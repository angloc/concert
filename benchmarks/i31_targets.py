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

from concert.diction.opts import LEGATO
from concert.voice import engine, glottis, tube

WORKER = Path(__file__).resolve().parent / "voice/worker.js"
PACKET = "voice.bin"
CONFIG = (
    "jit",
    "jhi",
    "shim",
    "rd",
    "Ks",
    "Ka",
    "nv",
    "nu",
    "nm",
    "gload",
    "lev",
)


def prepare(fixture: Path, output: Path) -> float:
    """Resolve control frames and pack them without rendering audio."""
    path = fixture / "inputs.json"
    if digest(path) != read_json(fixture / "voice.json")["inputs_sha256"]:
        raise ValueError("Fixture input checksum mismatch")
    inputs = read_json(path)
    if inputs["legato"] != LEGATO:
        raise ValueError("The fixture requires matching BIDE_LEGATO settings")
    line = inputs["line_index"]
    started = perf_counter()
    c = engine.prepare_line(
        inputs["controls"] | {"_voice": {line: inputs["voice"]}},
        line,
        inputs["settings"],
        shapes=inputs["shapes"],
    )
    seconds = perf_counter() - started
    _, (*state, index), gaussian = c.random.getstate()
    nasal = tube.nose_static(c.periods[0])
    register = c.settings.get("register_rd")
    settings = [
        *(c.settings[key] for key in CONFIG),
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
        c.lung_pressure,
        c.mouth_pressure,
        c.glottis,
        c.voicing,
        c.inhale,
        c.phonation,
        c.frication_modulation,
        c.frication_cutoff,
        c.frication_highpass,
        c.arc,
    )
    nuclei = [(g["t0"], g["t1"], engine.OPENV.get(g["ph"], 0)) for g in c.nuclei]
    with (output / PACKET).open("wb") as stream:
        stream.write(
            struct.pack(
                "<7I",
                1,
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
            list(zip(*tracks, strict=True)),
            c.coefficients,
            c.constants,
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
    return seconds


def run(args: argparse.Namespace) -> int:
    """Run one host and compare its binary64 output with the fixture."""
    args.output.mkdir(parents=True)
    with TemporaryDirectory() as temporary:
        source = Path(temporary)
        seconds = prepare(args.fixture, source)
        if args.host == "native":
            result = native(args.binary, source, args.output, args.runs)
        else:
            result = browser(
                args.binary, source, args.output, [PACKET], args.runs, worker=WORKER
            )
    result["python_control_preparation_seconds"] = seconds
    write_json(args.output / "timings.json", result)
    packed = args.output / PACKET
    with packed.open("rb") as stream:
        rate, channels, first, frames = struct.unpack("<IIiI", stream.read(16))
        (args.output / "mono.f64le").write_bytes(stream.read())
    packed.unlink()
    write_json(
        args.output / "voice.json",
        {
            "sample_rate_hz": rate,
            "channel_count": channels,
            "first_sample": first,
            "frames": frames,
        },
    )
    print(json.dumps(result, indent=2))
    return 0 if check(args.fixture, args.output) else 1


def main() -> int:
    """Run one benchmark host with an existing Python capture."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("host", choices=("native", "browser"))
    parser.add_argument("fixture", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--runs", type=int, default=3)
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("--runs must be positive")
    return run(args)


if __name__ == "__main__":
    raise SystemExit(main())
