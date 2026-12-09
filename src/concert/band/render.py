"""Render the chosen production arrangement as dry stereo stems and cue events."""

import argparse
import array
import json
import math
import multiprocessing as mp
import time
from pathlib import Path

from concert import ROOT
from concert.band import arrange as A
from concert.band import bodhran, bowed, guitar, harp, other, whistle
from concert.band.dsp import *
from concert.performance.production import DEFAULT, Production
from concert.voice.persona import transpose

STEMS = ("harp", "strings", "whistle", "other")
ADDITIONAL_STEMS = ("guitar", "bodhran")
DRONE_LEVEL = 0.17
# relative stem levels (linear)
LEVEL = {
    "harp": 0.30,
    "strings": 0.30,
    "whistle": 0.11,
    "other": 0.10,
    "guitar": 0.34,
    "bodhran": 0.19,
}


def zeros(n):
    """A silent buffer of `n` float samples."""
    return array.array("d", bytes(8 * n))


def add(dst, src, at, g):
    """Add `src`, scaled by `g`, into `dst` from sample `at`, clipping at both ends."""
    if at < 0:
        src = src[-at:]
        at = 0
    n = min(len(src), len(dst) - at)
    if n > 0:
        dst[at : at + n] = array.array(
            "d", [a + g * b for a, b in zip(dst[at : at + n], src)]
        )


def f32(x):
    """`x` as an array of 32-bit floats."""
    return array.array("f", x)


# ------------------------------------------------------------------ harp
def harp_notes(arrangement: A.Arrangement) -> list[tuple]:
    """The harp notes of the arrangement as synthesis jobs, with damping where the next bass note falls."""
    ev = sorted(arrangement.harp)
    out = []
    damp = [(t, m % 12) for t, m, v, k, r in ev if m <= 50] + [
        (n["t"], n["midi"] % 12)
        for L in arrangement.score_lines
        for s in L["syl"]
        for n in s["notes"]
        if n["d"] >= 0.7
    ]
    damp += [
        (n["t"], n["m"] % 12)
        for p in arrangement.strings
        for n in p["notes"]
        if n["d"] > 0.8
    ]
    damp.sort()
    chrom = arrangement.damp_pitch_classes
    for i, (t, m, v, kind, ring) in enumerate(ev):
        d = 6.0 if kind == "harm" else 5.5 if m < 63 else 5.0
        if ring:
            d = ring
        for t2, m2, v2, k2, r2 in ev[i + 1 :]:
            x = t2 - t
            if x > d:
                break
            if x < 0.10:
                continue
            pc = abs((m - m2) % 12)
            pc = min(pc, 12 - pc)
            if m2 == m:
                d = x - 0.012
                break
            if m <= 50 and m2 <= 50:
                d = x + 0.05
                break  # one bass at a time
            if x > 0.28 and abs(m - m2) == 1:
                d = x + 0.03
                break
            if x > 0.28 and pc == 1 and ((m % 12) in chrom or (m2 % 12) in chrom):
                d = x + 0.03
                break
            if x > 2.2 and abs(m - m2) <= 2 and m < 72:
                d = x + 0.10
                break
        if (
            m >= 51 and kind != "harm"
        ):  # the hand lies flat on whatever would rub against the new harmony
            for t2, pc2 in damp:
                if t + 0.12 < t2 < t + d and (m - pc2) % 12 in (1, 11):
                    d = t2 - t + 0.06
                    break
        out.append((t, m, v, max(0.10, d), kind, 100 + i))
    return out


def _harp_note(a):
    t, m, v, d, kind, seed, shift, tuning = a
    pre, x = harp.pluck(m + shift, v, d, seed, kind, tune=tuning)
    return t, m, pre, f32(x)


def _harp_body(a):
    i, force, shift, tuning, strings = a
    x = list(force)
    L, R = harp.radiate(x)
    sL, sR = harp.sympathetic(x, strings, shift=shift, tuning=tuning)
    k = 0.9
    return (
        i,
        f32([p + k * q for p, q in zip(L, sL)]),
        f32([p + k * q for p, q in zip(R, sR)]),
    )


def do_harp(pool, arrangement: A.Arrangement, n: int, shift: int) -> tuple:
    """Render the harp stem as (left, right)."""
    bus = [zeros(n), zeros(n)]  # low hand / high hand
    if not arrangement.harp:
        return tuple(bus)
    for t, m, pre, x in pool.imap_unordered(
        _harp_note,
        [(*job, shift, arrangement.harp_tuning) for job in harp_notes(arrangement)],
        4,
    ):
        w = min(1.0, max(0.0, (m - 46) / 26.0))
        at = int(t * SR) - pre
        add(bus[0], x, at, math.cos(w * math.pi / 2))
        add(bus[1], x, at, math.sin(w * math.pi / 2))
    L = zeros(n)
    R = zeros(n)
    seg = 15 * SR
    tail = 5 * SR
    jobs = []
    for b in (0, 1):
        for s in range(0, n, seg):
            jobs.append(
                (
                    (b, s),
                    f32(list(bus[b][s : s + seg]) + [0.0] * tail),
                    shift,
                    arrangement.harp_tuning,
                    arrangement.sympathetic_strings,
                )
            )
    for (b, s), l, r in pool.imap_unordered(_harp_body, jobs):
        p = (-0.30, 0.12)[b]
        gl = math.cos((p + 1) * math.pi / 4) * 1.35
        gr = math.sin((p + 1) * math.pi / 4) * 1.35
        add(L, l, s, gl)
        add(R, r, s, gr)
    return L, R


