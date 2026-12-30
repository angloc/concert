"""Check FLAC output by decoding with the independent capture toolchain."""

import hashlib
import math
import os
import random
import subprocess
import wave

import imageio_ffmpeg
import pytest

from concert_tools import flac
from concert_tools.wav import SR, write_wav


def decode(encoded, tmp_path):
    """Read stereo PCM using the independent decoder."""
    return subprocess.run(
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

    decoded = decode(encoded, tmp_path)
    with wave.open(str(wav), "rb") as source:
        original = source.readframes(count)
    assert len(decoded) == len(original)
    assert report["md5"] == hashlib.md5(decoded).hexdigest()
    assert (decoded != original) == requantise
    assert (report["noise_dbfs"] is not None) == requantise


def test_lossless_transient_after_the_first_128_frames(tmp_path):
    source = tmp_path / "transient.wav"
    encoded = tmp_path / "transient.flac"
    frame = 4096
    silence = [0] * (128 * frame)
    noise = random.Random(17)
    left = silence + [noise.uniform(-0.99, 0.99) for _ in range(frame + 25)]
    right = silence + [noise.uniform(-0.99, 0.99) for _ in range(frame + 25)]
    write_wav(str(source), [left, right])
    flac.encode(str(source), str(encoded), lossy=False)

    with wave.open(str(source), "rb") as wav:
        assert decode(encoded, tmp_path) == wav.readframes(wav.getnframes())
