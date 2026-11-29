"""Render a voice excerpt with the public stage command and the fitted singer."""

import json
import os
import shutil
import subprocess
import wave

from concert.voice import sing


def test_sing_selected_lines_with_release_and_diphthong_options(tmp_path):
    out = tmp_path / "voice.wav"
    legato = {
        "release": True,
        "relcoda": True,
        "diphhold": True,
        "tailglide": True,
        "artic": True,
        "tail": True,
        "fit": True,
        "pricefront": 0.35,
        "finalrel": True,
        "finalburst": 5,
        "siblip": 0.7,
        "fricrel": 1,
        "frlp": 8000,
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
