"""Exercise external resource lookup and the shipped ensemble definition."""

import json
from pathlib import Path

import pytest

from concert import ROOT
from concert.performance import score
from concert.performance.production import Production


def write(path, data):
    """Write a local JSON definition."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data))
    return path


def test_external_named_production(tmp_path):
    """Search ordered resource roots and resolve explicit files at their declaration."""
    cli = tmp_path / "cli"
    env = tmp_path / "env"
    song = write(
        env / "songs/demo/song.json",
        {
            "score": "music.abc",
            "lexicon": "words.txt",
            "performance": "interpretation.json",
            "cues": "cues.json",
            "sections": {"refrain": [{"mood": "chorus"}]},
        },
    )
    write(
        env / "songs/demo/arrangements/band.json",
        {
            "score": "../band.abc",
            "cast": {"fiddler": {"part": "Fiddle", "sections": ["refrain"]}},
        },
    )
    accent = write(cli / "accents/irish.json", {})
    write(env / "accents/irish.json", {"shadowed": True})
    instrument = write(tmp_path / "models/fiddle.json", {"family": "bowed"})
    data = {
        "song": "demo",
        "arrangement": "band",
        "cast": {
            "lead": {"voice": "baritone", "accent": "irish", "part": "Voice"},
            "fiddler": {"instrument": "./models/fiddle.json", "stage_degrees": -38},
        },
    }
    path = write(tmp_path / "production.json", data)
    production = Production.load(
        path, resource_paths=[cli], environ={"CONCERT_PATH": str(env)}
    )
    assert production.path("score") == song.with_name("music.abc")
    assert production.path("arrangement") == song.with_name("band.abc")
    assert production.path("accent") == accent
    assert production.cast["fiddler"]["sections"] == ["refrain"]
    assert Path(production.cast["fiddler"]["instrument"]) == instrument
    data["cast"]["fiddler"]["sections"] = ["wrong"]
    write(path, data)
    with pytest.raises(ValueError, match="wrong.*refrain"):
        Production.load(path, resource_paths=[cli, env])


def test_wild_rover_cast_shares_the_clock():
    """Select all four refrains for the choir and preserve one backing clock."""
    from concert.performance.render import section_windows
    from concert.tempo import TempoMap

    production = Production.load(Path(ROOT, "songs/wild-rover/ensemble.json"))
    lead = score.build(production=production)
    spans = section_windows(production, lead, ["refrain"])
    assert len(spans) == 4
    assert spans[0][0] == lead["lines"][4]["t0"]
    assert spans[-1][1] == lead["lines"][-1]["t1"]
    for name in ("second", "middle", "low"):
        backing = score.build(
            production=production.for_voice(name),
            shared_clock=TempoMap(**lead["tempo"]),
        )
        assert backing["tempo"] == lead["tempo"]
        assert backing["total"] == lead["total"]


def test_check_rejects_an_invalid_backing_part(tmp_path):
    """Find cast errors before running voice synthesis."""
    from concert.performance.cli import main

    source = Path(ROOT, "songs/wild-rover/ensemble.json")
    data = json.loads(source.read_text())
    data["cast"]["low"]["part"] = "Missing bass part"
    path = write(tmp_path / "bad.json", data)
    with pytest.raises(SystemExit, match="1"):
        main(["check", str(path)])


def test_seeded_variation_is_local_to_the_singer():
    """Repeat a singer's variation independently of another singer's seed."""
    from copy import deepcopy

    from concert.performance.perform import vary_singer

    production = Production.load(Path(ROOT, "songs/wild-rover/ensemble.json"))
    original = score.build(production=production)
    first, second, repeated = (deepcopy(original) for _ in range(3))
    vary_singer(first, production.cast["lead"]["variation"])
    vary_singer(second, production.cast["second"]["variation"])
    vary_singer(repeated, production.cast["lead"]["variation"])
    assert first == repeated
    assert first != second
    assert first["lines"][0]["t0"] == original["lines"][0]["t0"]
    assert first["lines"][0]["t1"] == original["lines"][0]["t1"]


def test_external_ensemble_renders_named_players_in_their_section(
    tmp_path, plan_shapes
):
    """Render a backing singer and harpist only in the later named section."""
    import shutil
    import wave

    from concert.band.dsp import SR
    from concert.performance.cli import main

    resources = tmp_path / "resources"
    song = resources / "songs" / "accent-probe"
    shutil.copytree(Path(ROOT, "songs/row-home"), song)
    definition = song / "song.json"
    data = json.loads(definition.read_text())
    data["sections"] = {"last-verse": [["4:0", "4:0@end"]]}
    write(definition, data)
    music = song / data["score"]
    music.write_text(
        music.read_text().replace("1/4=90", "1/4=360").replace("Row", "Love")
    )
    with (song / data["lexicon"]).open("a") as lexicon:
        lexicon.write("\nlove L STRUT1 V\n")
    accent = json.loads(Path(ROOT, "accents/irish.json").read_text())
    accent.update(rhotic=False)
    accent["vowels"]["STRUT"] = ["UH"]
    accent_path = write(resources / "accents/scouse-probe.json", accent)
    instrument = json.loads(Path(ROOT, "instruments/lever-harp/model.json").read_text())
    instrument["tuning_cents"] += 8
    write(resources / "instruments/audition-harp/model.json", instrument)
    path = write(
        tmp_path / "production.json",
        {
            "song": "accent-probe",
            "arrangement": "band",
            "mix": {"room": False},
            "cast": {
                "lead": {
                    "voice": "baritone",
                    "accent": "scouse-probe",
                    "part": "Voice",
                },
                "answer": {
                    "voice": "baritone",
                    "accent": "scouse-probe",
                    "part": "Voice",
                    "sections": ["last-verse"],
                    "stage_degrees": 35,
                },
                "harpist": {
                    "instrument": "audition-harp",
                    "part": "Harp",
                    "sections": ["last-verse"],
                    "stage_degrees": -35,
                },
            },
        },
    )
    build = tmp_path / "build"
    plan_shapes(build, "baritone")
    plan_shapes(build / "cast/answer", "baritone")
    main(["check", str(path), "--resource-path", str(resources)])
    main(
        ["render", str(path), "--build", str(build), "--resource-path", str(resources)]
    )
    played = json.loads((build / "score.json").read_text())
    assert played["lines"][0]["syl"][0]["ph"] == ["L", "UH", "V"]
    cut = int(played["lines"][0]["t1"] * SR)
    for name in ("stem_voice_answer.wav", "stem_harp_harpist.wav"):
        with wave.open(str(build / name), "rb") as track:
            assert not any(track.readframes(cut))
            assert any(track.readframes(track.getnframes()))
    stage = json.loads((build / "mix-stage.json").read_text())
    assert stage["angles"] == {"harp_harpist": -35, "voice_answer": 35}
    assert json.loads((build / "report.json").read_text())["clipped"] == 0

    stems = {track.name: track.read_bytes() for track in build.glob("stem_*.wav")}
    master = (build / "mix.wav").read_bytes()
    production = json.loads(path.read_text())
    production["cast"]["answer"]["stage_degrees"] = -15
    write(path, production)
    main(["remix", "--build", str(build)])
    stage = json.loads((build / "mix-stage.json").read_text())
    assert stage["angles"]["voice_answer"] == -15
    assert {
        track.name: track.read_bytes() for track in build.glob("stem_*.wav")
    } == stems
    assert (build / "mix.wav").read_bytes() != master
    output = tmp_path / "external.flac"
    main(["export", "--build", str(build), "--out", str(output)])
    assert output.read_bytes().startswith(b"fLaC")
    audition_build = tmp_path / "audition"
    plan_shapes(audition_build, "baritone")
    plan_shapes(audition_build / "cast/answer", "baritone")
    audition_wav = tmp_path / "phrase.wav"
    main(
        [
            "audition",
            str(path),
            "--resource-path",
            str(resources),
            "--build",
            str(audition_build),
            "--from-render",
            str(build),
            "--line",
            "2",
            "--out",
            str(audition_wav),
        ]
    )
    listened = json.loads((audition_build / "audition.json").read_text())
    assert "stem_voice_answer.wav" in listened["reused_stems"]
    assert "stem_harp_harpist.wav" in listened["reused_stems"]
    assert {
        track.name: track.read_bytes() for track in build.glob("stem_*.wav")
    } == stems
    with wave.open(str(audition_wav), "rb") as wav:
        assert wav.getnchannels() == 2
        assert any(wav.readframes(wav.getnframes()))

    accent["vowels"]["STRUT"] = ["AH"]
    write(accent_path, accent)
    with pytest.raises(SystemExit, match="1"):
        main(["remix", "--build", str(build)])
    accent["vowels"]["STRUT"] = ["UH"]
    write(accent_path, accent)
    production["cast"]["answer"]["offset_ms"] = 10
    write(path, production)
    with pytest.raises(SystemExit, match="1"):
        main(["remix", "--build", str(build)])


def test_voice_profile_geometry_reaches_the_tract_solver():
    from concert.diction import singer
    from concert.voice.tract import NEUTRAL, areas

    profile = singer.describe("tenor")
    contour = singer.load("tenor")["tract_contour"]
    assert contour == profile.tract_contour
    baseline, _ = areas(NEUTRAL)
    shaped, _ = areas(NEUTRAL, contour=contour)
    assert shaped != baseline


def test_versioned_cues_share_score_coordinates_and_quarter_note_units(
    tmp_path, plan_shapes
):
    import shutil

    from concert.performance import perform, render
    from concert.score.check import PitchRange, check_score

    song = tmp_path / "row-home"
    shutil.copytree(Path(ROOT, "songs/row-home"), song)
    path = song / "production.json"
    definition = json.loads(path.read_text())
    write(path, definition | {"format_version": 1, "song": "./song.json"})
    build = tmp_path / "build"
    plan_shapes(build, "baritone")
    args = ["--production", str(path), "--out", str(build)]
    word_cue = {"word": "row", "occurrence": 2, "edge": "onset"}
    write(
        song / "cues.json",
        {"interlude": {"beat": ["interlude", 0]}, "second-row": word_cue},
    )
    perform.main(args)
    original = json.loads((build / "production-timeline.json").read_text())
    production = Production.load(path)
    diagnostics = check_score(
        production.score,
        production.lexicon,
        production.accent,
        ranges={"Voice": PitchRange(0, 0)},
    )
    sounding = next(d for d in diagnostics if d.code == "out-of-range")
    assert sounding.position.anchor in str(sounding)

    cues = {
        "interlude": {"section": "interlude"},
        "inside-interlude": {"section": "interlude", "offset_quarters": "1/2"},
        "written-interlude": {"at": "3:1/2"},
        "first-note": {"at": sounding.position.anchor},
        "elapsed": {"elapsed_seconds": 1.25},
        "second-row": word_cue,
    }
    write(song / "cues.json", {"format_version": 1, "cues": cues})
    perform.main(args)
    updated = json.loads((build / "production-timeline.json").read_text())
    assert updated["cues"]["interlude"] == original["cues"]["interlude"]
    assert updated["cues"]["second-row"] == original["cues"]["second-row"]
    assert updated["cues"]["inside-interlude"] == updated["cues"]["written-interlude"]
    assert updated["cues"]["first-note"] == 2
    assert updated["cues"]["elapsed"] == 1.25
    cues["first-note"] = {"at": "99:0"}
    write(song / "cues.json", {"format_version": 1, "cues": cues})
    with pytest.raises(ValueError, match="Cue 'first-note'.*unknown bar.*99:0"):
        render.validate(Production.load(path))


def test_ensemble_cues_follow_the_arrangement_melody():
    from concert.performance import perform, score

    production = Production.load(Path(ROOT, "songs/wild-rover/ensemble.json"))
    written = score.build(production=production, include_coordinates=True)
    cues = perform.musical_cues(written, production.data("cues"), production.vocal_part)
    assert [cues[f"chorus-{verse}"] for verse in range(1, 5)] == [
        23.33613961398203,
        66.71840608643075,
        110.11998491363292,
        153.50724955667116,
    ]


def test_check_reports_resources_and_source_diagnostics(tmp_path, capsys):
    """Report errors and musical advisories before creating audio files."""
    from concert.performance.cli import main

    song = tmp_path / "song"
    write(
        song / "song.json",
        {
            "score": "score.abc",
            "lexicon": "lexicon.txt",
            "performance": "performance.json",
            "cues": "cues.json",
        },
    )
    (song / "score.abc").write_text(
        "%abc-2.1\nX:1\nT:Night Light\nM:4/4\nL:1/4\nQ:1/4=100\n"
        'V:V name="Voice"\nK:C\n[V:V]\nE2 ^F2 | G2 C2 |]\nw: Stars light our way\n'
    )
    (song / "lexicon.txt").write_text(
        "stars S T START1 Z\nlight L PRICE1 T\nour MOUTH1 R\nway W FACE1\n"
    )
    write(
        song / "performance.json",
        {
            "format_version": 1,
            "rules": {},
            "colour": {"plain": [0.42, 0.32]},
            "mood_presets": {"plain": {"colour": "plain"}},
            "phrases": [{"start": "1:0", "verse": 1, "mood": "plain"}],
        },
    )
    cues = {
        "format_version": 1,
        "cues": {"light/on": {"word": "moon", "occurrence": 1, "edge": "onset"}},
    }
    write(song / "cues.json", cues)
    data = {
        "format_version": 1,
        "song": "./song/song.json",
        "cast": {"lead": {"voice": "baritone", "accent": "irish", "part": "Voice"}},
        "mix": {"rom": False},
    }
    path = write(tmp_path / "production.json", data)
    command = ["check", str(path), "--json"]

    with pytest.raises(SystemExit, match="1"):
        main(command)
    report = json.loads(capsys.readouterr().out)
    assert report["format_version"] == 1
    typo = report["diagnostics"][0]
    assert (typo["file"], typo["field"], typo["severity"]) == (
        str(path),
        "/mix/rom",
        "error",
    )

    data["mix"] = {"room": False}
    write(path, data)
    with pytest.raises(SystemExit, match="1"):
        main(command)
    report = json.loads(capsys.readouterr().out)
    reference = next(d for d in report["diagnostics"] if d["severity"] == "error")
    assert (reference["code"], reference["file"], reference["field"]) == (
        "invalid-cue",
        str(song / "cues.json"),
        "/cues/light~1on/word",
    )
    assert "moon" in reference["message"]

    data["mix"]["room_change"] = {"cue": "missing"}
    write(path, data)
    cues["cues"]["light/on"]["word"] = "light"
    write(song / "cues.json", cues)
    with pytest.raises(SystemExit, match="1"):
        main(command)
    report = json.loads(capsys.readouterr().out)
    reference = next(d for d in report["diagnostics"] if d["severity"] == "error")
    assert (reference["code"], reference["file"], reference["field"]) == (
        "invalid-mix-cue",
        str(path),
        "/mix/room_change/cue",
    )

    del data["mix"]["room_change"]
    write(path, data)
    main(command)
    report = json.loads(capsys.readouterr().out)
    assert report["ok"]
    assert report["resources"]["song"] == str(song / "song.json")
    assert report["cast"]["lead"]["part"] == "Voice"
    assert report["cast"]["lead"]["voice"].endswith("singers/baritone/profile.json")
    advice = next(d for d in report["diagnostics"] if d["code"] == "out-of-key")
    assert (advice["file"], advice["part"], advice["position"]) == (
        str(song / "score.abc"),
        "Voice",
        "1:2",
    )
    assert not (tmp_path / "build").exists()

    main(["check", str(path)])
    output = capsys.readouterr().out
    assert "out-of-key" in output
    assert "Resources" in output
    assert "Cast" in output


@pytest.mark.parametrize(
    ("settings", "field"),
    [
        ({"body_scale": 0}, "/body_scale"),
        (
            {"bow": {"player": {"finger_transition": -1}}},
            "/bow/player/finger_transition",
        ),
        ({"bow": {"filter": {"brightnes": 1}}}, "/bow/filter/brightnes"),
        (
            {
                "bow": {
                    "register_voicing": {
                        "start_hz": 110,
                        "width_hz": 86,
                        "distance_reduction": 1,
                        "brightness_boost": 1.25,
                    }
                }
            },
            "/bow/register_voicing/distance_reduction",
        ),
    ],
)
def test_versioned_bowed_instrument_settings(tmp_path, settings, field):
    """Report invalid bowed settings at their declaring field."""
    from concert.performance.authoring import InputError

    profile = write(
        tmp_path / "model.json",
        {
            "format_version": 1,
            "family": "bowed",
            "body": "cello",
            "pitch_range_midi": [28, 67],
            **settings,
        },
    )
    definition = write(
        tmp_path / "production.json",
        {"audio": {"instruments": {"Strings": "model.json"}}},
    )
    with pytest.raises(InputError) as error:
        Production.load(definition).instrument("Strings")
    assert (error.value.file, error.value.field) == (profile, field)
