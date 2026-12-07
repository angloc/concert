"""Every worked example in the connected-speech catalogue, run through its own rule alone."""

import os
import unittest

from concert import ROOT
from concert.diction import connected as CS
from concert.diction import lexicon as LX


class Catalogue(unittest.TestCase):
    def test_examples(self):
        cat = CS.load()
        acc = LX.load_accent(os.path.join(ROOT, "accents", "irish-performance.json"))
        bad = []
        for R in cat["rules"]:
            if R["id"] not in CS.RULES:
                continue
            self.assertIn(R["source"].split()[0], cat["sources"])
            self.assertTrue(R["examples"], R["id"] + " has no worked examples")
            for ex in R["examples"]:
                sy = CS.parse(ex["in"], words=ex.get("words"))
                for i in range(len(sy)):
                    CS.transform(sy, i, R, acc)
                got = CS.show(sy)
                if got != ex["out"]:
                    bad.append(
                        "{}: {} -> {} (expected {})".format(
                            R["id"], ex["in"], got, ex["out"]
                        )
                    )
        self.assertEqual(bad, [], "\n" + "\n".join(bad))

    def test_show_round_trip(self):
        for t in ("M AW1 N . T IH0 N # S AY1 D", "AE0 N D # D AW1 N"):
            self.assertEqual(CS.show(CS.parse(t)), t)


def test_degemination_retains_the_carrier_of_a_syllabic_sonorant():
    rules = {rule["id"]: rule for rule in CS.load()["rules"]}
    syllables = CS.parse("M AW1 N . T IH0 N # N AY1 T", words="mountain night")
    CS.transform(syllables, 1, rules["syllabic-sonorant"], None)
    assert CS.transform(syllables, 1, rules["degemination"], None) is None
    assert CS.show(syllables) == "M AW1 N . T =N # N AY1 T"
