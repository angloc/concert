"""Check native and browser parity and enforce the native Rust coverage floor."""

import argparse
import json
import os
import struct
import subprocess
import wave
from pathlib import Path
from tempfile import TemporaryDirectory

import imageio_ffmpeg
import numpy as np
import parity
from i30_room import check as check_room
from i30_targets import browser, native
from i30_targets import prepare as room_packets
from i31_harp import check_stem
from i31_plan_verify import compare_edits, phrase_packets, render
from i31_production_browser import verify as verify_production_browser
from i31_song_verify import verify as verify_browser
from i31_stem import verify as verify_stem
from i31_targets import PACKET
from i31_targets import prepare as voice_packet
from i31_targets import run as verify_voice
from i31_voice import capture as capture_voice
from i31_voice import freeze, read_json

RENDERERS = ("room", "voice", "harp", "production")
MIN_LINE_COVERAGE = 95


def instrument(root: Path, env: dict[str, str]) -> tuple[dict, list]:
    """Build executables and run their unit tests with the same instrumentation."""
    binaries = {}
    objects = []
    metadata = json.loads(
        subprocess.check_output(
            ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"]
        )
    )
    target = root / "target"
    for package in metadata["packages"]:
        cargo = ["--locked", "-p", package["name"], "--target-dir", str(target)]
        result = subprocess.check_output(
            ["cargo", "test", *cargo, "--message-format=json"],
            env=env,
            text=True,
        )
        for line in result.splitlines():
            if not line.startswith("{"):
                print(line)
                continue
            item = json.loads(line)
            # Cargo also emits the actual binaries run by integration tests.
            # Their coverage maps are separate from the test harnesses.
            if item.get("executable"):
                objects.append(Path(item["executable"]))
        for item in package["targets"]:
            if "bin" not in item["kind"]:
                continue
            name = item["name"]
            key = name.removeprefix("concert-")
            # The calibration step already supplied the instrumented fitter.
            if key == "fit" or (
                target / "debug" / name in objects and key not in RENDERERS
            ):
                continue
            subprocess.run(
                ["cargo", "build", "--release", *cargo, "--bin", name],
                check=True,
                env=env,
            )
            binaries[key] = target / "release" / name
    return binaries, objects


def legacy_edits(fixture: Path, html: Path, voice: Path, output: Path) -> None:
    """Exercise edits to saved packets that predate the embedded phrase planner."""
    saved = phrase_packets(html)[0]
    count, knots = struct.unpack_from("<II", saved)
    header_end = 104 + 16 * (count + knots)
    beats = [struct.unpack_from("<d", saved, 104 + 16 * i)[0] for i in range(count)]
    straight = struct.pack(f"<{count * 3}d", *(x for b in beats for x in (b, 2, 2)))
    beats[1] += (beats[2] - beats[1]) / 4
    moved = struct.pack(f"<{count * 3}d", *(x for b in beats for x in (b, 2, 3)))
    for compact in (False, True):
        voice_packet(fixture, output, compact=compact)
        packet = saved[:header_end] + (output / PACKET).read_bytes()
        clock, samples = render(voice, packet, straight)
        assert len(samples) > 0 and np.isfinite(samples).all()
        changed_clock, changed = render(voice, packet, moved)
        assert len(changed) > 0 and np.isfinite(changed).all()
        assert changed_clock != clock or not np.array_equal(changed, samples)


def expressive_phrase(fixture: Path, work: Path, voice: Path) -> None:
    """Check internal inhalation and seeded vocal modulation against Python."""
    inputs = read_json(fixture / "inputs.json")
    controls = inputs["controls"]
    onset = controls["segs"][0]["t0"]
    controls["breaths"].append(
        {
            "line": inputs["line_index"],
            "t0": onset + 0.12,
            "t1": onset + 0.25,
            "depth": 0.4,
        }
    )
    inputs["voice"]["instability"] = [onset, 0.18, 6.0, 1.5, 0.1]
    inputs["settings"].update(
        xpose=2, xvib=0.05, flut=1.5, aflut=0.1, xam=0.1, ftune=1.5
    )
    freeze(inputs, work)
    result = verify_voice(
        argparse.Namespace(
            host="native",
            fixture=work,
            output=work / "native",
            binary=voice,
            runs=1,
            compact=False,
            curves=False,
            phonemes=True,
        )
    )
    if result:
        raise ValueError("Expressive phrase parity failed")


