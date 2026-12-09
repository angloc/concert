"""Feasibility-driven reductions in the ordinary vocal plan."""

import pytest

from concert.diction import connected
from concert.performance import feasibility, perform, score
from concert.performance.feasibility import shortfalls
from concert.performance.production import Production
from concert.voice import gest


def test_compromise_inventory_has_costs_and_no_fixed_gates():
    catalogue = connected.load()
    rules = {rule["id"]: rule for rule in catalogue["rules"]}
    assert {
        "weak-forms",
        "fit",
        "borrow-vowel-time",
        "shorten-consonants",
        "vowel-undershoot",
        "vowel-modification",
        "clearer-phonation",
        "final-stop-release",
        "final-stop-hold",
    } <= rules.keys()
    for rule in rules.values():
        assert rule["cost"] > 0
        assert rule["source"] and rule["examples"]
        assert "gate" not in rule


def _clusters(durations):
    written = score.build()
    examples = []
    for index, duration in enumerate(durations):
        line = written["lines"][0] | {"i": index, "text": "sand on"}
        start = 1 + index * 3
        line["syl"] = [
            {
                "word": word,
                "ph": phones,
                "t": time,
                "d": length,
                "notes": [{"midi": 60, "t": time, "d": length}],
                "interpretation": {},
            }
            for word, phones, time, length in (
                ("sand", ["S", "AE", "N", "D"], start, duration),
                ("on", ["AA", "N"], start + duration, 1),
            )
        ]
        examples.append(line)

    written["lines"] = examples
    return written


def test_same_cluster_is_reduced_only_when_it_needs_time(prior_shapes):
    written = _clusters((0.17, 0.75))
    table = prior_shapes("female")
    reductions = []
    segments = perform.segments(written, shapes=table, reductions=reductions)
    assert segments == perform.segments(written, shapes=table)
    assert [segment["line"] for segment in segments if segment["ph"] == "D"] == [1]
    (dropped,) = [row for row in reductions if row["rule"] == "td-prevocalic"]
    assert dropped["line"] == dropped["syl"] == 0
    assert dropped["cost"] > 0
    before, after = (shortfalls(dropped[side][0]) for side in ("before", "after"))
    assert sum(after.values()) < sum(before.values())
    assert dropped["reason"] == [
        flag for flag in sorted(before) if after.get(flag, 0) < before[flag]
    ]


@pytest.mark.parametrize(
    ("accent_state", "singer_state", "word_state", "duration", "governing"),
    [
        ("forbidden", "mandated", "mandated", 0.17, None),
        ("permitted", "forbidden", "forbidden", 0.17, ("accent", "permitted")),
        (None, "forbidden", "mandated", 0.17, None),
        (None, "mandated", "forbidden", 0.75, ("singer", "mandated")),
        (None, None, "mandated", 0.75, ("performance word", "mandated")),
        (None, None, "forbidden", 0.17, None),
    ],
)
def test_permission_precedence(
    prior_shapes, accent_state, singer_state, word_state, duration, governing
):
    rule = "td-prevocalic"
    written = _clusters((duration,))
    written["singer_permissions"] = {rule: singer_state} if singer_state else {}
    written["lines"][0]["syl"][0]["word_settings"] = {"permissions": {rule: word_state}}
    accent = {"permissions": {rule: accent_state}} if accent_state else None
    trace = []
    diagnostics = {}
    segments = perform.segments(
        written,
        accent=accent,
        shapes=prior_shapes("female"),
        reductions=trace,
        diagnostics=diagnostics,
    )
    assert any(segment["ph"] == "D" for segment in segments) == (governing is None)
    decisions = [row["permission"] for row in trace if row["rule"] == rule]
    if governing is None:
        assert decisions == []
        (remedy,) = diagnostics[0][0]["remedies"]
        expected_source = (
            "accent"
            if accent_state
            else "singer"
            if singer_state
            else "performance word"
        )
        assert remedy.pop("what")
        assert remedy == {
            "rule": rule,
            "syl": 0,
            "cost": 4,
            "source": expected_source,
            "remaining_deficits": {},
            "requires_consent": True,
        }
    else:
        source, setting = governing
        assert decisions == [{"source": source, "setting": setting}]


def test_emphasis_blocks_weak_forms_and_stacking(prior_shapes):
    production = Production.load()
    written = perform.linger(score.build(production=production))
    line = written["lines"][3]
    line["syl"][6]["word_settings"] = {"emphasis": True}
    line["permissions"] = {
        "weak-forms": "mandated",
        "fit": "mandated",
        "shorten-consonants": "mandated",
    }
    written["lines"] = [line]
    trace = []
    perform.segments(
        written,
        lex=production.lexicon,
        accent=production.accent,
        shapes=prior_shapes("female"),
        reductions=trace,
    )
    choices = [row for row in trace if row["line"] == 3 and row["syl"] == 6]
    assert [row["rule"] for row in choices] == ["fit"]
    other_rules = {row["rule"] for row in trace if row["syl"] == 8}
    assert {"fit", "shorten-consonants"} <= other_rules
    assert choices[0]["permission"] == {
        "source": "performance phrase",
        "setting": "mandated",
    }


def test_word_permission_overrides_a_performance_wide_mandate(prior_shapes):
    written = _clusters((0.17, 0.17))
    written["permissions"] = {"td-prevocalic": "mandated"}
    written["lines"][0]["syl"][0]["word_settings"] = {
        "permissions": {"td-prevocalic": "forbidden"}
    }
    segments = perform.segments(written, shapes=prior_shapes("female"))
    assert [segment["line"] for segment in segments if segment["ph"] == "D"] == [0]


@pytest.mark.parametrize(
    ("declarations", "message"),
    [
        ({"typo": "forbidden"}, "Unknown vocal compromise"),
        ({"td-prevocalic": "forbid"}, "Invalid permission"),
    ],
)
def test_bad_permissions_fail_before_planning(prior_shapes, declarations, message):
    written = _clusters((0.17,))
    written["permissions"] = declarations
    with pytest.raises(ValueError, match=message):
        perform.segments(written, shapes=prior_shapes("female"))


def test_vowel_measurement_reuses_unchanged_gestures(prior_shapes, monkeypatch):
    written = _clusters((0.75,))
    segments = perform.segments(written)
    controls = {"cr": perform.CR, "segs": segments, **perform.tracks(written, segments)}
    shapes = prior_shapes("female")
    original = gest.Track.sample
    sampled = []

    def observe(track, times):
        sampled.append(len(times))
        return original(track, times)

    monkeypatch.setattr(gest.Track, "sample", observe)
    cache = {}
    first = feasibility.measure(controls, written, shapes, vowel_cache=cache)
    assert sampled
    sampled.clear()
    assert feasibility.measure(controls, written, shapes, vowel_cache=cache) == first
    assert sampled == []

    changed = list(segments)
    changed[0] = changed[0] | {"t0": changed[0]["t0"] - 0.03}
    revised = controls | {"segs": changed}
    assert feasibility.measure(
        revised, written, shapes, vowel_cache=cache
    ) == feasibility.measure(revised, written, shapes)
