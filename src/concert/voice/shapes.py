"""shapes.py - where a singer's targets and fitted shape table live, and how they are loaded.

A singer's formant targets and starting postures are source data in singers/<name>/targets.json. The shape table is
derived from them by concert-fit and written to build/<name>/shapes.json, so the table always matches the tract model.
"""

import json
import os
from functools import cache
from hashlib import sha256
from pathlib import Path

from concert import ROOT


def build_path(build: Path, singer: str) -> Path:
    """Keep fitted shapes in the build even for an external profile."""
    key = sha256(singer.encode()).hexdigest() if Path(singer).is_absolute() else singer
    return build / key / "shapes.json"


def path(singer: str) -> str:
    """Where the fitted shape table of `singer` is written."""
    return str(build_path(Path(ROOT, "build"), singer))


@cache
def load(singer: str) -> dict:
    """The fitted shape table of `singer`: sound -> {"art": posture, "F": formants, "target", "cost"}."""
    p = path(singer)
    if not os.path.exists(p):
        raise SystemExit(
            f"no shape table for {singer}: run concert-fit --singer {singer}"
        )
    return json.loads(Path(p).read_text())
