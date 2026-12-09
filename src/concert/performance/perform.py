"""Resolve the vocal performance and the shared audio timeline."""

import argparse
import copy
import itertools
import json
import math
import random
import sys
from bisect import bisect_right
from dataclasses import dataclass
from hashlib import sha256
from pathlib import Path
from time import perf_counter

from concert import ROOT
from concert.diction import connected as CS
from concert.diction import singer
from concert.diction.opts import LEGATO
from concert.diction.phones import VOWEL_PHONES as VOW
from concert.performance import formats, score
from concert.performance.authoring import InputError, at_source, pointer
from concert.performance.production import DEFAULT, Production
from concert.prosody import edits as prosody_edits
from concert.score.model import Part
from concert.tempo import TempoMap
from concert.voice import fit as fitter
from concert.voice import persona, tract
from concert.voice.fit import fit_shapes
from concert.voice.shapes import build_path

CR = 200
SLIDE_EDGE_FRACTION = 0.15
SLIDE_FRACTION = 1 - 2 * SLIDE_EDGE_FRACTION
ON = {
    "P": 0.115,
    "B": 0.085,
    "T": 0.100,
    "D": 0.070,
    "K": 0.110,
    "G": 0.085,
    "S": 0.125,
    "Z": 0.090,
    "SH": 0.125,
    "ZH": 0.095,
    "CH": 0.130,
    "JH": 0.100,
    "F": 0.105,
    "V": 0.075,
    "TH": 0.10,
    "DH": 0.060,
    "HH": 0.070,
    "M": 0.085,
    "N": 0.078,
    "NG": 0.085,
    "L": 0.080,
    "R": 0.085,
    "W": 0.085,
    "Y": 0.075,
    "T_DENTAL": 0.10,
    "D_DENTAL": 0.07,
    "X": 0.11,
    "WH": 0.09,
}
OFF = {
    "P": 0.085,
    "B": 0.07,
    "T": 0.075,
    "D": 0.065,
    "K": 0.085,
    "G": 0.07,
    "S": 0.115,
    "Z": 0.095,
    "SH": 0.12,
    "ZH": 0.100,
    "CH": 0.120,
    "JH": 0.095,
    "F": 0.095,
    "V": 0.080,
    "TH": 0.09,
    "DH": 0.07,
    "HH": 0.06,
    "M": 0.100,
    "N": 0.095,
    "NG": 0.150,
    "L": 0.105,
    "R": 0.110,
    "W": 0.07,
    "Y": 0.07,
    "T_DENTAL": 0.075,
    "D_DENTAL": 0.065,
    "X": 0.12,
    "WH": 0.07,
}
ON_CLUSTER = (1, 1, 0.80, 0.70)
OFF_CLUSTER = (1, 1, 0.78, 0.66)
VOICED_OBS = {"B", "D", "D_DENTAL", "G", "V", "Z", "DH", "ZH", "JH"}
WEAK = {
    "the",
    "and",
    "are",
    "in",
    "or",
    "as",
    "to",
    "am",
    "a-",
    "an",
    "at",
    "for",
    "that",
    "it's",
    "with",
}


def linger(sc: dict, *, late: dict | None = None) -> dict:
    """rubato on a copy: the singer leans back on the words that matter; every other syllable breathes a little"""
    sc = copy.deepcopy(sc)
    rnd = random.Random(23)
    offsets = {} if late is None else late
    for L in sc["lines"]:
        syl = L["syl"]
        for si in range(len(syl)):
            d = syl[si]["interpretation"].get("late", 0.0)
            if si > 0:
                # An authored delay must not change the draws for later syllables.
                default_offset = max(-0.03, min(0.035, rnd.gauss(0.004, 0.016)))
                if d == 0:
                    d = default_offset
            d = 0 if si == 0 else offsets.get((L["i"], si), d)
            a = syl[si]
            d = min(d, a["notes"][0]["d"] * 0.45)
            a["t"] += d
            a["d"] -= d
            a["notes"][0]["t"] += d
            a["notes"][0]["d"] -= d
            if si > 0:
                b = syl[si - 1]
                b["d"] += d
                b["notes"][-1]["d"] += d
    return sc


def vary_singer(performance: dict, variation: dict) -> None:
    """Apply reproducible per-note pitch and syllable timing variation."""
    seed = variation["seed"]
    pitch = variation.get("pitch_cents", 0) * math.sqrt(3)
    timing = variation.get("timing_ms", 0) * math.sqrt(3) / 1000
    for line in performance["lines"]:
        syllables = line["syl"]
        for index, syllable in enumerate(syllables):
            if timing and index:
                previous = syllables[index - 1]
                first, last = syllable["notes"][0], previous["notes"][-1]
                limit = 0.20 * min(first["d"], last["d"])
                rng = random.Random(f"{seed}:timing:{line['i']}:{index}")
                offset = max(-limit, min(limit, rng.uniform(-timing, timing)))
                syllable["t"] += offset
                syllable["d"] -= offset
                first["t"] += offset
                first["d"] -= offset
                previous["d"] += offset
                last["d"] += offset
            if pitch:
                for note_index, note in enumerate(syllable["notes"]):
                    rng = random.Random(
                        f"{seed}:pitch:{line['i']}:{index}:{note_index}"
                    )
                    note["pitch_error_cents"] = rng.uniform(-pitch, pitch)


