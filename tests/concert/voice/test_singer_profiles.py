"""Moving the singers into singers/<name>/profile.json must not change a single setting the engine receives.
The fixture was captured from commit 4cd85f6 (danny-boy-female) before the move."""

import json
import unittest
from pathlib import Path

from concert import ROOT
from concert.diction import singer as SG
from concert.performance import score
from concert.voice import engine as EN
from concert.voice import persona as PS

SNAP = json.loads(
    Path(ROOT, "tests", "fixtures", "voice_cfg_snapshot.json").read_text()
)


class SingerProfiles(unittest.TestCase):
    def test_engine_defaults_unchanged(self):
        self.assertEqual(EN.CFG, SNAP["engine_CFG"])

    def test_baritone_profile_is_engine_default(self):
        b = SG.load("baritone")
        mic = b.pop("mic")
        self.assertEqual(mic, 0)
        self.assertEqual(dict(EN.CFG, **b), SNAP["engine_CFG"])

    def test_persona_lines_unchanged(self):
        written = score.build()
        for li in range(16):
            got = dict(EN.CFG, **PS.line_cfg(written, li))
            self.assertEqual(got, SNAP["persona_line_cfg"][str(li)], f"line {li + 1:d}")
            for (
                k,
                v,
            ) in got.items():  # same values and same types (an int must stay an int)
                self.assertIs(
                    type(v),
                    type(SNAP["persona_line_cfg"][str(li)][k]),
                    f"line {li + 1:d} {k}",
                )


if __name__ == "__main__":
    unittest.main()


def test_profile_exposes_capabilities_and_actual_vowel_targets():
    profile = SG.describe("female")
    assert profile.pitch_range.low < profile.comfortable_range.low
    assert profile.comfortable_range.high < profile.pitch_range.high
    assert profile.register_transitions
    assert profile.vibrato_rate_hz == (4.7, 5.8)
    assert profile.agility_semitones_per_second > 0
    assert profile.formants_hz["IY"][0] > 330


def test_danny_boy_personas_declare_perceptual_controls():
    casting = score.build()
    age, ghost = [p for line in casting["lines"] if (p := line["persona"])][::4]
    assert age == {"name": "age", "controls": {"age": 0.25}}
    assert ghost == {
        "name": "ghost",
        "controls": {"breathiness": 1, "tension": -1, "lightness": 1, "steadiness": 1},
    }
