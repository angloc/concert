"""Exercise the packaged command and compare the lossless download with its mix."""

import hashlib
import json
import os
import shutil
import subprocess
import wave
from pathlib import Path

import imageio_ffmpeg
import yaml

from concert_tools import ROOT
from repochecks.doccheck import installed_links


def test_packaged_audio_is_lossless(built, tmp_path):
    page, version = built
    audio = page.with_name(f"wild-rover_{version}.flac")
    digest = hashlib.sha256(audio.read_bytes()).hexdigest()
    checksums = audio.with_name("SHA256SUMS").read_text().splitlines()
    assert f"{digest}  {audio.name}" in checksums

    decoded = subprocess.run(
        [
            imageio_ffmpeg.get_ffmpeg_exe(),
            "-v",
            "error",
            "-xerror",
            "-i",
            str(audio),
            "-f",
            "s16le",
            "-",
        ],
        cwd=tmp_path,
        env=dict(os.environ),
        check=True,
        capture_output=True,
    ).stdout
    source = os.environ.get(
        "CONCERT_TEST_MIX", str(Path(ROOT, "build", "wild-rover.wav"))
    )
    with wave.open(source, "rb") as mix:
        assert (mix.getnchannels(), mix.getsampwidth(), mix.getframerate()) == (
            2,
            2,
            44100,
        )
        assert decoded == mix.readframes(mix.getnframes())


def test_native_distribution(built, tmp_path):
    """Exercise the shipped command and installed references away from the checkout."""
    page, version = built
    archive = page.with_name(f"concert_{version}_linux_amd64.zip")
    subprocess.run(["unzip", "-q", archive.resolve()], cwd=tmp_path, check=True)
    binary = tmp_path / "concert/bin/concert"
    data = tmp_path / "concert/share/concert"
    assert not installed_links(data)
    skills = data / "skills"
    expected = {
        "concert",
        "concert-author-song",
        "concert-author-instrument",
        "concert-operate",
        "concert-install",
    }
    assert {skill.name for skill in skills.iterdir()} == expected
    for skill in skills.iterdir():
        header = (skill / "SKILL.md").read_text().split("---", 2)[1]
        assert yaml.safe_load(header)["name"] == skill.name
    assert (data / "VERSION").read_text().strip() == version
    # A dynamically linked host build could pass here but fail on Alpine.
    headers = subprocess.check_output(["readelf", "-l", binary])
    assert b"INTERP" not in headers

    project = shutil.copytree(data / "songs/row-home", tmp_path / "work")
    production = project / "production.json"
    production.chmod(0o600)
    spec = json.loads(production.read_text())
    spec.update(song="./song.json", arrangement="./arrangements/band.json")
    production.write_text(json.dumps(spec))

    # In Actions run the same checks inside ReCLI's Alpine base, with only
    # the installation and the writable project visible to the command.
    command = []
    if os.environ.get("GITHUB_ACTIONS") == "true":
        command = [
            "docker",
            "run",
            "--rm",
            "--network=none",
            "--read-only",
            "--user",
            f"{os.getuid()}:{os.getgid()}",
            "-v",
            f"{tmp_path}/concert:{tmp_path}/concert:ro",
            "-v",
            f"{project}:{project}",
            "-w",
            project,
            "alpine:3.20@sha256:c64c687cbea9300178b30c95835354e34c4e4febc4badfe27102879de0483b5e",
        ]

    def run(*args):
        return subprocess.check_output(
            [*command, binary, *args], cwd=project, env=None if command else {}
        )

    assert run("--version").decode().strip() == version
    report = json.loads(run("check", production, "--json"))
    assert report["resources"]["performance"] == str(project / "performance.json")
    for key in ("voice", "accent"):
        assert Path(report["resources"][key]).is_relative_to(data)
    run("audition", production, "lead", "0", "line.pcm")
    evidence = json.loads(Path(ROOT, "benchmarks/fixtures/editor-pcm.json").read_text())
    frames = evidence["songs/row-home/production.json line 2:0 0"]["frames"]
    assert (project / "line.pcm").stat().st_size == frames * 4

    # A detached command must never silently find the build checkout.
    detached = shutil.copy(binary, tmp_path / "isolated")
    result = subprocess.run(
        [detached, "check", production, "--json"],
        cwd=project,
        env={},
        check=False,
        capture_output=True,
    )
    assert result.returncode == 1
    assert not json.loads(result.stdout)["ok"]