def pcm(path: Path) -> np.ndarray:
    """Read a stereo, 44.1 kHz reference WAV in planar order."""
    with wave.open(str(path)) as audio:
        assert (audio.getnchannels(), audio.getsampwidth(), audio.getframerate()) == (
            2,
            2,
            44100,
        )
        return (
            np.frombuffer(audio.readframes(audio.getnframes()), dtype="<i2")
            .reshape(-1, 2)
            .T
        )


def production_parity(
    work: Path,
    plan: Path,
    production_wasm: Path,
    voice_wasm: Path,
    voice: Path,
    production: Path,
) -> None:
    """Compare the same production through both application entry points."""
    packet = plan / "production.bin"
    output = work / "native.wav"
    env = {"LLVM_PROFILE_FILE": os.environ["LLVM_PROFILE_FILE"], "PATH": ""}
    subprocess.run([production, "--wav", packet, output], check=True, env=env)
    raw = subprocess.check_output(
        [
            imageio_ffmpeg.get_ffmpeg_exe(),
            "-v",
            "error",
            "-xerror",
            "-i",
            parity.ROOT / "mix.flac",
            "-f",
            "s16le",
            "-",
        ]
    )
    python = np.frombuffer(raw, dtype="<i2").reshape(-1, 2).T.astype(np.int32)
    master = pcm(output).astype(np.int32)
    assert python.shape == master.shape
    assert np.max(np.abs(master - python)) <= 1
    html = work / "production.html"
    parity.editor(plan, voice_wasm, voice, html, production_wasm)
    edited_packet = work / "edited.bin"
    browser_mix = verify_production_browser(
        html, python / 32768.0, tolerance=2 / 32768.0, edited_packet=edited_packet
    )
    subprocess.run([production, "--wav", edited_packet, output], check=True, env=env)
    assert np.max(np.abs(pcm(output) / 32768.0 - browser_mix)) <= 2 / 32768.0


def exercise(
    work: Path,
    plan: Path,
    voice_wasm: Path,
    room_wasm: Path,
    harp_wasm: Path,
    production_wasm: Path,
    reference_native: Path,
    binaries: dict,
) -> None:
    """Drive the native binaries and the browser with shared reference inputs."""
    for name in RENDERERS:
        executable = binaries[name]
        result = subprocess.run(
            [executable], check=False, capture_output=True, text=True
        )
        if result.returncode == 0 or "usage:" not in result.stderr:
            raise ValueError(f"{executable.name} accepted missing command-line inputs")
        result = subprocess.run(
            [executable, "0", work, work], check=False, capture_output=True, text=True
        )
        if result.returncode == 0 or "run count must be positive" not in result.stderr:
            raise ValueError(f"{executable.name} accepted zero render runs")

    room_fixture = work / "room-fixture"
    parity.room(plan, room_fixture)
    requests, room_output, room_browser = (
        work / name for name in ("room-requests", "room-native", "room-browser")
    )
    for directory in (requests, room_output, room_browser):
        directory.mkdir()
    names = room_packets(room_fixture, requests)
    native(binaries["room"], requests, room_output, 1)
    assert check_room(room_fixture, room_output)
    browser(room_wasm, requests, room_browser, names, 1)
    assert check_room(room_fixture, room_browser)

    fixture = work / "voice-fixture"
    capture_voice(plan, fixture, 1)
    for mode in ("control", "compact", "curves", "phonemes"):
        result = verify_voice(
            argparse.Namespace(
                host="native",
                fixture=fixture,
                output=work / f"voice-{mode}",
                binary=binaries["voice"],
                runs=1,
                compact=mode == "compact",
                curves=mode == "curves",
                phonemes=mode == "phonemes",
            )
        )
        if result:
            raise SystemExit(f"Voice parity failed for the {mode} packet")
    expressive_phrase(fixture, work / "expressive", binaries["voice"])
    html = work / "editor.html"
    parity.editor(plan, voice_wasm, binaries["voice"], html)
    compare_edits(
        phrase_packets(html),
        binaries["voice"],
        parity.edits(plan, "row"),
        reference_native,
    )
    legacy_edits(fixture, html, binaries["voice"], work / "voice-control")
    verify_browser(html, None)
    verify_stem(plan, work / "stem", binaries["voice"], voice_wasm)
    harp = work / "harp"
    frames, expected = parity.harp(plan, harp)
    check_stem(harp, binaries["harp"], harp_wasm, frames, None, expected)
    production_parity(
        work,
        plan,
        production_wasm,
        voice_wasm,
        binaries["voice"],
        binaries["production"],
    )
    packets = [
        path.with_suffix(".payload").read_bytes()
        + path.with_suffix(".model").read_bytes()
        for _, _, path in parity.lines(plan, "edits")
    ]
    compare_edits(
        packets, binaries["voice"], parity.edits(plan, "edits"), reference_native
    )


