"""Compare native and Chromium dry voice rendering with the Python phrase."""

import struct
from pathlib import Path

from fixture_io import write_json
from i30_targets import browser, native
from i31_voice import check

WORKER = Path(__file__).resolve().parents[1] / "crates/voice/worker.js"
PACKET = "voice.bin"


def render_packet(
    host: str, binary: Path, source: Path, output: Path, runs: int
) -> dict:
    """Run a prepared phrase or stem on the selected voice host."""
    if host == "native":
        return native(binary, source, output, runs)
    return browser(binary, source, output, [PACKET], runs, worker=WORKER)


def check_hosts(
    source: Path,
    reference: Path,
    work: Path,
    executable: Path,
    wasm: Path | None = None,
) -> None:
    """Compare each requested host with one independent voice reference."""
    hosts = {"native": executable}
    if wasm is not None:
        hosts["browser"] = wasm
    for host, binary in hosts.items():
        output = work / host
        output.mkdir(parents=True)
        timings = render_packet(host, binary, source, output, 1)
        write_json(output / "timings.json", timings)
        if not check_packet(reference, output):
            raise ValueError(f"{source.name} voice parity failed on {host}")
        print(f"{host}: {timings}", flush=True)


def check_packet(fixture: Path, output: Path) -> bool:
    """Decode one host response and compare the clock and samples."""
    packed = output / PACKET
    with packed.open("rb") as stream:
        rate, channels, first, frames = struct.unpack("<IIiI", stream.read(16))
        (output / "mono.f64le").write_bytes(stream.read())
    write_json(
        output / "voice.json",
        {
            "sample_rate_hz": rate,
            "channel_count": channels,
            "first_sample": first,
            "frames": frames,
        },
    )
    return check(fixture, output)
