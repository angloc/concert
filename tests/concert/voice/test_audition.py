"""Verify that the listening page preserves dynamic differences between clips."""

import array
import base64
import json
import re
import struct
import sys
import wave
from io import BytesIO
from types import SimpleNamespace

import pytest

from concert.voice import audition
from concert.voice.audition import Clip, listening_page


def test_offline_clips_keep_a_shared_level_and_display_findings():
    sections = [
        (
            "voice",
            "Common passages",
            "Formants within tolerance.",
            (
                Clip("Soft", array.array("d", [0.25]), ()),
                Clip(
                    "Loud",
                    array.array("d", [0.5]),
                    ("word: vowel-target",),
                    "From glen <to> glen",
                ),
            ),
        )
    ]
    page = listening_page(sections)
    sources = re.findall(r'src="data:audio/wav;base64,([^"]+)"', page)
    assert len(sources) == 2
    levels = []
    for source in sources:
        with wave.open(BytesIO(base64.b64decode(source))) as stream:
            (sample,) = struct.unpack("<h", stream.readframes(1))
            levels.append(sample)
    assert abs(2 * levels[0] - levels[1]) <= 1
    assert "word: vowel-target" in page
    assert (
        "<details><summary>Words</summary><p>From glen &lt;to&gt; glen</p></details>"
        in page
    )


def test_audition_cli_combines_both_sections_with_fit_and_preflight(
    tmp_path, monkeypatch
):
    """Use saved stages to verify the audition without fitting or synthesising again."""
    score_dir = tmp_path / "scores"
    score_dir.mkdir()
    reference = tmp_path / "render"
    voice = "baritone"
    paths = [score_dir / f"{voice}-{part}.json" for part in ("common", "range")]
    for path in paths:
        path.touch()

    paragraph = {"label": "Reference phrase", "show_words": True}
    production = SimpleNamespace(
        audio={"singer": voice}, data=lambda _: {"phrases": [paragraph]}
    )
    monkeypatch.setattr(audition.Production, "load", lambda _: production)
    calls = []

    def plan(args):
        calls.append(args)
        shapes = reference / voice / "shapes.json"
        shapes.parent.mkdir(parents=True, exist_ok=True)
        harmonics = [[500.0], [1510.0]] if "--fit" in args else [[500.0]]
        shapes.write_text(json.dumps({"AH": {"F": harmonics}}))
        (reference / "plan-check.json").write_text(
            json.dumps([{"line": 0, "word": "test", "flags": ["vowel-target"]}])
        )

    monkeypatch.setattr(audition, "AUDITIONS", score_dir)
    monkeypatch.setattr(audition.perform, "main", plan)
    monkeypatch.setattr(
        audition.singer,
        "describe",
        lambda _: SimpleNamespace(formants_hz={"AH": [500.0, 1500.0]}, tract_scale=1.0),
    )
    monkeypatch.setattr(
        audition.sing,
        "load",
        lambda *_args, **_kwargs: {"_score": {"lines": [{"text": "Test words"}]}},
    )

    def synth(lines, _config, *, singer, perf):
        assert lines == [0] and singer == voice and "AH" in perf["_shapes"]
        return [(0, 1, array.array("d", [0.25]))]

    monkeypatch.setattr(audition.sing, "render", synth)
    output = tmp_path / "pages/audition.html"
    monkeypatch.setattr(
        sys,
        "argv",
        [
            "concert-voice-auditions",
            "--singers",
            voice,
            "--out",
            str(output),
            "--build",
            str(reference),
        ],
    )
    audition.main()

    page = output.read_text()
    assert calls == [
        ["--production", str(paths[0]), "--out", str(reference), "--fit"],
        ["--production", str(paths[1]), "--out", str(reference)],
    ]
    assert "0 of 2 formants outside 5%. Largest difference 0.67%." in page
    assert "1 of 2 formants outside 5%. 1 fitted formants missing." in page
    assert page.count("test: vowel-target") == page.count("Test words") == 2
    paths[1].unlink()
    with pytest.raises(SystemExit) as error:
        audition.main()
    assert error.value.code == 2
