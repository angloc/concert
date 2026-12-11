"""Verify native compilation against the eight preserved, approved calibrations."""

import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from concert import ROOT


def verify(compiler: Path, names: tuple[str, ...] = ()) -> None:
    with TemporaryDirectory() as directory:
        for profile in sorted((Path(ROOT) / "singers").glob("*/profile.json")):
            if names and profile.parent.name not in names:
                continue
            output = Path(directory) / f"{profile.parent.name}.voice"
            subprocess.run([compiler, profile, output], check=True)
            if output.read_bytes() != profile.with_name("compiled.voice").read_bytes():
                raise ValueError(
                    f"Compiled calibration differs for {profile.parent.name}"
                )
            print(f"{profile.parent.name}: 20 identical postures", flush=True)


if __name__ == "__main__":
    verify(Path(sys.argv[1]))
