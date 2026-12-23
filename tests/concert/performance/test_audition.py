"""Exercise planning and short auditions through the production CLI."""

import json
import wave
from pathlib import Path

import pytest

from concert import ROOT
from concert.performance.cli import main


@pytest.fixture
def row_home(tmp_path, plan_shapes):
    """Provide a real production and a local shape table."""
    area = tmp_path / "rehearsal"
    plan_shapes(area, "baritone")
    return [
        str(Path(ROOT, "songs/row-home/production.json")),
        "--build",
        str(area),
    ], area


def _edit_first_line(area, edit):
    document = json.loads((area / "prosody-score.json").read_text())
    first = document["score"]["lines"][0]
    document["lines"][first["anchor"]] = {
        "syllables": [
            {"beat": beat + (0.125 if i == 1 else 0), "level": "mf"}
            for i, beat in enumerate(first["notation"]["starts"])
        ]
    }
    edit.write_text(json.dumps(document))


def test_editor_edit_plans_and_renders_a_short_line(row_home, tmp_path):
    """Resolve an actual editor document and synthesise just its edited phrase."""
    args, area = row_home
    main(["plan", *args])
    original = json.loads((area / "perf.json").read_text())
    edit = tmp_path / "edit.json"
    _edit_first_line(area, edit)
    main(["plan", *args, "--prosody", str(edit)])
    plan = json.loads((area / "resolved-plan.json").read_text())
    assert plan["duration"] == original["total"]
    assert plan["edited_lines"] == [1]
    assert plan["performers"]["lead"]["findings"] == "plan-check.json"
    assert plan["performers"]["Harp"]["part"] == "Harp"
    band = json.loads((area / plan["arrangement"]).read_text())
    assert band["players"]["Harp"][1]["harp"]
    assert json.loads((area / "perf.json").read_text())["segs"] != original["segs"]
    assert not list(area.glob("*.wav"))
    output = tmp_path / "audition.wav"
    main(["audition", *args, "--prosody", str(edit), "--out", str(output)])
    with wave.open(str(output), "rb") as wav:
        assert wav.getnframes() / wav.getframerate() < plan["duration"]
        assert any(wav.readframes(wav.getnframes()))


def test_rejects_a_stale_editor_score(row_home, tmp_path, capsys):
    """Reject edits whose embedded score disagrees with the selected production."""
    args, area = row_home
    main(["plan", *args])
    document = json.loads((area / "prosody-score.json").read_text())
    document["score"]["lines"][0]["syllables"][0] = "wrong"
    edit = tmp_path / "stale.json"
    edit.write_text(json.dumps(document))
    with pytest.raises(SystemExit, match="1"):
        main(["plan", *args, "--prosody", str(edit)])
    assert "current production score" in capsys.readouterr().err


@pytest.mark.parametrize(
    ("flag", "value", "message"),
    [
        ("--line", "0", "Line must be between"),
        ("--performer", "missing", "Unknown vocal performer"),
        ("--out", "line.flac", "Audition output must be a .wav"),
    ],
)
def test_rejects_invalid_audition(row_home, tmp_path, capsys, flag, value, message):
    """Invalid requests leave the audition unwritten."""
    args, _ = row_home
    out = tmp_path / "line.wav"
    with pytest.raises(SystemExit, match="1"):
        main(["audition", *args, "--out", str(out), flag, value])
    assert message in capsys.readouterr().err
    assert not out.exists()


def test_audition_reuses_plan_for_one_edited_line(row_home, tmp_path):
    """Reuse the unedited plan and match a full replan at the public output."""
    args, original = row_home
    main(["plan", *args])
    edit = tmp_path / "single-line.json"
    _edit_first_line(original, edit)
    source_plan = (original / "perf.json").read_bytes()
    incremental = tmp_path / "incremental"
    main(
        [
            "audition",
            args[0],
            "--build",
            str(incremental),
            "--from-plan",
            str(original),
            "--prosody",
            str(edit),
            "--out",
            str(tmp_path / "fast.wav"),
        ]
    )
    report = json.loads((incremental / "audition.json").read_text())
    assert report["replanned_lines"] == [1]
    assert (original / "perf.json").read_bytes() == source_plan
    full = tmp_path / "full"
    fitted = full / "baritone"
    fitted.mkdir(parents=True)
    (fitted / "shapes.json").write_bytes(
        (original / "baritone" / "shapes.json").read_bytes()
    )
    main(
        [
            "audition",
            args[0],
            "--build",
            str(full),
            "--prosody",
            str(edit),
            "--out",
            str(tmp_path / "full.wav"),
        ]
    )
    for name in (
        "perf.json",
        "plan-check.json",
        "reductions.json",
        "production-timeline.json",
    ):
        assert (incremental / name).read_bytes() == (full / name).read_bytes()
    assert (tmp_path / "fast.wav").read_bytes() == (tmp_path / "full.wav").read_bytes()


def test_rejects_saved_plan_from_different_inputs(
    row_home, tmp_path, monkeypatch, capsys
):
    args, original = row_home
    main(["plan", *args])
    edit = tmp_path / "edit.json"
    _edit_first_line(original, edit)
    out = tmp_path / "line.wav"
    monkeypatch.setenv("BIDE_SHIFT", "1")
    with pytest.raises(SystemExit, match="1"):
        main(
            [
                "audition",
                args[0],
                "--build",
                str(tmp_path / "preview"),
                "--from-plan",
                str(original),
                "--prosody",
                str(edit),
                "--out",
                str(out),
            ]
        )
    assert "different production inputs or rules" in capsys.readouterr().err
    assert not out.exists()


def test_sparse_ruler(row_home, tmp_path):
    """Apply only authored dynamics and refuse unsupported pronunciation."""
    args, area = row_home
    main(["plan", *args])
    edit = tmp_path / "edit.json"
    _edit_first_line(area, edit)
    document = json.loads(edit.read_text())
    document["version"] = 3
    line = next(iter(document["lines"].values()))
    line["syllables"] = [{"level": "p"}, {"beat": line["syllables"][1]["beat"]}, {}]
    edit.write_text(json.dumps(document))
    main(["plan", *args, "--prosody", str(edit)])
    line["articulation"] = {"syllables": [{}, {}, {}]}
    edit.write_text(json.dumps(document))
    with pytest.raises(SystemExit, match="1"):
        main(["plan", *args, "--prosody", str(edit)])
