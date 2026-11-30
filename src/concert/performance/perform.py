"""Resolve the vocal performance and the shared audio timeline."""

import argparse
import copy
import itertools
import json
import math
import random
import sys
from pathlib import Path

from concert import ROOT
from concert.diction import connected as CS
from concert.diction.opts import LEGATO
from concert.performance import score
from concert.performance.production import DEFAULT, Production
from concert.score.check import check_score
from concert.tempo import TempoMap

REDLOG = []


def reduce_line(L, lex, accent):
    """connected-speech catalogue on one line (song lexicon gives stress; accent maps weak forms)"""
    sy, log = CS.apply(
        CS.from_score(L["syl"], lex, accent, L.get("text")),
        CS.load(),
        accent,
        line=L["i"],
        only=LEGATO["reduce"] if isinstance(LEGATO["reduce"], list) else None,
    )
    REDLOG.extend(log)
    return sy


CR = 200
VOW = {
    "AA",
    "AE",
    "AH",
    "AO",
    "AW",
    "AY",
    "EH",
    "ER",
    "EY",
    "IH",
    "IY",
    "OW",
    "OH",
    "OY",
    "UH",
    "UW",
}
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
}
ON_CLUSTER = (1, 1, 0.80, 0.70)
OFF_CLUSTER = (1, 1, 0.78, 0.66)
VOICED_OBS = {"B", "D", "G", "V", "Z", "DH", "ZH", "JH"}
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
            if si > 0 and d == 0:
                d = max(-0.03, min(0.035, rnd.gauss(0.004, 0.016)))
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


def sstep(x):
    """Smootherstep of `x`, clamped to 0..1."""
    x = max(0.0, min(1.0, x))
    return x * x * x * (x * (6 * x - 15) + 10)


