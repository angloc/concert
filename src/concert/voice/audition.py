"""Render dry voice auditions as an offline listening page with a shared gain."""

import argparse
import array
import base64
import json
from dataclasses import dataclass
from html import escape
from io import BytesIO
from pathlib import Path

from concert import ROOT
from concert.diction import singer
from concert.performance import perform
from concert.performance.production import Production
from concert.voice import sing

AUDITIONS = Path(ROOT, "songs", "voice-audition")
FORMANT_TOLERANCE = 0.05


@dataclass(frozen=True)
class Clip:
    """A rendered audition phrase and its unresolved preflight findings."""

    label: str
    samples: array.array
    warnings: tuple[str, ...]
    words: str = ""


def _formant_result(voice: str, shapes: dict) -> str:
    profile = singer.describe(voice)
    errors = []
    missing = 0
    for sound, targets in profile.formants_hz.items():
        resonances = shapes[sound]["F"]
        errors.extend(
            abs(resonance[0] / profile.tract_scale - target) / target
            for resonance, target in zip(resonances, targets)
        )
        missing += max(0, len(targets) - len(resonances))
    outside = sum(error > FORMANT_TOLERANCE for error in errors)
    total = len(errors) + missing
    summary = (
        f"{outside + missing} of {total} formants outside {FORMANT_TOLERANCE:.0%}."
    )
    if missing:
        return f"{summary} {missing} fitted formants missing."
    return f"{summary} Largest difference {max(errors):.2%}."


def _render(path: Path, build: Path, *, refit: bool) -> tuple[str, tuple[Clip, ...]]:
    production = Production.load(path)
    voice = production.audio["singer"]
    arguments = ["--production", str(path), "--out", str(build)]
    if refit:
        arguments.append("--fit")
    perform.main(arguments)
    performance = sing.load(True, build=build)
    shapes = json.loads((build / voice / "shapes.json").read_text())
    performance["_shapes"] = shapes
    phrases = production.data("performance")["phrases"]
    written_lines = performance["_score"]["lines"]
    report = json.loads((build / "plan-check.json").read_text())
    rendered = sing.render(
        list(range(len(phrases))), {"persona": 1}, singer=voice, perf=performance
    )
    clips = tuple(
        Clip(
            phrase["label"],
            rendered[line][2],
            tuple(
                f"{row['word']}: {', '.join(row['flags'])}"
                for row in report
                if row["line"] == line
            ),
            written_lines[line]["text"] if phrase.get("show_words") else "",
        )
        for line, phrase in enumerate(phrases)
    )
    return _formant_result(voice, shapes), clips


def listening_page(sections: list[tuple[str, str, str, tuple[Clip, ...]]]) -> str:
    """Combine audition sections in a self-contained page using one playback gain."""
    peak = max(
        max(max(clip.samples), -min(clip.samples))
        for _, _, _, clips in sections
        for clip in clips
    )
    page = [
        """<!doctype html>
<html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Voice auditions</title>
<style>
body{max-width:64rem;margin:2rem auto;padding:0 1rem;font:1rem/1.5 system-ui}
.clips{display:grid;grid-template-columns:repeat(auto-fit,minmax(16rem,1fr));gap:.8rem}
article{border:1px solid #8888;border-radius:.5rem;padding:.65rem}
h3{font-size:1rem;margin:0 0 .4rem} audio{width:100%} section{margin-block:2rem}
</style>
<main>
<h1>Voice auditions</h1>
<p>Dry voice clips at a shared playback gain. Range limits and register transitions
are provisional. The glissandi cross those zones continuously.</p>"""
    ]
    for voice, part, fit, clips in sections:
        page.append(
            f'<section><h2>{escape(voice.capitalize())} · {escape(part)}</h2><p>{escape(fit)}</p><div class="clips">'
        )
        for clip in clips:
            wav = BytesIO()
            sing.write_wav(wav, clip.samples, reference_peak=peak)
            encoded = base64.b64encode(wav.getvalue()).decode("ascii")
            label = escape(clip.label)
            page.append(
                f'<article><h3>{label}</h3><audio controls preload="none" aria-label="{label}" src="data:audio/wav;base64,{encoded}"></audio>'
            )
            if clip.words:
                page.append(
                    f"<details><summary>Words</summary><p>{escape(clip.words)}</p></details>"
                )
            if clip.warnings:
                page.append("<details><summary>Preflight findings</summary><ul>")
                page.extend(f"<li>{escape(warning)}</li>" for warning in clip.warnings)
                page.append("</ul></details>")
            page.append("</article>")
        page.append("</div></section>")
    return "\n".join([*page, "</main></html>"])


def main() -> None:
    """Build the selected voice auditions and write their shared listening page."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--singers", nargs="+", default=["female", "baritone"])
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--build", type=Path, default=Path(ROOT, "build", "audition"))
    args = parser.parse_args()

    sections = []
    for voice in args.singers:
        for part, label in (
            ("common", "Common passages"),
            ("range", "Range and glissandi"),
        ):
            path = AUDITIONS / f"{voice}-{part}.json"
            if not path.is_file():
                parser.error(f"No {part} audition score for {voice!r}")
            fit, clips = _render(path, args.build, refit=part == "common")
            sections.append((voice, label, fit, clips))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(listening_page(sections), encoding="utf-8")


if __name__ == "__main__":
    main()
