"""Render a written instrumental audition as a dry band stem."""

import argparse
from pathlib import Path

from concert.band import arrange, render
from concert.performance.production import Production
from concert.score.check import PitchRange, check_score


def main(argv: list[str] | None = None) -> None:
    """Check a solo audition score and render its bowed-string stem."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("production", type=Path)
    parser.add_argument("--out", type=Path, required=True, help="output directory")
    args = parser.parse_args(argv)
    production = Production.load(args.production)
    score = production.arrangement
    if score is None or len(score.parts) != 1:
        parser.error("The audition requires one instrumental part")
    (part,) = score.parts
    instrument = production.instrument(part.name)
    if instrument["family"] != "bowed":
        parser.error("The audition requires a bowed-string instrument")
    tempi = [mark for mark in part.marks if mark.kind == "tempo"]
    if not part.notes or len(tempi) != 1 or tempi[0].position != part.notes[0].position:
        parser.error("Write a single tempo at the start of the audition")
    findings = check_score(
        score,
        ranges={
            part.name: PitchRange(
                *instrument["pitch_range_midi"],
                transpose=instrument.get("tuning_cents", 0) / 100,
            )
        },
    )
    for finding in findings:
        print(finding)
    if findings:
        parser.error("Resolve the audition score findings before rendering")

    quarters = float(sum(bar.duration for bar in part.bars))
    duration = quarters * 60 / float(tempi[0].value)
    timed = {
        "total": duration,
        "lines": [],
        "tempo": {"positions": [0, quarters * 2], "times": [0, duration]},
    }
    args.out.mkdir(parents=True, exist_ok=True)
    render.render(
        arrange.from_score(timed, production=production),
        args.out,
        shift=0,
        stems=("strings",),
    )


if __name__ == "__main__":
    main()
