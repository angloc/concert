"""Read and fingerprint the shared binary64 parity fixtures."""

import json
from hashlib import file_digest
from pathlib import Path

import numpy as np

PCM = np.dtype("<f8")


def digest(path: Path) -> str:
    """Fingerprint a fixture payload."""
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def read_json(path: Path) -> dict:
    """Read a fixture or audition metadata document."""
    return json.loads(path.read_text())


def write_json(path: Path, value: dict) -> None:
    """Write deterministic fixture metadata."""
    path.write_text(json.dumps(value, indent=2, allow_nan=False) + "\n")
