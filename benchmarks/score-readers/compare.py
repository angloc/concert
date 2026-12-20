"""Print a deterministic reader comparison using the locked music21 corpus."""

import re
import subprocess
from collections import Counter
from dataclasses import replace
from fractions import Fraction
from pathlib import Path
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

import music21

from concert.score import read_score, write_musicxml

CASES = Path(__file__).parent / "cases"
EXTERNAL = Path(music21.__file__).parent
BIN = Path("build/probe/debug/score-readers")


def run(op, path, *args):
    result = subprocess.run(
        [BIN, op, path, *args], check=False, capture_output=True, timeout=20
    )
    if result.returncode:
        if result.returncode != 1:
            raise RuntimeError(result.stderr.decode())
        return None
    return result.stdout


def projection(score):
    return [
        (
            part.name,
            [
                (
                    n.position.anchor,
                    n.duration,
                    n.pitch,
                    n.tie,
                    [word.text for word in n.lyrics if word.text],
                )
                for n in part.notes
            ],
            [(c.position.anchor, c.symbol, c.pitch_classes) for c in part.chords],
            sorted(
                (
                    m.position.anchor,
                    m.kind,
                    Fraction(m.value) if m.kind == "tempo" else m.value,
                )
                for m in part.marks
                if m.kind in ("dynamic", "tempo", "metre")
            ),
        )
        for part in score.parts
    ]


def controls():
    abc = read_score(CASES / "duet.abc")
    xml = read_score(CASES / "duet.musicxml")
    assert projection(abc) == projection(xml)
    assert [p.name for p in abc.parts] == ["Song", "Bass"]
    assert abc.parts[0].chords[0].pitch_classes == {0, 2, 4, 7}
    part = read_score(CASES / "offsets.musicxml").parts[0]
    assert [n.position.anchor for n in part.notes] == [
        "0:0",
        "12a#1:0",
        "12a#1:0",
        "12a#1:1",
        "12a#1:0",
        "12a#2:0",
    ]
    assert part.notes[0].duration == Fraction(1, 3)
    assert part.notes[4].staff == 2 and part.notes[-1].duration == 2
    assert any(
        m.kind == "dynamic" and m.position.anchor == "12a#1:2/3" for m in part.marks
    )
    print("Length collision:", run("collision", CASES / "thirds.abc").decode().strip())


def voice(path, score):
    results = []
    for key, name in re.findall(
        r'^V:(\S+)\s+name="([^"]+)"', path.read_text(), re.MULTILINE
    ):
        output = run("voice", path, key)
        if not output:
            results.append(key + "-reject")
            continue
        part = next(p for p in score.parts if p.name == name)
        actual = [
            (
                int(bar),
                Fraction(float(beat)),
                Fraction(float(length)),
                int(midi) if midi else None,
                tie == "true",
            )
            for bar, beat, length, midi, tie in (
                line.split("\t") for line in output.decode().splitlines()
            )
        ]
        expected = [
            (
                n.position.bar,
                n.position.beat,
                n.duration,
                n.pitch,
                n.tie in ("start", "continue"),
            )
            for n in part.notes
        ]
        results.append(key + ("-same" if actual == expected else "-diff"))
    return ",".join(results) or "no-named-voice"


def normalise(score):
    # Distinguish changes in musical value from 90.00 being written as 90.
    def mark(m):
        return replace(m, value=str(Fraction(m.value))) if m.kind == "tempo" else m

    return replace(
        score,
        parts=tuple(replace(p, marks=tuple(map(mark, p.marks))) for p in score.parts),
    )