def segments(sc, *, lex=None, accent=None):
    """Phoneme segments with times for every line of score `sc`."""
    if LEGATO.get("reduce") and lex is None:
        raise ValueError(
            "Connected-speech reduction needs the production lexicon and accent"
        )
    segs = []
    rnd = random.Random(11)
    for L in sc["lines"]:
        syl = L["syl"]
        info = []
        RS = reduce_line(L, lex, accent) if LEGATO.get("reduce") else None
        BRK = (
            [x["brk"] for x in CS.from_score(syl, None, None, L.get("text"))]
            if LEGATO.get("comma")
            else None
        )
        for s in syl:
            ph = s["ph"]
            vi = next(i for i, p in enumerate(ph) if p in VOW)
            info.append((ph[:vi], ph[vi], ph[vi + 1 :]))
        if RS:
            info = [(r["on"], r["nuc"], r["off"]) for r in RS]
        n = len(syl)
        onset_d = [
            [ON[p] * rnd.uniform(0.94, 1.08) for p in info[i][0]] for i in range(n)
        ]
        if RS:
            onset_d = [
                [d * m for d, m in zip(onset_d[i], RS[i]["on_mult"])] for i in range(n)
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
            end = (
                s["t"] + s["d"] if i == n - 1 else syl[i + 1]["t"] - sum(onset_d[i + 1])
            )
            end -= syl[i]["interpretation"].get("cut", 0.0)
            offd = [OFF[p] * rnd.uniform(0.94, 1.08) for p in off]
            if LEGATO.get("cons"):
                offd = [d * max(0.6, min(1.0, s["d"] / 0.35)) for d in offd]
            if RS:
                offd = [d * m for d, m in zip(offd, RS[i]["off_mult"])]
            if i == n - 1:
                offd = [d * 1.25 for d in offd]
            if (
                i == n - 1
                and LEGATO.get("finallen")
                and off
                and off[-1] in ("B", "D", "G")
            ):
                offd[-1] *= float(
                    LEGATO["finallen"]
                )  # a sung final stop: held, then released
            elif LEGATO.get("comma") and BRK[i]:
                offd = [
                    d * 1.25 for d in offd
                ]  # phrase-final lengthening at punctuation
            k = len(offd)
            f = OFF_CLUSTER[min(3, k)]
            offd = [d * f for d in offd]
            avail = end - t
            vmin = (
                max(0.05, 0.15 * avail)
                if LEGATO.get("keepcons")
                else max(0.10, 0.42 * avail)
            )
            if avail - sum(offd) < vmin and offd:
                q = max(
                    0.70 if LEGATO.get("keepcons") else 0.35, (avail - vmin) / sum(offd)
                )
                offd = [d * q for d in offd]
            x = t - sum(onset_d[i])
            for p, d in zip(on, onset_d[i]):
                segs.append(
                    {
                        "ph": p,
                        "t0": x,
                        "t1": x + d,
                        "line": L["i"],
                        "syl": i,
                        "role": "on",
                    }
                )
                x += d
            vend = end - sum(offd)
            # syllabic sonorant (connected-speech catalogue): the vowel shrinks to 20 ms and the sonorant carries the note
            el = bool(RS and RS[i]["syllabic"])
            if el:
                offd = [offd[0] + vend - (t + 0.02)] + offd[1:]
                vend = t + 0.02
            segs.append(
                {
                    "ph": nuc,
                    "t0": t,
                    "t1": vend,
                    "line": L["i"],
                    "syl": i,
                    "role": "nuc",
                    "d": s["d"],
                    "weak": bool(el) or s["word"].strip("-").lower() in WEAK,
                    "last": i == n - 1,
                }
            )
            x = vend
            for p, d in zip(off, offd):
                segs.append(
                    {
                        "ph": p,
                        "t0": x,
                        "t1": x + d,
                        "line": L["i"],
                        "syl": i,
                        "role": "off",
                    }
                )
                x += d
    segs.sort(key=lambda g: g["t0"])
    for a, b in itertools.pairwise(segs):  # no overlaps inside a line
        if a["line"] == b["line"] and a["t1"] > b["t0"]:
            a["t1"] = b["t0"]
    for g in segs:
        g["t0"] = round(g["t0"], 4)
        g["t1"] = round(g["t1"], 4)
    return segs


def tracks(sc, segs):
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
    for L in sc["lines"]:
        ls = [g for g in segs if g["line"] == L["i"]]
        t0 = ls[0]["t0"] - 0.02
        t1 = ls[-1]["t1"] + 0.03
        notes = []
        for si, s in enumerate(L["syl"]):
            for k, nn in enumerate(s["notes"]):
                notes.append(
                    {
                        "m": nn["midi"],
                        "t": nn["t"],
                        "d": nn["d"],
                        "syl": si,
                        "mel": k > 0,
                        "word": s["word"],
                        "interpretation": s["interpretation"],
                    }
                )
        for k, nt in enumerate(notes):
            nxt = notes[k + 1]["t"] if k + 1 < len(notes) else nt["t"] + nt["d"]
            nt["dur"] = nxt - nt["t"]
            nt["rate"] = rnd.uniform(4.9, 5.5)
            nt["ph"] = rnd.uniform(0, 6.28)
            nt["ext"] = (
                (0.10 + 0.32 * L["arc"][1]) * rnd.uniform(0.75, 1.2)
                if nt["dur"] > 0.62
                else 0.0
            )
            nt["von"] = rnd.uniform(0.16, 0.46)
            nt["spec"] = False
            nt["rate"] = rnd.uniform(4.7, 5.8)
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
            lev = -13.5 * (1 - dy)
            lev += 0.18 * (nt["m"] - 57)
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


def production_timeline(sc: dict, segs: list[dict], cues: dict) -> dict:
    """Resolve named musical, sung-word and elapsed cues for a performance."""
    clock = TempoMap(**sc["tempo"])
    words = performed_words(sc, segs)
    resolved = {}
    for name, cue in cues.items():
        if "beat" in cue:
            anchor, offset = cue["beat"]
            positions = (
                sc["sections"] if isinstance(anchor, str) else sc["line_positions"]
            )
            resolved[name] = clock.at(offset, origin=positions[anchor])
        elif "word" in cue:
            occurrences = [
                word for word in words if word["w"].casefold() == cue["word"].casefold()
            ]
            word = occurrences[cue["occurrence"] - 1]
            resolved[name] = word[{"onset": "t0", "end": "t1"}[cue["edge"]]]
        else:
            resolved[name] = cue["elapsed"]
    return {
        "origin": clock.times[0],
        "duration": sc["total"],
        "cues": resolved,
        "words": words,
    }


def main(argv: list[str] | None = None) -> None:
    """Check and perform a production, writing its audio controls and shared timeline."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--production", type=Path, default=DEFAULT)
    parser.add_argument("--out", type=Path, default=Path(ROOT, "build"))
    args = parser.parse_args(argv)
    selected = Production.load(args.production)
    diagnostics = check_score(selected.score, selected.lexicon, selected.accent)
    if selected.arrangement is not None:
        diagnostics += check_score(selected.arrangement)
    for diagnostic in diagnostics:
        print(diagnostic, file=sys.stderr)
    if any(diagnostic.severity == "error" for diagnostic in diagnostics):
        parser.exit(1, "The production score has errors.\n")
    sc0 = score.build(production=selected)
    sc0["production"] = str(args.production.resolve())
    sc = linger(sc0)
    segs = segments(sc, lex=selected.lexicon, accent=selected.accent)
    tr = tracks(sc, segs)
    br = breaths(sc, segs)
    production = production_timeline(sc0, segs, selected.data("cues"))
    build = args.out
    build.mkdir(parents=True, exist_ok=True)
    (build / "production-timeline.json").write_text(json.dumps(production))
    (build / "score.json").write_text(json.dumps(sc0, indent=1))
    (build / "perf.json").write_text(
        json.dumps(
            {
                "cr": CR,
                "total": production["duration"],
                "segs": segs,
                "breaths": br,
                **tr,
            }
        )
    )
    if LEGATO.get("reduce"):
        (build / "reductions.json").write_text(json.dumps(REDLOG, indent=1))
    print(
        f"Performed {sc0['title']} ({sc0['total']:.2f} s, {len(segs)} phoneme segments)"
    )
