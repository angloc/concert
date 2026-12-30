"""The instruments: physical models of harp, bowed strings, whistle and pipes, placed on the singer's clock."""

import json
from pathlib import Path

from concert import ROOT


def model(name: str) -> dict:
    """Read the same physical parameters embedded by the native renderer."""
    return json.loads(Path(ROOT, "shared", "band", name).read_text(encoding="utf-8"))
