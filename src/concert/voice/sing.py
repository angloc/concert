"""sing.py - a singing voice from a physical model of the vocal tract. Pure standard library.
concert-sing --lines 0,1,6 --out build/ex.wav
concert-sing --all --out build/voice.wav
"""

import argparse
import array
import contextlib
import json
import math
import os
import shutil
import time
import wave
from multiprocessing import Pool
from pathlib import Path
from tempfile import TemporaryDirectory

from concert import ROOT
from concert.diction import singer as SG
from concert.performance import perform as PF
from concert.performance.production import DEFAULT, Production
from concert.performance.rules import WEIGHTS
from concert.voice import engine as EN
from concert.voice import persona as PS
from concert.voice import shapes as SH

SR = EN.SR


def load(persona=False, *, build: Path | None = None):
    """Load control tracks and apply the score's personas if selected."""
    folder = Path(ROOT, "build") if build is None else build
    p = folder / "perf.json"
    if build is None and not p.exists():
        PF.main([])
    perf = json.loads(p.read_text())
    sc = json.loads((folder / "score.json").read_text())
    return prepare(perf, sc, persona=persona)


def prepare(controls: dict, sc: dict, *, persona: bool = True) -> dict:
    """Adapt reusable vocal controls to the synthesis engine."""
    perf = dict(controls)
    for name, digits in (("f0", 3), ("db", 2), ("tension", 3), ("breath", 3)):
        perf[name] = array.array("d", (round(value, digits) for value in perf[name]))
    if persona:
        PS.shape_perf(perf, sc)
    perf["_score"] = sc
    perf["_voice"] = {line["i"]: line.get("voice", {}) for line in sc["lines"]}
    return perf


_P = None


def _set_performance(perf):
    global _P
    _P = perf


def job(a):
    """Render one line in a worker process, for `a` = (line, settings, singer): (line, first sample, samples, seconds taken)."""
    global _P
    li, cfg, singer = a
    if _P is None:
        _P = load(bool(cfg.get("persona")))
    if cfg.get("persona"):
        user = {k: v for k, v in cfg.items() if k != "persona"}
        cfg = (
            _P["_line_cfg"][li] | user
            if "_line_cfg" in _P
            else PS.line_cfg(_P["_score"], li, user)
        )
    with contextlib.suppress(OSError):
        os.nice(10)
    t = time.time()
    shapes = _P["_shapes"] if "_shapes" in _P else SH.load(singer)
    n0, y = EN.render_line(_P, li, cfg, shapes=shapes)
    y = EN_post(y, (cfg or {}).get("mic", 0))
    return li, n0, y, time.time() - t


def EN_post(y, fem=0):
    """microphone: 2nd-order high-pass at 70 Hz, a light close-mic shelf, gentle top softening."""

    def biq(x, b0, b1, b2, a1, a2):
        x1 = x2 = y1 = y2 = 0.0
        o = array.array("d")
        for v in x:
            z = b0 * v + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2
            x2 = x1
            x1 = v
            y2 = y1
            y1 = z
            o.append(z)
        return o

    def hp(f, q):
        w = 2 * math.pi * f / SR
        c = math.cos(w)
        al = math.sin(w) / (2 * q)
        a0 = 1 + al
        return (
            (1 + c) / 2 / a0,
            -(1 + c) / a0,
            (1 + c) / 2 / a0,
            -2 * c / a0,
            (1 - al) / a0,
        )

    def shelf(f, g, low):
        A = 10 ** (g / 40)
        w = 2 * math.pi * f / SR
        c = math.cos(w)
        s = math.sin(w)
        al = s / 2 * math.sqrt(2)
        r = 2 * math.sqrt(A) * al
        if low:
            a0 = (A + 1) + (A - 1) * c + r
            return (
                A * ((A + 1) - (A - 1) * c + r) / a0,
                2 * A * ((A - 1) - (A + 1) * c) / a0,
                A * ((A + 1) - (A - 1) * c - r) / a0,
                -2 * ((A - 1) + (A + 1) * c) / a0,
                ((A + 1) + (A - 1) * c - r) / a0,
            )
        a0 = (A + 1) - (A - 1) * c + r
        return (
            A * ((A + 1) + (A - 1) * c + r) / a0,
            -2 * A * ((A - 1) + (A + 1) * c) / a0,
            A * ((A + 1) + (A - 1) * c - r) / a0,
            2 * ((A - 1) - (A + 1) * c) / a0,
            ((A + 1) - (A - 1) * c - r) / a0,
        )

    def lp(f, q):
        w = 2 * math.pi * f / SR
        c = math.cos(w)
        al = math.sin(w) / (2 * q)
        a0 = 1 + al
        return (
            (1 - c) / 2 / a0,
            (1 - c) / a0,
            (1 - c) / 2 / a0,
            -2 * c / a0,
            (1 - al) / a0,
        )

    y = biq(y, *lp(11000, 0.62))
    y = biq(y, *hp(75, 0.7))
    y = biq(y, *(shelf(330, 1.4, True) if fem else shelf(260, 3.2, True)))
    return y


