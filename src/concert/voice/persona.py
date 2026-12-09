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


def _voice_controls(base: dict, controls: dict) -> dict:
    """Translate perceptual persona controls relative to the cast voice."""
    age = controls.get("age", 0)
    breathiness = controls.get("breathiness", 0)
    tension = controls.get("tension", 0)
    lightness = controls.get("lightness", 0)
    steadiness = controls.get("steadiness", 0)
    cfg = {}
    if age:
        cfg.update(
            nv=base["nv"] + 0.25 * age,
            flut=base["flut"] + 26.0 * age,
            rd=base["rd"] + 0.35 * age,
            jit=base["jit"] + 1.5 * age,
            shim=base["shim"] + 1.6 * age,
            K=round(base["K"] + 0.02 * age, 12),
            aflut=1.3 * age,
            xam=0.6 * age,
            xvib=0.11 * age,
        )
    if breathiness:
        cfg["nv"] = round(cfg.get("nv", base["nv"]) + 0.55 * breathiness, 12)
        cfg["nu"] = round(base["nu"] + 0.15 * breathiness, 12)
    if tension:
        cfg["rd"] = round(cfg.get("rd", base["rd"]) - 0.7 * tension, 12)
    if lightness:
        cfg["K"] = round(cfg.get("K", base["K"]) - 0.07 * lightness, 12)
    if steadiness:
        cfg["flut"] = cfg.get("flut", base["flut"]) - 4 * steadiness
        cfg["jit"] = round(cfg.get("jit", base["jit"]) - 0.4 * steadiness, 12)
        cfg["shim"] = round(cfg.get("shim", base["shim"]) - 0.5 * steadiness, 12)
        cfg["aflut"] = cfg.get("aflut", 0) + 0.4 * steadiness
    return cfg


def _track_offsets(persona: dict) -> tuple[float, float, float] | None:
    if "tracks" in persona:
        return tuple(persona["tracks"])
    controls = persona.get("controls")
    if controls is None:
        return None
    age = controls.get("age", 0)
    lightness = controls.get("lightness", 0)
    breathiness = controls.get("breathiness", 0)
    tension = controls.get("tension", 0)
    return (
        -0.4 * age - 2.0 * lightness,
        0.1 * age + 0.3 * breathiness,
        -0.05 * age + 0.18 * tension,
    )


def line_cfg(
    score: dict, li: int, user: dict | None = None, *, voice: dict | None = None
) -> dict:
    """Combine the cast singer's profile, persona and any caller settings."""
    base = SG.load(score["singer"]) if voice is None else voice
    c = dict(base, xpose=transpose(score))
    persona = _persona(score, score["lines"][li])
    c.update(_voice_controls(c, persona.get("controls", {})))
    c.update(persona.get("voice", {}))
    c.update(user or {})
    return c


def shape_perf(perf: dict, score: dict) -> None:
    """Apply the persona's level, breath and tension offsets to the control tracks."""
    cr = perf["cr"]
    for line in score["lines"]:
        offsets = _track_offsets(_persona(score, line))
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
