"""Render a voice excerpt with the public stage command and the fitted singer."""

import json
import os
import shutil
import subprocess
import wave

from concert.voice import sing


def test_sing_selected_lines_with_release_and_articulation_options(tmp_path):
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
            shutil.which("concert-sing"),
            "--lines",
            "0,3",
            "--singer",
            "female",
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
        assert voice.getnframes() > 8 * sing.SR
        assert any(voice.readframes(voice.getnframes()))
