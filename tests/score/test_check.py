"""Check written scores through the pre-render command and score interface."""

import json
import subprocess
from fractions import Fraction
from pathlib import Path

import pytest

from concert.diction.lexicon import load_accent, load_lexicon
from concert.score import read_score
from concert.score.check import PitchRange, check_score

ROOT = Path(__file__).resolve().parents[2]
DANNY_BOY = ROOT / "songs/danny-boy"
ACCENT = ROOT / "accents/irish.json"


@pytest.fixture
def abc(tmp_path):
    def write(body, *, key="C"):
        path = tmp_path / "check.abc"
        path.write_text(f"X:1\nM:4/4\nL:1/4\nK:{key}\n{body}", encoding="utf-8")
        return path

    return write


def run_check(path, *options):
    return subprocess.run(
        ["concert-score-check", str(path), *options],
        cwd=path.parent,
        capture_output=True,
        text=True,
        check=False,
    )


def test_short_bar_and_lyric_mismatch_warn_by_default_and_fail_in_strict_mode(abc):
    path = abc('C4 | "C"C E G | C4 |]\nw: * Dan- ny boy *\nw: * bo- y * *\n')
    options = ("--lexicon", str(DANNY_BOY / "lexicon.txt"), "--accent", str(ACCENT))
    ordinary = run_check(path, *options)
    strict = run_check(path, *options, "--strict")
    assert ordinary.returncode == 0, ordinary.stderr
    assert strict.returncode == 1, strict.stderr
    assert strict.stderr == ordinary.stderr
    assert "2:0: error [bar-length]" in strict.stderr
    assert "3 quarter notes, expected 4" in strict.stderr
    assert "2:0: error [lyric-syllables]" in strict.stderr
    assert "verse 2" in strict.stderr
    assert "'boy' has 2 written syllables, expected 1" in strict.stderr


def test_accidental_scope_and_passing_note_are_advisories(abc):
    score = read_score(abc('"C"C D E G | ^F F G G | F F G G |]\n'))
    part = score.parts[0]
    assert [note.pitch for note in part.notes[4:10]] == [66, 66, 67, 67, 65, 65]

    diagnostics = check_score(score)
    assert [
        (d.position.bar, d.position.beat) for d in diagnostics if d.code == "out-of-key"
    ] == [
        (2, 0),
        (2, 1),
    ]
    assert any(
        d.position.bar == 1 and d.position.beat == 1 and d.code == "out-of-chord"
        for d in diagnostics
    )
    assert {d.severity for d in diagnostics} == {"advisory"}
    strict = run_check(abc('"C"C D E G |]\n'), "--strict")
    assert strict.returncode == 0, strict.stderr
    assert "1:1: advisory [out-of-chord]" in strict.stderr


def test_chord_line_checks_other_parts_and_tracks_changes(abc):
    score = read_score(
        abc(
            'V:V name="Voice"\nV:H name="Chords"\n'
            "[V:V] E2 E2 | B4 |]\n"
            '[V:H] "C"x2 "G"x2 | x4 |]\n'
        )
    )
    (diagnostic,) = check_score(score)
    assert diagnostic.part == "Voice"
    assert (diagnostic.position.bar, diagnostic.position.beat, diagnostic.code) == (
        1,
        2,
        "out-of-chord",
    )


def test_pickup_and_metre_change(abc):
    score = read_score(abc("G | C4 | [M:3/4] E3 | G2 |]\n"))
    assert check_score(score) == ()


def test_danny_boy_has_no_score_errors():
    diagnostics = check_score(
        read_score(DANNY_BOY / "score.abc"),
        load_lexicon(str(DANNY_BOY / "lexicon.txt")),
        load_accent(str(ACCENT)),
    )
    assert all(d.severity == "advisory" for d in diagnostics), diagnostics


