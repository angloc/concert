"""Package the saved inputs to selected-line phoneme planning."""

import random
import struct
from io import BytesIO

import numpy as np
from i31_curve_packet import write_name
from i31_voice import PCM

from concert.diction import connected, lexicon
from concert.diction.opts import LEGATO
from concert.performance import perform
from concert.performance.permissions import Permissions
from concert.voice import engine, tuning

RULES = (
    "weak-forms",
    "td-deletion",
    "td-prevocalic",
    "degemination",
    "place-assimilation",
    "yod-coalescence",
    "syllabic-sonorant",
    "linking-glide",
    "fit",
    "borrow-vowel-time",
    "shorten-consonants",
    "vowel-undershoot",
    "final-stop-release",
    "final-stop-hold",
)


def group(stream, phones) -> None:
    """Write a list of phone names or the flattened rows of a rule map."""
    stream.write(struct.pack("<I", len(phones)))
    for phone in phones:
        write_name(stream, phone)


def options(rule, accent):
    """Encode the catalogue data used by the Rust rule predicates."""
    name, p = rule["id"], rule["params"]
    if name == "weak-forms":
        rows = []
        for word, form in p["forms"].items():
            phones = lexicon.phones(form.split(), accent)
            i = next(i for i, phone in enumerate(phones) if phone in connected.VOWELS)
            rows.extend(
                (word, " ".join(phones[:i]), phones[i], " ".join(phones[i + 1 :]))
            )
        return (0.0, 0.0), (rows,)
    if name == "td-deletion":
        return (0.0, 0.0), (p["voiced"], p["not_before"])
    if name == "td-prevocalic":
        return (0.0, 0.0), (p["after"],)
    if name == "degemination":
        return (p["lengthen"], 0.0), ()
    if name == "place-assimilation":
        return (0.0, 0.0), (
            tuple(
                value
                for old, following in p["map"].items()
                for after, replacement in following.items()
                for value in (old, after, replacement)
            ),
        )
    if name == "yod-coalescence":
        return (0.0, 0.0), (
            tuple(value for pair in p["map"].items() for value in pair),
        )
    if name == "syllabic-sonorant":
        return (0.0, 0.0), (p["vowels"], p["after"], p["before"])
    if name == "linking-glide":
        return (p["shorten"], 0.0), (p["Y"], p["W"])
    return (
        p.get("overlap", p.get("floor", p.get("factor", 0.0))),
        p.get("vowel_share", 0.0),
    ), ()


