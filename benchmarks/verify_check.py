"""Compare both check reports and exit status outside the checkout."""

import json
import subprocess
import sys
from difflib import unified_diff
from pathlib import Path
from tempfile import TemporaryDirectory

REPORTS = Path("tests/fixtures/parity/check.json")


def portable(text, folder):
    return text.replace(str(folder), "$CASE").replace(str(Path.cwd()), "$ROOT")


def compare(binary, folder, production, expected, reports):
    for options in ([], ["--json"]):
        stdout, stderr = next(reports)
        result = subprocess.run(
            [
                Path(sys.executable).with_name("concert") if options else binary,
                "check",
                production,
                *options,
            ],
            env={"PATH": "", "CONCERT_NATIVE": str(binary)},
            cwd=folder,
            text=True,
            capture_output=True,
            check=False,
        )
        for reference, actual in ((stdout, result.stdout), (stderr, result.stderr)):
            actual = portable(actual, folder)
            if reference != actual:
                raise AssertionError(
                    "".join(
                        unified_diff(
                            reference.splitlines(True),
                            actual.splitlines(True),
                            "Python",
                            "native",
                        )
                    )
                )
        assert result.returncode == int(not expected)


def paired_scores(folder: Path):
    """Exercise the same written and tied syllables through both readers."""
    cases = Path("benchmarks/score-readers/cases").resolve()
    production = folder / "production.json"
    production.write_text(
        json.dumps(
            {
                "format_version": 1,
                "song": "./song.json",
                "cast": {
                    "solo": {
                        "part": "Song",
                        "voice": "baritone",
                        "accent": "irish-performance",
                    }
                },
            }
        )
    )
    (folder / "lexicon.txt").write_text("go G GOAT1\non LOT1 N\nhome HH GOAT1 M\n")
    (folder / "cues.json").write_text('{"format_version":1,"cues":{}}')
    for extension in ("abc", "musicxml"):
        (folder / "song.json").write_text(
            json.dumps(
                {
                    "score": str(cases / f"duet.{extension}"),
                    "performance": "performance.json",
                    "cues": "cues.json",
                    "lexicon": "lexicon.txt",
                }
            )
        )
        for overrides in ({}, {"syllables": {"1:2": {}}}, {"words": {"2:1": {}}}):
            phrase = {"start": "1:0", "verse": 1, "mood": "plain", **overrides}
            (folder / "performance.json").write_text(
                json.dumps(
                    {
                        "format_version": 1,
                        "rules": {},
                        "colour": {"plain": [0.42, 0.32]},
                        "mood_presets": {"plain": {"colour": "plain"}},
                        "phrases": [phrase],
                    }
                )
            )
            yield production, not overrides


def cases(folder: Path):
    yield from paired_scores(folder)
    songs = Path("songs").resolve()
    for filename in ("production.json", "ensemble.json"):
        for production in sorted(songs.glob(f"*/{filename}")):
            yield production, True
    production = folder / "production.json"
    data = json.loads((songs / "row-home/production.json").read_text())
    lead = data["cast"]["lead"]
    for target, key, value in (
        (data, "song", "./missing.json"),
        (data, "mix", {"room/~": False}),
        (lead, "voice", "missing"),
        (lead, "part", "unknown"),
        (lead, "sections", ["unknown"]),
        (data, "lead", "Harp"),
        (data, "mix", {"room_change": {"cue": "missing"}}),
    ):
        initial = target.copy()
        target[key] = value
        production.write_text(json.dumps(data))
        yield production, False
        target.clear()
        target.update(initial)


def verify(binary: Path, folder: Path) -> None:
    reports = iter(json.loads(REPORTS.read_text()))
    for production, expected in cases(folder):
        compare(binary, folder, production, expected, reports)
    assert next(reports, None) is None


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        verify(Path(sys.argv[1]).absolute(), Path(directory))
    print(
        "Native check matched preserved Python reports for ABC, MusicXML, bundled productions and invalid inputs."
    )
