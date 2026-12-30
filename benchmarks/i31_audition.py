"""Package the frozen Danny Boy phrase as an offline browser audition."""

import argparse
from base64 import b64encode
from pathlib import Path
from tempfile import TemporaryDirectory

from i31_targets import PACKET, WORKER, prepare

from concert_tools.page.offline import OfflinePage


def main() -> None:
    """Embed the control packet, Wasm module and worker in one HTML file."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixture", type=Path)
    parser.add_argument("wasm", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as temporary:
        source = Path(temporary)
        prepare(args.fixture, source)
        controls = b64encode((source / PACKET).read_bytes()).decode("ascii")
    OfflinePage().write(
        "crates/voice/audition.html",
        args.output,
        controls=controls,
        engine=b64encode(args.wasm.read_bytes()).decode("ascii"),
        worker=WORKER.read_text(encoding="utf-8"),
    )


if __name__ == "__main__":
    main()
