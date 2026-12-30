"""Reuse a completed production's stems when only its mix settings change."""

import json
import math
import os
from hashlib import file_digest
from pathlib import Path
from tempfile import TemporaryDirectory

from concert.diction import singer
from concert.mix import mix
from concert.performance.production import Production

MANIFEST = "production-build.json"


def seat(angle: float, radius: float = 2.8, height: float = 1.6) -> tuple:
    """Place a point on the stage semicircle in metres."""
    radians = math.radians(angle)
    return 4 + radius * math.sin(radians), 4.4 + radius * math.cos(radians), height


def _fingerprint(path: Path) -> str:
    with path.open("rb") as source:
        return file_digest(source, "sha256").hexdigest()


def _voice_inputs(voice: str) -> dict:
    path = singer.profile_path(voice)
    return {
        "profile": _fingerprint(path),
        "targets": singer.targets(voice),
    }


def inputs(production: Production) -> dict:
    """Capture the effective resources and settings that determine the stems."""
    audio = {
        key: value
        for key, value in production.audio.items()
        if key not in {"mix", "instruments"}
    }
    files = {
        key: _fingerprint(production.path(key))
        for key in (
            "score",
            "performance",
            "band_performance",
            "lexicon",
            "accent",
            "cues",
            "arrangement",
        )
        if audio.get(key)
    }
    instruments = production.audio.get("instruments", {})
    if not production.cast:
        files["instruments"] = {
            part: _fingerprint((production.folder / path).resolve())
            for part, path in instruments.items()
        }
    members = {}
    for name, member in production.cast.items():
        omit = {"stage_degrees"}
        if "voice" in member and name != production.lead:
            omit.add("level_lufs")
        data = {key: value for key, value in member.items() if key not in omit}
        if "voice" in member:
            data["profile_inputs"] = _voice_inputs(member["voice"])
            for key in ("score", "performance", "accent"):
                data[f"{key}_hash"] = _fingerprint(Path(member[key]))
        else:
            data["model_hash"] = _fingerprint(Path(member["instrument"]))
        members[name] = data
    common = {
        "audio": audio,
        "files": files,
        "lead": production.lead,
        "sections": production.sections,
        "voice": _voice_inputs(audio["singer"]),
        "environment": {
            key: os.environ[key]
            for key in ("BIDE_LEGATO", "BIDE_PHASE", "BIDE_SHIFT")
            if key in os.environ
        },
    }
    return json.loads(json.dumps({"common": common, "cast": members}))


def save(
    source: Path,
    production: Production,
    build: Path,
    roots: tuple[Path, ...],
    rendered_inputs: dict,
    stage_names: dict[str, str],
) -> None:
    """Record where the production came from and how its stems were mixed."""
    stage = json.loads((build / "mix-stage.json").read_text())
    stage["stage"] = {
        name: data
        for name, data in stage["stage"].items()
        if name == "voice" or (build / f"stem_{name}.wav").is_file()
    }
    stage["angles"] = {
        name: value for name, value in stage["angles"].items() if name in stage["stage"]
    }
    track_files = {
        name: "voice.wav" if name == "voice" else f"stem_{name}.wav"
        for name in stage["stage"]
    }
    (build / MANIFEST).write_text(
        json.dumps(
            {
                "version": 1,
                "production": str(source.resolve()),
                "resource_paths": [str(root.resolve()) for root in roots],
                "inputs": rendered_inputs,
                "tracks": stage_names,
                "files": {
                    file: _fingerprint(build / file) for file in track_files.values()
                },
                "mix": production.audio.get("mix", {}),
                "stage": stage,
                "cast_mix": {
                    name: {
                        key: member[key]
                        for key in ("stage_degrees", "level_lufs")
                        if key in member
                    }
                    for name, member in production.cast.items()
                },
            },
            indent=2,
        )
        + "\n"
    )


