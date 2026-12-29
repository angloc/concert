"""Compare both check reports and exit status outside the checkout."""

import json
import subprocess
import sys
from contextlib import redirect_stderr, redirect_stdout
from difflib import unified_diff
from io import StringIO
from pathlib import Path
from tempfile import TemporaryDirectory

from concert.performance.check import run


def compare(binary: Path, folder: Path, production: Path, expected: bool) -> None:
    for options in ([], ["--json"]):
        stdout, stderr = StringIO(), StringIO()
        with redirect_stdout(stdout), redirect_stderr(stderr):
            ok = run(production, (), as_json=bool(options))
        assert ok == expected, (production, stdout.getvalue(), stderr.getvalue())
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
            if reference.getvalue() != actual:
                raise AssertionError(
                    "".join(
                        unified_diff(
                            reference.getvalue().splitlines(True),
                            actual.splitlines(True),
                            "Python",
                            "native",
                        )
                    )
                )
        assert result.returncode == int(not ok)


def paired_scores(binary: Path, folder: Path) -> None:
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
            compare(binary, folder, production, not overrides)


def verify(binary: Path, folder: Path) -> None:
    paired_scores(binary, folder)
    songs = Path("songs").resolve()
    for filename in ("production.json", "ensemble.json"):
        for production in sorted(songs.glob(f"*/{filename}")):
            compare(binary, folder, production, True)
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
        compare(binary, folder, production, False)
        target.clear()
        target.update(initial)


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        verify(Path(sys.argv[1]).absolute(), Path(directory))
    print(
        "Native check matched Python for ABC, MusicXML, bundled productions and invalid inputs."
    )
