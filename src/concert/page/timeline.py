"""Project the shared audio timing and controls into the film's data script."""

import json
from pathlib import Path

from concert import ROOT


def project(sc: dict, segs: list[dict], tr: dict, production: dict) -> dict:
    """Project resolved timing and performance tracks into the film's format."""
    fps = 24
    cr = tr["cr"]
    n = int(production["duration"] * fps) + 1
    OPEN = {
        "AA": 0.95,
        "AE": 0.9,
        "AH": 0.6,
        "AO": 0.75,
        "AW": 0.85,
        "AY": 0.9,
        "EH": 0.65,
        "ER": 0.4,
        "EY": 0.55,
        "IH": 0.35,
        "IY": 0.25,
        "OW": 0.6,
        "OH": 0.6,
        "OY": 0.65,
        "UH": 0.35,
        "UW": 0.22,
    }
    RND = {
        "AO": 0.6,
        "OW": 0.8,
        "OH": 0.8,
        "OY": 0.5,
        "UW": 1,
        "UH": 0.7,
        "W": 1,
        "R": 0.4,
        "SH": 0.6,
        "ZH": 0.6,
        "CH": 0.6,
        "JH": 0.6,
        "AW": 0.4,
    }
    mo = [0.0] * n
    mr = [0.0] * n
    for g in segs:
        o = OPEN.get(
            g["ph"], {"M": 0, "B": 0, "P": 0, "F": 0.08, "V": 0.08}.get(g["ph"], 0.18)
        )
        r = RND.get(g["ph"], 0)
        for i in range(max(0, int(g["t0"] * fps)), min(n, int(g["t1"] * fps) + 1)):
            mo[i] = o
            mr[i] = r

    def smooth(a):
        return [
            (a[max(0, i - 1)] + 2 * a[i] + a[min(n - 1, i + 1)]) / 4 for i in range(n)
        ]

    mo = smooth(mo)
    mr = smooth(mr)
    lev = []
    f = []
    for i in range(n):
        j = min(len(tr["db"]) - 1, int(i / fps * cr))
        lev.append(round(max(0, min(1, (tr["db"][j] + 24) / 24)), 3))
        f.append(round(tr["f0"][j], 1))
    return {
        "total": production["duration"],
        "fps": fps,
        "lines": [
            {
                "i": L["i"],
                "verse": L["verse"],
                "t0": L["t0"],
                "t1": L["t1"],
                "text": L["text"],
                "mood": L["mood"],
            }
            for L in sc["lines"]
        ],
        "words": [
            {
                "line": w["line"],
                "w": w["w"],
                "t0": round(w["t0"], 3),
                "t1": round(w["t1"], 3),
            }
            for w in production["words"]
        ],
        "bars": sc["bars"],
        "mouth": [round(x, 2) for x in mo],
        "round": [round(x, 2) for x in mr],
        "level": lev,
        "f0": f,
    }


def main() -> None:
    """Write the existing film's JSON timeline and JavaScript data script."""
    build = Path(ROOT, "build")
    score = json.loads((build / "score.json").read_text())
    perf = json.loads((build / "perf.json").read_text())
    resolved = json.loads((build / "production-timeline.json").read_text())
    data = json.dumps(project(score, perf["segs"], perf, resolved))
    (build / "timeline.json").write_text(data)
    (build / "timeline.js").write_text(
        "window.BIDE=window.BIDE||{};BIDE.timeline=" + data + ";"
    )
