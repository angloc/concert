"""Feasibility-driven reductions in the ordinary vocal plan."""

from concert.diction import connected
from concert.performance import perform, score
from concert.performance.feasibility import shortfalls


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


def test_same_cluster_is_reduced_only_when_it_needs_time(prior_shapes):
    table = prior_shapes("female")
    written = score.build()
    examples = []
    for index, duration in enumerate((0.17, 0.75)):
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
