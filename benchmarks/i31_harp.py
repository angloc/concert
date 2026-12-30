"""Compare complete harp-stem renders from prepared arrangement controls."""

import numpy as np
from fixture_io import digest
from i30_targets import browser, native

from concert_tools.wav import write_wav

PACKET = "harp.bin"


def check_stem(work, executable, wasm, frames, expected, gain):
    """Exercise both hosts with one prepared bank and one reference."""
    packets = work / "input"
    for host in ("native", "browser"):
        output = work / host
        output.mkdir()
        if host == "native":
            result = native(executable, packets, output, 1)
        else:
            result = browser(wasm, packets, output, [PACKET], 1)
        audio = np.fromfile(output / PACKET, dtype="<f8")
        if audio.size != 2 * frames or not np.isfinite(audio).all():
            raise ValueError(f"{host} harp stem has an invalid frame count or samples")
        channels = audio.reshape((2, frames))
        wave = output / "harp.wav"
        write_wav(str(wave), list(channels), gain)
        if digest(wave) != expected:
            raise ValueError(f"{host} harp stem WAV differs from the Python reference")
        print(f"{host} harp stem WAV matches the reference; {result}", flush=True)
