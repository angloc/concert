"""Find explicit or named Concert resource files."""

import os
from collections.abc import Mapping, Sequence
from pathlib import Path

from concert import ROOT


def resource_roots(
    paths: Sequence[Path] = (), *, environ: Mapping[str, str] | None = None
) -> tuple[Path, ...]:
    """Search CLI roots, environment roots and the bundled resources in order."""
    environment = os.environ if environ is None else environ
    configured = environment.get("CONCERT_PATH", "").split(os.pathsep)
    return (*paths, *(Path(path) for path in configured if path), Path(ROOT))


def resolve(
    reference: str, folder: Path, roots: Sequence[Path], kind: str, layout: str
) -> Path:
    """Find a resource by name or resolve its explicit path at its declaration."""
    path = Path(reference)
    if (
        path.is_absolute()
        or path.name != reference
        or path.suffix
        or reference.startswith(".")
    ):
        candidate = (folder / path).resolve()
        if candidate.is_file():
            return candidate
        raise ValueError(f"{kind}: resource file does not exist: {candidate}")
    for root in roots:
        candidate = (root / kind / layout.format(name=reference)).resolve()
        if candidate.is_file():
            return candidate
    searched = ", ".join(str(root / kind) for root in roots)
    raise ValueError(f"Unknown {kind} resource {reference!r}; searched {searched}")
