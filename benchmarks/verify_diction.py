"""Compare written notes and sung phonemes from the Wasm resolver with Python."""

import argparse
import json
import re
import subprocess
from fractions import Fraction
from pathlib import Path

from concert.diction.lexicon import VOWEL_PHONES, stresses
from concert.performance.perform import segments
from concert.performance.production import Production
from concert.performance.score import _set_phones, _vocal_syllables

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
    subprocess.run(
        ["node", "benchmarks/editor-engine/tests/verify.mjs", args.wasm],
        input=json.dumps(examples),
        text=True,
        check=True,
    )


if __name__ == "__main__":
    main()