def sstep(x):
    """Smootherstep of `x`, clamped to 0..1."""
    x = max(0.0, min(1.0, x))
    return x * x * x * (x * (6 * x - 15) + 10)


def _line_segments(
    line: dict,
    rnd: random.Random,
    reduced: list[dict] | None = None,
    *,
    glide_advance: dict[str, float] | None = None,
) -> list[dict]:
    segs = []
    syl = line["syl"]
    info = []
    breaks = (
        [x["brk"] for x in CS.from_score(syl, None, None, line.get("text"))]
        if LEGATO.get("comma")
        else None
    )
    for s in syl:
        ph = s["ph"]
        vi = next(i for i, p in enumerate(ph) if p in VOW)
        info.append((ph[:vi], ph[vi], ph[vi + 1 :]))
    n = len(syl)
    onset_draws = [[rnd.uniform(0.94, 1.08) for _ in on] for on, _, _ in info]
    coda_draws = [[rnd.uniform(0.94, 1.08) for _ in off] for _, _, off in info]
    if reduced:
        info = [(r["on"], r["nuc"], r["off"]) for r in reduced]
    # Retain the same draws for existing slots, regardless of insertions elsewhere.
    extra = random.Random(line["i"])
    for onset, coda in zip(onset_draws, coda_draws, strict=True):
        # A rule can insert a glide or replace the phones of a function word.
        onset.extend(extra.uniform(0.94, 1.08) for _ in range(3))
        coda.extend(extra.uniform(0.94, 1.08) for _ in range(3))
    onset_d = [
        [ON[p] * draw for p, draw in zip(info[i][0], onset_draws[i])] for i in range(n)
    ]
    if reduced:
        onset_d = [
            [d * m for d, m in zip(onset_d[i], reduced[i]["on_mult"])] for i in range(n)
        ]
    if LEGATO.get("cons"):
        cf = [max(0.6, min(1.0, syl[i]["d"] / 0.35)) for i in range(n)]
        onset_d = [[d * cf[i] for d in onset_d[i]] for i in range(n)]
    for i in range(n):  # clusters are shorter than the sum of parts
        k = len(onset_d[i])
        f = ON_CLUSTER[min(3, k)]
        onset_d[i] = [d * f for d in onset_d[i]]
    for i in range(n):
        s = syl[i]
        on, nuc, off = info[i]
        t = s["t"]
        end = s["t"] + s["d"] if i == n - 1 else syl[i + 1]["t"] - sum(onset_d[i + 1])
        end -= syl[i]["interpretation"].get("cut", 0.0)
        offd = [OFF[p] * draw for p, draw in zip(off, coda_draws[i])]
        if LEGATO.get("cons"):
            offd = [d * max(0.6, min(1.0, s["d"] / 0.35)) for d in offd]
        if reduced:
            offd = [d * m for d, m in zip(offd, reduced[i]["off_mult"])]
        if i == n - 1:
            offd = [d * 1.25 for d in offd]
        options = reduced[i].get("compromises", {}) if reduced else {}
        hold = options.get("final-stop-hold", {}).get("factor", LEGATO.get("finallen"))
        if i == n - 1 and hold and off and off[-1] in ("B", "D", "G"):
            offd[-1] *= float(hold)
        elif LEGATO.get("comma") and breaks[i]:
            offd = [d * 1.25 for d in offd]  # phrase-final lengthening at punctuation
        k = len(offd)
        f = OFF_CLUSTER[min(3, k)]
        offd = [d * f for d in offd]
        avail = end - t
        vmin = (
            max(0.05, 0.15 * avail)
            if LEGATO.get("keepcons")
            else max(0.10, 0.42 * avail)
        )
        floor = 0.70 if LEGATO.get("keepcons") else 0.35
        if borrow := options.get("borrow-vowel-time"):
            # The vowel gives up time while keeping a positive nucleus.
            vmin = max(0.05, 0.15 * avail)
            floor = borrow["floor"]
        if shorten := options.get("shorten-consonants"):
            vmin = max(vmin, avail * shorten["vowel_share"])
            floor = shorten["floor"]
        if avail - sum(offd) < vmin and offd:
            q = max(floor, (avail - vmin) / sum(offd))
            offd = [d * q for d in offd]
        x = t - sum(onset_d[i])
        for p, d in zip(on, onset_d[i]):
            segs.append(
                {
                    "ph": p,
                    "t0": x,
                    "t1": x + d,
                    "line": line["i"],
                    "syl": i,
                    "role": "on",
                }
            )
            x += d
        vend = end - sum(offd)
        # syllabic sonorant (connected-speech catalogue): the vowel shrinks to 20 ms and the sonorant carries the note
        el = bool(reduced and reduced[i]["syllabic"])
        if el:
            placeholder = max(0.001, min(0.02, end - t - sum(offd[1:]) - 0.001))
            offd = [max(0.001, offd[0] + vend - t - placeholder)] + offd[1:]
            vend = t + placeholder
        advance = glide_advance.get(nuc, 0) if glide_advance else 0
        segs.append(
            {
                "ph": nuc,
                "t0": t,
                "t1": vend,
                "line": line["i"],
                "syl": i,
                "role": "nuc",
                "d": s["d"],
                "weak": bool(el) or s["word"].strip("-").lower() in WEAK,
                "last": i == n - 1,
                **({"glide_advance_ms": advance} if advance else {}),
            }
        )
        x = vend
        for p, d in zip(off, offd):
            segs.append(
                {
                    "ph": p,
                    "t0": x,
                    "t1": x + d,
                    "line": line["i"],
                    "syl": i,
                    "role": "off",
                }
            )
            x += d
    if reduced:
        for segment in segs:
            syllable = reduced[segment["syl"]]
            if syllable["syllabic"] and segment["role"] == "nuc":
                segment["syllabic"] = True
            options = syllable.get("compromises", {})
            controls = {
                name: options[name]
                for name in ("fit", "vowel-undershoot", "final-stop-release")
                if name in options
            }
            if controls:
                segment["compromises"] = controls
    return segs


