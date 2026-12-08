"""Exercise the score reader and writer through ABC and MusicXML."""

import hashlib
import json
from dataclasses import asdict
from fractions import Fraction
from pathlib import Path
from xml.etree.ElementTree import parse
from zipfile import ZipFile

import pytest

from concert.score import read_score, write_musicxml


def test_written_harmony_survives_at_the_written_beat(tmp_path):
    abc = tmp_path / "harmony.abc"
    abc.write_text(
        """%abc-2.1
X:1
T:Harmony
M:4/4
L:1/4
K:C
"Cadd9"C "F6/9"D "G7b9"E "Cmaj7#11"F |
"Dsus2"G "Esus4"A "A7sus4"B "C/E"c |
""",
        encoding="utf-8",
    )
    summary = [
        (1, 0, "Cadd9", 0, 0, {0, 2, 4, 7}),
        (1, 1, "F6/9", 5, 5, {0, 2, 5, 7, 9}),
        (1, 2, "G7b9", 7, 7, {2, 5, 7, 8, 11}),
        (1, 3, "Cmaj7#11", 0, 0, {0, 4, 6, 7, 11}),
        (2, 0, "Dsus2", 2, 2, {2, 4, 9}),
        (2, 1, "Esus4", 4, 4, {4, 9, 11}),
        (2, 2, "A7sus4", 9, 9, {2, 4, 7, 9}),
        (2, 3, "C/E", 0, 4, {0, 4, 7}),
    ]

    score = read_score(abc)
    xml = tmp_path / "harmony.musicxml"
    write_musicxml(score, xml)
    degrees = parse(xml).findall(".//harmony/degree")
    assert degrees and all(degree.get("print-object") == "no" for degree in degrees)
    for read in (score, read_score(xml)):
        assert [
            (
                chord.position.bar,
                chord.position.beat,
                chord.symbol,
                chord.root,
                chord.bass,
                chord.pitch_classes,
            )
            for chord in read.parts[0].chords
        ] == summary


def test_score_keeps_durations_and_syllables_through_export(tmp_path):
    abc = tmp_path / "song.abc"
    abc.write_text(
        """%abc-2.1
X:1
T:A song
M:4/4
L:1/8
Q:1/4=69
K:Eb
!p!!<(!DE !breath!F2-F2 !<)!!fermata!G2 |
w: Dan- ny boy _ now.
""",
        encoding="utf-8",
    )

    score = read_score(abc)
    xml = tmp_path / "song.musicxml"
    write_musicxml(score, xml)
    for read in (score, read_score(xml)):
        part = read.parts[0]
        assert [
            (note.position.beat, note.duration, note.pitch, note.tie)
            for note in part.notes
        ] == [
            (0, Fraction(1, 2), 62, None),
            (Fraction(1, 2), Fraction(1, 2), 63, None),
            (1, 1, 65, "start"),
            (2, 1, 65, "stop"),
            (3, 1, 67, None),
        ]
        assert [
            lyric.text for note in part.notes for lyric in note.lyrics if lyric.text
        ] == [
            "Dan",
            "ny",
            "boy",
            "now.",
        ]
        assert {(mark.kind, mark.position.beat) for mark in part.marks} >= {
            ("dynamic", 0),
            ("crescendo", 0),
            ("breath-mark", 1),
            ("fermata", 3),
            ("tempo", 0),
            ("key", 0),
            ("metre", 0),
        }


def test_native_musicxml_reads_staves_offsets_and_structured_harmony(tmp_path):
    xml = """<score-partwise version="4.0">
      <work><work-title>A native score</work-title></work>
      <part-list><score-part id="H"><part-name>Harp</part-name></score-part></part-list>
      <part id="H"><measure number="0">
        <attributes><divisions>12</divisions>
          <key><fifths>2</fifths><mode>minor</mode></key>
          <time><beats>6</beats><beat-type>8</beat-type></time><staves>2</staves>
        </attributes>
        <direction><direction-type><metronome><beat-unit>quarter</beat-unit>
          <beat-unit-dot/><per-minute>60</per-minute></metronome></direction-type>
        </direction>
        <direction><direction-type><wedge type="diminuendo" number="2"/></direction-type>
          <staff>1</staff></direction>
        <note><pitch><step>B</step><alter>-1</alter><octave>4</octave></pitch>
          <duration>4</duration><voice>1</voice><staff>1</staff>
          <notations><articulations><staccato/></articulations></notations>
        </note>
        <direction><direction-type><wedge type="stop" number="2"/></direction-type>
          <offset>2</offset><staff>1</staff></direction>
        <harmony><root><root-step>D</root-step></root><kind>dominant</kind>
          <bass><bass-step>F</bass-step><bass-alter>1</bass-alter></bass>
          <degree><degree-value>9</degree-value><degree-alter>-1</degree-alter>
            <degree-type>add</degree-type></degree><offset>2</offset>
        </harmony>
        <forward><duration>8</duration></forward><backup><duration>12</duration></backup>
        <note><pitch><step>D</step><octave>3</octave></pitch>
          <duration>12</duration><voice>2</voice><staff>2</staff>
        </note>
        <note><chord/><pitch><step>A</step><octave>3</octave></pitch>
          <duration>12</duration><voice>2</voice><staff>2</staff>
          <notations><technical><harmonic><natural/></harmonic></technical></notations>
        </note>
      </measure></part>
    </score-partwise>"""
    path = tmp_path / "native.mxl"
    with ZipFile(path, "w") as archive:
        archive.writestr(
            "META-INF/container.xml",
            '<container><rootfiles><rootfile full-path="score.xml"/></rootfiles></container>',
        )
        archive.writestr("score.xml", xml)
    score = read_score(path)
    assert score.title == "A native score"
    (part,) = score.parts
    assert part.bars[0].duration == 1
    assert [
        (
            note.staff,
            note.voice,
            note.position.bar,
            note.position.beat,
            note.duration,
            note.pitch,
        )
        for note in part.notes
    ] == [
        (1, "1", 0, 0, Fraction(1, 3), 70),
        (2, "2", 0, 0, 1, 50),
        (2, "2", 0, 0, 1, 57),
    ]
    (chord,) = part.chords
    assert (
        chord.symbol,
        chord.position.beat,
        chord.root,
        chord.bass,
        chord.pitch_classes,
    ) == ("D7b9/F#", Fraction(1, 2), 2, 6, {0, 2, 3, 6, 9})
    marks = {mark.kind: mark for mark in part.marks}
    assert marks["diminuendo"].end.beat == Fraction(1, 2)
    assert float(marks["tempo"].value) == 90
    assert marks["staccato"].staff == 1
    assert marks["harmonic"].staff == 2

    exported = tmp_path / "native.musicxml"
    write_musicxml(score, exported)
    assert read_score(exported) == score


