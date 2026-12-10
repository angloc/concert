"""Exercise the prosody ruler in the standalone browser editor."""

import json

import pytest
from playwright.sync_api import expect


@pytest.fixture(scope="session")
def prosody_page(package_dir):
    """Use the editor from the current package."""
    pages = sorted(package_dir.glob("prosody-editor_*.html"))
    assert len(pages) == 1, f"expected one packaged editor, found {pages}"
    return pages[0]


def test_short_beat_ticks_snap_and_shift_bypasses_them(playwright, prosody_page):
    """Draw the interior beats and let a Shift drag bypass their snapping."""
    with playwright.chromium.launch() as browser:
        page = browser.new_page(viewport={"width": 1280, "height": 850})
        page.goto(prosody_page.as_uri())
        ruler = page.get_by_role("group", name="Syllable timing and loudness")
        ticks = ruler.locator("[data-beat-tick]")
        expect(ticks).to_have_count(9)
        bar = ruler.locator('[data-bar="1"]')
        assert ticks.first.bounding_box()["height"] < bar.bounding_box()["height"]

        timing = page.get_by_role("slider", name="Timing: I've")
        handle = timing.bounding_box()
        tick = ticks.nth(1).bounding_box()
        x = handle["x"] + handle["width"] / 2
        y = handle["y"] + handle["height"] / 2
        page.mouse.move(x, y)
        page.mouse.down()
        page.mouse.move(tick["x"] + 4, y)
        expect(timing).to_have_attribute("aria-valuenow", "2")
        page.keyboard.down("Shift")
        assert 2 < float(timing.get_attribute("aria-valuenow")) < 2.5
        page.keyboard.up("Shift")
        expect(timing).to_have_attribute("aria-valuenow", "2")
        page.mouse.up()

        page.keyboard.press("Control+z")
        expect(timing).to_have_attribute("aria-valuenow", "2.5")
        page.set_viewport_size({"width": 320, "height": 850})
        expect(ticks).to_have_count(9)
        assert page.evaluate("document.documentElement.scrollWidth === innerWidth")


def test_one_editor_opens_portable_score_documents(playwright, prosody_page):
    """Use one offline editor for bundled and user-supplied scores."""
    with playwright.chromium.launch() as browser:
        page = browser.new_page(offline=True, accept_downloads=True)
        page.goto(prosody_page.as_uri())
        version = prosody_page.stem.removeprefix("prosody-editor_")
        expect(page.get_by_text(f"Version {version}", exact=True)).to_be_visible()
        select = page.get_by_label("Score")
        select.select_option("songs/danny-boy/production.json")
        expect(
            page.get_by_role("heading", name="Danny Boy", exact=True)
        ).to_be_visible()
        page.get_by_text("Audition the edited line", exact=True).click()
        expect(page.locator("[data-audition-command]")).to_contain_text("--line 1")
        page.get_by_label("Song line").select_option(index=1)
        expect(page.locator("[data-audition-command]")).to_contain_text("--line 2")
        with page.expect_download() as download:
            page.get_by_role("button", name="Download JSON").click()
        exported = download.value.path()
        select.select_option("songs/wild-rover/production.json")
        page.get_by_label("Open JSON file").set_input_files(exported)
        expect(
            page.get_by_role("heading", name="Danny Boy", exact=True)
        ).to_be_visible()
        portable = json.loads(exported.read_text())
        portable["production"] = portable["score"]["production"] = "example/score"
        portable["score"]["title"] = "Portable example"
        portable["score"]["lines"][0]["text"] = "Portable first line"
        page.get_by_text("Paste JSON", exact=True).click()
        page.get_by_label("Prosody JSON").fill(json.dumps(portable))
        page.get_by_role("button", name="Open pasted JSON").click()
        expect(page.get_by_role("heading", name="Portable first line")).to_be_visible()


def test_legacy_prosody_opens_and_invalid_edits_preserve_it(playwright, prosody_page):
    """Convert an aligned guide, then keep the document if a later import fails."""
    with playwright.chromium.launch() as browser:
        page = browser.new_page(offline=True, accept_downloads=True)
        page.goto(prosody_page.as_uri())

        def download():
            with page.expect_download() as pending:
                page.get_by_role("button", name="Download JSON").click()
            return json.loads(pending.value.path().read_text())

        original = download()
        line = original["score"]["lines"][0]
        anchor = line["anchor"]
        count = len(line["syllables"])
        guide = {
            "soft": "p",
            "loud": "ff",
            "peakSyllable": 2,
            "boundaries": [i / (count + 2) for i in range(count)] + [1],
            "contour": [0.8] * count + [0.0],
        }
        legacy = {
            "version": 1,
            "production": original["production"],
            "lines": {anchor: guide},
        }
        page.get_by_text("Paste JSON", exact=True).click()
        paste = page.get_by_label("Prosody JSON")
        open_paste = page.get_by_role("button", name="Open pasted JSON")
        status = page.locator("song-prosody > output")
        paste.fill(json.dumps(legacy))
        open_paste.click()
        expect(status).to_have_text("Opened JSON.")
        converted = download()
        assert converted["version"] == 2
        syllables = converted["lines"][anchor]["syllables"]
        assert len(syllables) == count
        assert syllables[0]["level"] == "p"
        assert syllables[2]["level"] == "ff"

        for bad, message in (
            (legacy | {"version": 3}, "Expected a version 1 or 2 prosody document."),
            (
                legacy | {"production": "missing"},
                "The document must include a valid score",
            ),
            (
                legacy | {"lines": {anchor: guide | {"loud": "quiet"}}},
                "Invalid syllable timing or loudness",
            ),
        ):
            paste.fill(json.dumps(bad))
            open_paste.click()
            expect(status).to_contain_text(message)
        assert download() == converted

        page.get_by_role("button", name="Reset line").click()
        assert download()["lines"] == {}
        page.get_by_role("button", name="Undo").click()
        assert download() == converted
        page.get_by_role("button", name="Redo").click()
        assert download()["lines"] == {}
