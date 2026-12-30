"""Render a voice excerpt with the public stage command and the fitted singer."""

import json
import os
import shutil
import subprocess
import sys
import wave

import pytest

from concert.voice import sing


@pytest.mark.parametrize(
    ("selection", "duration"),
    [
        (["--lines", "0,0", "--singer", "baritone"], None),
        (["--all", "--persona"], 10),
    ],
)
def test_sing_with_release_and_articulation_options(tmp_path, selection, duration):
    # Keep the saved performance and fitted shapes independent of checkout builds.
    shutil.unpack_archive(
        "tests/fixtures/parity/audio.tar.xz", tmp_path / "build", filter="data"
    )
    out = tmp_path / "voice.wav"
    legato = {
        "release": True,
        "artic": True,
        "tail": True,
        "fit": True,
        "finalrel": True,
    }
    subprocess.run(
        [
            sys.executable,
            "-c",
            "from concert.voice import shapes, sing; shapes.ROOT = sing.ROOT = '.'; sing.main()",
            *selection,
            "--xpose",
            "5",
            "--out",
            str(out),
        ],
        cwd=tmp_path,
        env=dict(os.environ, BIDE_LEGATO=json.dumps(legato)),
        check=True,
        capture_output=True,
    )
    with wave.open(str(out), "rb") as voice:
        assert (voice.getnchannels(), voice.getframerate()) == (1, sing.SR)
        if duration is None:
            assert 4 * sing.SR < voice.getnframes() < 10 * sing.SR
        else:
            assert voice.getnframes() == duration * sing.SR
        assert any(voice.readframes(voice.getnframes()))


@pytest.mark.parametrize(
    ("options", "diagnostic"),
    [
        (["--audition-scale", "2"], "--audition-scale requires --audition-rule"),
        (["--production", "test.json"], "--production requires --audition-rule"),
        (
            ["--audition-rule", "high_loud", "--lines", "0,1"],
            "requires one zero-based line",
        ),
    ],
)
def test_sing_rejects_incompatible_audition_options(tmp_path, options, diagnostic):
    out = tmp_path / "voice.wav"
    result = subprocess.run(
        [shutil.which("concert-sing"), *options, "--out", str(out)],
        cwd=tmp_path,
        env=dict(os.environ),
        check=False,
        capture_output=True,
        text=True,
    )
    assert result.returncode == 2
    assert diagnostic in result.stderr
    assert not out.exists()