@pytest.fixture
def musicxml_with_inline_marks(tmp_path):
    path = tmp_path / "inline.musicxml"
    path.write_text(
        """<score-partwise version="4.0">
        <part-list><score-part id="P"><part-name>Voice</part-name></score-part></part-list>
        <part id="P"><measure number="1">
          <attributes><divisions>4</divisions></attributes>
          <harmony><root><root-step>G</root-step></root><kind text="7">dominant</kind>
            <degree><degree-value>9</degree-value><degree-alter>-1</degree-alter>
              <degree-type>add</degree-type></degree>
          </harmony>
          <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration><type>quarter</type>
            <notations><dynamics><p/></dynamics></notations>
          </note>
          <sound tempo="80"><offset>-2</offset></sound>
        </measure></part>
      </score-partwise>""",
        encoding="utf-8",
    )
    return path


def test_musicxml_combines_kind_text_with_visible_degrees(musicxml_with_inline_marks):
    (chord,) = read_score(musicxml_with_inline_marks).parts[0].chords
    assert chord.symbol == "G7b9"
    assert chord.pitch_classes == {2, 5, 7, 8, 11}


def test_musicxml_reads_dynamics_attached_to_a_note(musicxml_with_inline_marks):
    (mark,) = (
        m
        for m in read_score(musicxml_with_inline_marks).parts[0].marks
        if m.kind == "dynamic"
    )
    assert (mark.position.beat, mark.value, mark.pitch) == (0, "p", 60)


def test_musicxml_reads_standalone_playback_tempo(musicxml_with_inline_marks):
    (mark,) = (
        m
        for m in read_score(musicxml_with_inline_marks).parts[0].marks
        if m.kind == "tempo"
    )
    assert (mark.position.beat, mark.value) == (Fraction(1, 2), "80")


def test_danny_boy_full_score_survives_round_trip(tmp_path):
    fixture = Path(__file__).resolve().parents[2] / "songs/danny-boy/score.abc"
    score = read_score(fixture)
    voice, harmony = score.parts
    harp, *_ = read_score(fixture.with_name("arrangement.abc")).parts
    assert score.title == "Danny Boy"
    assert [part.name for part in score.parts] == ["Voice", "Chords"]
    assert sum(note.pitch is not None for note in voice.notes) == 183
    assert sum(note.pitch is not None for note in harp.notes) == 401
    assert sum(mark.kind == "harmonic" for mark in harp.marks) == 14
    assert [chord.symbol for chord in harmony.chords if chord.position.bar == 6] == [
        "Eb/Bb",
        "Cmadd9",
    ]
    assert [chord.symbol for chord in harmony.chords if chord.position.bar == 7] == [
        "Fmadd9",
        "Bb7sus4",
        "Bb7",
    ]
    assert [chord.symbol for chord in harmony.chords if chord.position.bar == 24] == [
        "Gm7",
        "Cmadd9",
    ]
    # The vocal transcription has 180 events before three barline ties are split.
    # Keep the original notation digest. Score checks cover authored labels separately.
    voice_digest = hashlib.sha256(
        json.dumps(
            asdict(
                voice,
                dict_factory=lambda fields: {
                    key: value
                    for key, value in fields
                    if key not in {"written_label", "occurrence"}
                },
            ),
            default=str,
            sort_keys=True,
            separators=(",", ":"),
        ).encode()
    ).hexdigest()
    assert (
        voice_digest
        == "7b45360ac132db0dd131feefd2cc3fe7f62217bbc70c8846ff12e00f81055a06"
    )
    first = tmp_path / "danny-boy.musicxml"
    second = tmp_path / "danny-boy-again.musicxml"
    write_musicxml(score, first)
    assert read_score(first) == score
    write_musicxml(read_score(fixture), second)
    assert first.read_bytes() == second.read_bytes()


@pytest.mark.parametrize(
    ("extension", "source", "error"),
    [
        (".mid", "", "Unsupported score file"),
        (".musicxml", "<score-timewise/>", "Expected partwise MusicXML"),
        (".abc", "%%abc-include other.abc\n", "must be expanded"),
        (".abc", "X:1\nX:2\n", "one ABC tune"),
        (".abc", "", "abc2xml could not read"),
        (
            ".abc",
            'X:1\nM:4/4\nK:C\n"Cmajblah"C |\n',
            "Unsupported chord quality",
        ),
    ],
)
def test_unsupported_scores_explain_what_failed(tmp_path, extension, source, error):
    path = tmp_path / f"score{extension}"
    path.write_text(source, encoding="utf-8")
    with pytest.raises(ValueError, match=error):
        read_score(path)
