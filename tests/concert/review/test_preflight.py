"""Review short acoustic inputs against a fitted articulator shape."""

import csv
import json
import math

import pytest

from concert.band.dsp import SR, write_wav
from concert.review import preflight
from concert.voice import shapes


def test_preflight_reports_vowel_and_onset_levels(tmp_path):
    voice = [0.2 * math.sin(2 * math.pi * 880 * i / SR) for i in range(SR // 2)]
    write_wav(str(tmp_path / "voice.wav"), [voice])
    for name in ("harp", "strings", "whistle", "other"):
        quiet = [v * 0.1 for v in voice]
        write_wav(str(tmp_path / f"stem_{name}.wav"), [quiet, quiet])
    segment = {"line": 0, "syl": 0}
    performance = {
        "cr": 100,
        "f0": [250.0] * 40 + [0.0] * 10,
        "segs": [
            dict(segment, role="on", ph="T", t0=0.05, t1=0.1),
            dict(segment, role="nuc", ph="EH", t0=0.1, t1=0.25),
            dict(segment, role="nuc", ph="unknown", t0=0.25, t1=0.4),
            dict(segment, role="nuc", ph="EH", t0=0.4, t1=0.5),
        ],
    }
    (tmp_path / "perf.json").write_text(json.dumps(performance))
    (tmp_path / "score.json").write_text(
        json.dumps(
            {"singer": "female", "transpose": 4, "lines": [{"syl": [{"word": "test"}]}]}
        )
    )
    singer = tmp_path / "female"
    singer.mkdir()
    table = shapes.load("female")
    (singer / "shapes.json").write_text(json.dumps({"EH": table["EH"]}))

    output = tmp_path / "review.csv"
    preflight.main([str(tmp_path), "--csv", str(output)])
    (row,) = json.loads((tmp_path / "preflight_rows.json").read_text())
    assert (row["li"], row["word"], row["ph"]) == (1, "test", "EH")
    assert row["F2"] > row["F1"] > 0
    assert row["cons"] == pytest.approx(0, abs=0.25)
    assert row["mask"] > 10
    with output.open(newline="") as csvfile:
        (csv_row,) = csv.DictReader(csvfile)
    assert float(csv_row["ratio"]) == row["ratio"]
