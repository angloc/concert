"""Pack gesture envelopes and the performance plan for on-demand synthesis."""

import random
import struct
from pathlib import Path

import numpy as np
from i31_voice import PCM

from concert.diction.opts import LEGATO
from concert.voice import engine, gest, glottis, tract, tube, tuning

SOURCE_CONTROLS = (
    "jit",
    "jhi",
    "shim",
    "rd",
    "Ks",
    "Ka",
    "nv",
    "nu",
    "nm",
    "gload",
    "lev",
)

CURVES = (
    "LP",
    "LH",
    "J",
    "X",
    "Y",
    "TR",
    "TT",
    "BP",
    "LA",
    "EP",
    "cTT",
    "sTT",
    "hTT",
    "cTD",
    "sTD",
    "hTD",
    "cLI",
    "cLD",
    "VEL",
    "LAT",
    "VST",
    "GA",
    "AV",
)


def pack_curves(inputs: dict, path: Path, *, phonemes: bool = False) -> int | None:
    """Store a phrase and return the shared model offset for a phoneme packet."""
    li = inputs["line_index"]
    perf = inputs["controls"]
    voice = inputs["voice"]
    shapes = inputs["shapes"]
    settings = engine.CFG | inputs["settings"]
    contour = tuple(tuple(point) for point in settings.get("tract_contour", ()))
    segs = [dict(g) for g in perf["segs"] if g["line"] == li]
    breaths = [b for b in perf["breaths"] if b["line"] == li]
    onset, end = segs[0]["t0"], segs[-1]["t1"]
    start = (breaths[0]["t0"] if breaths else onset) - 0.10
    stop = end + 0.42
    curves = None if phonemes else gest.Score(segs, perf, shapes).T
    _, (*state, index), gaussian = random.Random(
        7000 + li * 13 + settings.get("variation_seed", 0)
    ).getstate()
    register = settings.get("register_rd")
    acoustic = (
        settings["K"],
        settings["ep"],
        settings["Kf"],
        settings["wr"],
        settings["hf"],
        engine.BURSTGAIN,
        float(engine.LIPCON),
        float(engine.BURST),
        float(segs[0]["ph"] == "F"),
    )
    source = (
        *(settings[key] for key in SOURCE_CONTROLS),
        settings.get("effhp", 260.0),
        settings.get("lref", engine.LREF),
        voice.get("fry_bias", 0.12),
        onset,
        end,
        stop,
        *(register or (0.0, 0.0, 0.0)),
        gaussian or 0.0,
    )
    rate = perf["cr"]
    first = max(0, int(start * rate))
    last = int((stop + 0.035) * rate) + 2
    performance = list(
        zip(
            *(perf[key][first:last] for key in ("f0", "db", "tension", "breath")),
            strict=True,
        )
    )
    nuclei = [g for g in segs if g["role"] == "nuc"]
    table = tuning.table(shapes, contour) if settings.get("ftune") else {}
    tuning_rows = [
        (
            g["t0"],
            g["t1"],
            engine.OPENV.get(g["ph"], 0.0),
            float(bool(g.get("weak"))),
            *table.get(tuning.MAP.get(g["ph"], g["ph"]), (0.0, 0.0, 0.0)),
        )
        for g in nuclei
    ]
    tract_tables = (
        tract.neutral_diameters(contour),
        tract.T_JW,
        tract.T_FX,
        tract.T_FY,
        tract.T_TR,
        tract.T_EP,
    )
    with path.open("wb") as stream:
        stream.write(
            struct.pack(
                "<7I",
                4 if phonemes else 3,
                0,
                len(nuclei),
                index,
                gaussian is not None,
                bool(register),
                engine.REL,
            )
        )
        np.asarray(state, dtype="<u4").tofile(stream)
        for values in (
            source,
            *(
                (acoustic,)
                if phonemes
                else (glottis.TABLE, acoustic, tube.NAREA, tract_tables)
            ),
            (
                start,
                rate,
                *(
                    settings.get(k) or 0.0
                    for k in ("xpose", "xvib", "flut", "aflut", "xam", "ftune")
                ),
                *voice.get("instability", (0.0,) * 5),
                *voice.get("long_note_decay", (8.0, 0.28)),
            ),
            *(() if phonemes else (tuning_rows,)),
        ):
            np.asarray(values, dtype=PCM).tofile(stream)
        stream.write(struct.pack("<III", first, len(performance), len(breaths)))
        np.asarray(performance, dtype=PCM).tofile(stream)
        np.asarray([(b["t0"], b["t1"], b["depth"]) for b in breaths], dtype=PCM).tofile(
            stream
        )
        if phonemes:
            write_phonemes(stream, segs, table)
            model_offset = stream.tell()
            write_voice(stream, shapes)
            for values in (tube.NAREA, tract_tables, glottis.TABLE):
                np.asarray(values, dtype=PCM).tofile(stream)
            return model_offset
        for key in CURVES:
            curve = curves[key]
            if isinstance(curve, gest.Track):
                rows = curve._moves()
                mode, rest = 0, curve.v0
            else:
                rows = sorted(curve.b)
                mode, rest = {"min": 1, "max": 2, "mul": 3}[curve.mode], curve.rest
            stream.write(struct.pack("<IId", mode, len(rows), rest))
            np.asarray(rows, dtype=PCM).tofile(stream)
    return None


SCORE_FLAGS = (
    "artic",
    "tail",
    "release",
    "cons",
    "fit",
    "place",
    "finalrel",
    "codaasp",
)


def write_name(stream, value: str) -> None:
    """Write a length-prefixed phoneme or fitted posture name."""
    data = value.encode("utf-8")
    stream.write(struct.pack("<I", len(data)))
    stream.write(data)


def write_voice(stream, shapes: dict) -> None:
    """Write the fitted voice model shared by the phrases."""
    stream.write(struct.pack("<I", len(shapes)))
    for key, shape in sorted(shapes.items()):
        write_name(stream, key)
        np.asarray(
            [*(shape["art"][k] for k in CURVES[:10]), shape["F"][0][0]], dtype=PCM
        ).tofile(stream)


def write_phonemes(stream, segs: list[dict], tuning_table: dict) -> None:
    """Write the phoneme segments and rule switches for one line."""
    flags = sum(bool(LEGATO.get(name)) << i for i, name in enumerate(SCORE_FLAGS))
    stream.write(struct.pack("<II", flags, len(segs)))
    for segment in segs:
        ph = segment["ph"]
        write_name(stream, ph)
        compromises = segment.get("compromises", {})
        flags = (
            bool(segment.get("weak"))
            | (("vowel-undershoot" in compromises) << 1)
            | (("final-stop-release" in compromises) << 2)
            | (("fit" in compromises) << 3)
        )
        role = {"nuc": 0, "on": 1, "co": 2}.get(segment["role"], 2)
        stream.write(struct.pack("<III", role, segment["syl"], flags))
        np.asarray(
            (
                segment["t0"],
                segment["t1"],
                segment.get("glide_advance_ms", 0.0),
                compromises.get("fit", {}).get("overlap", 0.0),
                engine.OPENV.get(ph, 0.0),
                *tuning_table.get(tuning.MAP.get(ph, ph), (0.0, 0.0, 0.0)),
            ),
            dtype=PCM,
        ).tofile(stream)