def _finish_segments(segs: list[dict]) -> list[dict]:
    segs.sort(key=lambda g: g["t0"])
    for a, b in itertools.pairwise(segs):  # no overlaps inside a line
        if a["line"] == b["line"] and a["t1"] > b["t0"]:
            a["t1"] = b["t0"]
    for g in segs:
        g["t0"] = round(g["t0"], 4)
        g["t1"] = round(g["t1"], 4)
    return segs


class _PitchReads:
    """Record the span of pitch samples used by one phrase's search."""

    def __init__(self, samples: list[float]):
        self.samples = samples
        self.span: tuple[int, int] | None = None

    def __getitem__(self, index: slice) -> list[float]:
        start, end, _ = index.indices(len(self.samples))
        if start < end:
            if self.span is not None:
                start, end = min(start, self.span[0]), max(end, self.span[1])
            self.span = start, end
        return self.samples[index]


def segments(
    sc: dict,
    *,
    lex: dict | None = None,
    accent: dict | None = None,
    shapes: dict | None = None,
    reductions: list[dict] | None = None,
    diagnostics: dict[int, dict[int, dict]] | None = None,
    inventory: dict | None = None,
    profile: singer.Profile | None = None,
    context: dict | None = None,
    reuse: dict | None = None,
    edited: set[int] | None = None,
) -> list[dict]:
    """Plan phoneme times, choosing measured compromises when fitted shapes are supplied."""
    rnd = random.Random(11)
    planned = []
    glide_advance = sc.get("glide_advance_ms")
    for line in sc["lines"]:
        state = rnd.getstate()
        planned.append(
            (line, state, _line_segments(line, rnd, glide_advance=glide_advance))
        )
    if shapes is None or LEGATO.get("reduce") is False:
        return _finish_segments([g for _, _, line in planned for g in line])

    from concert.performance.compromises import choose
    from concert.performance.feasibility import VowelCache, measure
    from concert.performance.permissions import Permissions

    # Candidate changes keep the written pitch and clock. Use the same pitch
    # reference and random duration draws for every alternative to a line.
    reference = _finish_segments([dict(g) for _, _, line in planned for g in line])
    pitch = tracks(sc, reference, profile=profile)["f0"]
    if context is not None:
        context.update(pitch=pitch, windows={}, replanned_lines=[])
    inventory = CS.load() if inventory is None else inventory
    selection = LEGATO.get("reduce")
    result = []

    def resolve(line, state):
        assessments: dict[str, list[dict]] = {}
        vowel_cache: VowelCache = {}
        reads = _PitchReads(pitch) if context is not None else pitch

        def plan(syllables):
            rnd.setstate(state)
            return _finish_segments(
                _line_segments(line, rnd, syllables, glide_advance=glide_advance)
            )

        def assess(syllables):
            segs = plan(syllables)
            # The score line, pitch track and fitted shapes are fixed here.
            key = json.dumps(segs, sort_keys=True, separators=(",", ":"))
            if key in assessments:
                return assessments[key]
            performance = {"cr": CR, "f0": reads, "segs": segs}
            rows = measure(
                performance, {"lines": [line]}, shapes, vowel_cache=vowel_cache
            )
            assessments[key] = rows
            return rows

        syllables = CS.from_score(line["syl"], lex, accent, line.get("text"))
        chosen, trace = choose(
            syllables,
            inventory,
            accent,
            assess,
            only=selection if isinstance(selection, list) else None,
            diagnostics=None
            if diagnostics is None
            else diagnostics.setdefault(line["i"], {}),
            permissions=Permissions(
                accent=(accent or {}).get("permissions", {}),
                singer=sc.get("singer_permissions", {}),
                performance=sc.get("permissions", {}),
                phrase=line.get("permissions", {}),
                words={
                    spoken["w"]: written["word_settings"]
                    for spoken, written in zip(syllables, line["syl"], strict=True)
                    if "word_settings" in written
                },
            ),
        )
        if context is not None:
            context["windows"][str(line["i"])] = reads.span
            context["replanned_lines"].append(line["i"] + 1)
        return plan(chosen), trace

    for line, state, _ in planned:
        index = line["i"]
        if reuse is not None and index not in (edited or ()):
            window = reuse["context"]["windows"][str(index)]
            interval = slice(*window) if window is not None else slice(0, 0)
            if pitch[interval] == reuse["context"]["pitch"][interval]:
                result.extend(g for g in reuse["segments"] if g["line"] == index)
                if reductions is not None:
                    reductions.extend(
                        g for g in reuse["reductions"] if g["line"] == index
                    )
                if diagnostics is not None:
                    diagnostics[index] = {
                        int(syl): findings
                        for syl, findings in reuse["search"][str(index)].items()
                    }
                continue
        resolved, trace = resolve(line, state)
        result.extend(resolved)
        if reductions is not None:
            reductions.extend(trace)
    return _finish_segments(result)


