"""Exercise the prosody ruler in the standalone browser editor."""

import json
from pathlib import Path

import pytest
from playwright.sync_api import expect

from concert import ROOT


@pytest.fixture(scope="session")
def prosody_page():
    """Use the single editor that the release workflow publishes."""
    pages = sorted(Path(ROOT, "dist").glob("prosody-editor_*.html"))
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
