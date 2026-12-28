"""Excite the modes of a frame drum with a short tipper impact."""

import json
import math
import random
from importlib.resources import files

from concert.band.dsp import SR, TAU, eq

_SKIN = json.loads(
    files(__package__).joinpath("bodhran.json").read_text(encoding="utf-8")
)


def strike(velocity: float, damped: bool, resonance: float, seed: int) -> list[float]:
    """Render a tipper stroke with optional damping hand on the drumhead."""
    rng = random.Random(seed)
    scale = resonance * rng.uniform(0.96, 1.04) * (1.12 if damped else 1.0)
    losses = 0.38 if damped else 1.0
    attack = eq(
        [rng.uniform(-1, 1) for _ in range(int(0.027 * SR))],
        ("bp", *_SKIN["band_pass"]),
        ("lp", *_SKIN["low_pass"]),
    )
    sound = [0.0] * int(0.36 * losses * SR)
    for i in range(len(sound)):
        t = i / SR
        skin = sum(
            amplitude
            * math.sin(TAU * scale * ratio * t)
            * math.exp(-t / (decay * losses))
            for ratio, amplitude, decay in _SKIN["modes"]
        )
        tipper = 0.22 * attack[i] * math.exp(-t / 0.006) if i < len(attack) else 0.0
        taper = min(1.0, (len(sound) - 1 - i) / (0.02 * SR))
        sound[i] = (skin + tipper) * velocity * taper
    return sound
