"""Compare native and Chromium dry voice rendering with the Python phrase."""

import argparse
import json
import struct
from pathlib import Path
from tempfile import TemporaryDirectory
from time import perf_counter

import numpy as np
from i30_targets import browser, native
from i31_voice import PCM, check, digest, read_json, write_json

WORKER = Path(__file__).resolve().parents[1] / "crates/voice/worker.js"
PACKET = "voice.bin"


def prepare(
    fixture: Path,
    output: Path,
    *,
    compact: bool = False,
    curves: bool = False,
    phonemes: bool = False,
) -> float:
    """Resolve control frames and pack them without rendering audio."""
    from i31_curve_packet import pack_curves

    from concert.diction.opts import LEGATO

    path = fixture / "inputs.json"
    if digest(path) != read_json(fixture / "voice.json")["inputs_sha256"]:
        raise ValueError("Fixture input checksum mismatch")
    inputs = read_json(path)
    if curves or phonemes:
        if inputs["legato"] != LEGATO:
            raise ValueError("The fixture requires matching BIDE_LEGATO settings")
        started = perf_counter()
        pack_curves(inputs, output / PACKET, phonemes=phonemes)
        return perf_counter() - started
    return pack_controls(inputs, output / PACKET, compact=compact)


def pack_controls(inputs: dict, path: Path, *, compact: bool = False) -> float:
    """Pack the prepared dry voice controls for Rust."""
    from i31_curve_packet import SOURCE_CONTROLS

    from concert.diction.opts import LEGATO
    from concert.voice import engine, glottis, tube

    if inputs["legato"] != LEGATO:
        raise ValueError("The fixture requires matching BIDE_LEGATO settings")
    line = inputs["line_index"]
    started = perf_counter()
    c = engine.prepare_line(
        inputs["controls"] | {"_voice": {line: inputs["voice"]}},
        line,
        inputs["settings"],
        shapes=inputs["shapes"],
        gesture_only=compact,
    )
    seconds = perf_counter() - started
    _, (*state, index), gaussian = c.random.getstate()
    nasal = tube.nose_static(c.periods[0])
    register = c.settings.get("register_rd")
    settings = [
        *(c.settings[key] for key in SOURCE_CONTROLS),
        c.settings.get("effhp", 260.0),
        c.settings.get("lref", engine.LREF),
        c.voice.get("fry_bias", 0.12),
        c.onset,
        c.offset,
        c.stop,
        *(register or (0.0, 0.0, 0.0)),
        gaussian if gaussian is not None else 0.0,
    ]
    tracks = (
        c.times,
        c.periods,
        c.pitch,
        c.level,
        c.tension,
        c.breath,
        () if compact else c.lung_pressure,
        () if compact else c.mouth_pressure,
        c.glottis,
        c.voicing,
        c.inhale,
        c.phonation,
        () if compact else c.frication_modulation,
        () if compact else c.frication_cutoff,
        () if compact else c.frication_highpass,
        c.arc,
    )
    nuclei = [(g["t0"], g["t1"], engine.OPENV.get(g["ph"], 0)) for g in c.nuclei]
    with path.open("wb") as stream:
        stream.write(
            struct.pack(
                "<7I",
                2 if compact else 1,
                len(c.times),
                len(nuclei),
                index,
                gaussian is not None,
                bool(register),
                engine.REL,
            )
        )
        np.asarray(state, dtype="<u4").tofile(stream)
        for values in (
            settings,
            *(
                ()
                if compact
                else (list(zip(*tracks, strict=True)), c.coefficients, c.constants)
            ),
            [
                *nasal["mk"],
                *nasal["rad"],
                *nasal["s0"],
                *nasal["s1"],
                *(nasal[k] for k in ("gn", "hn", "hc", "hb", "ha")),
            ],
            glottis.TABLE,
            engine.kernel(2 * 19500.0 * c.periods[0]),
            nuclei,
        ):
            np.asarray(values, dtype=PCM).tofile(stream)
        if compact:
            for values in (c.acoustic_settings, tube.NAREA[:7], c.tract_tables):
                np.asarray(values, dtype=PCM).tofile(stream)
            # Adjacent values in each track compress better than interleaved rows.
            for values in (*(track for track in tracks if len(track)), *c.articulation):
                np.asarray(values, dtype=PCM).tofile(stream)
    return seconds


def run(args: argparse.Namespace) -> int:
    """Run one host and compare its binary64 output with the fixture."""
    args.output.mkdir(parents=True)
    with TemporaryDirectory() as temporary:
        source = Path(temporary)
        seconds = prepare(
            args.fixture,
            source,
            compact=args.compact,
            curves=args.curves,
            phonemes=args.phonemes,
        )
        result = render_packet(args.host, args.binary, source, args.output, args.runs)
    preparation = (
        "packet"
        if args.phonemes
        else "curve"
        if args.curves
        else "gesture"
        if args.compact
        else "control"
    )
    result[f"python_{preparation}_preparation_seconds"] = seconds
    write_json(args.output / "timings.json", result)
    print(json.dumps(result, indent=2))
    passed = check_packet(args.fixture, args.output)
    (args.output / PACKET).unlink()
    return 0 if passed else 1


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


def main() -> int:
    """Run one benchmark host with an existing Python capture."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("host", choices=("native", "browser"))
    parser.add_argument("fixture", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--runs", type=int, default=3)
    packet = parser.add_mutually_exclusive_group()
    packet.add_argument(
        "--compact", action="store_true", help="prepare acoustic frames in Rust"
    )
    packet.add_argument(
        "--curves", action="store_true", help="sample gesture curves in Rust"
    )
    packet.add_argument(
        "--phonemes", action="store_true", help="generate gesture curves in Rust"
    )
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("--runs must be positive")
    return run(args)


if __name__ == "__main__":
    raise SystemExit(main())