# ------------------------------------------------------------------ strings
SEAT = {"B": 0.42, "T": 0.16, "A": -0.20, "S": -0.46}


def _bow(a):
    pi, pl, ph, shift = a
    ph = dict(ph, notes=[dict(n, m=n["m"] + shift) for n in ph["notes"]])
    seed = 1000 + 37 * pi + 7 * pl
    solo = ph["players"] == 1
    t0 = ph["notes"][0]["t"] - 0.30
    t1 = max(n["t"] + n["d"] for n in ph["notes"]) + 0.25
    bow = ph.get("bow", {})
    ctl = bowed.controls(
        ph["notes"],
        t0,
        t1,
        seed,
        ph["kind"],
        1.2 if not solo else 0.75,
        **bow.get("player", {}),
    )
    brightness_scales = None
    if register_voicing := bow.get("register_voicing"):
        ctl, brightness_scales = bowed.voice_register(ctl, **register_voicing)
    noise = bow.get("friction_noise", 0.03 if solo else 0.052)
    x = bowed.bow_string(ctl, seed=seed, noise=noise)
    x = bowed.bow_light(
        x, ctl, seed, brightness_scales=brightness_scales, **bow.get("filter", {})
    )
    x += [0.0] * int(0.4 * SR)
    for i, note in enumerate(ph["notes"]):
        if note.get("pizzicato"):
            pre, force = harp.pluck(note["m"], note["dyn"][1], note["d"], seed + i)
            at = int((note["t"] - t0) * SR) - pre
            # Both excitations drive the same body, including their decay tails.
            for j, sample in enumerate(force[: len(x) - at], at):
                x[j] += 0.32 * sample
    # the player's seat (and instrument) is fixed for the whole song
    y = bowed.radiate(
        x,
        ph["kind"],
        50 + 10 * "BTAS".index(ph["part"]) + pl,
        scale=ph.get("body_scale", 1.0),
    )
    g = ph["gain"] * (1.0 if solo else 0.80 if ph["players"] == 2 else 0.66)
    n = int(0.02 * SR)
    e = len(y)
    for k in range(n):
        y[k] *= k / n
        y[e - 1 - k] *= k / n
    return pi, pl, t0, f32([v * g for v in y])


def do_strings(pool, arrangement: A.Arrangement, n: int, shift: int) -> tuple:
    """Render the strings stem as (left, right), each player seated across the stage."""
    L = zeros(n)
    R = zeros(n)
    jobs = [
        (i, p, ph, shift)
        for i, ph in enumerate(arrangement.strings)
        for p in range(ph["players"])
    ]
    jobs.sort(key=lambda j: -(j[2]["notes"][-1]["t"] - j[2]["notes"][0]["t"]))
    for pi, pl, t0, y in pool.imap_unordered(_bow, jobs):
        ph = arrangement.strings[pi]
        pan = SEAT[ph["part"]] + (pl - (ph["players"] - 1) / 2) * 0.13
        a = (pan + 1) * math.pi / 4
        at = int(t0 * SR)
        d = int(pan * 13)  # seat: level + a few samples of time
        add(L, y, at + max(0, d), math.cos(a))
        add(R, y, at + max(0, -d), math.sin(a))
    return L, R


# ------------------------------------------------------------------ whistle / other
def _whis(a):
    i, ph, shift = a
    ph = [dict(n, m=n["m"] + shift) for n in ph]
    t0 = ph[0]["t"] - 0.25
    t1 = ph[-1]["t"] + ph[-1]["d"] + 0.2
    c = whistle.controls(ph, t0, t1, 70 + i)
    y = whistle.play(c, 70 + i)
    n = 800
    for k in range(n):
        y[k] *= k / n
        y[-1 - k] *= k / n
    return t0, f32(y)


def do_whistle(pool, arrangement: A.Arrangement, n: int, shift: int) -> tuple:
    """Render the whistle stem as (left, right)."""
    L = zeros(n)
    R = zeros(n)
    for t0, y in pool.imap(
        _whis, [(i, phrase, shift) for i, phrase in enumerate(arrangement.whistle)]
    ):
        add(L, y, int(t0 * SR), math.cos(0.56 * math.pi / 2 * 1.0))
        add(R, y, int(t0 * SR) + 4, math.sin(0.56 * math.pi / 2))
    return L, R


def _drone(job):
    d, shift = job
    sh = d["shape"]
    return d["t0"], f32(
        other.drone(
            d["t1"] - d["t0"],
            d["seed"],
            notes=tuple((m + shift, level) for m, level in d["notes"]),
            env=lambda t: interp(sh, t) * d["peak"],
        )
    )


