"""Review a written vocal plan without producing any audio."""

import json

import pytest

from concert.voice import shapes


@pytest.fixture(scope="module")
def shape_table():
    return {
        phone: {"art": data["prior"], "F": [[value] for value in data["formants"]]}
        for phone, data in shapes.targets("female").items()
    }


def test_feasibility_reports_open_time_targets_and_consonant_floors(
    tmp_path, shape_table
):
    from concert.performance.feasibility import main

    performance = {
        "cr": 200,
        "f0": [0.0] * 240,
        "segs": [
            {"line": 3, "syl": 0, "ph": "EH", "role": "nuc", "t0": 0.2, "t1": 0.75},
            {"line": 3, "syl": 1, "ph": "S", "role": "on", "t0": 0.75, "t1": 0.77},
            {"line": 3, "syl": 1, "ph": "AY", "role": "nuc", "t0": 0.77, "t1": 0.79},
        ],
    }
    (tmp_path / "perf.json").write_text(json.dumps(performance))
    (tmp_path / "score.json").write_text(
        json.dumps(
            {
                "singer": "female",
                "lines": [{"i": 3, "syl": [{"word": "eh"}, {"word": "sigh"}]}],
            }
        )
    )
    singer = tmp_path / "female"
    singer.mkdir()
    (singer / "shapes.json").write_text(json.dumps(shape_table))

    main([str(tmp_path)])

    long, short = json.loads((tmp_path / "feasibility.json").read_text())
    assert (long["line"], long["syl"], long["word"], long["ph"]) == (3, 0, "eh", "EH")
    assert 300 < long["open_ms"] < 550
    assert long["target_error"]["nucleus"] == pytest.approx(0, abs=0.01)
    assert long["flags"] == []
    assert 0 < short["open_ms"] < 20
    assert short["target_error"]["nucleus"] is None
    assert short["target_error"]["glide"] > 0.5
    (onset,) = short["consonants"]
    assert onset == {"ph": "S", "role": "on", "duration_ms": 20, "floor_ms": 87.5}
    assert short["flags"] == ["open-time", "vowel-target", "consonant-floor"]
    assert list(tmp_path.glob("*.wav")) == []


def test_feasibility_handles_a_line_with_a_single_vowel(shape_table):
    from concert.performance.feasibility import measure

    performance = {
        "cr": 200,
        "f0": [0.0] * 200,
        "segs": [
            {"line": 0, "syl": 0, "ph": "AY", "role": "nuc", "t0": 0.1, "t1": 0.9}
        ],
    }
    score = {"lines": [{"i": 0, "syl": [{"word": "I"}]}]}

    (row,) = measure(performance, score, shape_table)

    assert row["open_ms"] == 800
    assert row["target_error"]["nucleus"] < 0.01
    assert row["target_error"]["glide"] < 0.3
    assert row["consonants"] == []