def tracks(sc, segs, *, profile: singer.Profile | None = None):
    """Control tracks at CR Hz for the whole song: pitch, level, tension and breath."""
    n = int(sc["total"] * CR) + 1
    rnd = random.Random(5)
    f0 = [0.0] * n
    db = [-60.0] * n
    ten = [0.4] * n
    bre = [0.4] * n
    # slow human drift: filtered random walk, semitones
    drift = [0.0] * n
    a = b = 0.0
    for i in range(n):
        a += (rnd.gauss(0, 1) - a) * 0.012
        b += (a - b) * 0.03
        drift[i] = b * 1.6
    amwob = [0.0] * n
    a = b = 0.0
    for i in range(n):
        a += (rnd.gauss(0, 1) - a) * 0.03
        b += (a - b) * 0.06
        amwob[i] = b * 2.2
    voice = sc.get("singer", singer.DEFAULT)
    profile = singer.describe(voice) if profile is None else profile
    vibrato_low, vibrato_high = profile.vibrato_rate_hz
    extent_low, extent_high = profile.vibrato_extent_cents
    for L in sc["lines"]:
        ls = [g for g in segs if g["line"] == L["i"]]
        t0 = ls[0]["t0"] - 0.02
        t1 = ls[-1]["t1"] + 0.03
        notes = []
        for si, s in enumerate(L["syl"]):
            for k, nn in enumerate(s["notes"]):
                notes.append(
                    {
                        "m": nn["midi"] + nn.get("pitch_error_cents", 0) / 100,
                        "t": nn["t"],
                        "d": nn["d"],
                        "syl": si,
                        "mel": k > 0,
                        "word": s["word"],
                        "charge": s.get("melodic_charge", 0),
                        "interpretation": s["interpretation"],
                    }
                )
        for k, nt in enumerate(notes):
            nxt = notes[k + 1]["t"] if k + 1 < len(notes) else nt["t"] + nt["d"]
            nt["dur"] = nxt - nt["t"]
            nt["rate"] = rnd.uniform(4.9, 5.5)
            nt["ph"] = rnd.uniform(0, 6.28)
            nt["ext"] = (
                (extent_low / 100 + (extent_high - extent_low) / 100 * L["arc"][1])
                * rnd.uniform(0.75, 1.2)
                if nt["dur"] > 0.62
                else 0.0
            )
            nt["von"] = rnd.uniform(0.16, 0.46)
            slide = nt["interpretation"].get("pitch_slide", 0)
            if (
                abs(slide) * 1.5
                > SLIDE_FRACTION * nt["d"] * profile.agility_semitones_per_second
            ):
                raise ValueError(
                    f"Pitch slide on {nt['word']!r} exceeds {voice}'s agility"
                )
            nt["spec"] = False
            nt["rate"] = rnd.uniform(vibrato_low, vibrato_high)
            if quiet := L.get("quiet_vibrato"):
                nt["ext"] = min(nt["ext"], quiet[0])
                nt["von"] = quiet[1]
            if (vibrato := nt["interpretation"].get("vibrato")) and nt["dur"] > 0.4:
                nt["ext"], nt["von"] = vibrato
                nt["spec"] = True
            nt["apex"] = False
        top = max(x["m"] for x in notes)
        for x in notes:
            x["apex"] = x["m"] == top
        ten0, bre0 = sc["colour"][
            LEGATO.get("color") or L["color"]
        ]  # "color": diagnostic override for every line
        high_loud = L.get("high_loud", 0.18)
        i0, i1 = int(t0 * CR), min(n - 1, int(t1 * CR))
        for i in range(i0, i1 + 1):
            t = i / CR
            k = 0
            while k + 1 < len(notes) and t >= notes[k + 1]["t"] - 0.10:
                k += 1
            nt = notes[k]
            m = nt["m"]

            def glide(a, bn, t=t):  # a -> note bn
                iv = abs(bn["m"] - a)
                w = min(0.16, 0.080 + 0.011 * iv)
                if bn["mel"]:
                    w *= 1.15
                return a + (bn["m"] - a) * sstep((t - (bn["t"] - 0.62 * w)) / w)

            if LEGATO.get("pitch"):

                def glide(a, bn, _k=k, t=t, notes=notes):
                    iv = abs(bn["m"] - a)
                    w = min(0.16, 0.080 + 0.011 * iv)
                    if bn["mel"]:
                        w *= 1.15
                    pd = notes[_k - 1]["dur"] if _k > 0 else bn["dur"]
                    w = max(
                        w, min(0.25, 0.45 * min(pd, bn["dur"]))
                    )  # glide grows with the notes, centred on the change
                    return a + (bn["m"] - a) * sstep((t - (bn["t"] - 0.5 * w)) / w)

            if k > 0:
                m = glide(notes[k - 1]["m"], nt)
            else:
                m = nt["m"] - L["arc"][4] * (
                    1 - sstep((t - (nt["t"] - 0.10)) / 0.22)
                )  # scoop into the phrase
            iv = nt["m"] - (notes[k - 1]["m"] if k > 0 else nt["m"])
            kick = not (LEGATO.get("pitch") and nt["dur"] < 0.4)
            if kick and iv >= 3:
                m += 0.26 * math.exp(-(((t - nt["t"] - 0.085) / 0.045) ** 2))
            if kick and iv <= -3:
                m -= 0.16 * math.exp(-(((t - nt["t"] - 0.085) / 0.05) ** 2))
            if nt["ext"] > 0:
                x = t - nt["t"]
                tail = 0.15 if nt["spec"] and nt["ext"] > 0.4 else 0.30
                e = (
                    nt["ext"]
                    * sstep((x - nt["von"]) / 0.50)
                    * (1 - 0.75 * sstep((x - nt["dur"] + tail) / (tail - 0.02)))
                )
                if fade := nt["interpretation"].get("vibrato_fade"):
                    e *= 1 - sstep((t - fade[0]) / fade[1])
                r = nt["rate"] * (
                    1 - 0.06 * sstep((x - nt["dur"] * 0.6) / (nt["dur"] * 0.4 + 0.01))
                )
                m += e * math.sin(nt["ph"] + 6.2832 * r * x)
            te = ls[-1]["t1"]
            m -= L["arc"][5] * sstep((t - (te - 0.16)) / 0.18)
            m += drift[i] * nt["interpretation"].get("drift", 1.0)
            if slide := nt["interpretation"].get("pitch_slide"):
                fraction = (t - nt["t"]) / nt["d"]
                m += slide * sstep((fraction - SLIDE_EDGE_FRACTION) / SLIDE_FRACTION)
            if pitch_break := nt["interpretation"].get("pitch_break"):
                height, delay, width = pitch_break
                m += height * math.exp(-(((t - nt["t"] - delay) / width) ** 2))
            f0[i] = 440 * 2 ** ((m - 69) / 12)
            u = max(0, min(1, (t - L["t0"]) / (L["t1"] - L["t0"])))
            A = L["arc"]
            pk = A[3]
            dy = (
                (A[0] + (A[1] - A[0]) * sstep(u / pk))
                if u < pk
                else (A[1] + (A[2] - A[1]) * sstep((u - pk) / (1 - pk)))
            )
            if level := L["syl"][nt["syl"]].get("editor_level"):
                dy = level
            lev = -13.5 * (1 - dy)
            lev += high_loud * (nt["m"] - 57)
            lev += nt["charge"]
            x = (t - nt["t"]) / max(0.1, nt["dur"])
            if nt["dur"] > 0.8:
                pos = L.get("swell_peak", 0.45)
                xx = max(0, min(1, x))
                sw = (
                    math.sin(math.pi / 2 * xx / pos)
                    if xx < pos
                    else math.cos(math.pi / 2 * (xx - pos) / (1 - pos))
                )
                lev += 3.0 * sw - 1.5
            if nt["word"].strip("-").lower() in WEAK:
                lev += 1.5 if nt["apex"] else -2.0
            lev += amwob[i]
            lev -= 10 * sstep((t - (te - 0.22)) / 0.22) + 14 * (
                1 - sstep((t - t0) / 0.10)
            )
            db[i] = lev
            q = (dy - 0.45) * 0.55
            ten[i] = max(0.05, min(0.95, ten0 + q * 0.6 + amwob[i] * 0.02))
            bre[i] = max(
                0.03, min(0.95, bre0 - q * 0.5 + 0.25 * sstep((t - (te - 0.35)) / 0.35))
            )
    if LEGATO.get("level"):
        h = 6
        for L in sc["lines"]:
            ls = [g for g in segs if g["line"] == L["i"]]
            a = int((ls[0]["t0"] + 0.12) * CR)
            b = int((ls[-1]["t1"] - 0.25) * CR)
            src = db[a - h : b + h + 1]
            for i in range(a, b + 1):
                db[i] = sum(src[i - a : i - a + 2 * h + 1]) / (2 * h + 1)
    for g in segs:  # consonant microprosody
        if g["ph"] in VOICED_OBS:
            c = (g["t0"] + g["t1"]) / 2
            w = (g["t1"] - g["t0"]) * 0.6 + 0.02
            for i in range(int((c - 3 * w) * CR), int((c + 3 * w) * CR)):
                if 0 <= i < n and f0[i] > 0:
                    f0[i] *= 2 ** (-0.30 * math.exp(-(((i / CR - c) / w) ** 2)) / 12)
    return {"f0": f0, "db": db, "tension": ten, "breath": bre}


