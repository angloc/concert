"""Compare edited Rust playback with the Python planner on the same pitch input."""

import gzip
import re
import subprocess
from base64 import b64decode
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
from fixture_io import PCM
from i31_targets import PACKET


def phrase_packets(html: Path) -> list[bytes]:
    """Reassemble the line and shared model exactly as the editor does."""
    source = html.read_bytes()
    models = {
        int(key): gzip.decompress(b64decode(data))
        for key, data in re.findall(
            rb'<script data-audition-model="(\d+)"[^>]*>([^<]+)', source
        )
    }
    return [
        gzip.decompress(b64decode(data)) + models[int(index)]
        for index, data in re.findall(
            rb'<script data-audition-line="[^"]+"[^>]*data-model-index="(\d+)"[^>]*>([^<]+)',
            source,
        )
    ]


def render(native: Path, packet: bytes, edit: bytes | None = None):
    """Run the benchmark binary and return its sample clock and waveform."""
    with TemporaryDirectory() as temp:
        root = Path(temp)
        out = root / "out"
        out.mkdir()
        (root / PACKET).write_bytes(packet)
        command = [native.resolve(), "1", root, out]
        if edit is not None:
            edit_path = root / "edit.bin"
            edit_path.write_bytes(edit)
            command.append(edit_path)
        subprocess.run(command, check=True, stdout=subprocess.DEVNULL)
        output = (out / PACKET).read_bytes()
    return output[:16], np.frombuffer(output, dtype=PCM, offset=16)


def compare_edits(packets, native, edits, reference_native):
    """Render both sides on the same host to compare every sample exactly."""
    for number, reference, edit_packet, compromises in edits:
        expected_clock, expected = render(reference_native or native, reference)
        clock, samples = render(native, packets[number - 1], edit_packet)
        if clock != expected_clock or not np.array_equal(samples, expected):
            raise ValueError(f"Line {number} differs from the Python planner")
        print(
            f"Line {number}: identical samples, {compromises} pronunciation or timing compromises."
        )
