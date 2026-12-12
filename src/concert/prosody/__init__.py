"""Build an offline authoring page from Concert's vocal score."""

from concert.performance import score
from concert.performance.production import Production


def catalogue(production: Production, reference: str) -> dict:
    """Describe the written lead phrases for the offline editor."""
    vocal = score.build(production=production, include_notation=True)
    lines = []
    for phrase, line in zip(
        production.data("performance")["phrases"], vocal["lines"], strict=True
    ):
        lines.append(
            {
                "anchor": phrase["start"],
                "verse": line["verse"],
                "section": "Chorus" if phrase["mood"] == "chorus" else "Verse",
                "text": line["text"],
                "syllables": [syllable["word"] for syllable in line["syl"]],
                "notation": line["notation"],
                "arc": line["arc"][:4],
            }
        )
    return {
        "production": reference,
        "title": vocal["title"],
        "bpm": vocal["bpm"],
        "lines": lines,
    }
