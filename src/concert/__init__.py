"""concert: songs rendered from a physical voice model, modelled instruments and a hand-drawn film."""

import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
"""The repository root: the data folders (songs/, singers/, accents/), film/ and build/."""


def main() -> None:
    """Forward the checkout command to the same binary used by the editor."""
    binary = os.environ.get(
        "CONCERT_NATIVE",
        os.path.join(ROOT, "build/editor-engine/release/concert-native"),
    )
    try:
        os.execv(binary, [binary, *sys.argv[1:]])
    except OSError as exc:
        raise SystemExit(f"{exc}. Run make native-cli or set CONCERT_NATIVE.") from exc