def render(lines, cfg=None, workers=2, singer=SG.DEFAULT, *, perf=None):
    """Render `lines` with settings `cfg` and the shapes of `singer`, in up to two processes; returns line -> job result."""
    _set_performance(perf)
    if len(lines) == 1 or workers == 1:
        res = [job((l, cfg, singer)) for l in lines]
    else:
        with Pool(
            min(workers, len(lines), 2), initializer=_set_performance, initargs=(perf,)
        ) as p:
            res = list(p.imap_unordered(job, [(l, cfg, singer) for l in lines]))
            p.close()
            p.join()
    return {r[0]: r for r in res}


def timeline(
    perf: dict,
    lines: list[int],
    *,
    offset_ms: float = 0,
    workers: int = 2,
    span: tuple[int, int] | None = None,
) -> array.array:
    """Place the selected rendered phrases on the production's sample clock."""
    rendered = (
        render(lines, {"persona": 1}, workers, perf["_score"]["singer"], perf=perf)
        if lines
        else {}
    )
    origin, end = span or (0, math.ceil(perf["total"] * SR))
    samples = array.array("d", bytes(8 * (end - origin)))
    offset = round(offset_ms * SR / 1000) - origin
    for line in sorted(rendered):
        _, start, phrase, _ = rendered[line]
        start += offset
        left = max(0, -start)
        right = min(len(phrase), len(samples) - start)
        for index in range(left, right):
            samples[start + index] += phrase[index]
    return samples


def write(path, y, peak_db=-3.0, *, reference_peak: float | None = None):
    """Write a 16-bit WAV normalised to its own or a shared reference peak."""
    d = os.path.dirname(os.path.abspath(path))
    os.makedirs(d, exist_ok=True)
    with open(path, "wb") as output:
        write_wav(output, y, peak_db=peak_db, reference_peak=reference_peak)


def write_wav(output, samples, *, peak_db=-3.0, reference_peak: float | None = None):
    """Encode mono PCM at the render rate into a binary stream."""
    peak = (
        max(max(samples), -min(samples)) if reference_peak is None else reference_peak
    ) or 1.0
    gain = 10 ** (peak_db / 20) / peak
    pcm = array.array("h", (int(max(-1, min(1, v * gain)) * 32767) for v in samples))
    with wave.open(output, "wb") as stream:
        stream.setnchannels(1)
        stream.setsampwidth(2)
        stream.setframerate(SR)
        stream.writeframes(pcm.tobytes())


