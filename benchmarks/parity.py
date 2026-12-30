"""Replay the preserved application decisions in a private working directory."""

import lzma
import struct
import tarfile
from pathlib import Path

import numpy as np
from fixture_io import PCM, digest, read_json
from i30_room import INPUTS
from i31_song_audition import build_page

ROOT = Path("tests/fixtures/parity")
VOICE_MODES = ("control", "compact", "curves", "phonemes", "expressive")


def unpack(folder: Path, name="audio"):
    """Read trusted repository evidence without ever writing back to it."""
    with tarfile.open(ROOT / f"{name}.tar.xz") as archive:
        archive.extractall(folder, filter="data")


def lines(plan, name):
    for number, count in enumerate(read_json(plan / name / "compromises.json"), 1):
        yield number, count, plan / name / str(number)


def phrases(plan):
    catalogue = read_json(plan / "prosody-score.json")["score"]
    for line, (_, _, path) in zip(catalogue["lines"], lines(plan, "row"), strict=True):
        yield (
            line["anchor"],
            path.with_suffix(".payload").read_bytes(),
            path.with_suffix(".model").read_bytes(),
            path.with_suffix(".phrase").read_bytes(),
        )


def edits(plan, name):
    for number, count, path in lines(plan, name):
        yield (
            number,
            path.with_suffix(".expected").read_bytes(),
            path.with_suffix(".edit").read_bytes(),
            count,
        )


def editor(plan, wasm, native, html, production=None, version=None):
    build_page(
        plan,
        wasm,
        native,
        html,
        phrases=phrases(plan),
        production=(production, plan / "production.bin") if production else None,
        version=version,
    )


def stems(plan):
    """Read both requests and the harp gain from the same production packet."""
    packet = (plan / "production.bin").read_bytes()
    magic, frames, voice, harp = struct.unpack_from("<4sIII", packet)
    start = len(packet) - harp - voice
    assert (
        magic == b"CP01"
        and packet[start : start + 4] == b"STEM"
        and packet[-harp:][:4] == b"HARP"
    )
    (gain,) = struct.unpack_from("<d", packet, start - 16)
    return (
        packet[start:-harp],
        packet[-harp:],
        (frames, gain, read_json(plan / "harp.json")["sha256"]),
    )


def room_inputs(plan, fixture):
    """Exercise the captured sends with deterministic broadband inputs and a silent decay."""
    calls = read_json(plan / "room.json")
    fixture.mkdir(exist_ok=True)
    rng = np.random.default_rng(1)
    for i, call in enumerate(calls):
        kind = call["processor"]
        stem = f"{i:02d}-{kind}"
        call["output"] = f"{stem}.f64le"
        call["inputs"] = {}
        for key in INPUTS[kind]:
            path = fixture / f"{stem}-{key}.f64le"
            samples = rng.uniform(-0.25, 0.25, call["frames"])
            samples[len(samples) // 2 :] = 0
            samples.astype(PCM).tofile(path)
            call["inputs"][key] = {"file": path.name, "sha256": digest(path)}
    return calls


def room(plan, fixture):
    """Replay the same input sequence and check against the saved binary64 outputs."""
    calls = room_inputs(plan, fixture)
    expected = fixture / "expected"
    expected.mkdir()
    for call, saved in zip(
        calls, read_json(fixture / "room.json")["calls"], strict=True
    ):
        assert (
            call["settings"] == saved["settings"] and call["inputs"] == saved["inputs"]
        )
        name = call["output"]
        (expected / name).write_bytes(
            lzma.decompress((ROOT / f"{name}.xz").read_bytes())
        )


if __name__ == "__main__":
    import argparse
    from tempfile import TemporaryDirectory

    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("wasm", "native", "production", "packet_dir", "html"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--version", required=True)
    args = parser.parse_args()
    with TemporaryDirectory() as folder:
        plan = Path(folder)
        unpack(plan)
        editor(plan, args.wasm, args.native, args.html, args.production, args.version)
        args.packet_dir.mkdir(parents=True, exist_ok=True)
        (args.packet_dir / "production.bin").write_bytes(
            (plan / "production.bin").read_bytes()
        )
