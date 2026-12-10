"""Check native and browser parity and enforce the native Rust coverage floor."""

import argparse
import json
import os
import struct
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
from i30_room import capture as capture_room
from i30_room import check as check_room
from i30_targets import browser, native
from i30_targets import prepare as room_packets
from i31_plan_verify import phrase_packets, render
from i31_plan_verify import verify as verify_edits
from i31_song_audition import build_page
from i31_song_verify import verify as verify_browser
from i31_stem import verify as verify_stem
from i31_targets import PACKET
from i31_targets import prepare as voice_packet
from i31_targets import run as verify_voice
from i31_voice import capture as capture_voice

CRATES = ("room", "voice")
MIN_LINE_COVERAGE = 95


def instrument(root: Path, env: dict[str, str]) -> tuple[dict, list]:
    """Build executables and run their unit tests with the same instrumentation."""
    binaries = {}
    objects = []
    for crate in CRATES:
        cargo = [
            "--locked",
            "--manifest-path",
            f"{crate}/Cargo.toml",
            "--target-dir",
            str(root / crate),
        ]
        result = subprocess.check_output(
            ["cargo", "test", *cargo, "--message-format=json"],
            cwd="benchmarks",
            env=env,
            text=True,
        )
        for line in result.splitlines():
            if not line.startswith("{"):
                print(line)
                continue
            item = json.loads(line)
            if item.get("executable") and item["profile"]["test"]:
                objects.append(Path(item["executable"]))
        subprocess.run(
            ["cargo", "build", "--release", *cargo],
            cwd="benchmarks",
            check=True,
            env=env,
        )
        binaries[crate] = root / crate / "release" / f"concert-{crate}"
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


def exercise(
    work: Path,
    reference: Path,
    plan: Path,
    edit_plan: Path,
    voice_wasm: Path,
    room_wasm: Path,
    binaries: dict,
) -> None:
    """Drive the native binaries and the browser with shared reference inputs."""
    room_fixture = work / "room-fixture"
    capture_room(reference, room_fixture, None)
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
    html = work / "editor.html"
    build_page(plan, voice_wasm, binaries["voice"], html)
    verify_edits(plan, html, binaries["voice"], [1, 2])
    legacy_edits(fixture, html, binaries["voice"], work / "voice-control")
    verify_browser(html, None)
    verify_stem(plan, work / "stem", binaries["voice"], voice_wasm)
    editor = work / "liverpool.html"
    build_page(edit_plan, voice_wasm, binaries["voice"], editor)
    count = len(phrase_packets(editor))
    verify_edits(edit_plan, editor, binaries["voice"], list(range(1, count + 1)))


def coverage(work: Path, objects: list[Path]) -> None:
    """Apply the line floor to all native Rust coverage maps together."""
    libdir = subprocess.check_output(
        ["rustc", "--print", "target-libdir"], cwd="benchmarks", text=True
    )
    tools = Path(libdir.strip()).parent / "bin"
    profile = work / "merged.profdata"
    subprocess.run(
        [
            tools / "llvm-profdata",
            "merge",
            "-sparse",
            *work.glob("*.profraw"),
            "-o",
            profile,
        ],
        check=True,
    )
    options = [
        f"-instr-profile={profile}",
        r"-ignore-filename-regex=/(rustc|\.cargo|tests)/",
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
    """Run the Rust quality gate against a previously rendered reference."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("reference", "plan", "edit_plan", "voice_wasm", "room_wasm"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="rust-verify-", dir="build") as directory:
        work = Path(directory).resolve()
        env = os.environ | {
            "RUSTFLAGS": "-C instrument-coverage",
            "LLVM_PROFILE_FILE": str(work / "%m-%p.profraw"),
        }
        binaries, objects = instrument(work, env)
        os.environ["LLVM_PROFILE_FILE"] = env["LLVM_PROFILE_FILE"]
        exercise(
            work,
            args.reference,
            args.plan,
            args.edit_plan,
            args.voice_wasm,
            args.room_wasm,
            binaries,
        )
        coverage(work, list(binaries.values()) + objects)


if __name__ == "__main__":
    main()
