"""Assemble the portable command and its read-only resource tree."""

import os
import re
import subprocess
import sys
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

from concert_tools import ROOT

DATA = Path("concert/share/concert")
BINARY = Path("concert/bin/concert")


def _sources() -> list[Path]:
    # Never publish untracked takes, user skills or local project files.
    files = subprocess.check_output(
        [
            "git",
            "ls-files",
            "-z",
            "--",
            "LICENSE",
            "accents",
            "singers",
            "instruments",
            "songs",
            "shared",
            "crates/cli/src/check/guide.schema.json",
            "skills/*/SKILL.md",
            "docs/user",
            "docs/installer",
            "docs/knowledge/description",
            "docs/knowledge/performance/sung-words.md",
        ],
        cwd=ROOT,
    )
    paths = [Path(os.fsdecode(name)) for name in files.split(b"\0") if name]
    examples = {p.parent.name for p in paths if p.match("songs/*/production.json")}
    return [p for p in paths if p.parts[0] != "songs" or p.parts[1] in examples]


def _document(path: Path, text: str, files: list[Path], version: str) -> str:
    # Keep operational references local. Point developer-only links at the source.
    def reference(match: re.Match[str]) -> str:
        href = match[1]
        name, _, fragment = href.partition("#")
        target = Path(os.path.normpath(path.parent / name))
        if any(p == target or target in p.parents for p in files):
            return match[0]
        ref = "main" if version == "0.0.0" else f"v{version}"
        anchor = f"#{fragment}" if fragment else ""
        return f"](https://github.com/angloc/concert/tree/{ref}/{target}{anchor})"

    return re.sub(r"\]\((?!#|[a-z]+:)([^)]+)\)", reference, text)


def build(binary: Path, output: Path, version: str, voices: Path) -> None:
    """Write a stable ZIP with a fixed executable path across releases."""
    files = _sources()
    with ZipFile(output, "w") as archive:

        def add(path: Path, data: bytes) -> None:
            info = ZipInfo(path.as_posix())
            info.external_attr = (0o100555 if path == BINARY else 0o100444) << 16
            archive.writestr(info, data, compress_type=ZIP_DEFLATED)

        add(BINARY, binary.read_bytes())
        add(DATA / "VERSION", f"{version}\n".encode())
        for path in files:
            source = Path(ROOT) / path
            if path.name == "compiled.voice":
                source = voices / f"{path.parent.name}.voice"
            data = source.read_bytes()
            if path.suffix == ".md":
                text = _document(path, data.decode(), files, version)
                if path.name == "SKILL.md" and path.parent.name != "concert":
                    original = path.parent.name
                    name = f"concert-{original}"
                    path = Path("skills") / name / path.name
                    text = text.replace(f"name: {original}\n", f"name: {name}\n", 1)
                data = text.encode()
            add(DATA / path, data)


def main() -> None:
    """Build the native release archive from the Make package inputs."""
    _, binary, output, version, voices = sys.argv
    build(Path(binary), Path(output), version, Path(voices))
