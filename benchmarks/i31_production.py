"""Prepare the voice-and-harp production and verify both complete renders."""

import argparse
import math
import struct
from pathlib import Path
from random import Random
from tempfile import TemporaryDirectory

import numpy as np
from i30_targets import browser, native
from i31_harp import model_packet
from i31_stem import prepare as prepare_voice

from concert.band import dsp
from concert.band.render import LEVEL
from concert.mix import mix
from concert.performance.production import Production
from concert.performance.render import validate_references

PACKET = "production.bin"


def prepare(plan: Path, output: Path) -> Path:
    """Bundle pre-render controls and deterministic dither state."""
    production = Production.load(Path("songs/row-home/production.json"))
    arrangement = validate_references(production).group
    output.mkdir(parents=True, exist_ok=True)
    frames = int(arrangement.duration * dsp.SR)
    with TemporaryDirectory() as directory:
        voice = Path(directory) / "voice.bin"
        harp = Path(directory) / "harp.bin"
        prepare_voice(plan, voice)
        model_packet(harp, arrangement, frames, production.audio["transpose"])
        voice_data, harp_data = voice.read_bytes(), harp.read_bytes()
    packet = output / PACKET
    with packet.open("wb") as stream:
        stream.write(
            struct.pack("<4sIII", b"CP01", frames, len(voice_data), len(harp_data))
        )
        stream.write(struct.pack("<624I", *Random(1).getstate()[1][:-1]))
        filters = (
            *mix.V_HP,
            *mix.V_EQ,
            *mix.V_ESS,
            *mix.PRES,
            *mix.BAND_EQ,
            *mix.KC,
            ("hs", 6500.0, 0.6, -1.5),
            ("hp", 28.0, 0.6),
        )
        for row in filters:
            coeffs = dsp.biquad_coefs(*row) if isinstance(row[0], str) else row
            stream.write(struct.pack("<5d", *coeffs))
        for phase in (0.25, 0.5, 0.75):
            coeffs = []
            for k in range(-11, 13):
                x = math.pi * (phase - k)
                coeffs.append(math.sin(x) / x * (0.5 + 0.5 * math.cos(x / 12.5)))
            stream.write(struct.pack("<24d", *coeffs))
        v, h = mix.STAGE["voice"], mix.STAGE["harp"]
        stream.write(
            struct.pack(
                "<13d", *v[3], *h[3], *v[1:3], *h[1:3], h[0], LEVEL["harp"], mix.TARGET
            )
        )
        stream.write(voice_data)
        stream.write(harp_data)
    return packet


def verify(
    packet: Path, reference: Path, output: Path, binary: Path, wasm: Path
) -> None:
    """Check the whole stereo waveform on the two Rust hosts."""
    expected = np.fromfile(reference / "master.f32le", dtype="<f4").reshape(2, -1)
    for host in ("native", "browser"):
        folder = output / host
        folder.mkdir(parents=True)
        if host == "native":
            result = native(binary, packet.parent, folder, 1)
        else:
            result = browser(wasm, packet.parent, folder, [PACKET], 1)
        audio = np.fromfile(folder / PACKET, dtype="<f8").reshape(2, -1)
        if audio.shape != expected.shape or not np.isfinite(audio).all():
            raise ValueError(
                f"{host} changed the production clock or produced non-finite samples"
            )
        residual = audio - expected
        peak = np.abs(residual).max()
        if peak > 1e-6:
            raise ValueError(
                f"{host} full stereo parity failed: peak residual {peak:.3e}"
            )
        print(
            f"{host}: full stereo peak residual {peak:.3e}; measurements {result}",
            flush=True,
        )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("plan", "reference", "work", "native", "wasm"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    packet = prepare(args.plan, args.work / "packets")
    verify(packet, args.reference, args.work, args.native, args.wasm)


if __name__ == "__main__":
    main()