def breaths(sc, segs):
    """Breaths between lines: where each starts, how long and how deep."""
    out = []
    for L in sc["lines"]:
        a = next(g for g in segs if g["line"] == L["i"])["t0"]
        prev = [g for g in segs if g["line"] == L["i"] - 1]
        room = a - (prev[-1]["t1"] if prev else a - 1.2)
        d = min(L.get("breath_length", 0.36), max(0.18, room - 0.06))
        out.append(
            {
                "t0": round(a - 0.045 - d, 4),
                "t1": round(a - 0.045, 4),
                "depth": L.get("breath_depth", round(0.42 + 0.45 * L["arc"][1], 3)),
                "line": L["i"],
            }
        )
    for L in sc["lines"]:
        li = L["i"]
        for si, syllable in enumerate(L["syl"][:-1]):
            if not syllable["interpretation"].get("catch_breath"):
                continue
            e = max(g["t1"] for g in segs if g["line"] == li and g["syl"] == si)
            nx = min(g["t0"] for g in segs if g["line"] == li and g["syl"] == si + 1)
            if nx - e > 0.14:
                out.append(
                    {
                        "t0": round(e + 0.03, 4),
                        "t1": round(nx - 0.03, 4),
                        "depth": 0.45,
                        "line": li,
                    }
                )
    out.sort(key=lambda b: b["t0"])
    return out


