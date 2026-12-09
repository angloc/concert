"""Exercise accent loading, lexical mapping and speech gestures."""

import json
from pathlib import Path

import pytest

from concert import ROOT
from concert.diction import lexicon
from concert.voice import gest


def test_complete_inventory_maps_stressed_and_weak_syllables(prior_shapes):
    accent = lexicon.load_accent(str(Path(ROOT, "accents/irish.json")))
    assert accent["inventory"] == "english"
    shapes = prior_shapes("baritone")
    transcription = {"example": ["KIT2", "T", "KIT0"]}
    stressed, weak = lexicon.sung_stress("example", transcription, accent)
    assert (stressed[1], weak[1]) == (2, 0)
    for phones, _ in (stressed, weak):
        nucleus = next(phone for phone in phones if phone in lexicon.VOWEL_PHONES)
        posture, _ = gest.vowel_targets(shapes, {"ph": nucleus}, None, None)
        assert posture.keys() == set(gest.BODY)


def test_phones_apply_vowel_consonant_and_rhoticity_rules(tmp_path):
    path = tmp_path / "accent.json"
    mapping = {
        "vowels": {"TRAP": ["AE"]},
        "consonants": {"TH": ["T_DENTAL"]},
        "word_final_after_vowel": {"K": "X"},
    }
    path.write_text(json.dumps(mapping))
    accent = lexicon.load_accent(str(path))
    assert lexicon.phones(["TH", "TRAP1", "(r)"], accent) == ["T_DENTAL", "AE"]
    assert lexicon.phones(["B", "TRAP1", "K"], accent) == ["B", "AE", "X"]
    assert lexicon.phones(["B", "TRAP1", "NG", "K"], accent) == ["B", "AE", "NG", "K"]
    path.write_text(json.dumps(mapping | {"rhotic": True}))
    assert lexicon.phones(["TH", "TRAP1", "(r)"], lexicon.load_accent(str(path))) == [
        "T_DENTAL",
        "AE",
        "R",
    ]


@pytest.mark.parametrize(
    ("fields", "diagnostic"),
    [
        ({"inventory": "english"}, "missing.*NURSE"),
        ({"vowels": []}, "expected vowel and consonant maps"),
        ({"vowels": {"KIT": ["IH", "BAD"]}}, "unsupported phones"),
        ({"vowels": {"KIT": ["IH", "IY"]}}, "one sung nucleus"),
        ({"consonants": {"TH": ["IH"]}}, "invalid consonant mapping"),
        ({"r_optional": "IH"}, "invalid r_optional phone"),
        ({"word_final_after_vowel": {"K": "IH"}}, "invalid word-final consonant rules"),
    ],
)
def test_invalid_accent_mappings_are_reported_at_load(tmp_path, fields, diagnostic):
    path = tmp_path / "accent.json"
    path.write_text(json.dumps({"vowels": {"KIT": ["IH"]}} | fields))
    with pytest.raises(ValueError, match=diagnostic):
        lexicon.load_accent(str(path))


def test_dental_and_dorsal_gestures_are_distinct(prior_shapes):
    """Dental stops close ahead of alveolars and dorsal frication stays open."""
    from concert.diction.phones import CONSONANT_PHONES
    from concert.performance.perform import OFF, ON

    assert OFF.keys() >= CONSONANT_PHONES
    assert ON.keys() >= CONSONANT_PHONES
    shapes = prior_shapes("baritone")
    perf = {"cr": 200, "f0": [150.0] * 350}

    def tracks(phone):
        phones = (("AA", "nuc", 0.2, 0.5), (phone, "off", 0.5, 0.66))
        segments = [
            {
                "ph": ph,
                "role": role,
                "t0": start,
                "t1": stop,
                "line": 0,
                "syl": 0,
                "d": stop - start,
            }
            for ph, role, start, stop in phones
        ]
        return gest.Score(segments, perf, shapes).T

    alveolar, dental, fricative = (tracks(phone) for phone in ("T", "T_DENTAL", "X"))
    assert dental["sTT"].sample([0.54])[0] > alveolar["sTT"].sample([0.54])[0]
    assert dental["cTT"].sample([0.54])[0] < 0
    assert fricative["cTD"].sample([0.58])[0] == pytest.approx(0.42, abs=0.05)
    assert fricative["GA"].sample([0.58])[0] > 0.1


def test_linking_r_is_lexical_and_respects_phrase_punctuation():
    """Scouse links a written final R only into a following vowel."""
    from concert.performance.score import _set_phones

    scouse = lexicon.load_accent(str(Path(ROOT, "accents/scouse.json")))
    lex = {"far": ["F", "START1"], "off": ["LOT1", "F"]}

    def second_phone(first):
        syllables = [{"word": "far", "text": first}, {"word": "off", "text": "off"}]
        _set_phones(syllables, lex, scouse)
        return syllables[1]["ph"][0]

    assert second_phone("far") == "R"
    assert second_phone("far,") == "LOT_ROUNDED"
    assert not lexicon.links_r(["L", "GOAT1"], scouse)
