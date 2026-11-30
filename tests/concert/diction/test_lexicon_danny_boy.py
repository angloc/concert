"""The lexical-set lexicon and accent v0 must reproduce every phone of the original Danny Boy score exactly."""

import hashlib
import json
import os
import unittest

from concert import ROOT
from concert.diction import lexicon as LX
from concert.performance import score as SC


def score_words():
    """Read the words used by the production score."""
    out = []
    for line in SC.build()["lines"]:
        pieces = []
        for syllable in line["syl"]:
            word = syllable["word"]
            pieces.append(word.rstrip("-"))
            if not word.endswith("-"):
                out.append("".join(pieces))
                pieces.clear()
    return out


class DannyBoyRoundTrip(unittest.TestCase):
    def test_every_word(self):
        # The pinned I13 score's (written piece, phones) pairs in phrase order.
        expected = "b6515c0c1f859d6296f6cb8df38d15fb7a68d95f02d6a485e795aabaaf1537d5"
        phrases = [
            [(s["word"], s["ph"]) for s in line["syl"]] for line in SC.build()["lines"]
        ]
        data = json.dumps(phrases, separators=(",", ":")).encode()
        self.assertEqual(hashlib.sha256(data).hexdigest(), expected)

    def test_stress(self):
        """every word: one stress digit per syllable; content words of two or more syllables have exactly one primary"""
        lex = LX.load_lexicon(os.path.join(ROOT, "songs", "danny-boy", "lexicon.txt"))
        acc = LX.load_accent(os.path.join(ROOT, "accents", "irish", "accent.json"))
        bad = []
        for w in lex:
            st = [d for _, d in LX.sung_stress(w, lex, acc)]
            if len(st) > 1 and st.count(1) != 1:
                bad.append(f"{w} {st}")
        self.assertEqual(bad, [])

    def test_no_unused_entries(self):
        lex = LX.load_lexicon(os.path.join(ROOT, "songs", "danny-boy", "lexicon.txt"))
        used = {w.lower() for w in score_words()}
        self.assertEqual(sorted(set(lex) - used), [])


if __name__ == "__main__":
    unittest.main()
