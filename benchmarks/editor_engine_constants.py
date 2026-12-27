"""Generate the reusable master filters from the Concert DSP models."""

import math
from pathlib import Path
from struct import pack

from concert.band import dsp
from concert.band.render import LEVEL
from concert.mix import mix


def write_models(folder: Path):
    folder.mkdir(exist_ok=True)
    master = bytearray()
    for row in (
        *mix.V_HP,
        *mix.V_EQ,
        *mix.V_ESS,
        *mix.PRES,
        *mix.BAND_EQ,
        *mix.KC,
        ("hs", 6500.0, 0.6, -1.5),
        ("hp", 28.0, 0.6),
    ):
        master.extend(
            pack("<5d", *(dsp.biquad_coefs(*row) if isinstance(row[0], str) else row))
        )
    for phase in (0.25, 0.5, 0.75):
        for k in range(-11, 13):
            x = math.pi * (phase - k)
            master.extend(
                pack("<d", math.sin(x) / x * (0.5 + 0.5 * math.cos(x / 12.5)))
            )
    v, h = mix.STAGE["voice"], mix.STAGE["harp"]
    master.extend(
        pack("<13d", *v[3], *h[3], *v[1:3], *h[1:3], h[0], LEVEL["harp"], mix.TARGET)
    )
    (folder / "master.bin").write_bytes(master)


if __name__ == "__main__":
    write_models(Path(__file__).resolve().parents[1] / "crates/engine" / "model")
