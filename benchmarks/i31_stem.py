"""Prepare and verify a complete vocal stem on the production sample clock."""

import argparse
import math
import struct
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
from i30_targets import browser, native
from i31_curve_packet import pack_curves
from i31_targets import PACKET, WORKER
from i31_voice import PCM, check, digest, read_json, write_json

from concert.performance.production import Production
from concert.voice import engine, sing


def prepare(build: Path, packet: Path, reference: Path | None = None) -> None:
    """Bundle the lead phrases and save the floating-point Python reference."""
    plan = read_json(build / "resolved-plan.json")
    lead = plan["lead"]
    files = plan["performers"][lead]
    if "offset_ms" in files:
        offset = files["offset_ms"]
    else:
        production = Production.load(Path(plan["production"]))
        offset = production.cast.get(lead, {}).get("offset_ms", 0)
    score = read_json(build / files["score"])
    perf = sing.prepare(read_json(build / files["controls"]), score)
    shapes = read_json(build / files["shapes"])
    settings = {
        int(k): v for k, v in read_json(build / files["voice_settings"]).items()
    }
    windows = files["windows"]
    lines = [
        item["i"]
        for item in score["lines"]
        if windows is None or any(start <= item["t0"] < end for start, end in windows)
    ]
    frames = math.ceil(perf["total"] * sing.SR)
    with packet.open("wb") as output, TemporaryDirectory() as temporary:
        output.write(
            struct.pack(
                "<4siIIi",
                b"STEM",
                0,
                frames,
                len(lines),
                round(offset * sing.SR / 1000),
            )
        )
        phrase = Path(temporary) / PACKET
        for line in lines:
            controls = {k: perf[k] for k in ("cr", "f0", "db", "tension", "breath")}
            controls.update(
                {
                    k: [item for item in perf[k] if item["line"] == line]
                    for k in ("segs", "breaths")
                }
            )
            pack_curves(
                {
                    "line_index": line,
                    "controls": controls,
                    "voice": perf["_voice"][line],
                    "settings": engine.CFG | settings[line],
                    "shapes": shapes,
                },
                phrase,
                phonemes=True,
            )
            data = phrase.read_bytes()
            output.write(
                struct.pack("<II", len(data), bool(settings[line].get("mic", 0)))
            )
            output.write(data)
    if reference is None:
        return
    perf["_shapes"] = shapes
    perf["_line_cfg"] = settings
    samples = sing.timeline(perf, lines, offset_ms=offset)
    reference.mkdir()
    waveform = reference / "mono.f64le"
    np.asarray(samples, dtype=PCM).tofile(waveform)
    write_json(
        reference / "voice.json",
        {
            "sample_rate_hz": sing.SR,
            "channel_count": 1,
            "first_sample": 0,
            "frames": frames,
            "waveform_sha256": digest(waveform),
        },
    )


def verify(build: Path, work: Path, executable: Path, wasm: Path) -> None:
    """Check that each host independently matches the same Python waveform."""
    work.mkdir()
    source, reference = (work / name for name in ("input", "python"))
    source.mkdir()
    prepare(build, source / PACKET, reference)
    for host in ("native", "browser"):
        output = work / host
        output.mkdir()
        if host == "native":
            timings = native(executable, source, output, 1)
        else:
            timings = browser(wasm, source, output, [PACKET], 1, worker=WORKER)
        with (output / PACKET).open("rb") as stream:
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
        write_json(output / "timings.json", timings)
        if not check(reference, output):
            raise ValueError(f"Vocal stem parity failed on {host}")
        print(f"{host}: {timings}", flush=True)


def main() -> None:
    """Verify a lead stem built from an existing resolved production plan."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("plan", "work", "native", "wasm"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    verify(args.plan, args.work, args.native, args.wasm)


if __name__ == "__main__":
    main()
