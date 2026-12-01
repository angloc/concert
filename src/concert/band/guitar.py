"""Steel-string guitar bridge excitation and body radiation."""

from collections.abc import Sequence

from concert.band import harp
from concert.band.dsp import eq, make_bank

# Air, top and back modes followed by higher soundboard modes.
MODES = (
    (102, 9, 0.80, 0),
    (183, 13, 0.88, 0),
    (228, 17, 0.75, 0),
    (370, 13, 0.48, 0),
    (514, 17, 0.70, 0),
    (724, 19, 0.32, 0),
    (950, 22, 0.34, 0),
    (1370, 26, 0.28, 0),
    (2140, 26, 0.19, 0),
    (3040, 31, 0.14, 0),
)


def pluck(
    midi: float, velocity: float, duration: float, seed: int
) -> tuple[int, list[float]]:
    """Excite a guitar string with a pick nearer the bridge and a faster decay."""
    return harp.pluck(midi, velocity, duration, seed, "nail", 0.23, decay=0.64)


def radiate(force: Sequence[float]) -> list[float]:
    """Sum the body's resonance and the direct string sound."""
    body, _ = make_bank(MODES)(force)
    direct = eq(force, ("hp", 85, 0.7), ("lp", 5900, 0.7))
    return [a + 0.25 * b for a, b in zip(body, direct)]
