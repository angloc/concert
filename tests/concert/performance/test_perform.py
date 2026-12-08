"""The score-to-performance interface with connected speech and timing options."""

import json
import os
import subprocess
import sys
from copy import deepcopy
from itertools import pairwise
from pathlib import Path
from shutil import copytree

import pytest

from concert import ROOT


def test_connected_speech_retains_a_nucleus_per_score_syllable(tmp_path, plan_shapes):
    plan_shapes(tmp_path, "female")
    generate = """
import json
from concert.performance import perform, score
from concert.performance.production import Production
from pathlib import Path

production = Production.load()
sc = perform.linger(score.build())
sc["lines"] = sc["lines"][:4]
table = json.loads(Path("female/shapes.json").read_text())
reductions = []
segs = perform.segments(sc, lex=production.lexicon, accent=production.accent,
                        shapes=table, reductions=reductions)
tr = perform.tracks(sc, segs)
print(json.dumps({
    "syllables": [len(line["syl"]) for line in sc["lines"]],
    "nuclei": [[g["line"], g["syl"], g["t0"], g["t1"]] for g in segs if g["role"] == "nuc"],
    "reductions": reductions,
    "has_pitch": max(tr["f0"]) > 200,
}))
"""
    settings = {
        "reduce": True,
        "keepcons": True,
        "comma": True,
        "cons": True,
        "finallen": 2,
        "pitch": True,
        "level": True,
    }
    result = subprocess.run(
        [sys.executable, "-c", generate],
        cwd=tmp_path,
        env=dict(os.environ, BIDE_LEGATO=json.dumps(settings)),
        check=True,
        capture_output=True,
        text=True,
    )
    performance = json.loads(result.stdout)
    assert performance["has_pitch"]
    assert performance["reductions"]
    assert [(line, syl) for line, syl, _, _ in performance["nuclei"]] == [
        (line, syl)
        for line, count in enumerate(performance["syllables"])
        for syl in range(count)
    ]
    assert all(end > start for _, _, start, end in performance["nuclei"])


def test_peace_has_a_short_catch_breath_before_until():
    from concert.performance import perform, score

    sc = perform.linger(score.build())
    segs = perform.segments(sc)
    line = sc["lines"][15]
    peace = next(
        i for i, syllable in enumerate(line["syl"]) if syllable["word"] == "peace"
    )
    coda = next(
        g
        for g in segs
        if g["line"] == line["i"] and g["syl"] == peace and g["role"] == "off"
    )
    onset = next(g for g in segs if g["line"] == line["i"] and g["syl"] == peace + 1)
    assert 0.15 <= onset["t0"] - coda["t1"] <= 0.18
    assert any(
        b["line"] == line["i"] and coda["t1"] < b["t0"] < b["t1"] < onset["t0"]
        for b in perform.breaths(sc, segs)
    )


def test_liverpool_uses_local_timing_and_earlier_price_glides():
    from concert.performance import perform, render, score
    from concert.performance.production import Production

    production = Production.load(
        Path(ROOT, "songs/leaving-of-liverpool/production.json")
    )
    assert render.validate(production) == ()
    written = score.build(production=production)
    assert written["bpm"] == 104
    baseline = deepcopy(written)
    for line in baseline["lines"]:
        for syllable in line["syl"]:
            syllable["interpretation"].pop("late", None)

    adjusted, original = perform.linger(written), perform.linger(baseline)
    changed = {
        (new["i"], a["word"])
        for new, old in zip(adjusted["lines"], original["lines"], strict=True)
        for a, b in zip(new["syl"], old["syl"], strict=True)
        if a["d"] != b["d"]
    }
    assert changed == {(0, "ing"), (0, "Stage"), (24, "rick"), (24, "Street")}
    nuclei = [g for g in perform.segments(adjusted) if g["role"] == "nuc"]
    assert {g["ph"] for g in nuclei if "glide_advance_ms" in g} == {"AY"}
    assert all(g["glide_advance_ms"] == 50 for g in nuclei if g["ph"] == "AY")


