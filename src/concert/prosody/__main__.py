"""Build the standalone prosody editor."""

import argparse
from pathlib import Path

from concert.prosody import build_page

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--out", type=Path, required=True)
parser.add_argument("--version", default="0.0.0")
args = parser.parse_args()
build_page(args.out, args.version)
