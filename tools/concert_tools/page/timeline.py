"""Project the shared audio timing and controls into the film's data script."""

import argparse
import json
from itertools import groupby
from pathlib import Path

from concert_tools import ROOT


def project(report: dict) -> dict:
    """Project the recorded lead onto the film clock without replanning it."""
    audio = report["audio"]
    duration = audio["frames"] / audio["sample_rate"]
    voice = report["structure"]["voices"][report["lead"]]
    offset = (voice.get("offset_ms") or 0) / 1000
    tr = report["film"]
    lines, words, bars, segs = [], [], [], []
    first_bars = {}
    groups = groupby(voice["events"], key=lambda e: e["line"])
    for (index, group), score, phones in zip(
        groups, voice["catalogue"]["lines"], tr["phrases"], strict=True
    ):
        events = list(group)
        phrase = voice["phrases"][index]
        verse = score["verse"]
        lines.append(
            {
                "i": index,
                "verse": verse,
                "text": score["text"],
                "mood": phrase["mood"],
                "t0": events[0]["start"],
                "t1": events[-1]["end"],
            }
        )
        start_bar = int(score["anchor"].split(":")[0])
        base = first_bars.setdefault(verse, start_bar)
        for event in events:
            bar, beat = event["anchor"].split(":")
            if beat == "0":
                bars.append(
                    {
                        "line": index,
                        "bar": int(bar) - base,
                        "t": event["start"],
                        "verse": verse,
                    }
                )
        syllables = [list(g) for _, g in groupby(phones, key=lambda p: p["syl"])]
        spans = zip(events, syllables, strict=True)
        grouped = groupby(
            spans, key=lambda pair: (pair[0]["word"], pair[0]["occurrence"])
        )
        for text, (_, parts) in zip(score["text"].split(), grouped, strict=True):
            sounds = [p for _, sounds in parts for p in sounds]
            words.append(
                {
                    "line": index,
                    "w": text,
                    "t0": round(sounds[0]["t0"] + offset, 3),
                    "t1": round(sounds[-1]["t1"] + offset, 3),
                }
            )
        segs.extend(phones)
    fps = 24
    cr = tr["cr"]
    n = int(duration * fps) + 1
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
        for i in range(
            max(0, int((g["t0"] + offset) * fps)),
            min(n, int((g["t1"] + offset) * fps) + 1),
        ):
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
        j = max(0, min(len(tr["db"]) - 1, int((i / fps - offset) * cr)))
        lev.append(round(max(0, min(1, (tr["db"][j] + 24) / 24)), 3))
        f.append(round(tr["f0"][j], 1))
    return {
        "total": duration,
        "fps": fps,
        "lines": lines,
        "words": words,
        "bars": bars,
        "mouth": [round(x, 2) for x in mo],
        "round": [round(x, 2) for x in mr],
        "level": lev,
        "f0": f,
    }


def main() -> None:
    """Write the existing film's JSON timeline and JavaScript data script."""
    build = Path(ROOT, "build")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    data = json.dumps(project(json.loads(parser.parse_args().manifest.read_text())))
    (build / "timeline.json").write_text(data)
    (build / "timeline.js").write_text(
        "window.BIDE=window.BIDE||{};BIDE.timeline=" + data + ";"
    )
