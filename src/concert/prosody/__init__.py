"""Build an offline authoring page from Concert's vocal score."""

from pathlib import Path

from concert import ROOT
from concert.page.offline import OfflinePage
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


def build_page(output: Path, version: str) -> None:
    """Build one editor with scores that can be opened without a separate file."""
    catalogues = [
        catalogue(Production.load(Path(ROOT, ref)), ref)
        for ref in (
            "songs/wild-rover/production.json",
            "songs/danny-boy/production.json",
        )
    ]
    OfflinePage().write(
        "src/concert/prosody/editor.html",
        output,
        version=version,
        catalogues=catalogues,
    )
