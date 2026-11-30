"""Choose vocal compromises by measured improvement and cost."""

from collections import Counter
from collections.abc import Callable
from copy import deepcopy

from concert.diction import connected
from concert.performance.feasibility import shortfalls
from concert.performance.permissions import Permissions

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


def _deltas(
    before: list[dict[str, float]], after: list[dict[str, float]]
) -> list[float]:
    return [
        sum(new.values()) - sum(old.values())
        for old, new in zip(before, after, strict=True)
    ]


def choose(
    syllables: list[dict],
    inventory: dict,
    accent: dict | None,
    assess: Callable[[list[dict]], list[dict]],
    only: list[str] | None = None,
    permissions: Permissions | None = None,
    diagnostics: dict[int, dict] | None = None,
) -> tuple[list[dict], list[dict]]:
    """Return the lowest-cost improvements and a trace of the choices.

    If requested, collect attempts and measured remedies by syllable index.
    """
    implemented = connected.RULES.keys() | _GESTURES | _TIMING
    permissions = permissions or Permissions()
    permissions.validate(implemented)
    rules = [
        rule
        for rule in inventory["rules"]
        if rule["id"] in implemented and (only is None or rule["id"] in only)
    ]
    rows = assess(syllables)
    stacking = Counter()
    used = set()
    used_emphasis = set()
    mandated_phones = set()
    trace = []

    def record(index, rule, outcome, affected):
        if diagnostics is not None:
            for syllable in sorted(affected | {index}):
                attempts = diagnostics.setdefault(
                    syllable, {"attempts": [], "remedies": []}
                )["attempts"]
                attempt = {"syl": index, "rule": rule, "outcome": outcome}
                if attempt not in attempts:
                    attempts.append(attempt)

    while True:
        missing = [shortfalls(row) for row in rows]
        pressured = any(missing)
        candidates = []
        forbidden = []
        for index in range(len(syllables)):
            for order, rule in enumerate(rules):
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
                scope = words | {syllables[index]["w"]}
                # A weak form replaces the phones and could undo a mandatory rewrite.
                if name == "weak-forms" and scope & mandated_phones:
                    continue
                emphasis = permissions.emphasised(scope)
                if emphasis and (name == "weak-forms" or emphasis & used_emphasis):
                    continue
                source, setting = permissions.resolve(name, scope)
                if setting != "mandated" and not pressured:
                    continue
                mandated = setting == "mandated"
                premium = (
                    0
                    if mandated
                    else inventory["stacking_cost"] * sum(stacking[w] for w in words)
                )
                cost = 0 if mandated else rule["cost"] + premium
                if setting == "forbidden":
                    if diagnostics is not None:
                        forbidden.append((cost, index, name, source, what, proposed))
                    continue
                candidates.append(
                    (
                        (not mandated, order if mandated else cost, index, name),
                        cost,
                        proposed,
                        words,
                        premium,
                        what,
                        emphasis,
                        source,
                        setting,
                    )
                )

        for (
            priority,
            cost,
            proposed,
            words,
            premium,
            what,
            emphasis,
            source,
            setting,
        ) in sorted(candidates, key=lambda candidate: candidate[0]):
            _, _, index, name = priority
            after = assess(proposed)
            remaining = [shortfalls(row) for row in after]
            deltas = _deltas(missing, remaining)
            affected = {
                i
                for i, (old, new) in enumerate(zip(missing, remaining, strict=True))
                if old != new
            }
            worsens = any(delta > 1e-9 for delta in deltas)
            improves = any(delta < -1e-9 for delta in deltas)
            if setting != "mandated" and (worsens or not improves):
                record(
                    index,
                    name,
                    "increases a syllable’s shortfall" if worsens else "no improvement",
                    affected,
                )
                continue
            record(
                index,
                name,
                "mandated" if setting == "mandated" else "applied",
                affected,
            )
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
                    "permission": {"source": source, "setting": setting},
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
            if setting != "mandated":
                stacking.update(words)
            elif name in connected.RULES and name != "weak-forms":
                mandated_phones.update(words)
            used_emphasis.update(emphasis)
            used.add((index, name))
            break
        else:
            for cost, index, name, source, what, proposed in sorted(
                forbidden, key=lambda candidate: candidate[:3]
            ):
                remaining = [shortfalls(row) for row in assess(proposed)]
                deltas = _deltas(missing, remaining)
                if any(delta > 1e-9 for delta in deltas):
                    continue
                for syl, delta in enumerate(deltas):
                    if delta < -1e-9:
                        diagnostic = diagnostics.setdefault(
                            syl, {"attempts": [], "remedies": []}
                        )
                        diagnostic["remedies"].append(
                            {
                                "rule": name,
                                "syl": index,
                                "cost": cost,
                                "source": source,
                                "what": what,
                                "remaining_deficits": remaining[syl],
                                "requires_consent": True,
                            }
                        )
            break
    return syllables, trace