def audition(
    production: Path,
    rule: str,
    line: int,
    out: Path,
    build: Path,
    *,
    exaggeration: float = 2,
) -> None:
    """Render a line with one rule off, fitted and exaggerated."""
    if not math.isfinite(exaggeration) or exaggeration <= 1:
        raise ValueError("Audition scale must be a finite number greater than one")
    selected = Production.load(production)
    settings = selected.data("performance")
    if "rules" not in settings:
        raise ValueError("The selected production has no performance rules")
    if line not in range(len(settings["phrases"])):
        raise ValueError(f"Line {line} is outside the selected production")
    singer = selected.audio["singer"]
    table = build / singer / "shapes.json"
    cached = Path(SH.path(singer))
    if not table.exists() and cached.exists():
        table.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(cached, table)

    clips = {}
    for scale in (0, 1, exaggeration):
        PF.main(
            ["--production", str(production), "--out", str(build)],
            rule_scales={rule: scale},
        )
        perf = load(True, build=build)
        perf["_shapes"] = json.loads(table.read_text())
        result = render([line], {"persona": 1}, singer=singer, perf=perf)
        clips[scale] = result[line][2]

    peak = max(max(max(clip), -min(clip)) for clip in clips.values())
    for scale, clip in clips.items():
        path = out.with_name(f"{out.stem}-{scale:g}x.wav")
        write(path, clip, reference_peak=peak)
        print(f"wrote {path}")


def main() -> None:
    """Command line: concert-sing (--lines L,... | --all) --out file.wav [options]."""
    ap = argparse.ArgumentParser()
    ap.add_argument("--lines")
    ap.add_argument("--all", action="store_true")
    ap.add_argument("--out", required=True)
    ap.add_argument("--cfg", default="{}")
    ap.add_argument("--persona", action="store_true")
    ap.add_argument("--singer")
    ap.add_argument("--xpose", type=float)
    ap.add_argument("--workers", type=int, default=2)
    ap.add_argument("--audition-rule", choices=WEIGHTS)
    ap.add_argument(
        "--audition-scale", type=float, help="exaggerated rule multiplier (default: 2)"
    )
    ap.add_argument("--production", type=Path, help="production for a rule audition")
    a = ap.parse_args()
    if a.audition_rule:
        if a.all or a.lines is None or not a.lines.isdecimal():
            ap.error("--audition-rule requires one zero-based line number in --lines")
        with TemporaryDirectory(prefix="concert-audition-") as folder:
            try:
                audition(
                    a.production or DEFAULT,
                    a.audition_rule,
                    int(a.lines),
                    Path(a.out),
                    Path(folder),
                    exaggeration=2 if a.audition_scale is None else a.audition_scale,
                )
            except ValueError as error:
                ap.error(str(error))
        return
    if a.audition_scale is not None:
        ap.error("--audition-scale requires --audition-rule")
    if a.production:
        ap.error("--production requires --audition-rule")
    t = time.time()
    cfg = json.loads(a.cfg)
    if a.persona:
        cfg["persona"] = 1
    if a.singer and not a.persona:
        cfg = dict(SG.load(a.singer), **cfg)
    if a.xpose is not None:
        cfg["xpose"] = a.xpose
    perf = load(a.persona)
    singer = perf["_score"]["singer"] if a.persona else (a.singer or SG.DEFAULT)
    # fail before rendering when the singer's shapes have not been fitted
    SH.load(singer)
    if a.all:
        R = render(
            list(range(len(perf["_score"]["lines"]))), cfg, a.workers, singer, perf=perf
        )
        y = array.array("d", bytes(8 * math.ceil(perf["total"] * SR)))
        for li, n0, s, dt in R.values():
            for i, v in enumerate(s):
                k = n0 + i
                if 0 <= k < len(y):
                    y[k] += v
    else:
        ls = [int(x) for x in a.lines.split(",")]
        R = render(sorted(set(ls)), cfg, a.workers, singer, perf=perf)
        y = array.array("d")
        i = 0
        while i < len(ls):
            j = i
            while j + 1 < len(ls) and ls[j + 1] == ls[j] + 1:
                j += 1
            n0 = min(R[l][1] for l in ls[i : j + 1])
            n1 = max(R[l][1] + len(R[l][2]) for l in ls[i : j + 1])
            blk = array.array("d", bytes(8 * (n1 - n0)))
            for l in ls[i : j + 1]:
                o = R[l][1] - n0
                for k, v in enumerate(R[l][2]):
                    blk[o + k] += v
            y += blk
            if j + 1 < len(ls):
                y += array.array("d", bytes(8 * int(0.25 * SR)))
            i = j + 1
    write(a.out, y)
    print(f"wrote {a.out}  {len(y) / SR:.2f} s  in {time.time() - t:.1f} s")
