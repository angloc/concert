"""Verify that the listening page preserves dynamic differences between clips."""

import array
import base64
import re
import struct
import wave
from io import BytesIO

from concert.voice.audition import Clip, listening_page


def test_offline_clips_keep_a_shared_level_and_display_findings():
    sections = [
        (
            "voice",
            "Common passages",
            "Formants within tolerance.",
            (
                Clip("Soft", array.array("d", [0.25]), ()),
                Clip(
                    "Loud",
                    array.array("d", [0.5]),
                    ("word: vowel-target",),
                    "From glen <to> glen",
                ),
            ),
        )
    ]
    page = listening_page(sections)
    sources = re.findall(r'src="data:audio/wav;base64,([^"]+)"', page)
    assert len(sources) == 2
    levels = []
    for source in sources:
        with wave.open(BytesIO(base64.b64decode(source))) as stream:
            (sample,) = struct.unpack("<h", stream.readframes(1))
            levels.append(sample)
    assert abs(2 * levels[0] - levels[1]) <= 1
    assert "word: vowel-target" in page
    assert (
        "<details><summary>Words</summary><p>From glen &lt;to&gt; glen</p></details>"
        in page
    )