def roundtrip(op, path, score, tmp):
    data = run(op, path)
    if data is None:
        return "reject"
    copy = tmp / ("copy" + (".abc" if op == "rewrite" else ".musicxml"))
    copy.write_bytes(data)
    try:
        other = read_score(copy)
    except (ValueError, ET.ParseError):
        return "unreadable"
    if score == other:
        return "same"
    left, right = normalise(score), normalise(other)
    if left == right:
        return "tempo-format"
    kinds = set()
    if left.title != right.title:
        kinds.add("title")
    if len(left.parts) != len(right.parts):
        kinds.add("parts")
    for a, b in zip(left.parts, right.parts, strict=False):
        for field in ("id", "name", "bars", "notes", "chords", "marks"):
            if getattr(a, field) != getattr(b, field):
                kinds.add(field)
        if a.marks != b.marks:
            kinds.update(m.kind for m in (Counter(a.marks) - Counter(b.marks)))
    return "+".join(sorted(kinds)) or "diff"


def elements(op, path, xml):
    data = run(op, path)
    if data is None:
        return "reject"
    tags = []
    for line in data.decode().splitlines():
        name, start, end = line.split("\t")
        raw = xml[int(start) : int(end)]
        if not raw.startswith(b"<") or not raw.endswith(b">"):
            return "range"
        tags.append(name)
    return (
        "same"
        if tags == [n.tag.split("}")[-1] for n in ET.fromstring(xml).iter()]
        else "diff"
    )


def compare_xml(path, tmp):
    if path.suffix == ".mxl":
        with ZipFile(path) as archive:
            root = ET.fromstring(archive.read("META-INF/container.xml")).find(
                ".//{*}rootfile"
            )
            xml = archive.read(root.attrib["full-path"])
    else:
        xml = path.read_bytes()
    tree = elements("tree", path, xml)
    if tree == "reject" and elements("tree-dtd", path, xml) == "same":
        tree = "needs-dtd"
    stream = elements("stream", path, xml)
    try:
        score = read_score(path)
    except (ValueError, ET.ParseError):
        return "no-reference", tree, stream
    return roundtrip("musicxml", path, score, tmp), tree, stream


def compare_abc(path, tmp):
    tunes = run("abc", path)
    count = tunes.decode().strip() if tunes else "reject"
    score = read_score(path)
    out = tmp / "score.musicxml"
    write_musicxml(score, out)
    assert score == read_score(out)
    mxl = tmp / "score.mxl"
    with ZipFile(mxl, "w", ZIP_DEFLATED) as archive:
        archive.writestr(
            ZipInfo("META-INF/container.xml"),
            '<container><rootfiles><rootfile full-path="nested/part.xml"/></rootfiles></container>',
            compress_type=ZIP_DEFLATED,
        )
        archive.writestr(
            ZipInfo("nested/part.xml"), out.read_bytes(), compress_type=ZIP_DEFLATED
        )
    assert score == read_score(mxl)
    return (
        count,
        roundtrip("rewrite", path, score, tmp),
        voice(path, score),
        *compare_xml(out, tmp),
        *compare_xml(mxl, tmp),
    )


def main():
    controls()
    with TemporaryDirectory() as folder:
        tmp = Path(folder)
        print("ABC tunes rewrite voice XML(model tree stream) MXL(model tree stream)")
        for path in [
            *sorted(Path("songs").rglob("*.abc")),
            *sorted(CASES.glob("*.abc")),
            EXTERNAL / "corpus/ryansMammoth/LimerickLassJig.abc",
        ]:
            print(
                path.parent.name + "/" + path.name, *compare_abc(path, tmp), flush=True
            )
        print("Independent XML/MXL model tree stream")
        suite = EXTERNAL / "musicxml/lilypondTestSuite"
        for path in [
            *sorted(CASES.glob("*.musicxml")),
            *(
                next(suite.glob(key + "-*"))
                for key in (
                    "21e",
                    "23a",
                    "33b",
                    "42a",
                    "43c",
                    "46d",
                    "61b",
                    "61d",
                    "90a",
                )
            ),
            EXTERNAL / "corpus/bach/bwv66.6.mxl",
        ]:
            print(path.name, *compare_xml(path, tmp), flush=True)


if __name__ == "__main__":
    main()