def load(build: Path) -> dict:
    """Read a complete production build's manifest."""
    path = build / MANIFEST
    if not path.is_file():
        raise ValueError(
            f"{build}: no completed production build. Run concert-reference render first."
        )
    manifest = json.loads(path.read_text())
    if manifest.get("version") != 1:
        raise ValueError(f"{path}: unsupported production build version")
    return manifest


def verify_stems(build: Path, manifest: dict) -> None:
    """Check the saved stems against a completed render's manifest."""
    for file, fingerprint in manifest["files"].items():
        if Path(file).name != file or file.startswith("."):
            raise ValueError(f"Invalid stem filename {file!r} in the completed render")
        path = build / file
        if not path.is_file() or _fingerprint(path) != fingerprint:
            raise ValueError(
                f"{path}: rendered stem is missing or changed. Run concert-reference render."
            )


def run(build: Path) -> dict:
    """Remix the build from the current production and its original track list."""
    original = load(build)
    production = Production.load(
        Path(original["production"]),
        resource_paths=[Path(path) for path in original["resource_paths"]],
    )
    current = inputs(production)
    previous = original["inputs"]
    if current["common"] != previous["common"]:
        raise ValueError(
            "Score, lead or shared render inputs changed. Run concert-reference render."
        )
    changed = [
        name
        for name in current["cast"].keys() | previous["cast"].keys()
        if current["cast"].get(name) != previous["cast"].get(name)
    ]
    if changed:
        raise ValueError(
            f"Render inputs changed for {', '.join(sorted(changed))}. Run concert-reference render."
        )
    verify_stems(build, original)

    settings = production.audio.get("mix", {})
    old_settings = original["mix"]
    dry = 10 ** ((settings.get("band_db", 0) - old_settings.get("band_db", 0)) / 20)
    wet = 10 ** ((settings.get("wet_db", 0) - old_settings.get("wet_db", 0)) / 20)
    old_stage = original["stage"]
    stage = {
        name: [
            gain if name == "voice" or name.startswith("voice_") else gain * dry,
            early * wet,
            late * wet,
            position,
        ]
        for name, (gain, early, late, position) in old_stage["stage"].items()
    }
    angles = old_stage["angles"].copy()
    group_angles = settings.get("stage_degrees") or {}
    old_groups = old_settings.get("stage_degrees") or {}
    for name in (old_groups.keys() | group_angles.keys()) & stage.keys():
        if name in group_angles:
            angles[name] = group_angles[name]
        else:
            angles.pop(name, None)
    for name, member in production.cast.items():
        track = original["tracks"].get(name)
        old = original["cast_mix"][name]
        degree = member.get("stage_degrees")
        if track is None:
            if degree != old.get("stage_degrees"):
                raise ValueError(
                    f"{name} is in a grouped band stem. Set its position and render it separately once."
                )
            continue
        group = "voice" if track == "voice" else track.split("_", 1)[0]
        default = 0 if track.startswith("voice_") else group_angles.get(group)
        angle = degree if degree is not None else default
        if angle is None:
            angles.pop(track, None)
        else:
            angles[track] = angle
        if degree != old.get("stage_degrees"):
            height = stage[track][3][2]
            if group in mix.STAGE and (
                degree is None or (track == "voice" and degree == 0)
            ):
                stage[track][3] = mix.STAGE[group][3]
            else:
                stage[track][3] = seat(
                    degree or 0, 1.6 if track == "voice" else 2.8, height
                )
        if track.startswith("voice_"):
            delta = member.get("level_lufs", -23) - old.get("level_lufs", -23)
            stage[track][0] *= 10 ** (delta / 20)

    with TemporaryDirectory(prefix=".remix-", dir=build) as folder:
        master = Path(folder, "mix.wav")
        report = mix.mix_production(
            build / "voice.wav",
            master,
            build,
            settings=settings,
            saved_stage={"stage": stage, "angles": angles},
        )
        master.replace(build / "mix.wav")
    (build / "report.json").write_text(json.dumps(report, indent=1) + "\n")
    return report
