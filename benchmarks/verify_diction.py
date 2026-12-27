"""Compare written notes and sung phonemes from the Wasm resolver with Python."""

import argparse
import json
import os
import re
import subprocess
from fractions import Fraction
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np

from concert.diction import singer
from concert.diction.lexicon import VOWEL_PHONES, stresses
from concert.performance.perform import segments
from concert.performance.production import Production
from concert.performance.score import _set_phones, _vocal_syllables
from concert.voice import persona

SONGS = (
    "row-home/production",
    "danny-boy/production",
    "leaving-of-liverpool/production",
    "wild-rover/production",
    "wild-rover/ensemble",
)


def coordinate(anchor):
    bar, beat = anchor.split(":")
    return int(bar), float(Fraction(beat))


def cases(production):
    part = production.vocal_part
    abc = production.path("score").read_text()
    voice = re.search(
        r'^V:(\S+)\s+name="' + re.escape(part.name) + '"', abc, re.MULTILINE
    )
    bpm = float(
        next(
            mark.value
            for part_with_tempo in (part, production.score.parts[0])
            for mark in part_with_tempo.marks
            if mark.kind == "tempo"
        )
    )
    quarter = 60.0 / bpm
    written = _vocal_syllables(part)
    starts = {note.position.anchor: i for i, (note, _) in enumerate(written)}
    phrases = [phrase["start"] for phrase in production.performance()["phrases"]]
    for i, anchor in enumerate(phrases):
        end = phrases[i + 1] if i + 1 < len(phrases) else None
        group = written[starts[anchor] : starts[end] if end else None]
        pieces = [dict(piece) for _, piece in group]
        _set_phones(pieces, production.lexicon, production.accent)
        word = ""
        stress = []
        for piece in pieces:
            word += piece["word"].rstrip("-")
            if not piece["word"].endswith("-"):
                stress.extend(
                    stresses(production.lexicon[word.lower()], production.accent)
                )
                word = ""
        expected = []
        for (note, _), piece, level in zip(group, pieces, stress, strict=True):
            phones = piece["ph"]
            vowel = next(i for i, phone in enumerate(phones) if phone in VOWEL_PHONES)
            at = float(part.bar_starts[note.position.label] + note.position.beat)
            notes = []
            for item in piece["notes"]:
                duration = item["d"] / 2  # Python stores written lengths in eighths.
                notes.append({"midi": item["midi"], "duration": duration, "start": at})
                at += duration
            expected.append(
                {
                    "phones": {
                        "onset": phones[:vowel],
                        "nucleus": phones[vowel],
                        "coda": phones[vowel + 1 :],
                        "stress": level,
                    },
                    "notes": notes,
                }
            )
        timed = [
            piece
            | {
                "t": item["notes"][0]["start"] * quarter,
                "d": sum(note["duration"] for note in item["notes"]) * quarter,
                "interpretation": {},
            }
            for piece, item in zip(pieces, expected, strict=True)
        ]
        planned = segments({"lines": [{"i": 0, "syl": timed}]})
        yield {
            "label": f"{part.name} {anchor}",
            "sources": {
                "abc": abc,
                "voice": voice[1],
                "lexicon": production.path("lexicon").read_text(),
                "accent": production.accent,
                "start": coordinate(anchor),
                "end": coordinate(end) if end else None,
            },
            "expected": expected,
            "timing": [
                {k: segment[k] for k in ("ph", "syl", "role", "t0", "t1")}
                for segment in planned
            ],
        }


def compare_personas(native, sources, full):
    """Compare authored controls with Python-resolved source and track overrides."""
    performance = json.loads(Path("songs/row-home/performance.json").read_text())
    personas = json.loads(Path("songs/danny-boy/performance.json").read_text())[
        "personas"
    ]
    voices = (
        sorted(Path("singers").glob("*/profile.json"))
        if full
        else [singer.profile_path("tenor")]
    )
    with TemporaryDirectory() as folder:
        target = Path(folder) / "preview.f32"
        for path in voices:
            name = path.parent.name
            request = dict(
                sources,
                voice="Voice",
                profile=json.loads(path.read_text()),
                compiled=list(path.with_name("compiled.voice").read_bytes()),
                transpose=0,
                syllable_count=3,
                production={
                    "performance": performance,
                    "lead": "Voice",
                    "anchor": "2:0",
                },
            )

            def render(reading, request=request):
                performance["personas"] = {"2:0": reading}
                subprocess.run(
                    [native, "preview", "-", target],
                    input=json.dumps(request).encode(),
                    check=True,
                )
                return np.fromfile(target, dtype="<f4")

            plain = render({})
            for anchor in ["27:5/2", "29:5/2"] if full else ["29:5/2"]:
                reading = personas[anchor]
                score = {
                    "singer": name,
                    "transpose": 0,
                    "lines": [{"t0": 0, "t1": 1, "persona": reading}],
                }
                settings = persona.line_cfg(score, 0)
                tracks = {
                    "cr": 1,
                    "f0": [200],
                    "db": [0.0],
                    "tension": [0.5],
                    "breath": [0.0],
                }
                persona.shape_perf(tracks, score)
                expected = render(
                    {
                        "voice": settings,
                        "tracks": [
                            tracks["db"][0],
                            tracks["breath"][0],
                            round(tracks["tension"][0] - 0.5, 12),
                        ],
                    }
                )
                if np.array_equal(expected, plain):
                    raise ValueError(f"{name}: silent persona at {anchor}")
                np.testing.assert_allclose(
                    render(reading),
                    expected,
                    rtol=0,
                    atol=1e-6,
                    equal_nan=False,
                    err_msg=f"{name} at {anchor}",
                )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("wasm", type=Path)
    parser.add_argument("--all", action="store_true")
    args = parser.parse_args()
    examples = []
    for path in SONGS if args.all else SONGS[:2]:
        production = Production.load(Path("songs", path + ".json"))
        for name, member in production.cast.items():
            if "voice" in member:
                phrases = cases(production.for_voice(name))
                examples.extend(phrases if args.all else [next(phrases)])
    if native := os.environ.get("CONCERT_NATIVE"):
        compare_personas(native, examples[0]["sources"], args.all)
    subprocess.run(
        ["node", "baseline/tests/verify_editor_diction.mjs", args.wasm],
        input=json.dumps(examples),
        text=True,
        check=True,
    )


if __name__ == "__main__":
    main()