def do_other(pool, arrangement: A.Arrangement, n: int, shift: int) -> tuple:
    """Render the far-off pipes and footfalls as (left, right)."""
    L = zeros(n)
    R = zeros(n)
    for t0, y in pool.imap(_drone, [(drone, shift) for drone in arrangement.drones]):
        add(L, y, int(t0 * SR), 0.40 * DRONE_LEVEL)
        add(
            R, y, int(t0 * SR) + 330, 0.62 * DRONE_LEVEL
        )  # from over the hill, off to the right
    for k, (t, w) in enumerate(arrangement.feet):
        y = other.footfall(w, 900 + k)
        at = int((t - 0.012) * SR)
        add(L, y, at, 1.35 * (1.04 if k % 2 else 0.96))
        add(R, y, at, 1.35 * (0.96 if k % 2 else 1.04))
    return L, R


def _guitar_note(job: tuple) -> tuple[float, int, array.array]:
    index, (onset, midi, velocity, duration), shift = job
    pre, samples = guitar.pluck(midi + shift, velocity, duration, 517 + index)
    return onset, pre, f32(samples)


def do_guitar(pool, arrangement: A.Arrangement, n: int, shift: int) -> tuple:
    """Render the guitar strings into one soundboard."""
    bridge = zeros(n)
    jobs = [(i, note, shift) for i, note in enumerate(arrangement.guitar)]
    for onset, pre, samples in pool.imap(_guitar_note, jobs, 4):
        add(bridge, samples, int(onset * SR) - pre, 1.0)
    sound = guitar.radiate(bridge)
    return [0.82 * s for s in sound], [0.57 * s for s in sound]


def _bodhran_hit(job: tuple) -> tuple[float, array.array]:
    index, (onset, velocity, damped, resonance) = job
    return onset, f32(bodhran.strike(velocity, damped, resonance, 791 + index))


def do_bodhran(pool, arrangement: A.Arrangement, n: int, shift: int) -> tuple:
    """Render the unpitched strokes at their performed onsets."""
    left, right = zeros(n), zeros(n)
    for onset, sound in pool.imap(_bodhran_hit, enumerate(arrangement.bodhran), 4):
        i = int(onset * SR)
        add(left, sound, i, 0.60)
        add(right, sound, i, 0.80)
    return left, right


def render(
    arrangement: A.Arrangement,
    build: Path,
    *,
    shift: int,
    stems: tuple[str, ...] | None = None,
    stem_name: str | None = None,
    write_events: bool = True,
) -> None:
    """Render the selected stems and write the arrangement events to the output directory."""
    for part, count in arrangement.overrides.items():
        print(f"{part}: {count} per-note overrides", flush=True)
    if stems is None:
        active = tuple(name for name in ADDITIONAL_STEMS if getattr(arrangement, name))
        stems = STEMS + active
        for name in ADDITIONAL_STEMS:
            if name not in active:
                (build / f"stem_{name}.wav").unlink(missing_ok=True)
    n = int(arrangement.duration * SR)
    t00 = time.time()
    with mp.Pool(2) as pool:
        for w in stems:
            t = time.time()
            L, R = {
                "harp": do_harp,
                "strings": do_strings,
                "whistle": do_whistle,
                "other": do_other,
                "guitar": do_guitar,
                "bodhran": do_bodhran,
            }[w](pool, arrangement, n, shift)
            pk = max(max(L), -min(L), max(R), -min(R))
            g = LEVEL[w]
            cl = write_wav(str(build / f"stem_{stem_name or w}.wav"), [L, R], g)
            print(
                f"{w!s:<8} {time.time() - t:.1f}s raw peak {pk:.3f} -> {pk * g:.3f} clipped {cl:d}",
                flush=True,
            )
        pool.close()
        pool.join()
    if write_events:
        (build / "events.json").write_text(json.dumps(events(arrangement)))
    print(f"total {time.time() - t00:.1f}s")


def events(arrangement: A.Arrangement) -> dict:
    """Return arrangement cues for the timeline and film tools."""
    return {
        "footfalls": [round(t, 3) for t, _ in arrangement.feet],
        "whistle": [
            [round(n["t"], 3), round(n["d"], 3), n["m"]]
            for part in arrangement.whistle
            for n in part
        ],
        "harp": [
            [round(n[0], 3), n[1], round(n[2], 2), n[4]]
            for n in harp_notes(arrangement)
        ],
    }


def main(argv: list[str] | None = None) -> None:
    """Render the selected arrangement stems and events to build/."""
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--production", type=Path, help="production used by concert-perform"
    )
    parser.add_argument(
        "stems",
        nargs="*",
        metavar="STEM",
        help="harp, strings, whistle, other, guitar or bodhran",
    )
    args = parser.parse_args(argv)
    if unknown := set(args.stems) - set(STEMS + ADDITIONAL_STEMS):
        parser.error(f"Unknown stems: {', '.join(sorted(unknown))}")
    build = Path(ROOT) / "build"
    score = json.loads((build / "score.json").read_text())
    production = Production.load(
        args.production or Path(score.get("production", DEFAULT))
    )
    arrangement = A.from_score(score, production=production)
    render(arrangement, build, shift=transpose(score), stems=tuple(args.stems) or None)
