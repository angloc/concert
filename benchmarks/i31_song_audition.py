"""Bundle a saved production into the song-wide offline prosody editor."""

import gzip
import subprocess
from base64 import b64encode
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
from fixture_io import PCM, read_json
from i31_targets import PACKET, WORKER

from concert_tools.page.offline import OfflinePage


def build_page(
    build: Path,
    wasm: Path,
    native: Path,
    output: Path,
    *,
    production: tuple[Path, Path] | None = None,
    version: str | None = None,
    phrases,
) -> None:
    """Package saved phonemes for every line and measure its playback gain."""
    catalogue = read_json(build / "prosody-score.json")["score"]
    packets = []
    models = {}
    with TemporaryDirectory() as temporary:
        directory = Path(temporary)
        packet = directory / PACKET
        rendered = directory / "rendered"
        rendered.mkdir()
        for anchor, payload, model, phrase in phrases:
            model_index = models.setdefault(model, len(models))
            packet.write_bytes(phrase)
            encoded = b64encode(gzip.compress(payload, compresslevel=4, mtime=0))
            subprocess.run(
                [native.resolve(), "1", directory, rendered],
                check=True,
                stdout=subprocess.DEVNULL,
            )
            samples = np.fromfile(rendered / PACKET, dtype=PCM, offset=16)
            peak = float(np.max(np.abs(samples)))
            if not np.isfinite(peak) or peak == 0:
                raise ValueError(f"Invalid reference peak for line {anchor}")
            packets.append((anchor, peak, model_index, encoded.decode("ascii")))
    OfflinePage().write(
        "web/prosody/editor.html",
        output,
        page_title=f"{catalogue['title']} · Prosody editor",
        catalogues=[catalogue],
        version=version,
        audition={
            "engine": b64encode(wasm.read_bytes()).decode("ascii"),
            "worker": WORKER.read_text(encoding="utf-8"),
            "packets": packets,
            "production": {
                "engine": b64encode(production[0].read_bytes()).decode("ascii"),
                "packet": b64encode(
                    gzip.compress(production[1].read_bytes(), mtime=0)
                ).decode("ascii"),
            }
            if production
            else None,
            "models": [
                b64encode(gzip.compress(data, compresslevel=4, mtime=0)).decode("ascii")
                for data in models
            ],
        },
    )
