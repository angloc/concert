"""Bundle a saved production into the song-wide offline prosody editor."""

import argparse
import gzip
import subprocess
from base64 import b64encode
from pathlib import Path
from struct import pack
from tempfile import TemporaryDirectory

import numpy as np
from i31_targets import PACKET, WORKER
from i31_voice import PCM, read_json

from concert.page.offline import OfflinePage


def saved_packet(score: dict, line: dict, index: int) -> bytes:
    """Encode the selected phrase's written and performed clock."""
    from concert.performance.rules import DYNAMICS

    timing = score["lines"][index]
    notation = line["notation"]
    tempo = list(zip(score["tempo"]["positions"], score["tempo"]["times"], strict=True))
    boundaries = list(
        zip(notation["starts"], (s["t"] for s in timing["syl"]), strict=True)
    )
    values = [
        score["line_positions"][index],
        notation["beats"],
        score["lines"][index - 1]["t1"] if index else 0,
        timing["t1"],
        *DYNAMICS.values(),
        *(value for boundary in boundaries for value in boundary),
        *(value for knot in tempo for value in knot),
    ]
    return pack(f"<II{len(values)}d", len(boundaries), len(tempo), *values)


def prepared_phrases(build: Path, catalogue: dict):
    """Yield each phrase's edit packet components and plain voice packet."""
    from i31_curve_packet import pack_curves
    from i31_plan_packet import PlannerInputs

    from concert.diction import singer
    from concert.performance import perform
    from concert.performance.perform import linger, vary_singer
    from concert.performance.production import Production
    from concert.voice import engine, sing

    plan = read_json(build / "resolved-plan.json")
    if plan["edited_lines"] or not plan["ready"]:
        raise ValueError(
            "Prepare an unedited concert-reference plan before building the editor"
        )
    production = Production.load(Path(plan["production"]))
    files = plan["performers"][plan["lead"]]
    score = read_json(build / files["score"])
    perf = sing.prepare(read_json(build / files["controls"]), score)
    settings = read_json(build / files["voice_settings"])
    shapes = read_json(build / files["shapes"])
    timing = linger(score)
    if variation := production.audio.get("variation"):
        vary_singer(timing, variation)
    reuse = build / "audition-reuse.json"
    if reuse.is_file():
        pitch = read_json(reuse)["context"]["pitch"]
    else:
        nominal = perform.segments(timing)
        pitch = perform.tracks(
            timing, nominal, profile=singer.describe(score["singer"])
        )["f0"]
    planner = PlannerInputs(production, timing, pitch)
    with TemporaryDirectory() as temporary:
        directory = Path(temporary)
        packet = directory / PACKET
        for index, line in enumerate(catalogue["lines"]):
            controls = {k: perf[k] for k in ("cr", "f0", "db", "tension", "breath")}
            controls.update(
                {
                    k: [item for item in perf[k] if item["line"] == index]
                    for k in ("segs", "breaths")
                }
            )
            offset = pack_curves(
                {
                    "line_index": index,
                    "controls": controls,
                    "voice": perf["_voice"][index],
                    "settings": engine.CFG | settings[str(index)],
                    "shapes": shapes,
                },
                packet,
                phonemes=True,
            )
            assert offset is not None
            phrase = packet.read_bytes()
            model = phrase[offset:]
            planning = planner.phrase(index, controls, shapes, settings[str(index)])
            payload = (
                saved_packet(timing, line, index)
                + pack("<4sI", b"PLAN", len(planning))
                + planning
                + phrase[:offset]
            )
            yield line["anchor"], payload, model, phrase


def build_page(
    build: Path,
    wasm: Path,
    native: Path,
    output: Path,
    markings: list[str] | None = None,
    *,
    production: tuple[Path, Path] | None = None,
    version: str | None = None,
    phrases=None,
) -> None:
    """Package saved phonemes for every line and measure its playback gain."""
    catalogue = read_json(build / "prosody-score.json")["score"]
    if phrases is None:
        phrases = prepared_phrases(build, catalogue)
    packets = []
    models = {}
    with TemporaryDirectory() as temporary:
        directory = Path(temporary)
        packet = directory / PACKET
        rendered = directory / "rendered"
        rendered.mkdir()
        for anchor, payload, model, phrase in phrases:
            model_index = models.setdefault(model, len(models))
            packet.write_bytes(phrase)
            encoded = b64encode(gzip.compress(payload, compresslevel=4, mtime=0))
            subprocess.run(
                [native.resolve(), "1", directory, rendered],
                check=True,
                stdout=subprocess.DEVNULL,
            )
            samples = np.fromfile(rendered / PACKET, dtype=PCM, offset=16)
            peak = float(np.max(np.abs(samples)))
            if not np.isfinite(peak) or peak == 0:
                raise ValueError(f"Invalid reference peak for line {anchor}")
            packets.append((anchor, peak, model_index, encoded.decode("ascii")))
    comparison = None
    if markings is not None:
        line = catalogue["lines"][0]
        starts = line["notation"]["starts"]
        if len(markings) != len(starts):
            raise ValueError(
                "Provide one dynamics marking per syllable on the opening line"
            )
        comparison = {
            "version": 2,
            "production": catalogue["production"],
            "score": catalogue,
            "lines": {
                line["anchor"]: {
                    "syllables": [
                        {"beat": beat, "level": level}
                        for beat, level in zip(starts, markings, strict=True)
                    ]
                }
            },
        }
    OfflinePage().write(
        "src/concert/prosody/editor.html",
        output,
        page_title=f"{catalogue['title']} · Prosody editor",
        catalogues=[catalogue],
        version=version,
        audition={
            "engine": b64encode(wasm.read_bytes()).decode("ascii"),
            "worker": WORKER.read_text(encoding="utf-8"),
            "packets": packets,
            "comparison": comparison,
            "production": {
                "engine": b64encode(production[0].read_bytes()).decode("ascii"),
                "packet": b64encode(
                    gzip.compress(production[1].read_bytes(), mtime=0)
                ).decode("ascii"),
            }
            if production
            else None,
            "models": [
                b64encode(gzip.compress(data, compresslevel=4, mtime=0)).decode("ascii")
                for data in models
            ],
        },
    )


def main() -> None:
    """Build the offline editor from the saved plan and WebAssembly renderer."""
    from concert.performance.rules import DYNAMICS

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path)
    parser.add_argument("wasm", type=Path)
    parser.add_argument("native", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument(
        "--comparison-markings",
        nargs="+",
        choices=DYNAMICS,
        help="enable the dynamics comparison and initialise the opening line",
    )
    args = parser.parse_args()
    build_page(
        args.build, args.wasm, args.native, args.output, args.comparison_markings
    )


if __name__ == "__main__":
    main()
