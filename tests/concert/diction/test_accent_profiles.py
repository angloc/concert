"""Profiles cover the common English input inventory independently of a song."""

import json
from pathlib import Path

import pytest

from concert import ROOT
from concert.diction import lexicon
from concert.voice import gest


@pytest.mark.parametrize("name", ["irish", "scouse"])
def test_complete_profile_has_one_nucleus_per_lexical_set(name, prior_shapes):
    """Every stressed or weak vowel category can be syllabified and sung."""
    accent = lexicon.load_accent(str(Path(ROOT, f"accents/{name}.json")))
    assert accent["inventory"] == "english"
    assert frozenset(accent["vowels"]) >= lexicon.ENGLISH_VOWEL_SETS
    assert frozenset(accent["consonants"]) >= lexicon.ENGLISH_CONSONANTS
    shapes = prior_shapes("baritone")
    for vowel in accent["vowels"]:
        for stress in ("0", "1", "2"):
            syllables = lexicon.syllabify(lexicon.phones([vowel + stress], accent))
            assert len(syllables) == 1, (name, vowel)
            nucleus = next(
                phone for phone in syllables[0] if phone in lexicon.VOWEL_PHONES
            )
            posture, _ = gest.vowel_targets(shapes, {"ph": nucleus}, None, None)
            assert posture.keys() == set(gest.BODY)


def test_profiles_distinguish_rhoticity_and_mergers():
    """Reference words exercise differences beyond the lexicon of any song."""
    irish = lexicon.load_accent(str(Path(ROOT, "accents/irish.json")))
    scouse = lexicon.load_accent(str(Path(ROOT, "accents/scouse.json")))
    assert lexicon.phones(["L", "STRUT1", "V"], scouse) == ["L", "UH", "V"]
    assert lexicon.phones(["L", "STRUT1", "V"], irish) == ["L", "AH", "V"]
    assert lexicon.phones(["NURSE1"], scouse) == lexicon.phones(["SQUARE1"], scouse)
    assert lexicon.phones(["NORTH1"], irish) != lexicon.phones(["FORCE1"], irish)
    assert lexicon.phones(["BOOK1"], scouse) != lexicon.phones(["FOOT1"], scouse)
    assert lexicon.phones(["BOOK1"], irish) == lexicon.phones(["FOOT1"], irish)
    assert lexicon.phones(["F", "START1"], scouse) == ["F", "A"]
    assert lexicon.phones(["F", "START1"], irish) == ["F", "A", "R"]
    assert lexicon.phones(["TH", "KIT1", "N"], irish) == ["T_DENTAL", "IH", "N"]
    assert lexicon.phones(["B", "TRAP1", "K"], scouse) == ["B", "AE", "X"]
    assert lexicon.phones(["B", "TRAP1", "NG", "K"], scouse) == ["B", "AE", "NG", "K"]


def test_invalid_profile_inventory_is_reported_at_load(tmp_path):
    """Missing sets and unknown engine phones are configuration errors."""
    path = tmp_path / "accent.json"
    path.write_text(json.dumps({"inventory": "english", "vowels": {"KIT": ["IH"]}}))
    with pytest.raises(ValueError, match="missing.*NURSE"):
        lexicon.load_accent(str(path))
    path.write_text(json.dumps({"vowels": {"KIT": ["IH", "BAD"]}}))
    with pytest.raises(ValueError, match="BAD"):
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
