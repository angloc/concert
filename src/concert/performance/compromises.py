"""Choose vocal compromises by measured improvement and cost."""

from collections import Counter
from collections.abc import Callable
from copy import deepcopy

from concert.diction import connected
from concert.performance.feasibility import shortfalls

_GESTURES = {"fit", "vowel-undershoot", "final-stop-release"}
_TIMING = {"borrow-vowel-time", "shorten-consonants", "final-stop-hold"}


def _transform(syllables, index, rule, accent):
    name = rule["id"]
    if name in connected.RULES:
        return connected.transform(syllables, index, rule, accent)
    syllable = syllables[index]
    if name.startswith("final-stop-") and (
        index != len(syllables) - 1 or syllable["off"][-1:] not in (["B"], ["D"], ["G"])
    ):
        return None
    if name in _TIMING and not syllable["off"]:
        return None
    if name == "fit" and not (syllable["on"] or syllable["off"]):
        return None
    syllable.setdefault("compromises", {})[name] = rule["params"]
    return rule["does"]


def choose(
    syllables: list[dict],
    inventory: dict,
    accent: dict | None,
    assess: Callable[[list[dict]], list[dict]],
    only: list[str] | None = None,
) -> tuple[list[dict], list[dict]]:
    """Return the measured, lowest-cost improvements and a trace of the choices."""
    implemented = connected.RULES.keys() | _GESTURES | _TIMING
    rules = [
        rule
        for rule in inventory["rules"]
        if rule["id"] in implemented and (only is None or rule["id"] in only)
    ]
    rows = assess(syllables)
    stacking = Counter()
    used = set()
    trace = []
    while any(row["flags"] for row in rows):
        missing = [shortfalls(row) for row in rows]
        candidates = []
        for index in range(len(syllables)):
            for rule in rules:
                name = rule["id"]
                if (index, name) in used:
                    continue
                proposed = deepcopy(syllables)
                what = _transform(proposed, index, rule, accent)
                if what is None:
                    continue
                words = {
                    old["w"]
                    for old, new in zip(syllables, proposed, strict=True)
                    if old != new
                }
                premium = inventory["stacking_cost"] * sum(stacking[w] for w in words)
                candidates.append(
                    (
                        rule["cost"] + premium,
                        index,
                        name,
                        proposed,
                        words,
                        premium,
                        what,
                    )
                )

        for cost, index, name, proposed, words, premium, what in sorted(
            candidates, key=lambda candidate: candidate[:3]
        ):
            after = assess(proposed)
            remaining = [shortfalls(row) for row in after]
            deltas = [
                sum(new.values()) - sum(old.values())
                for old, new in zip(missing, remaining, strict=True)
            ]
            if any(delta > 1e-9 for delta in deltas) or not any(
                delta < -1e-9 for delta in deltas
            ):
                continue
            changed = [
                (old, new) for old, new in zip(rows, after, strict=True) if old != new
            ]
            trace.append(
                {
                    "rule": name,
                    "line": rows[index]["line"],
                    "syl": index,
                    "what": what,
                    "cost": cost,
                    "stacking_cost": premium,
                    "reason": sorted(
                        {
                            flag
                            for old, new, delta in zip(
                                missing, remaining, deltas, strict=True
                            )
                            if delta < -1e-9
                            for flag, deficit in old.items()
                            if new.get(flag, 0) < deficit
                        }
                    ),
                    "before": [old for old, _ in changed],
                    "after": [new for _, new in changed],
                }
            )
            syllables, rows = proposed, after
            stacking.update(words)
            used.add((index, name))
            break
        else:
            break
    return syllables, trace
