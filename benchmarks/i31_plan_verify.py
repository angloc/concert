"""Compare edited Rust playback with the Python planner on the same pitch input."""

import argparse
import gzip
import math
import re
import struct
import subprocess
from base64 import b64decode
from bisect import bisect_right
from pathlib import Path
from random import Random
from tempfile import TemporaryDirectory

import numpy as np
from i31_targets import PACKET
from i31_voice import PCM, read_json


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


def warp(start, end, t):
    """Map time between the original and edited syllable boundaries."""
    i = bisect_right(start, t)
    if i in (0, len(start)):
        edge = max(0, i - 1)
        return t + (end[edge] - start[edge])
    u = (t - start[i - 1]) / (start[i] - start[i - 1])
    return end[i - 1] + (end[i] - end[i - 1]) * u


def retimed(track, first, end, original, target, rate):
    """Apply the preview's local pitch warp to the saved performance grid."""
    left = max(0, math.floor(warp(original, target, first / rate) * rate))
    right = math.ceil(warp(original, target, (end - 1) / rate) * rate)
    saved = track[first:end]

    def sample(i):
        x = warp(target, original, i / rate) * rate
        j = int(x)
        if j < first:
            return saved[0]
        if j >= end - 1:
            return saved[-1]
        a, b = saved[j - first : j - first + 2]
        return a + (b - a) * (x - math.trunc(x))

    return (
        [saved[0]] * left
        + [sample(i) for i in range(left, max(right, left + 1) + 1)]
        + [saved[-1]] * rate
    )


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


def reference_edits(build: Path, lines):
    """Yield the exact Python planner output and user edit for each line."""
    from i31_curve_packet import pack_curves

    from concert.diction import connected
    from concert.performance import feasibility, perform
    from concert.performance.compromises import choose
    from concert.performance.permissions import Permissions
    from concert.performance.production import Production
    from concert.prosody import edits
    from concert.voice import engine, sing

    plan = read_json(build / "resolved-plan.json")
    files = plan["performers"][plan["lead"]]
    production = Production.load(Path(plan["production"]))
    catalogue = read_json(build / "prosody-score.json")["score"]
    score = read_json(build / files["score"])
    shapes = read_json(build / files["shapes"])
    settings = read_json(build / files["voice_settings"])
    perf = sing.prepare(read_json(build / files["controls"]), score)
    reference = read_json(build / "audition-reuse.json")["context"]["pitch"]
    rate = perf["cr"]
    unedited = perform.linger(score)
    if variation := production.audio.get("variation"):
        perform.vary_singer(unedited, variation)
    rng = Random(11)
    states = []
    for line in unedited["lines"]:
        states.append(rng.getstate())
        perform._line_segments(line, rng)

    for number in lines:
        index = number - 1
        performed = perform.linger(score)
        if variation:
            perform.vary_singer(performed, variation)
        line = performed["lines"][index]
        original = [s["t"] for s in line["syl"]] + [line["t1"]]
        beats = catalogue["lines"][index]["notation"]["starts"]
        revised = beats.copy()
        edited = min(4, len(beats) - 1)
        end_beat = catalogue["lines"][index]["notation"]["beats"]
        following = beats[edited + 1] if edited + 1 < len(beats) else end_beat
        revised[edited] += min(0.125, (following - beats[edited]) / 2)
        edits.apply(performed, {index: (beats, revised, [0.56] * len(beats))})
        target = [s["t"] for s in line["syl"]] + [line["t1"]]

        old = [seg for seg in perf["segs"] if seg["line"] == index]
        breaths = [b for b in perf["breaths"] if b["line"] == index]
        start = (breaths[0]["t0"] if breaths else old[0]["t0"]) - 0.10
        stop = old[-1]["t1"] + 0.42
        first = max(0, int(start * rate))
        end = min(len(reference), int((stop + 0.035) * rate) + 2)
        pitch = retimed(reference, first, end, original, target, rate)

        def timing(syllables, state=states[index], line=line):
            rng.setstate(state)
            return perform._finish_segments(
                perform._line_segments(
                    line, rng, syllables, glide_advance=score.get("glide_advance_ms")
                )
            )

        def assess(syllables, pitch=pitch, line=line, timing=timing):
            return feasibility.measure(
                {"cr": rate, "f0": pitch, "segs": timing(syllables)},
                {"lines": [line]},
                shapes,
            )

        syllables = connected.from_score(
            line["syl"], production.lexicon, production.accent, line.get("text")
        )
        chosen, trace = choose(
            syllables,
            connected.load(),
            production.accent,
            assess,
            permissions=Permissions(
                accent=production.accent.get("permissions", {}),
                singer=score.get("singer_permissions", {}),
                performance=score.get("permissions", {}),
                phrase=line.get("permissions", {}),
                words={
                    spoken["w"]: written["word_settings"]
                    for spoken, written in zip(syllables, line["syl"], strict=True)
                    if "word_settings" in written
                },
            ),
        )
        controls = {
            k: retimed(perf[k], first, end, original, target, rate)
            for k in ("f0", "db", "tension", "breath")
        }
        controls.update(
            cr=rate,
            segs=timing(chosen),
            breaths=[
                b
                | {
                    "t0": warp(original, target, b["t0"]),
                    "t1": warp(original, target, b["t1"]),
                }
                for b in breaths
            ],
        )
        with TemporaryDirectory() as temp:
            reference_packet = Path(temp) / PACKET
            pack_curves(
                {
                    "line_index": index,
                    "controls": controls,
                    "shapes": shapes,
                    "voice": perf["_voice"][index],
                    "settings": engine.CFG | settings[str(index)],
                },
                reference_packet,
                phonemes=True,
            )
            reference_data = reference_packet.read_bytes()

        edit_packet = struct.pack(
            f"<{len(revised) * 3}d", *(x for beat in revised for x in (beat, 4.0, 4.0))
        )
        yield number, reference_data, edit_packet, len(trace)


def verify(
    build: Path,
    packets: list[bytes],
    native: Path,
    lines: list[int],
    *,
    reference_native: Path | None = None,
) -> None:
    """Check edited phrases against Python's timing and selection rules."""
    compare_edits(packets, native, reference_edits(build, lines), reference_native)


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


def main() -> None:
    """Check three Liverpool lines by default."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path)
    parser.add_argument("html", type=Path)
    parser.add_argument("native", type=Path)
    parser.add_argument("--lines", nargs="+", type=int, default=[1, 12, 32])
    parser.add_argument("--all-lines", action="store_true")
    args = parser.parse_args()
    packets = phrase_packets(args.html)
    lines = list(range(1, len(packets) + 1)) if args.all_lines else args.lines
    verify(args.build, packets, args.native, lines)


if __name__ == "__main__":
    main()
