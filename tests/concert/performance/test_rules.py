"""Score-driven interpretation through the production entry point."""

import json
import wave
from pathlib import Path

import pytest

from concert import ROOT
from concert.performance import perform, score
from concert.performance.production import Production


@pytest.fixture
def rule_production(tmp_path):
    source = Production.load(Path(ROOT, "songs", "row-home", "production.json"))
    path = tmp_path / "production.json"
    definition = json.loads((source.folder / "production.json").read_text())
    definition.update(
        song="./song.json", arrangement=str(source.documents["arrangement"])
    )
    path.write_text(json.dumps(definition))
    (tmp_path / "song.json").write_text(
        json.dumps(
            {
                "score": "score.abc",
                "performance": "performance.json",
                "lexicon": str(source.path("lexicon")),
                "cues": str(source.path("cues")),
            }
        )
    )

    def load(*, dynamic="p", weights=None, override=None):
        (tmp_path / "score.abc").write_text(
            source.path("score")
            .read_text()
            .replace("E F G", f"!{dynamic}!!<(!E F/2 !<)!!breath!G3/2")
            .replace("Row row home", "Row, row home")
        )
        settings = source.data("performance")
        settings["rules"] = {"weights": weights or {}}
        settings["mood_presets"] = {
            "calm": {"colour": "dark", "weights": {"phrase_arch": 0.5}},
        }
        settings["colour"]["dark"] = [0.3, 0.5]
        for phrase in settings["phrases"]:
            for key in ("arc", "colour", "dynamics", "tempo"):
                phrase.pop(key, None)
        settings["phrases"][0]["preset"] = "calm"
        if override is not None:
            settings["phrases"][0]["arc"] = {"end": override}
        (tmp_path / "performance.json").write_text(json.dumps(settings))
        return Production.load(path)

    return load


def test_rule_weights_and_written_marks_shape_a_second_song(rule_production):
    plain = score.build(production=rule_production())
    louder = score.build(production=rule_production(dynamic="f"))
    line = plain["lines"][0]
    assert line["color"] == "dark"
    assert louder["lines"][0]["arc"][1] > line["arc"][1]
    assert plain == score.build(production=rule_production())

    for name, index in (
        ("final_ritard", 2),
        ("punctuation", 0),
        ("duration_contrast", 1),
    ):
        zero = score.build(production=rule_production(weights={name: 0}))
        original = line["syl"][index]["d"]
        changed = zero["lines"][0]["syl"][index]["d"]
        assert original != changed, name
        assert zero["total"] == pytest.approx(zero["tempo"]["times"][-1], abs=0.0001)

    fixed = score.build(production=rule_production(override=0.33))
    assert fixed["lines"][0]["arc"][2] == 0.33
    assert fixed["rule_report"]["remaining"] == 1


@pytest.mark.parametrize("name,track", [("high_loud", "db"), ("melodic_charge", "db")])
def test_rule_weights_reach_the_voice_tracks(rule_production, name, track):
    def plan(weight):
        production = rule_production(weights={name: weight})
        planned = perform.linger(score.build(production=production))
        segments = perform.segments(
            planned, lex=production.lexicon, accent=production.accent
        )
        return perform.tracks(planned, segments)

    assert plan(0)[track] != plan(2)[track]


def test_audition_renders_three_versions_at_a_common_gain(
    tmp_path, rule_production, plan_shapes
):
    from concert.voice.sing import audition

    rule_production()
    plans = tmp_path / "plans"
    plan_shapes(plans, "baritone")
    out = tmp_path / "row.wav"
    audition(tmp_path / "production.json", "high_loud", 0, out, plans, exaggeration=5)

    def samples(scale):
        with wave.open(str(tmp_path / f"row-{scale}x.wav")) as rendered:
            assert rendered.getnchannels() == 1
            return rendered.readframes(rendered.getnframes())

    assert len({samples(scale) for scale in (0, 1, 5)}) == 3
