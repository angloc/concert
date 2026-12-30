"""Play instrumental notation through the shared production clock."""

import json
from pathlib import Path

import numpy as np
import pytest

from concert import ROOT
from concert.band import arrange
from concert.performance.production import Production


def test_plays_written_dynamics_roll_and_harmonic_on_the_shared_clock(tmp_path):
    (tmp_path / "harp.abc").write_text(
        'X:1\nT:Part\nM:3/4\nL:1/4\nV:H name="Harp"\nK:C\n'
        "[V:H]\n!p!!arpeggio![CE] !f!!harmonic!G z |\n"
    )
    (tmp_path / "performance.json").write_text(
        json.dumps(
            {
                "format_version": 1,
                "players": {
                    "Harp": {
                        "lay_back_seconds": 0.02,
                        "roll_spread_seconds": 0.1,
                        "overrides": {"1:1:67": {"ring_seconds": 0.5}},
                    }
                },
            }
        )
    )
    production = Production(
        tmp_path,
        {
            "arrangement": "harp.abc",
            "performance": "performance.json",
            "instruments": {
                "Harp": str(Path(ROOT, "instruments/lever-harp/model.json"))
            },
        },
    )
    performed = {
        "total": 5.0,
        "lines": [],
        "tempo": {"positions": [0, 6], "times": [0, 3]},
    }
    band = arrange.from_score(performed, production=production)
    low, high, harmonic = band.harp
    assert [low[1], high[1], harmonic[1]] == [60, 64, 67]
    assert [low[0], high[0], harmonic[0]] == pytest.approx([0.02, 0.12, 1.02])
    assert harmonic[2] > high[2]
    assert harmonic[3:] == ("harm", 0.5)
    assert band.overrides == {"Harp": 1}


def test_second_production_plays_during_the_instrumental_passage(tmp_path, plan_shapes):
    from concert.performance import perform

    path = Path(ROOT, "songs/row-home/production.json")
    plan_shapes(tmp_path, "baritone")
    perform.main(["--production", str(path), "--out", str(tmp_path)])
    played = json.loads((tmp_path / "score.json").read_text())
    timeline = json.loads((tmp_path / "production-timeline.json").read_text())
    production = Production.load(path)
    band = arrange.from_score(played, production=production)

    assert played["singer"] == "baritone"
    assert band.duration == timeline["duration"] == 10
    assert timeline["cues"]["second-row"] == timeline["words"][1]["t0"]
    assert timeline["cues"]["interlude"] == pytest.approx(4)
    assert any(4 < onset < 6 for onset, *_ in band.harp)
    assert band.overrides == {"Harp": 0}


def test_bowed_audition_plays_techniques_from_the_round_tripped_score(tmp_path):
    from concert.score import read_score, write_musicxml

    path = Path(ROOT, "songs/bowed-string-audition/fiddle-common.json")
    production = Production.load(path)
    xml = tmp_path / "bowed.musicxml"
    write_musicxml(production.arrangement, xml)
    assert read_score(xml) == production.arrangement

    from_xml = Production(
        production.folder, dict(production.audio, arrangement=str(xml))
    )
    performed = {
        "total": 33.6,
        "lines": [],
        "tempo": {"positions": [0, 112], "times": [0, 33.6]},
    }
    for selected in (production, from_xml):
        notes = arrange.from_score(performed, production=selected).strings[0]["notes"]
        assert [note.get("slur", False) for note in notes[1:5]] == [
            False,
            True,
            True,
            True,
        ]
        assert [note.get("bow") for note in notes[5:9]] == [-1, 1, -1, 1]
        assert [note["d"] for note in notes[9:13]] == pytest.approx([0.3] * 4)
        assert [note.get("pizzicato", False) for note in notes[-5:]] == [
            True,
            True,
            True,
            True,
            False,
        ]

    from concert.band import audition
    from concert.band.dsp import read_wav

    audition.main([str(path), "--out", str(tmp_path)])
    sample_rate, (left, _) = read_wav(str(tmp_path / "stem_strings.wav"))

    def peak(start, end):
        return max(
            abs(sample)
            for sample in left[round(start * sample_rate) : round(end * sample_rate)]
        )

    # In both bars the first note occupies 0.6 seconds on paper.
    assert peak(7.55, 7.65) > 0.01  # The first slurred note still sounds.
    assert peak(17.15, 17.25) < 0.005  # The first staccato note has released.
    assert peak(26.4, 26.55) > 0.005  # The plucked onset reaches the stem.

    # The steady D should carry upper partials above the adjacent bow noise.
    sustain = np.array(left[round(2.8 * sample_rate) : round(3.1 * sample_rate)])
    frequencies = np.fft.rfftfreq(len(sustain), 1 / sample_rate)
    power = np.abs(np.fft.rfft(sustain * np.hanning(len(sustain)))) ** 2
    fundamental_bins = np.flatnonzero(np.abs(frequencies - 293.66) < 15)
    fundamental = frequencies[fundamental_bins[np.argmax(power[fundamental_bins])]]
    harmonic = (
        np.abs(frequencies - np.round(frequencies / fundamental) * fundamental) < 25
    )
    upper = power[harmonic & (frequencies > 1800) & (frequencies < 4500)].sum()
    noise = power[~harmonic & (frequencies > 450) & (frequencies < 4500)].sum()
    assert upper > 3 * noise


