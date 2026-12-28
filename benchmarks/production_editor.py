"""Bundle authored productions, a shared engine and calibrated voices for offline editing."""

import gzip
import hashlib
import json
import subprocess
import sys
from base64 import b64encode
from pathlib import Path

from concert import ROOT
from concert.page.offline import OfflinePage
from concert.performance.production import Production
from concert.prosody import catalogue


def build(
    engine: Path, output: Path, voice_dir: Path, version: str, native: Path
) -> None:
    """Package the authored scores, voices and renderer with the release version."""
    root = Path(ROOT)
    files = {}
    catalogues = []
    singers = {}
    voices = {}
    compiled = {}
    for folder in ("songs", "accents", "singers", "instruments"):
        for path in sorted((root / folder).rglob("*")):
            if path.suffix not in {".abc", ".json", ".txt"}:
                continue
            if folder == "singers" and path.name == "targets.json":
                name = path.parent.name
                compiled[name] = b64encode(
                    (voice_dir / f"{name}.voice").read_bytes()
                ).decode()
                continue
            name = path.relative_to(root).as_posix()
            files[name] = path.read_text()
            if folder != "songs" or path.suffix != ".json":
                continue
            data = json.loads(files[name])
            if not isinstance(data, dict) or "song" not in data or "cast" not in data:
                continue
            production = Production.load(path)
            report = json.loads(
                subprocess.check_output([native, "plan", "--production", path])
            )
            singers[name] = {}
            for role, member in production.cast.items():
                if "voice" not in member:
                    continue
                ref = name if role == production.lead else f"{name}#{role}"
                singers[name][ref] = f"{role} ({member['voice']})"
                selected = production.for_voice(role)
                vocal = catalogue(selected, ref)
                plan = report["structure"]["voices"][role]
                active = {plan["phrases"][e["line"]]["start"] for e in plan["events"]}
                vocal["lines"] = [
                    line for line in vocal["lines"] if line["anchor"] in active
                ]
                if len(vocal["lines"]) != len(active):
                    raise ValueError(
                        f"{ref}: editor and performed phrase anchors differ"
                    )
                voices[ref] = {
                    "seconds": report["structure"]["performed"]["seconds"],
                    "revision": hashlib.sha256(
                        selected.path("score").read_bytes()
                    ).hexdigest(),
                    "cues": report["structure"].get("cues", {}),
                    "guide": plan.get("guide", []),
                    "part": member["part"],
                    "lead": production.cast[production.lead]["part"],
                    "performance": selected.path("performance")
                    .relative_to(root)
                    .as_posix(),
                    "sections": member.get("sections"),
                    "offset_ms": member.get("offset_ms", 0),
                    "variation": member.get("variation"),
                    "selectors": production.sections,
                    "score": selected.path("score").relative_to(root).as_posix(),
                    "lexicon": selected.path("lexicon").relative_to(root).as_posix(),
                    "accent": selected.path("accent").relative_to(root).as_posix(),
                    "voice": member["voice"],
                    "transpose": selected.audio["transpose"],
                }
                catalogues.append(vocal)
    OfflinePage().write(
        "src/concert/prosody/productions.html",
        output,
        version=version,
        catalogues=catalogues,
        sources=files,
        singers=singers,
        voices=voices,
        compiled=compiled,
        source_editor=True,
        render_label="Preview singer line",
        engine=b64encode(
            gzip.compress(engine.read_bytes(), compresslevel=9, mtime=0)
        ).decode(),
        worker=(root / "src/concert/prosody/source-worker.js").read_text(),
    )


if __name__ == "__main__":
    build(
        Path(sys.argv[1]),
        Path(sys.argv[2]),
        Path(sys.argv[3]),
        sys.argv[4],
        Path(sys.argv[5]),
    )