def coverage(work: Path, objects: list[Path], fit_profiles: list[Path]) -> None:
    """Apply the line floor to all native Rust coverage maps together."""
    libdir = subprocess.check_output(["rustc", "--print", "target-libdir"], text=True)
    tools = Path(libdir.strip()).parent / "bin"
    profile = work / "merged.profdata"
    subprocess.run(
        [
            tools / "llvm-profdata",
            "merge",
            "-sparse",
            *work.glob("*.profraw"),
            *fit_profiles,
            "-o",
            profile,
        ],
        check=True,
    )
    options = [
        f"-instr-profile={profile}",
        r"-ignore-filename-regex=/(rustc|\.cargo|registry/src|tests)/",
        *(f"-object={path}" for path in objects),
    ]
    subprocess.run([tools / "llvm-cov", "report", *options], check=True)
    summary = subprocess.check_output(
        [tools / "llvm-cov", "export", "-summary-only", *options], text=True
    )
    lines = json.loads(summary)["data"][0]["totals"]["lines"]
    if (
        lines["count"] == 0
        or lines["covered"] * 100 < MIN_LINE_COVERAGE * lines["count"]
    ):
        raise SystemExit(
            f"Native Rust line coverage {lines['percent']:.2f}% is below {MIN_LINE_COVERAGE}%"
        )


def main() -> None:
    """Run the Rust quality gate against the preserved short fixtures."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in (
        "voice_wasm",
        "room_wasm",
        "harp_wasm",
        "production_wasm",
        "reference_native",
        "fit_compiler",
    ):
        parser.add_argument(name, type=Path)
    parser.add_argument("fit_profiles", type=Path, nargs="+")
    args = parser.parse_args()
    with TemporaryDirectory(prefix="rust-verify-", dir="build") as directory:
        work = Path(directory).resolve()
        env = os.environ | {
            "RUSTFLAGS": "-C instrument-coverage",
            "LLVM_PROFILE_FILE": str(work / "%m-%p.profraw"),
        }
        plan = work / "parity"
        parity.unpack(plan)
        binaries, objects = instrument(work, env)
        os.environ["LLVM_PROFILE_FILE"] = env["LLVM_PROFILE_FILE"]
        exercise(
            work,
            plan,
            args.voice_wasm,
            args.room_wasm,
            args.harp_wasm,
            args.production_wasm,
            args.reference_native,
            binaries,
        )
        coverage(
            work, [args.fit_compiler, *binaries.values(), *objects], args.fit_profiles
        )


if __name__ == "__main__":
    main()
