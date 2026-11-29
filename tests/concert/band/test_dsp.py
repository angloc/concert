"""Checks for the band signal toolbox against known signals and file formats."""

import math
import struct
import wave

import pytest

from concert.band import dsp


def test_signal_frequency_and_spectrogram(tmp_path):
    frequency = 440
    signal = [math.sin(dsp.TAU * frequency * i / dsp.SR) for i in range(6000)]
    assert dsp.f0_estimate(signal, 435) == pytest.approx(frequency, abs=0.2)
    assert dsp.f0_estimate([0] * len(signal), 435) == 435
    assert dsp.cents(880, 440) == 1200
    assert dsp.ifft(dsp.fft(signal[:32])) == pytest.approx(signal[:32])
    assert dsp.fft([1]) == [1 + 0j]

    png = tmp_path / "spectrum.png"
    dsp.spectrogram(signal, png, w=24, h=16, n=1024, marks=[0.05])
    header = png.read_bytes()
    assert header.startswith(b"\x89PNG\r\n\x1a\n")
    assert struct.unpack(">II", header[16:24]) == (24, 16)


def test_filter_response_and_bank():
    frequency = 500
    coefs = dsp.biquad_coefs("lp", frequency)
    assert dsp.mag_db(coefs, frequency) == pytest.approx(-3.01, abs=0.01)
    assert dsp.mag_db(coefs, 5000) < -35
    with pytest.raises(ValueError, match="unknown"):
        dsp.biquad_coefs("unknown", frequency)

    modes = [(frequency, 3, 1.0, 0.25)]
    assert dsp.bank_response(modes, frequency, ch=1) == pytest.approx(0.25)
    left, right = dsp.make_bank(modes)([1.0] + [0.0] * 100)
    assert left[0] > 0
    assert right == pytest.approx([x * 0.25 for x in left])


def test_wav_clipping_and_pcm(tmp_path):
    path = str(tmp_path / "samples.wav")
    assert dsp.write_wav(path, [[0, 2, -2]], dither=False) == 2
    rate, channels, samples = dsp.read_pcm(path)
    assert (rate, channels, list(samples)) == (dsp.SR, 1, [0, 32767, -32768])

    raw = tmp_path / "samples.f32"
    dsp.save_f32(raw, [0.5, -0.25])
    assert list(dsp.load_f32(raw)) == [0.5, -0.25]


@pytest.mark.parametrize("width", [3, 4])
def test_read_wider_wav_samples(tmp_path, width):
    path = str(tmp_path / "wide.wav")
    with wave.open(path, "wb") as audio:
        audio.setparams((1, width, dsp.SR, 0, "NONE", ""))
        peak = 1 << (8 * width - 2)
        audio.writeframes(peak.to_bytes(width, "little", signed=True))
        audio.writeframes((-peak).to_bytes(width, "little", signed=True))

    assert dsp.read_wav(path) == (dsp.SR, [[0.5, -0.5]])
    with pytest.raises(ValueError, match="expected 16-bit"):
        dsp.read_pcm(path)