def test_musicxml_implicit_measure_and_additive_metre(tmp_path):
    path = tmp_path / "additive.musicxml"
    path.write_text(
        """<score-partwise version="4.0">
        <part-list><score-part id="P"><part-name>Harp</part-name></score-part></part-list>
        <part id="P">
          <measure number="0" implicit="yes">
            <attributes><divisions>2</divisions>
              <time><beats>3+2</beats><beat-type>8</beat-type></time>
            </attributes>
            <note><rest/><duration>1</duration></note>
          </measure>
          <measure number="1"><note><rest/><duration>5</duration></note></measure>
          <measure number="2a" implicit="yes"><note><rest/><duration>2</duration></note></measure>
          <measure number="2a" implicit="yes"><note><rest/><duration>2</duration></note></measure>
          <measure number="2b" implicit="yes"><note><rest/><duration>2</duration></note></measure>
        </part>
        </score-partwise>""",
        encoding="utf-8",
    )

    score = read_score(path)
    assert check_score(score) == ()
    (part,) = score.parts
    assert [note.position.anchor for note in part.notes] == [
        "0:0",
        "1:0",
        "2a#1:0",
        "2a#2:0",
        "2b:0",
    ]
    assert part.resolve_anchor("0:0") == 0
    assert part.resolve_anchor("2a#2:1/2") == Fraction(9, 2)
    assert part.resolve_anchor("2b:0") == 5
    with pytest.raises(ValueError, match="ambiguous bar '2a'"):
        part.resolve_anchor("2a:0")
    with pytest.raises(ValueError, match="outside bar"):
        part.resolve_anchor("0:1/2")
    with pytest.raises(ValueError, match="unknown bar"):
        part.resolve_anchor("99:0")
    with pytest.raises(ValueError, match="invalid score coordinate"):
        part.resolve_anchor("2b:1/0")


def test_checker_requires_accent_and_lexicon_for_lyrics(abc):
    path = abc("C4 |]\nw: boy\n")
    missing = run_check(path)
    assert missing.returncode == 2
    assert "needs a lexicon and accent" in missing.stderr
    incomplete = run_check(path, "--lexicon", str(DANNY_BOY / "lexicon.txt"))
    assert incomplete.returncode == 2
    assert "must be supplied together" in incomplete.stderr


def test_unknown_word_is_a_located_error(abc):
    path = abc("C4 |]\nw: missing!\n")
    findings = check_score(
        read_score(path),
        load_lexicon(str(DANNY_BOY / "lexicon.txt")),
        load_accent(str(ACCENT)),
    )
    (diagnostic,) = findings
    assert diagnostic.code == "unknown-word"
    assert diagnostic.severity == "error"
    assert str(diagnostic).endswith("verse 1: 'missing' is missing from the lexicon")


def test_check_reports_the_sounding_range_of_the_cast_part(abc):
    written = read_score(abc("C4 | d4 |]\n"))
    part = written.parts[0]
    report = check_score(
        written, ranges={part.name or part.id: PitchRange(60, 74, transpose=2)}
    )
    assert [(item.code, item.position.bar) for item in report] == [("out-of-range", 2)]
    assert "76" in report[0].message


def test_production_check_uses_voice_and_instrument_cast(tmp_path):
    source = ROOT / "songs" / "row-home"
    from concert.performance.production import Production

    audio = dict(Production.load(source / "production.json").audio)
    (tmp_path / "harp.json").write_text(json.dumps({"pitch_range_midi": [100, 110]}))
    audio["instruments"] = {"Harp": "harp.json"}
    audio["transpose"] = 12
    production = tmp_path / "production.json"
    production.write_text(json.dumps({"audio": audio}))

    result = subprocess.run(
        ["concert-score-check", "--production", str(production), "--strict"],
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == 0, result.stderr
    assert "Voice, 2:0: advisory [out-of-range]" in result.stderr
    assert "Harp, 1:0: advisory [out-of-range]" in result.stderr
