"""Page assembly: one self-contained page that shows its version."""

import base64
import json
import wave
from html.parser import HTMLParser
from io import BytesIO

import pytest

from concert_tools.page import build
from concert_tools.page import timeline as film
from concert_tools.page.offline import OfflinePage


class VersionText(HTMLParser):
    """Collects the text of the element with id="version"."""

    def __init__(self):
        super().__init__()
        self.depth, self.text = 0, ""

    def handle_starttag(self, tag, attrs):
        if self.depth or dict(attrs).get("id") == "version":
            self.depth += 1

    def handle_endtag(self, tag):
        if self.depth:
            self.depth -= 1

    def handle_data(self, data):
        if self.depth:
            self.text += data


def test_page_shows_the_version_it_was_built_with(tmp_path):
    """--version is shown verbatim as text in the page shell."""
    out = tmp_path / "page.html"
    build.main(["--light", "--version", "1.2.3-rc.1", "--out", str(out)])
    parser = VersionText()
    parser.feed(out.read_text())
    assert parser.text.strip() == "1.2.3-rc.1"


def test_missing_song_uses_the_saved_clock_and_reports_missing_optional_assets(
    tmp_path, monkeypatch, capsys
):
    """Keep the preview playable when only the JSON timeline has been built."""
    monkeypatch.setattr(build, "ROOT", tmp_path)
    monkeypatch.setattr("concert_tools.page.offline.ROOT", tmp_path)
    timeline = tmp_path / "build/timeline.json"
    timeline.parent.mkdir()
    data = film.project(
        {
            "audio": {"frames": 11025, "sample_rate": 44100},
            "lead": "a",
            "structure": {
                "voices": {
                    "a": {
                        "catalogue": {
                            "lines": [{"anchor": "2:0", "text": "Go", "verse": 1}]
                        },
                        "phrases": [{"start": "2:0", "mood": "plain"}],
                        "events": [
                            {
                                "line": 0,
                                "anchor": "2:0",
                                "word": "go",
                                "occurrence": 1,
                                "start": 0,
                                "end": 0.25,
                            }
                        ],
                    }
                }
            },
            "film": {
                "cr": 200,
                "phrases": [[{"ph": "OH", "syl": 0, "t0": 0.01, "t1": 0.24}]],
                "f0": [220],
                "db": [-12],
            },
        }
    )
    assert data["words"] == [{"line": 0, "w": "Go", "t0": 0.01, "t1": 0.24}]
    assert data["level"] == [0.5] * 7
    assert data["f0"] == [220] * 7
    timeline.write_text(json.dumps(data))
    template = tmp_path / "film/index.src.html"
    template.parent.mkdir()
    template.write_text(
        '{{ script("build/timeline.js", "film/not-built.js", optional=true) }}'
        '<audio src="data:audio/wav;base64,{{ song }}"></audio>'
    )
    output = tmp_path / "preview/page.html"

    build.main(["--out", str(output)])

    page = output.read_text()
    wav = base64.b64decode(page.split("base64,", 1)[1].split('"', 1)[0])
    with wave.open(BytesIO(wav)) as audio:
        assert audio.getnframes() / audio.getframerate() == 0.25
        assert audio.readframes(4) == b"\x80" * 4
    assert "BIDE.timeline=" + json.dumps(data) in page
    assert "silent placeholder" in capsys.readouterr().err
    assert "missing: film/not-built.js" in output.with_name("SIZES.txt").read_text()


def test_inline_asset_errors_leave_the_old_page_intact(tmp_path, monkeypatch):
    """Refuse an unterminated asset rather than replacing the current deliverable."""
    monkeypatch.setattr("concert_tools.page.offline.ROOT", tmp_path)
    page = OfflinePage()
    template = tmp_path / "page.src.html"
    css = tmp_path / "page.css"
    output = tmp_path / "page.html"
    output.write_text("Previous page")
    template.write_text('{{ stylesheet("page.css") }}')
    css.write_text('p:after { content: "</style>"; }')
    with pytest.raises(ValueError, match="style terminator"):
        page.write(template.name, output)
    template.write_text('{{ script("missing.js") }}')
    with pytest.raises(FileNotFoundError):
        page.write(template.name, output)
    assert output.read_text() == "Previous page"