def test_fiddle_keeps_the_open_e_steady_and_changes_slurred_pitch_quickly():
    from concert.band import bowed

    path = Path(ROOT, "songs/bowed-string-audition/fiddle-range.json")
    production = Production.load(path)
    timed = {
        "total": 16.8,
        "lines": [],
        "tempo": {"positions": [0, 56], "times": [0, 16.8]},
    }
    (phrase,) = arrange.from_score(timed, production=production).strings
    controls = bowed.controls(
        phrase["notes"],
        0.0,
        11.0,
        1000,
        phrase["kind"],
        0.75,
        **phrase.get("bow", {}).get("player", {}),
    )
    open_e = [c[0] for c in controls[round(6.2 * bowed.CR) : round(7.0 * bowed.CR)]]
    assert max(open_e) - min(open_e) < 0.1

    transition = controls[round(10.0 * bowed.CR) : round(10.35 * bowed.CR)]
    frequencies = [c[0] for c in transition]
    assert min(frequencies) < 447 and max(frequencies) > 486
    assert sum(447 < f < 486 for f in frequencies) <= 5
    assert all(c[1] and not c[5] for c in transition)


def test_plays_damped_strums_and_unpitched_hits(tmp_path):
    from concert.band import render
    from concert.band.dsp import read_wav
    from concert.score import read_score, write_musicxml

    (tmp_path / "parts.abc").write_text(
        "X:1\nT:Parts\nM:3/4\nL:1/4\n%%score G B\n"
        'V:G name="Guitar"\nV:B name="Bodhran" clef=perc stafflines=1\nK:C\n'
        "[V:G] v!arpeggio![CEG] u!arpeggio!.[CEG] z |\n"
        "[V:B]\nI:percmap C C 36 normal\n!accent!C .C z |\n"
    )
    (tmp_path / "performance.json").write_text(
        json.dumps(
            {
                "format_version": 1,
                "players": {
                    "Guitar": {
                        "lay_back_seconds": 0.012,
                        "strum_spread_seconds": 0.018,
                    },
                    "Bodhran": {"lay_back_seconds": 0.01},
                },
            }
        )
    )
    production = Production(
        tmp_path,
        {
            "arrangement": "parts.abc",
            "performance": "performance.json",
            "instruments": {
                "Guitar": str(Path(ROOT, "instruments/acoustic-guitar/model.json")),
                "Bodhran": str(Path(ROOT, "instruments/bodhran/model.json")),
            },
        },
    )
    xml = tmp_path / "band.musicxml"
    write_musicxml(production.arrangement, xml)
    round_trip = read_score(xml)
    assert round_trip.parts == production.arrangement.parts
    (drum,) = [part for part in round_trip.parts if part.name == "Bodhran"]
    assert [
        (note.pitch, note.position.beat) for note in drum.notes if not note.rest
    ] == [
        (None, 0),
        (None, 1),
    ]

    timed = {
        "total": 1.5,
        "lines": [],
        "tempo": {"positions": [0, 6], "times": [0, 1.5]},
    }
    band = arrange.from_score(timed, production=production)
    down, up = band.guitar[:3], band.guitar[3:]
    assert [note[1] for note in down] == [60, 64, 67]
    assert [note[1] for note in up] == [67, 64, 60]
    assert [note[0] for note in down] == pytest.approx([0.012, 0.030, 0.048])
    assert [note[3] for note in up] == pytest.approx([0.2, 0.182, 0.164])
    assert [hit[0] for hit in band.bodhran] == pytest.approx([0.01, 0.51])
    render.render(band, tmp_path, shift=0, stems=("guitar", "bodhran"))
    for stem in ("guitar", "bodhran"):
        _, channels = read_wav(str(tmp_path / f"stem_{stem}.wav"))
        assert max(max(channel) for channel in channels) > 0.005