def performed_words(sc: dict, segs: list[dict]) -> list[dict]:
    """Combine performed syllable segments into timed words in score order."""
    words = []
    for L in sc["lines"]:
        cur = None
        for i, s in enumerate(L["syl"]):
            g = [x for x in segs if x["line"] == L["i"] and x["syl"] == i]
            w = s["word"]
            cont = w.endswith("-")
            if cur is None:
                cur = {
                    "line": L["i"],
                    "w": w.rstrip("-"),
                    "t0": g[0]["t0"],
                    "t1": g[-1]["t1"],
                }
            else:
                cur["w"] += w.rstrip("-")
                cur["t1"] = g[-1]["t1"]
            if not cont:
                words.append(cur)
                cur = None
    return words


def _score_time(sc: dict, clock: TempoMap, part: Part, anchor: str) -> float:
    written = float(part.resolve_anchor(anchor) * 2)
    knots = sc["written_clock"]
    index = bisect_right(knots, written, key=lambda knot: knot[0])
    start, origin = knots[index - 1]
    if start == written:
        return clock.at(origin)
    end, target = knots[index]
    return clock.at(origin + (written - start) * (target - origin) / (end - start))


def _word_occurrence(words: list[str], cue: dict) -> int:
    matches = [
        i for i, word in enumerate(words) if word.casefold() == cue["word"].casefold()
    ]
    occurrence = cue["occurrence"]
    if type(occurrence) is not int or not 1 <= occurrence <= len(matches):
        raise ValueError(f"no occurrence {occurrence!r} of {cue['word']!r}")
    return matches[occurrence - 1]


def _planned_words(sc: dict) -> list[str]:
    words = []
    for line in sc["lines"]:
        word = ""
        for syllable in line["syl"]:
            piece = syllable["word"]
            word += piece.rstrip("-")
            if not piece.endswith("-"):
                words.append(word)
                word = ""
    return words


def validate_cues(sc: dict, cues: dict, part: Part, source: Path) -> set[str]:
    """Check cue targets against the planned vocal text and the shared clock."""
    versioned = formats.version(cues, source)
    if versioned:
        with at_source(source, "cues", code="invalid-cue"):
            musical_cues(sc, cues, part, source=source)
    entries = cues["cues"] if versioned else cues
    words = _planned_words(sc)
    for name, cue in entries.items():
        field = ("cues", name) if versioned else (name,)
        if "word" in cue:
            with at_source(source, *field, "word", code="invalid-cue"):
                _word_occurrence(words, cue)
            with at_source(source, *field, "edge", code="invalid-cue"):
                if cue["edge"] not in {"onset", "end"}:
                    raise ValueError("Expected onset or end")
        elif not versioned and "beat" in cue:
            with at_source(source, *field, "beat", code="invalid-cue"):
                _legacy_beat(sc, TempoMap(**sc["tempo"]), cue)
        elif not versioned:
            with at_source(source, *field, "elapsed", code="invalid-cue"):
                float(cue["elapsed"])
    return set(entries)


