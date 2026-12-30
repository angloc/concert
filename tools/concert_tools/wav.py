"""Deterministic PCM encoding shared by reference renders and stem checks."""

import array
import math
import random
import sys
import wave
from collections.abc import Sequence

SR = 44100


def write_wav(
    path: str,
    chans: Sequence[Sequence[float]],
    gain: float = 1.0,
    dither: bool = True,
    seed: int = 1,
) -> int:
    """16-bit, TPDF dither (digital silence stays silent); works in blocks so long songs do not need gigabytes"""
    n = len(chans[0])
    nc = len(chans)
    r = random.Random(seed).random
    g = gain * 32767.0
    clipped = 0
    BL = 1 << 18
    with wave.open(path, "wb") as w:
        w.setnchannels(nc)
        w.setsampwidth(2)
        w.setframerate(SR)
        for i in range(0, n, BL):
            m = min(BL, n - i)
            out = array.array("h", bytes(2 * m * nc))
            for c, x in enumerate(chans):
                seg = x[i : i + m]
                y = (
                    [
                        math.floor(v * g + (r() - r()) * 0.5 + 0.5) if v else 0
                        for v in seg
                    ]
                    if dither
                    else [math.floor(v * g + 0.5) for v in seg]
                )
                if max(y) > 32767 or min(y) < -32768:
                    clipped += sum(1 for v in y if v > 32767 or v < -32768)
                    y = [min(32767, max(-32768, v)) for v in y]
                out[c::nc] = array.array("h", y)
            if sys.byteorder == "big":
                out.byteswap()
            w.writeframes(out.tobytes())
    return clipped
