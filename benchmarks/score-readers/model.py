"""Capture the written events and independent Python clock for Rust model tests."""

from pathlib import Path

from concert.score import read_score


def capture(filename: str) -> None:
    """Emit pipe-separated rows for the fixed, pipe-free comparison cases."""
    score = read_score(Path(__file__).parent / "cases" / filename)
    print("score", filename, score.title, sep="|")
    for part in score.parts:
        print("part", part.id, part.name, sep="|")
        for bar in part.bars:
            print("bar", bar.start.anchor, bar.duration, int(bar.implicit), sep="|")
        for note in part.notes:
            anchor = note.position.anchor
            print(
                "note",
                anchor,
                part.resolve_anchor(anchor),
                note.duration,
                "rest" if note.rest else note.pitch,
                note.spelling or "",
                note.tie or "",
                note.voice,
                note.staff,
                int(note.hidden),
                sep="|",
            )
            for lyric in note.lyrics:
                print(
                    "lyric",
                    lyric.verse,
                    lyric.text,
                    lyric.syllabic or "",
                    lyric.extend or "",
                    sep="|",
                )
        for mark in part.marks:
            anchor = mark.position.anchor
            print(
                "mark",
                anchor,
                part.resolve_anchor(anchor),
                mark.kind,
                mark.value,
                mark.staff,
                sep="|",
            )
        for chord in part.chords:
            print(
                "chord",
                chord.position.anchor,
                chord.symbol,
                chord.root,
                chord.bass,
                chord.staff,
                *sorted(chord.pitch_classes),
                sep="|",
            )


if __name__ == "__main__":
    for case in ("duet.abc", "duet.musicxml", "offsets.musicxml"):
        capture(case)