def _legacy_beat(sc: dict, clock: TempoMap, cue: dict) -> float:
    anchor, offset = cue["beat"]
    positions = sc["sections"] if isinstance(anchor, str) else sc["line_positions"]
    return clock.at(offset, origin=positions[anchor])


def musical_cues(
    sc: dict, cues: dict, part: Part, *, source: Path | None = None
) -> dict[str, float]:
    """Resolve versioned score and section cues before synthesis."""
    clock = TempoMap(**sc["tempo"])
    resolved = {}
    for name, cue in cues["cues"].items():
        selectors = {"at", "section", "word", "elapsed_seconds"} & cue.keys()
        try:
            if len(selectors) != 1:
                raise ValueError(
                    "expected exactly one of at, section, word or elapsed_seconds"
                )
            if "at" in cue:
                resolved[name] = _score_time(sc, clock, part, cue["at"])
            elif "section" in cue:
                section = cue["section"]
                if section not in sc["sections"]:
                    raise ValueError(f"unknown instrumental section {section!r}")
                offset = formats.eighths(cue.get("offset_quarters", 0))
                resolved[name] = clock.at(offset, origin=sc["sections"][section])
        except ValueError as error:
            if source is not None:
                field = (next(iter(selectors)),) if len(selectors) == 1 else ()
                raise InputError(
                    source,
                    pointer("cues", name, *field),
                    f"Cue {name!r}: {error}",
                    "invalid-cue",
                ) from error
            raise ValueError(f"Cue {name!r}: {error}") from error
    return resolved


def production_timeline(
    sc: dict, segs: list[dict], cues: dict, *, part: Part | None = None
) -> dict:
    """Resolve named musical, sung-word and elapsed cues for a performance."""
    clock = TempoMap(**sc["tempo"])
    words = performed_words(sc, segs)
    versioned = formats.version(cues, "Cue document")
    musical = {}
    if versioned:
        if part is None:
            raise ValueError("Versioned cues need a written vocal part")
        musical = musical_cues(sc, cues, part)
        cues = cues["cues"]
    resolved = {}
    for name, cue in cues.items():
        if name in musical:
            resolved[name] = musical[name]
        elif not versioned and "beat" in cue:
            resolved[name] = _legacy_beat(sc, clock, cue)
        elif "word" in cue:
            try:
                word = words[_word_occurrence([word["w"] for word in words], cue)]
            except ValueError as error:
                raise ValueError(f"Cue {name!r}: {error}") from error
            resolved[name] = word[{"onset": "t0", "end": "t1"}[cue["edge"]]]
        else:
            resolved[name] = cue["elapsed_seconds" if versioned else "elapsed"]
    return {
        "origin": clock.times[0],
        "duration": sc["total"],
        "cues": resolved,
        "words": words,
    }


@dataclass
class VoicePlan:
    """Score, timing, feasibility and the data needed by the voice engine."""

    score: dict
    timeline: dict
    controls: dict
    reductions: list
    feasibility: list
    search: dict
    shapes: dict
    voice_settings: dict[int, dict]
    phrase_context: dict | None = None


def plan_voice(
    sc: dict,
    cues: dict,
    part: Part,
    lex: dict,
    accent: dict,
    shapes: dict,
    *,
    profile: singer.Profile,
    inventory: dict,
    voice_settings: dict[int, dict],
    variation: dict | None,
    edits: dict[int, tuple] | None,
    capture_context: bool = False,
    reuse: dict | None = None,
) -> VoicePlan:
    """Resolve a vocal performance without doing file I/O or rendering samples."""
    from concert.performance.feasibility import measure

    performed = linger(sc)
    if variation:
        vary_singer(performed, variation)
    if edits:
        prosody_edits.apply(performed, edits)
    reductions, search = [], {}
    context = {} if capture_context or reuse is not None else None
    segs = segments(
        performed,
        lex=lex,
        accent=accent,
        shapes=shapes,
        reductions=reductions,
        diagnostics=search,
        inventory=inventory,
        profile=profile,
        context=context,
        reuse=reuse,
        edited=set(edits) if edits else None,
    )
    tr = tracks(performed, segs, profile=profile)
    rows = measure({"cr": CR, "segs": segs, **tr}, performed, shapes)
    timeline = production_timeline(sc, segs, cues, part=part)
    clean = {k: v for k, v in sc.items() if k != "written_clock"}
    controls = {
        "cr": CR,
        "total": timeline["duration"],
        "segs": segs,
        "breaths": breaths(performed, segs),
        **tr,
    }
    return VoicePlan(
        clean,
        timeline,
        controls,
        reductions,
        rows,
        search,
        shapes,
        voice_settings,
        context,
    )