def test_shared_timeline_tracks_tempo_and_performed_word_occurrences():
    from concert.band import arrange
    from concert.performance import perform, score
    from concert.performance.production import Production

    def resolve(bpm, late=None):
        production = Production.load()
        written = score.build(bpm=bpm, production=production, include_coordinates=True)
        sung = perform.linger(written, late=late)
        segments = perform.segments(sung)
        cues = production.data("cues")
        cues["cues"] |= {
            "downbeat": {"at": "4:0"},
            "first": {"word": "the", "occurrence": 1, "edge": "onset"},
            "second": {"word": "the", "occurrence": 2, "edge": "end"},
            "fixed": {"elapsed_seconds": 4.0},
        }
        timeline = perform.production_timeline(
            written, segments, cues, part=production.vocal_part
        )
        return timeline, written, arrange.from_score(written)

    original, written, band = resolve(69)
    slower, slow_score, slow_band = resolve(60)
    delayed, _, _ = resolve(69, {(0, 4): 0.1})

    assert original["origin"] == 0
    assert original["duration"] == written["total"] == band.duration
    assert slower["duration"] > original["duration"]
    assert slower["cues"]["fixed"] == original["cues"]["fixed"] == 4
    assert slower["cues"]["downbeat"] > original["cues"]["downbeat"]
    assert round(original["cues"]["downbeat"], 4) == written["lines"][0]["syl"][3]["t"]
    assert round(slower["cues"]["downbeat"], 4) == slow_score["lines"][0]["syl"][3]["t"]
    assert slow_band.harp[26][0] - band.harp[26][0] == pytest.approx(
        slower["cues"]["downbeat"] - original["cues"]["downbeat"], abs=0.0001
    )
    for cue in ("interlude", "outro", "ghost-line", "fade-start", "fade-end"):
        assert slower["cues"][cue] == pytest.approx(original["cues"][cue] * 69 / 60)
    assert slow_band.harp[0][0] > band.harp[0][0]
    assert slow_band.whistle[0][0]["t"] > band.whistle[0][0]["t"]
    assert slow_band.whistle[1][0]["t"] > band.whistle[1][0]["t"]
    assert delayed["cues"]["downbeat"] == original["cues"]["downbeat"]
    assert delayed["cues"]["first"] > original["cues"]["first"]
    assert delayed["cues"]["second"] == original["cues"]["second"]
    first, second, *_ = [word for word in original["words"] if word["w"] == "the"]
    assert original["cues"]["first"] == first["t0"]
    assert original["cues"]["second"] == second["t1"]
    assert original["cues"]["second"] > original["cues"]["first"]


def test_perform_selects_the_declared_inputs_without_a_film(tmp_path, plan_shapes):
    from concert.performance import perform

    (tmp_path / "example.abc").write_text(
        "X:1\nT:An example\nM:2/4\nL:1/4\nQ:1/4=60\n"
        'V:V name="Voice"\nK:C\n[V:V]\nC D |\nw: go go\n'
    )
    (tmp_path / "lexicon.txt").write_text("go G GOAT1\n")
    accent = json.loads(Path(ROOT, "accents/irish-performance.json").read_text())
    accent["vowels"]["GOAT"] = ["OW"]
    (tmp_path / "accent.json").write_text(json.dumps(accent))
    (tmp_path / "interpretation.json").write_text(
        json.dumps(
            {
                "colour": {"plain": [0.42, 0.32]},
                "phrases": [
                    {
                        "start": "1:0",
                        "verse": "v1",
                        "mood": "plain",
                        "colour": "plain",
                        "dynamics": [0.4, 0.4],
                        "arc": [0.4, 0.5, 0.4, 0.5, 0, 0],
                        "tempo": {
                            "pickup": 0,
                            "pickup_stretch": 1,
                            "body_stretch": 1,
                            "final_stretch": 1.5,
                        },
                        "syllables": {"1:1": {"late": 0.12}},
                    }
                ],
            }
        )
    )
    (tmp_path / "cues.json").write_text(
        '{"second": {"word": "go", "occurrence": 2, "edge": "onset"}}'
    )
    production = tmp_path / "production.json"
    production.write_text(
        json.dumps(
            {
                "audio": {
                    "score": "example.abc",
                    "voice_part": "Voice",
                    "lexicon": "lexicon.txt",
                    "accent": "accent.json",
                    "singer": "baritone",
                    "transpose": -2,
                    "performance": "interpretation.json",
                    "cues": "cues.json",
                }
            }
        )
    )
    out = tmp_path / "out"
    plan_shapes(out, "baritone")

    perform.main(["--production", str(production), "--out", str(out), "--strict"])

    score = json.loads((out / "score.json").read_text())
    timing = json.loads((out / "production-timeline.json").read_text())
    first, second = score["lines"][0]["syl"]
    assert json.loads((out / "reductions.json").read_text()) == []
    assert json.loads((out / "plan-check.json").read_text()) == []
    assert score["singer"] == "baritone"
    assert score["transpose"] == -2
    assert first["notes"][0]["midi"] == 60
    assert second["ph"] == ["G", "OW"]
    assert second["notes"][0]["d"] == 1.5
    assert timing["duration"] == 2.5
    assert timing["cues"]["second"] == timing["words"][1]["t0"]
    assert timing["cues"]["second"] > 1
    assert {f.name for f in out.iterdir()} == {
        "score.json",
        "perf.json",
        "production-timeline.json",
        "reductions.json",
        "plan-check.json",
        "baritone",
    }


