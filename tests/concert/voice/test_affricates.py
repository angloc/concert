"""CH/JH/ZH articulation: closure then postalveolar friction for the affricates; voicing as expected."""

import pytest

from concert.voice import gest as GE


def build(cons, shapes):
    t = 0.30
    segs = []
    for ph, role, d in (("AH", "nuc", 0.25), (cons, "on", 0.14), ("IH", "nuc", 0.25)):
        segs.append(
            {
                "ph": ph,
                "t0": t,
                "t1": t + d,
                "line": 0,
                "syl": 0 if role == "nuc" and not segs else 1,
                "role": role,
                "d": d,
            }
        )
        t += d
    perf = {"cr": 200, "f0": [150.0] * 400}
    return GE.Score(segs, perf, shapes), segs[1]


@pytest.mark.parametrize(
    ("phone", "sustain", "channel"),
    [("CH", 0.80, 0.40), ("JH", 0.85, 0.43), ("ZH", 0.50, 0.43)],
)
def test_postalveolar_articulation(phone, sustain, channel, prior_shapes):
    score, segment = build(phone, prior_shapes("baritone"))
    start, end = segment["t0"], segment["t1"]

    def at(track, phase):
        return score.T[track].sample([start + phase * (end - start)])[0]

    if phone in ("CH", "JH"):
        assert at("cTT", 0.25) < 0
    assert at("cTT", sustain) == pytest.approx(channel, abs=0.03)
    if phone == "CH":
        assert at("GA", 0.60) > 0.15
    else:
        assert at("GA", sustain) < 0.07