def prepare_voice(
    source: Path,
    production: Production,
    build: Path,
    *,
    fit: bool,
    clock: TempoMap | None = None,
    edits: dict[int, tuple] | None = None,
    rule_scales: dict[str, float] | None = None,
    fitted_from: Path | None = None,
    capture_context: bool = False,
    reuse: dict | None = None,
) -> tuple[VoicePlan, dict]:
    """Resolve score inputs and fitted shapes before calling the voice planner."""
    started = perf_counter()
    cues = production.data("cues") if clock is None else {}
    sc = score.build(
        production=production,
        rule_scales=rule_scales,
        shared_clock=clock,
        include_coordinates=bool(formats.version(cues, "Cue document")),
    )
    sc["production"] = str(source.resolve())
    voice = sc["singer"]
    table = build_path(build, voice)
    stamp = table.with_name("shape-inputs.sha256")
    digest = sha256(singer.profile_path(voice).read_bytes())
    digest.update(json.dumps(singer.targets(voice), sort_keys=True).encode())
    for module in (fitter, tract):
        digest.update(Path(module.__file__).read_bytes())
    key = digest.hexdigest()
    if fitted_from is not None and not table.exists() and not fit:
        cached = build_path(fitted_from, voice)
        inputs = cached.with_name(stamp.name)
        if cached.is_file() and inputs.is_file() and inputs.read_text() == key:
            table.parent.mkdir(parents=True, exist_ok=True)
            table.write_bytes(cached.read_bytes())
            stamp.write_text(key)
    if reuse is not None:
        table.parent.mkdir(parents=True, exist_ok=True)
        table.write_text(json.dumps(reuse["shapes"]))
        stamp.write_text(key)
    refit = fit or not table.is_file() or (stamp.is_file() and stamp.read_text() != key)
    if refit:
        fit_shapes(voice, table)
        stamp.write_text(key)
    fitted = json.loads(table.read_text())
    profile, model = singer.describe(voice), singer.load(voice)
    settings = {
        line["i"]: persona.line_cfg(sc, line["i"], voice=model) for line in sc["lines"]
    }
    inventory = CS.load()
    ready = perf_counter()
    plan = plan_voice(
        sc,
        cues,
        production.vocal_part,
        production.lexicon,
        production.accent,
        fitted,
        profile=profile,
        voice_settings=settings,
        inventory=inventory,
        variation=production.audio.get("variation"),
        edits=edits,
        capture_context=capture_context,
        reuse=reuse,
    )
    return plan, {
        "inputs_and_shapes_seconds": ready - started,
        "voice_planning_seconds": perf_counter() - ready,
        "shapes": "fitted" if refit else "reused",
    }


def write_voice_plan(plan: VoicePlan, build: Path, *, strict: bool) -> bool:
    """Write preflight findings and publish controls if the plan can proceed."""
    from concert.performance.feasibility import report_shortfalls

    build.mkdir(parents=True, exist_ok=True)
    if (
        report_shortfalls(plan.feasibility, plan.search, build, strict=strict)
        and strict
    ):
        return False
    (build / "production-timeline.json").write_text(json.dumps(plan.timeline))
    (build / "score.json").write_text(json.dumps(plan.score, indent=1))
    (build / "perf.json").write_text(json.dumps(plan.controls))
    (build / "reductions.json").write_text(json.dumps(plan.reductions, indent=2) + "\n")
    return True


def main(
    argv: list[str] | None = None,
    *,
    rule_scales: dict[str, float] | None = None,
    production: Production | None = None,
    shared_clock: TempoMap | None = None,
) -> None:
    """Check and perform a production, writing its audio controls and shared timeline."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--production", type=Path, default=DEFAULT)
    parser.add_argument("--resource-path", type=Path, action="append", default=[])
    parser.add_argument("--out", type=Path, default=Path(ROOT, "build"))
    parser.add_argument("--fit", action="store_true", help="refit the cast singer")
    parser.add_argument(
        "--strict", action="store_true", help="refuse unresolved vocal shortfalls"
    )
    args = parser.parse_args(argv)
    selected = production or Production.load(
        args.production, resource_paths=args.resource_path
    )
    diagnostics = selected.check_scores()
    for diagnostic in diagnostics:
        print(diagnostic, file=sys.stderr)
    if any(diagnostic.severity == "error" for diagnostic in diagnostics):
        parser.exit(1, "The production score has errors.\n")
    plan, _ = prepare_voice(
        args.production,
        selected,
        args.out,
        fit=args.fit,
        clock=shared_clock,
        rule_scales=rule_scales,
    )
    if not write_voice_plan(plan, args.out, strict=args.strict):
        parser.exit(1, "Preflight refused the performance.\n")
    sc0, segs = plan.score, plan.controls["segs"]
    if report := sc0.get("rule_report"):
        if "baseline" in report:
            print(
                f"Performance rules replaced {report['replaced']} of "
                f"{report['baseline']['overrides']} comparable overrides "
                f"({report['remaining']} remain)."
            )
        else:
            print(
                f"Performance rules: {report['remaining']} explicit phrase overrides."
            )
    print(
        f"Performed {sc0['title']} ({sc0['total']:.2f} s, {len(segs)} phoneme segments)"
    )
