"""Sustain coda frication and suspend phonation for an internal breath."""

import math

from concert.voice import engine, persona, shapes, sing


def render(line):
    perf = sing.load(True)
    trace = {}
    start, samples = engine.render_line(
        perf,
        line,
        persona.line_cfg(perf["_score"], line),
        trace,
        shapes=shapes.load("female"),
    )
    return perf, trace, start, samples


def test_voiced_labiodental_friction_survives_before_nasal():
    perf, trace, _, _ = render(12)
    coda = next(g for g in perf["segs"] if g["line"] == 12 and g["ph"] == "V")
    middle = (coda["t0"] + coda["t1"]) / 2
    assert (
        max(
            fr
            for t, fr in zip(trace["times"], trace["info"]["fr"])
            if middle <= t <= middle + 0.015
        )
        > 0.1
    )


def test_internal_breath_breaks_the_sustained_vowel():
    perf, _, start, samples = render(15)
    breath = [b for b in perf["breaths"] if b["line"] == 15][1]
    middle = (breath["t0"] + breath["t1"]) / 2

    def rms(t):
        index = round(t * engine.SR) - start
        window = samples[index : index + round(0.04 * engine.SR)]
        return math.sqrt(sum(sample**2 for sample in window) / len(window))

    # Inhalation may be audible. The sustained vowel should still drop away.
    assert rms(middle - 0.02) < 0.10 * rms(breath["t0"] - 0.32)


def test_breath_initial_frication_builds_before_sustaining_f():
    perf, trace, _, _ = render(1)
    onset = next(g for g in perf["segs"] if g["line"] == 1 and g["ph"] == "F")

    def mean_friction(begin, end):
        frames = [
            fr
            for t, fr in zip(trace["times"], trace["info"]["fr"])
            if onset["t0"] + begin <= t < onset["t0"] + end
        ]
        return sum(frames) / len(frames)

    early = mean_friction(-0.008, 0.008)
    sustained = mean_friction(0.034, 0.050)
    assert 0 < early < 0.25 * sustained
    assert sustained > 0.1
