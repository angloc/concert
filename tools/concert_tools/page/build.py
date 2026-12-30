"""build.py - put the whole film into one file: dist/bide.html (picture + song, nothing fetched).

concert-page            full build (build/song.flac inside; a silent WAV of the right length if it is not there yet)
concert-page --light    no song inside (the player runs on a silent clock)
concert-page --song X   use another file;  --out Y  write elsewhere;  --version V  the version the page shows
"""

import argparse
import base64
import json
import os
import struct
import sys
import zlib
from pathlib import Path

from concert_tools import ROOT
from concert_tools.page.offline import OfflinePage

P = lambda *a: os.path.join(ROOT, *a)


def read(path):
    """Text of the UTF-8 file at `path`."""
    with open(path, encoding="utf-8") as f:
        return f.read()


def silent_wav(seconds, rate=8000):
    """A silent 8-bit mono WAV file of `seconds`, as bytes."""
    n = round(seconds * rate)
    head = (
        b"RIFF"
        + struct.pack("<I", 36 + n)
        + b"WAVEfmt "
        + struct.pack("<IHHIIHH", 16, 1, 1, rate, rate, 1, 8)
        + b"data"
        + struct.pack("<I", n)
    )
    return head + b"\x80" * n


def kb(n):
    """Byte count `n` as KB or MB for the size report."""
    return f"{n / 1024:,.1f} KB" if n < 1 << 20 else f"{n / 1048576:,.2f} MB"


def main(argv: list[str] | None = None) -> None:
    """Command line: assemble the page and print a size report (also written to SIZES.txt beside it)."""
    ap = argparse.ArgumentParser()
    ap.add_argument("--light", action="store_true")
    ap.add_argument("--song", default=P("build", "song.flac"))
    ap.add_argument("--out", default=P("dist", "bide.html"))
    ap.add_argument(
        "--version", default="0.0.0", help="application version shown on the page"
    )
    a = ap.parse_args(argv)

    overrides = {}
    if not os.path.exists(P("build", "timeline.js")) and os.path.exists(
        P("build", "timeline.json")
    ):
        overrides["build/timeline.js"] = (
            "window.BIDE=window.BIDE||{};BIDE.timeline="
            + read(P("build", "timeline.json"))
            + ";"
        )
    page = OfflinePage(overrides)

    song, song_note = b"", "left out (--light)"
    if not a.light:
        if os.path.exists(a.song):
            with open(a.song, "rb") as f:
                song = f.read()
            song_note = os.path.relpath(a.song, ROOT)
        else:
            total = json.loads(read(P("build", "timeline.json")))["total"]
            song = silent_wav(total)
            song_note = f"PLACEHOLDER: {total:.2f} s of silence ({os.path.relpath(a.song, ROOT)} not found)"
            print("warning: no song yet, using a silent placeholder", file=sys.stderr)

    data = page.write(
        "film/index.src.html",
        Path(a.out),
        song=base64.b64encode(song).decode(),
        version=a.version,
    )
    rows, tags, missing = page.scripts, page.tags, page.missing
    for m in missing:
        print("warning: missing, skipped:", m, file=sys.stderr)

    code = sum(n for _, n in rows)
    lines = [
        f"{os.path.relpath(a.out, ROOT)}  {kb(len(data))}",
        f"  song   {kb(len(song)):>12}  ({kb(len(base64.b64encode(song)))} as text)  {song_note}",
        f"  code   {kb(code):>12}  ({kb(len(zlib.compress(chr(10).join(tags).encode(), 9)))} compressed)",
    ]
    lines += [f"    {kb(n):>12}  {rel}" for rel, n in rows]
    if missing:
        lines.append("  missing: " + ", ".join(missing))
    text = "\n".join(lines) + "\n"
    with open(
        os.path.join(os.path.dirname(os.path.abspath(a.out)), "SIZES.txt"), "w"
    ) as f:
        f.write(text)
    print(text, end="")