@pytest.mark.parametrize("strict", [False, True])
def test_preflight_reports_infeasible_score(tmp_path, plan_shapes, strict):
    production = tmp_path / "songs" / "row-home" / "production.json"
    copytree(Path(ROOT, "songs", "row-home"), production.parent)
    score = production.with_name("score.abc")
    score.write_text(score.read_text().replace("1/4=90", "1/4=1200"))
    out = tmp_path / "out"
    plan_shapes(out, "baritone")

    result = subprocess.run(
        [
            sys.executable,
            "-c",
            "from concert.performance.perform import main; main()",
            "--production",
            str(production),
            "--out",
            str(out),
            "--resource-path",
            str(tmp_path),
            *(["--strict"] if strict else []),
        ],
        cwd=tmp_path,
        env=dict(os.environ, BIDE_LEGATO="{}"),
        check=False,
        capture_output=True,
        text=True,
    )
    assert result.returncode == int(strict), result.stderr
    assert "Preflight" in result.stderr
    assert "change-timing" in result.stderr
    shortfalls = json.loads((out / "plan-check.json").read_text())
    assert {row["line"] for row in shortfalls} == {0, 1}
    assert any(row["attempts"] for row in shortfalls)
    assert all(row["deficits"] and row["reason"] for row in shortfalls)
    assert all(row["remedies"][-1]["requires_consent"] for row in shortfalls)
    assert (out / "perf.json").exists() is not strict


def test_danny_boy_uses_the_full_vowel_in_and_down(tmp_path, plan_shapes):
    from concert.performance import perform

    plan_shapes(tmp_path, "female")
    perform.main(["--out", str(tmp_path)])
    perf = json.loads((tmp_path / "perf.json").read_text())
    assert (
        next(
            g["ph"]
            for g in perf["segs"]
            if g["line"] == 1 and g["syl"] == 4 and g["role"] == "nuc"
        )
        == "AE"
    )


def test_written_audition_reaches_both_ends_of_a_continuous_slide(
    tmp_path, plan_shapes
):
    plan_shapes(tmp_path, "baritone")
    production = Path(ROOT, "songs/voice-audition/baritone-range.json")
    result = subprocess.run(
        ["concert-perform", "--production", str(production), "--out", str(tmp_path)],
        text=True,
        capture_output=True,
        check=False,
    )
    assert result.returncode == 0, result.stderr
    score = json.loads((tmp_path / "score.json").read_text())
    perf = json.loads((tmp_path / "perf.json").read_text())
    line = score["lines"][6]
    duration = line["t1"] - line["t0"]
    contour = [
        perf["f0"][round((line["t0"] + duration * fraction) * perf["cr"])]
        for fraction in (0.1, 0.3, 0.5, 0.7, 0.9)
    ]
    assert contour[0] == pytest.approx(110)
    assert contour[-1] == pytest.approx(440)
    assert all(a < b for a, b in pairwise(contour))
