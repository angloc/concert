"""Mix short real PCM inputs without reading the project's build directory."""

import array
import json
import math
import subprocess
import sys
import wave

import pytest

from concert.band.dsp import SR
from concert.mix import mix


def write_tone(path, rate, channels, peak):
    """Write a tone with quiet edges and a short strong attack."""
    samples = array.array("h")
    for i in range(int(0.8 * rate)):
        t = i / rate
        amplitude = peak if 0.24 < t < 0.28 else 0.03 * peak
        sample = round(32767 * amplitude * math.sin(2 * math.pi * 270 * t))
        samples.extend([sample] * channels)
    with wave.open(str(path), "wb") as audio:
        audio.setparams((channels, 2, rate, 0, "NONE", ""))
        audio.writeframes(samples.tobytes())


def test_mix_short_stems(tmp_path):
    inputs = tmp_path / "inputs"
    inputs.mkdir()
    voice = inputs / "voice.wav"
    write_tone(voice, 22050, 2, 0.8)
    for name in ("harp", "strings", "whistle", "other"):
        write_tone(inputs / f"stem_{name}.wav", SR, 2, 0 if name == "whistle" else 0.2)
    out = tmp_path / "mix.wav"
    report = mix.run(
        str(voice),
        str(out),
        build=inputs,
        duration=0.8,
        ghost_on=0.25,
        fade=(0.65, 0.75),
        target=-10,
    )
    assert report["clipped"] == 0
    assert report["true_peak_dbtp"] <= -1.0
    assert report["duck_max_db"] < 0
    assert not (tmp_path / "mix.wav.voice.wav").exists()
    with wave.open(str(out), "rb") as audio:
        assert (audio.getnchannels(), audio.getframerate(), audio.getnframes()) == (
            2,
            SR,
            int(0.8 * SR),
        )
        assert any(audio.readframes(int(0.75 * SR)))
        assert not any(audio.readframes(audio.getnframes()))


@pytest.mark.parametrize("instrument", ["harp", "guitar", "bodhran"])
def test_band_only_mix_uses_its_own_build_directory(tmp_path, instrument):
    stems = {"harp", "strings", "whistle", "other", instrument}
    for name in stems:
        write_tone(
            tmp_path / f"stem_{name}.wav", SR, 2, 0.1 if name == instrument else 0
        )
    out = tmp_path / "band.wav"
    report = mix.run("", str(out), True, build=tmp_path, duration=0.8)

    assert report["clipped"] == 0
    assert "voice_in_lufs" not in report
    with wave.open(str(out), "rb") as audio:
        assert audio.getnframes() == int(0.8 * SR)
        assert any(audio.readframes(audio.getnframes()))


def test_production_places_and_raises_the_dry_band(tmp_path):
    build = tmp_path / "build"
    build.mkdir()
    for name in ("harp", "strings", "whistle", "other", "guitar"):
        write_tone(build / f"stem_{name}.wav", SR, 2, 0.1 if name == "guitar" else 0)
    (build / "production-timeline.json").write_text(
        json.dumps({"duration": 0.8, "cues": {}})
    )
    (build / "score.json").write_text(
        json.dumps(
            {"mix": {"room": False, "band_db": 3, "stage_degrees": {"guitar": -90}}}
        )
    )

    command = [
        sys.executable,
        "-c",
        "from pathlib import Path; from concert.mix import mix; mix.ROOT = str(Path.cwd()); mix.main()",
        "--band-only",
    ]
    levels = []
    for options in ([], ["--band", "0"]):
        subprocess.run(command + options, cwd=tmp_path, check=True, capture_output=True)
        with wave.open(str(build / "mix.wav"), "rb") as audio:
            samples = array.array("h", audio.readframes(audio.getnframes()))
        left, right = samples[::2], samples[1::2]
        assert max(abs(sample) for sample in right) <= 1
        levels.append(sum(sample**2 for sample in left))
    assert levels[0] / levels[1] == pytest.approx(10 ** (3 / 10), rel=0.01)
