"""Compare complete harp-stem renders from prepared arrangement controls."""

import argparse
import math
from multiprocessing.pool import Pool
from pathlib import Path
from struct import pack
from time import perf_counter

import numpy as np
from i30_targets import browser, native
from i31_voice import digest

from concert_tools.wav import write_wav

PACKET = "harp.bin"


def model_packet(path: Path, group, frames: int, shift: int) -> None:
    """Prepare initial plucks and resonator coefficients without rendering stems."""
    from concert.band import dsp, harp
    from concert.band.render import harp_notes

    jobs = harp_notes(group)
    strings = list(
        harp.prepare_sympathetic(
            group.sympathetic_strings, shift=shift, tuning=group.harp_tuning
        )
    )
    with path.open("wb") as stream:
        stream.write(
            pack("<4s4I", b"HARP", frames, len(jobs), len(harp.BOARD), len(strings))
        )
        for kind, hz, q in (("hp", 165, 0.62), ("hp", 125, 0.6), ("lp", 5200, 0.6)):
            stream.write(pack("<5d", *dsp.biquad_coefs(kind, hz, q)))
        for frequency, q, left, right in harp.BOARD:
            omega = dsp.TAU * frequency / dsp.SR
            alpha = math.sin(omega) / (2 * q)
            a0 = 1 + alpha
            # Match the coefficient precision of Python's generated modal bank.
            stream.write(
                pack(
                    "<5d",
                    float(f"{alpha / a0:.9g}"),
                    float(f"{2 * math.cos(omega) / a0:.12g}"),
                    float(f"{(1 - alpha) / a0:.12g}"),
                    float(f"{left:.6g}"),
                    float(f"{right:.6g}"),
                )
            )
        for delay, *controls in strings:
            stream.write(pack("<I7d", delay, *controls))
        for time, note, velocity, duration, kind, seed in jobs:
            primary, secondary, count, dead, gain, pre, noise = harp.prepare_pluck(
                note + shift, velocity, duration, seed, kind, tune=group.harp_tuning
            )
            pan = min(1.0, max(0.0, (note - 46) / 26.0)) * math.pi / 2
            stream.write(
                pack(
                    "<i2d3IdI",
                    int(time * dsp.SR) - pre,
                    math.cos(pan),
                    math.sin(pan),
                    count,
                    dead,
                    pre,
                    gain,
                    len(noise),
                )
            )
            np.asarray(noise, dtype="<f8").tofile(stream)
            for delay, b, p, stiffness, tuning, initial in (primary, secondary):
                stream.write(pack("<I4d", delay, b, p, stiffness, tuning))
                np.asarray(initial, dtype="<f8").tofile(stream)


def verify(
    production: Path,
    work: Path,
    executable: Path,
    wasm: Path,
    reference_wav: Path | None = None,
) -> None:
    """Check the harp stem against the existing WAV or a fresh floating-point render."""
    from concert.band import dsp
    from concert.band.render import LEVEL, do_harp
    from concert.performance.production import Production
    from concert.performance.render import validate_references
    from concert.voice.persona import transpose

    definition = Production.load(production)
    group = validate_references(definition).group
    shift = transpose(definition.audio)
    frames = int(group.duration * dsp.SR)
    packets = work / "input"
    packets.mkdir(parents=True)
    model_packet(packets / PACKET, group, frames, shift)
    reference = expected = None
    if reference_wav is None:
        started = perf_counter()
        with Pool(2) as pool:
            reference = np.asarray(do_harp(pool, group, frames, shift), dtype="<f8")
        print(f"Python harp stem: {perf_counter() - started:.3f} s", flush=True)
    else:
        expected = digest(reference_wav)
    check_stem(work, executable, wasm, frames, reference, expected, LEVEL["harp"])


def check_stem(work, executable, wasm, frames, reference, expected, gain):
    """Exercise both hosts with one prepared bank and one reference."""
    packets = work / "input"
    for host in ("native", "browser"):
        output = work / host
        output.mkdir()
        if host == "native":
            result = native(executable, packets, output, 1)
        else:
            result = browser(wasm, packets, output, [PACKET], 1)
        audio = np.fromfile(output / PACKET, dtype="<f8")
        if audio.size != 2 * frames or not np.isfinite(audio).all():
            raise ValueError(f"{host} harp stem has an invalid frame count or samples")
        channels = audio.reshape((2, frames))
        if reference is not None:
            peak = float(np.max(np.abs(channels - reference)))
            if not np.any(reference) or peak > 1e-6:
                raise ValueError(
                    f"{host} harp stem exceeds the 1e-6 sample tolerance: {peak}"
                )
            print(f"{host} harp stem: peak residual {peak:.3e}; {result}", flush=True)
        else:
            wave = output / "harp.wav"
            write_wav(str(wave), list(channels), gain)
            if digest(wave) != expected:
                raise ValueError(
                    f"{host} harp stem WAV differs from the Python reference"
                )
            print(f"{host} harp stem WAV matches the reference; {result}", flush=True)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("production", "work", "native", "wasm"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    verify(args.production, args.work, args.native, args.wasm)


if __name__ == "__main__":
    main()
