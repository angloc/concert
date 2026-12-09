"""Sustain coda frication and suspend phonation for an internal breath."""

import math

from concert.voice import engine


def render(phones, shapes, breaths=(), *, pitch=196, settings=None, voice=None):
    """Render one phrase with controlled pitch and timing."""
    perf = {
        "cr": 200,
        "f0": [pitch] * 300,
        "db": [-12.0] * 300,
        "tension": [0.5] * 300,
        "breath": [0.12] * 300,
        "segs": [
            {"line": 0, "syl": syl, "role": role, "ph": phone, "t0": start, "t1": stop}
            for syl, role, phone, start, stop in phones
        ],
        "_voice": {0: voice or {}},
        "breaths": [
            {"line": 0, "t0": start, "t1": stop, "depth": depth}
            for start, stop, depth in breaths
        ],
    }
    trace = {}
    start, samples = engine.render_line(perf, 0, settings, debug=trace, shapes=shapes)
    return trace, start, samples


def test_voiced_labiodental_friction_survives_before_nasal(prior_shapes):
    trace, _, _ = render(
        [
            (0, "nuc", "AH", 0.2, 0.42),
            (0, "off", "V", 0.42, 0.54),
            (1, "on", "M", 0.54, 0.61),
            (1, "nuc", "IY", 0.61, 0.85),
        ],
        prior_shapes("baritone"),
    )
    middle = 0.48
    assert (
        max(
            fr
            for t, fr in zip(trace["times"], trace["info"]["fr"])
            if middle <= t <= middle + 0.015
        )
        > 0.1
    )


def test_internal_breath_breaks_the_sustained_vowel(prior_shapes):
    _, start, samples = render(
        [(0, "nuc", "AH", 0.2, 1.2)],
        prior_shapes("baritone"),
        breaths=[(0.1, 0.19, 0.4), (0.65, 0.85, 0.4)],
    )

    def rms(t):
        index = round(t * engine.SR) - start
        window = samples[index : index + round(0.04 * engine.SR)]
        return math.sqrt(sum(sample**2 for sample in window) / len(window))

    # Inhalation may be audible. The sustained vowel should still drop away.
    assert rms(0.73) < 0.10 * rms(0.33)


def test_breath_initial_frication_builds_before_sustaining_f(prior_shapes):
    trace, _, _ = render(
        [(0, "on", "F", 0.2, 0.34), (0, "nuc", "AH", 0.34, 0.65)],
        prior_shapes("baritone"),
        breaths=[(0.1, 0.19, 0.4)],
    )

    def mean_friction(begin, end):
        frames = [
            fr
            for t, fr in zip(trace["times"], trace["info"]["fr"])
            if 0.2 + begin <= t < 0.2 + end
        ]
        return sum(frames) / len(frames)

    early = mean_friction(-0.008, 0.008)
    sustained = mean_friction(0.034, 0.050)
    assert 0 < early < 0.25 * sustained
    assert sustained > 0.1


def test_high_front_vowel_opens_the_jaw_when_tuning_is_enabled(prior_shapes):
    from concert.voice import persona

    score = {
        "singer": "female",
        "transpose": 0,
        "lines": [{"i": 0, "persona": {"controls": {"age": 0.5}}}],
    }
    settings = persona.line_cfg(score, 0) | {"register_rd": (60, 80, 0.12)}
    phones = [
        (0, "on", "D_DENTAL", 0.2, 0.3),
        (0, "nuc", "IY", 0.3, 0.74),
        (0, "off", "Z", 0.74, 0.86),
        (1, "on", "K", 0.86, 0.98),
        (1, "nuc", "OH", 0.98, 1.3),
    ]
    shapes = prior_shapes(score["singer"])
    voice = {"instability": (0.3, 0.2, 20, 1, 0.1)}
    tuned, _, samples = render(
        phones, shapes, pitch=570, settings=settings, voice=voice
    )
    untuned, _, dry = render(
        phones, shapes, pitch=570, settings=settings | {"ftune": 0}, voice=voice
    )
    frames = [i for i, t in enumerate(tuned["times"]) if 0.45 < t < 0.6]
    assert max(tuned["S"]["J"][i] - untuned["S"]["J"][i] for i in frames) > 0.05
    assert samples != dry
