"""Load vocal capabilities and apply persona controls to the cast voice."""

import pytest

from concert.diction import singer
from concert.voice import persona


def test_line_settings_layer_controls_and_caller_overrides():
    score = {
        "singer": "baritone",
        "transpose": 2,
        "lines": [
            {"i": 0},
            {
                "i": 1,
                "persona": {
                    "controls": {
                        "age": 0.5,
                        "breathiness": 0.5,
                        "tension": -0.5,
                        "lightness": 0.5,
                        "steadiness": 0.5,
                    },
                    "voice": {"xam": 0.12},
                },
            },
        ],
    }
    neutral = persona.line_cfg(score, 0)
    shaped = persona.line_cfg(score, 1, {"xpose": 4})
    assert neutral == singer.load("baritone") | {"xpose": 2}
    assert shaped["nv"] > neutral["nv"]
    assert shaped["rd"] > neutral["rd"]
    assert shaped["K"] < neutral["K"]
    assert shaped["xam"] == 0.12
    assert shaped["xpose"] == 4


def test_persona_offsets_only_apply_to_the_selected_phrase():
    score = {
        "lines": [
            {"i": 0, "t0": 1.1, "t1": 1.5, "persona": {"controls": {"age": 0.5}}},
            {"i": 1, "t0": 3, "t1": 4},
        ],
    }
    perf = {
        "cr": 10,
        "f0": [200] * 50,
        "db": [-12.0] * 50,
        "breath": [0.1] * 50,
        "tension": [0.3] * 50,
    }
    persona.shape_perf(perf, score)
    assert [perf[key][11] for key in ("db", "breath", "tension")] == pytest.approx(
        [-12.2, 0.15, 0.275]
    )
    assert [perf[key][30] for key in ("db", "breath", "tension")] == [-12.0, 0.1, 0.3]


def test_profile_exposes_capabilities_and_actual_vowel_targets():
    profile = singer.describe("female")
    assert profile.pitch_range.low < profile.comfortable_range.low
    assert profile.comfortable_range.high < profile.pitch_range.high
    assert profile.register_transitions
    assert profile.vibrato_rate_hz[0] < profile.vibrato_rate_hz[1]
    assert profile.agility_semitones_per_second > 0
    assert profile.formants_hz["IY"][0] > 0
