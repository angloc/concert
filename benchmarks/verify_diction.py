"""Compare written notes and sung phonemes from the Wasm resolver with Python."""

import argparse
import json
import os
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np


def compare_personas(native, sources, saved):
    """Compare authored controls with Python-resolved source and track overrides."""
    performance = json.loads(Path("songs/row-home/performance.json").read_text())
    reading = json.loads(Path("songs/danny-boy/performance.json").read_text())[
        "personas"
    ]["29:5/2"]
    path = Path("singers/tenor/profile.json")
    with TemporaryDirectory() as folder:
        target = Path(folder) / "preview.f32"
        request = dict(
            sources,
            voice="Voice",
            profile=json.loads(path.read_text()),
            compiled=list(path.with_name("compiled.voice").read_bytes()),
            transpose=0,
            syllable_count=3,
            production={
                "performance": performance,
                "lead": "Voice",
                "anchor": "2:0",
            },
        )

        def render(reading, request=request):
            performance["personas"] = {"2:0": reading}
            subprocess.run(
                [native, "preview", "-", target],
                input=json.dumps(request).encode(),
                check=True,
            )
            return np.fromfile(target, dtype="<f4")

        plain = render({})
        expected = render(saved)
        if np.array_equal(expected, plain):
            raise ValueError("Silent tenor persona at 29:5/2")
        np.testing.assert_allclose(
            render(reading), expected, rtol=0, atol=1e-6, equal_nan=False
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("wasm", type=Path)
    args = parser.parse_args()
    evidence = json.loads(Path("tests/fixtures/parity/diction.json").read_text())
    examples, saved = evidence["examples"], evidence["persona"]
    if native := os.environ.get("CONCERT_NATIVE"):
        compare_personas(native, examples[0]["sources"], saved)
    subprocess.run(
        ["node", "baseline/tests/verify_editor_diction.mjs", args.wasm],
        input=json.dumps(examples),
        text=True,
        check=True,
    )


if __name__ == "__main__":
    main()
