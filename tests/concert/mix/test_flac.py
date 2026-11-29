"""Check FLAC output by decoding with the independent capture toolchain."""

import hashlib
import math
import os
import subprocess
import wave

import imageio_ffmpeg
import pytest

from concert.band.dsp import SR, write_wav
from concert.mix import flac


@pytest.mark.parametrize("requantise", [False, True])
def test_encoded_stream_decodes(tmp_path, requantise):
    count = 16384 + 100
    left = [
        0.5 * math.sin(2 * math.pi * 440 * i / SR) if i < 8192 else 0
        for i in range(count)
    ]
    right = [v * 0.9 for v in left]
    wav = tmp_path / "source.wav"
    encoded = tmp_path / "encoded.flac"
    write_wav(str(wav), [left, right])
    report, _, _ = flac.encode(str(wav), str(encoded), lossy=requantise)

    decoded = subprocess.run(
        [
            imageio_ffmpeg.get_ffmpeg_exe(),
            "-v",
            "error",
            "-i",
            str(encoded),
            "-f",
            "s16le",
            "-",
        ],
        cwd=tmp_path,
        env=dict(os.environ),
        check=True,
        capture_output=True,
    ).stdout
    with wave.open(str(wav), "rb") as source:
        original = source.readframes(count)
    assert len(decoded) == len(original)
    assert report["md5"] == hashlib.md5(decoded).hexdigest()
    assert (decoded != original) == requantise
    assert (report["noise_dbfs"] is not None) == requantise
