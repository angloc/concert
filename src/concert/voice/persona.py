"""Apply the production's declared persona overlays to a cast singer."""

import os

from concert.diction import singer as SG


def transpose(score: dict) -> int:
    """Return the production's transposition in semitones, with the test override."""
    return int(os.environ.get("BIDE_SHIFT", score["transpose"]))


def _persona(score: dict, line: dict) -> dict:
    preset = os.environ.get("BIDE_PHASE")
    declared = line.get("persona", {})
    if preset is None or declared.get("name") == preset:
        return declared
    # A forced persona uses the nearest phrase declaring that persona.
    matches = [
        other
        for other in score["lines"]
        if other.get("persona", {}).get("name", "mid") == preset
    ]
    if not matches:
        return declared
    nearest = min(matches, key=lambda other: abs(line["i"] - other["i"]))
    return nearest.get("persona", {})


def line_cfg(score: dict, li: int, user: dict | None = None) -> dict:
    """Combine the cast singer's profile, persona and any caller settings."""
    c = dict(SG.load(score["singer"]), xpose=transpose(score))
    c.update(_persona(score, score["lines"][li]).get("voice", {}))
    c.update(user or {})
    return c


def shape_perf(perf: dict, score: dict) -> None:
    """Apply the persona's level, breath and tension offsets to the control tracks."""
    cr = perf["cr"]
    for line in score["lines"]:
        offsets = _persona(score, line).get("tracks")
        if offsets is None:
            continue
        db, br, tn = offsets
        i0 = max(0, int((line["t0"] - 0.6) * cr))
        i1 = min(len(perf["db"]) - 1, int((line["t1"] + 0.6) * cr))
        for i in range(i0, i1 + 1):
            if perf["db"][i] > -50:
                perf["db"][i] += db
            if perf["f0"][i] > 60:
                perf["breath"][i] = min(0.95, perf["breath"][i] + br)
            perf["tension"][i] = max(0.05, perf["tension"][i] + tn)
