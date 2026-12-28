"""Generate the bowed bodies and master filters from the Concert DSP models."""

import json
import math
from pathlib import Path
from struct import pack

from concert.band import bowed, dsp
from concert.band.render import LEVEL
from concert.mix import mix


def write_models(folder: Path):
    folder.mkdir(exist_ok=True)
    bodies = {}
    for kind, seed, filters in [
        ("cello", 50, [58, 180, 3200]),
        ("viola", 70, [120, 260, 3800]),
        ("violin", 80, [120, 260, 3800]),
    ]:
        bodies[kind] = {
            "filters": filters,
            "modes": [
                [round(f, 10), round(q, 10), float(f"{gain:.6g}")]
                for f, q, gain, _ in bowed.body(kind, seed)
            ],
        }
    (folder / "bowed.json").write_text(
        "{\n"
        + ",\n".join(
            f'  "{name}": ' + json.dumps(body).replace("], [", "],\n    [")
            for name, body in bodies.items()
        )
        + "\n}\n"
    )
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
