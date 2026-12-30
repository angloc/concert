"""Capture the short parity cases from a reviewed reference build, outside CI."""

import io
import json
import lzma
import subprocess
import tarfile
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from tempfile import TemporaryDirectory

import imageio_ffmpeg
import parity
import verify_check
import verify_diction
from i30_room import PCM, capture, replay, write_json
from i31_plan_verify import reference_edits
from i31_production import prepare
from i31_song_audition import prepared_phrases
from i31_stem import prepare as prepare_stem
from i31_targets import PACKET
from i31_targets import prepare as prepare_voice
from i31_voice import capture as capture_voice
from i31_voice import digest, freeze, read_json

from concert.performance.check import run
from concert.performance.production import Production


def capture_text():
    reports = []
    with TemporaryDirectory() as directory:
        folder = Path(directory)
        for production, expected in verify_check.cases(folder):
            for as_json in (False, True):
                with (
                    redirect_stdout(io.StringIO()) as out,
                    redirect_stderr(io.StringIO()) as err,
                ):
                    ok = run(production, (), as_json=as_json)
                assert ok == expected
                reports.append(
                    [verify_check.portable(s.getvalue(), folder) for s in (out, err)]
                )
    examples = []
    for song in verify_diction.SONGS[:2]:
        production = Production.load(Path("songs", song + ".json"))
        examples.append(
            next(verify_diction.cases(production.for_voice(production.lead)))
        )
    reading = read_json(Path("songs/danny-boy/performance.json"))["personas"]["29:5/2"]
    diction = {
        "examples": examples,
        "persona": verify_diction.resolve("tenor", reading),
    }
    for key, value in (("check", reports), ("diction", diction)):
        (parity.ROOT / f"{key}.json").write_text(
            json.dumps(value, ensure_ascii=False, separators=(",", ":")) + "\n"
        )


def record(archive, name, data):
    """Keep host paths, timestamps and ownership out of the evidence."""
    if not isinstance(data, bytes):
        data = json.dumps(data, separators=(",", ":"), allow_nan=False).encode()
    member = tarfile.TarInfo(name)
    member.size = len(data)
    archive.addfile(member, io.BytesIO(data))


def phrases(archive, plan, name):
    catalogue = read_json(plan / "prosody-score.json")["score"]
    lines = range(1, len(catalogue["lines"]) + 1)
    counts = []
    if name == "row":
        record(archive, "prosody-score.json", {"score": catalogue})
    edits = reference_edits(plan, lines)
    for packet, edit in zip(prepared_phrases(plan, catalogue), edits, strict=True):
        _, payload, model, phrase = packet
        number, expected, change, count = edit
        prefix = f"{name}/{number}"
        if name == "row":
            record(archive, f"{prefix}.phrase", phrase)
        for suffix, data in (
            ("payload", payload),
            ("model", model),
            ("expected", expected),
            ("edit", change),
        ):
            record(archive, f"{prefix}.{suffix}", data)
        counts.append(count)
    record(archive, f"{name}/compromises.json", counts)


def capture_audio(build: Path):
    plan = build / "rust-reference-plan"
    subprocess.run(
        [
            imageio_ffmpeg.get_ffmpeg_exe(),
            "-loglevel",
            "error",
            "-y",
            "-i",
            build / "mix.wav",
            "-map_metadata",
            "-1",
            "-bitexact",
            parity.ROOT / "mix.flac",
        ],
        check=True,
    )
    with (
        TemporaryDirectory() as directory,
        tarfile.open(parity.ROOT / "audio.tar.xz", "w:xz") as archive,
    ):
        work = Path(directory)
        packet = prepare(plan, work).read_bytes()
        record(archive, "production.bin", packet)
        record(archive, "harp.json", {"sha256": digest(build / "stem_harp.wav")})
        capture(build, work / "room", None)
        calls = read_json(work / "room/room.json")["calls"]
        rooms = []
        for c in calls:
            path = work / "room" / next(iter(c["inputs"].values()))["file"]
            rooms.append(
                {
                    "processor": c["processor"],
                    "settings": c["settings"],
                    "frames": path.stat().st_size // 8,
                }
            )
        record(archive, "room.json", rooms)
        info = read_json(plan / "resolved-plan.json")
        files = info["performers"][info["lead"]]
        production = Production.load(Path(info["production"]))
        member = {
            "offset_ms": production.cast[info["lead"]].get("offset_ms", 0),
            "windows": files["windows"],
        }
        for key in ("score", "controls", "shapes", "voice_settings"):
            member[key] = files[key]
            value = read_json(plan / files[key])
            if key == "score":
                value.pop("production")
            record(archive, files[key], value)
        record(
            archive,
            "resolved-plan.json",
            {"lead": "lead", "performers": {"lead": member}},
        )
        phrases(archive, plan, "row")
        phrases(archive, build / "vocal-edits-plan", "edits")


def expressive_phrase(fixture: Path, work: Path):
    """Preserve the internal inhalation and seeded modulation case."""
    inputs = read_json(fixture / "inputs.json")
    controls = inputs["controls"]
    onset = controls["segs"][0]["t0"]
    controls["breaths"].append(
        {
            "line": inputs["line_index"],
            "t0": onset + 0.12,
            "t1": onset + 0.25,
            "depth": 0.4,
        }
    )
    inputs["voice"]["instability"] = [onset, 0.18, 6.0, 1.5, 0.1]
    inputs["settings"].update(
        xpose=2, xvib=0.05, flut=1.5, aflut=0.1, xam=0.1, ftune=1.5
    )
    freeze(inputs, work)


def capture_dsp():
    """Freeze the independent Python references from the preserved controls."""
    with (
        TemporaryDirectory() as directory,
        tarfile.open(parity.ROOT / "dsp.tar.xz", "w:xz", preset=2) as archive,
    ):
        plan = Path(directory)
        parity.unpack(plan)
        room = plan / "room"
        calls = parity.room_inputs(plan, room)
        manifest = {"sample_rate_hz": 44100, "calls": calls}
        write_json(room / "room.json", manifest)
        expected = room / "expected"
        replay(room, expected, 1)
        for call in calls:
            path = expected / call["output"]
            call["sha256"] = digest(path)
            call["frames"] = path.stat().st_size // (2 * PCM.itemsize)
            (parity.ROOT / f"{path.name}.xz").write_bytes(
                lzma.compress(path.read_bytes(), preset=2)
            )
        record(archive, "room/room.json", manifest)
        voice = plan / "voice"
        capture_voice(plan, voice, 1)
        expressive_phrase(voice, plan / "expressive")
        for mode in parity.VOICE_MODES:
            fixture = plan / "expressive" if mode == "expressive" else voice
            prepare_voice(
                fixture,
                plan,
                compact=mode == "compact",
                curves=mode == "curves",
                phonemes=mode in ("phonemes", "expressive"),
            )
            record(archive, f"{mode}/{PACKET}", (plan / PACKET).read_bytes())
        prepare_stem(plan, plan / PACKET, plan / "stem")
        stem, _, _ = parity.stems(plan)
        assert stem == (plan / PACKET).read_bytes()
        for name in ("voice", "expressive", "stem"):
            for file in ("mono.f64le", "voice.json"):
                path = plan / name / file
                record(archive, f"{name}/{file}", path.read_bytes())


if __name__ == "__main__":
    capture_text()
    capture_audio(Path("build"))
    capture_dsp()
