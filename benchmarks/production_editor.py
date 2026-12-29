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
            report = json.loads(
                subprocess.check_output([native, "plan", "--production", path])
            )
            singers[name] = {}
            structure = report["structure"]
            lead = report["lead"]
            for role, plan in structure["voices"].items():
                member = report["cast"][role]
                singer = Path(member["voice"]).parent.name
                ref = name if role == lead else f"{name}#{role}"
                singers[name][ref] = f"{role} ({singer})"
                catalogues.append({"production": ref, **plan["catalogue"]})
                voices[ref] = {
                    "seconds": structure["performed"]["seconds"],
                    "revision": hashlib.sha256(
                        Path(member["score"]).read_bytes()
                    ).hexdigest(),
                    "cues": structure.get("cues", {}),
                    "guide": plan.get("guide", []),
                    "part": member["part"],
                    "lead": report["cast"][lead]["part"],
                    "performance": Path(member["performance"])
                    .relative_to(root)
                    .as_posix(),
                    "sections": member.get("sections"),
                    "offset_ms": plan["offset_ms"] or 0,
                    "variation": plan["variation"],
                    "selectors": structure["selectors"] or {},
                    "score": Path(member["score"]).relative_to(root).as_posix(),
                    "lexicon": Path(report["resources"]["lexicon"])
                    .relative_to(root)
                    .as_posix(),
                    "accent": Path(member["accent"]).relative_to(root).as_posix(),
                    "voice": singer,
                    "transpose": structure["transpose"],
                }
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