class PlannerInputs:
    """Resolve saved pronunciation inputs and consonant draws once per song."""

    def __init__(self, production, score, pitch):
        self.production = production
        self.score = score
        self.pitch = pitch
        catalogue = connected.load()
        only = LEGATO.get("reduce")
        self.rules = [
            rule
            for rule in catalogue["rules"]
            if only is not False
            and rule["id"] in RULES
            and (not isinstance(only, list) or rule["id"] in only)
        ]
        self.stacking = catalogue["stacking_cost"]
        rng = random.Random(11)
        self.syllables = {}
        for line in score["lines"]:
            syllables = connected.from_score(
                line["syl"], production.lexicon, production.accent, line.get("text")
            )
            draws_on = [
                [rng.uniform(0.94, 1.08) for _ in syl["on"]] for syl in syllables
            ]
            draws_off = [
                [rng.uniform(0.94, 1.08) for _ in syl["off"]] for syl in syllables
            ]
            extra = random.Random(line["i"])
            for on, off in zip(draws_on, draws_off, strict=True):
                on.extend(extra.uniform(0.94, 1.08) for _ in range(3))
                off.extend(extra.uniform(0.94, 1.08) for _ in range(3))
            self.syllables[line["i"]] = syllables, draws_on, draws_off

    def phrase(self, index, controls, shapes, settings) -> bytes:
        """Encode one phrase's rule inputs, nominal durations and reference pitch."""
        line = self.score["lines"][index]
        syllables, on, off = self.syllables[index]
        word_settings = {
            spoken["w"]: written["word_settings"]
            for spoken, written in zip(syllables, line["syl"], strict=True)
            if "word_settings" in written
        }
        permissions = Permissions(
            accent=(self.production.accent or {}).get("permissions", {}),
            singer=self.score.get("singer_permissions", {}),
            performance=self.score.get("permissions", {}),
            phrase=line.get("permissions", {}),
            words=word_settings,
        )
        inventory = perform.ON
        rate = controls["cr"]
        # Keep the same pitch context window as the saved synthesis packet.
        segs, breaths = controls["segs"], controls["breaths"]
        start = (breaths[0]["t0"] if breaths else segs[0]["t0"]) - 0.10
        stop = segs[-1]["t1"] + 0.42
        first = max(0, int(start * rate))
        pitch = self.pitch[first : int((stop + 0.035) * rate) + 2]
        flags = (
            bool(LEGATO.get("cons"))
            | (bool(LEGATO.get("keepcons")) << 1)
            | (bool(LEGATO.get("comma")) << 2)
        )
        stream = BytesIO()
        stream.write(
            struct.pack(
                "<IIIIIdd",
                len(syllables),
                len(self.rules),
                len(inventory),
                first,
                len(pitch),
                self.stacking,
                LEGATO.get("finallen") or 0.0,
            )
        )
        stream.write(struct.pack("<I", flags))
        stream.write(np.asarray(pitch, dtype=PCM).tobytes())

        def f64s(values):
            stream.write(np.asarray(values, dtype=PCM).tobytes())

        for phone, length in inventory.items():
            write_name(stream, phone)
            f64s([length, perform.OFF[phone]])
        advancement = self.score.get("glide_advance_ms", {})
        stream.write(struct.pack("<I", len(advancement)))
        for phone, ms in advancement.items():
            write_name(stream, phone)
            f64s([ms])
        contour = tuple(tuple(point) for point in settings.get("tract_contour", ()))
        formants = tuning.table(shapes, contour) if settings.get("ftune") else {}
        vowels = sorted(connected.VOWELS | engine.OPENV.keys())
        stream.write(struct.pack("<I", len(vowels)))
        for phone in vowels:
            write_name(stream, phone)
            f64s(
                [
                    engine.OPENV.get(phone, 0.0),
                    *formants.get(tuning.MAP.get(phone, phone), (0.0, 0.0, 0.0)),
                ]
            )
        for spoken, written, on_draw, off_draw in zip(
            syllables, line["syl"], on, off, strict=True
        ):
            word = spoken["w"]
            info = spoken["winit"] | (spoken["wfin"] << 1) | (spoken["brk"] << 2)
            info |= (written["word"].strip("-").lower() in perform.WEAK) << 3
            info |= bool(word_settings.get(word, {}).get("emphasis")) << 4
            stream.write(struct.pack("<IIII", word, spoken["st"], info, len(on_draw)))
            stream.write(struct.pack("<I", len(off_draw)))
            f64s([written["d"], written["interpretation"].get("cut", 0.0)])
            f64s(on_draw)
            f64s(off_draw)
            write_name(stream, spoken["word"])
            write_name(stream, spoken["nuc"])
            group(stream, spoken["on"])
            group(stream, spoken["off"])
        for rule in self.rules:
            rule_id = rule["id"]
            mask = sum(1 << stress for stress in rule.get("stress", (0, 1, 2)))
            numeric, tables = options(rule, self.production.accent)
            stream.write(struct.pack("<III", RULES.index(rule_id), mask, len(tables)))
            f64s([rule["cost"], *numeric])
            for table in tables:
                group(stream, table)
            for word in range(max(s["w"] for s in syllables) + 1):
                _, permission = permissions.resolve(rule_id, {word})
                stream.write(
                    struct.pack(
                        "<I",
                        {"permitted": 0, "mandated": 1, "forbidden": 2}[permission],
                    )
                )
        return stream.getvalue()
