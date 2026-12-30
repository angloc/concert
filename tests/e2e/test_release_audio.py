"""Verify packaged lossless audio against its source mix."""

import hashlib
import os
import subprocess
import wave
from pathlib import Path

import imageio_ffmpeg

from concert_tools import ROOT


def test_packaged_audio_is_lossless(built, tmp_path):
    page, version = built
    audio = page.with_name(f"wild-rover_{version}.flac")
    digest = hashlib.sha256(audio.read_bytes()).hexdigest()
    checksums = audio.with_name("SHA256SUMS").read_text().splitlines()
    assert f"{digest}  {audio.name}" in checksums

    decoded = subprocess.run(
        [
            imageio_ffmpeg.get_ffmpeg_exe(),
            "-v",
            "error",
            "-xerror",
            "-i",
            str(audio),
            "-f",
            "s16le",
            "-",
        ],
        cwd=tmp_path,
        env=dict(os.environ),
        check=True,
        capture_output=True,
    ).stdout
    source = os.environ.get(
        "CONCERT_TEST_MIX", str(Path(ROOT, "build", "wild-rover.wav"))
    )
    with wave.open(source, "rb") as mix:
        assert (mix.getnchannels(), mix.getsampwidth(), mix.getframerate()) == (
            2,
            2,
            44100,
        )
        assert decoded == mix.readframes(mix.getnframes())
