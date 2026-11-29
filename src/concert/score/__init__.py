"""Read ABC and MusicXML into the Concert score model."""

from pathlib import Path

from .interchange import read_score
from .model import Score

__all__ = ["Score", "read_score", "write_musicxml"]


def write_musicxml(score: Score, path: Path) -> None:
    """Write the score's notation as partwise MusicXML."""
    path.write_bytes(score._musicxml)
