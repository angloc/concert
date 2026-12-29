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
        page.get_by_label("Score").select_option("songs/wild-rover/production.json")
        ruler = page.get_by_role("group", name="Syllable timing and loudness")
        ticks = ruler.locator("[data-beat-tick]")
        expect(ticks).to_have_count(9)
        bar = ruler.locator('[data-bar="1"]')
        assert ticks.first.bounding_box()["height"] < bar.bounding_box()["height"]

        timing = ruler.locator("[data-edge=start]:visible").first
        handle = timing.bounding_box()
        tick = ticks.nth(1).bounding_box()
        x = handle["x"] + handle["width"] / 2
        y = handle["y"] + handle["height"] / 2
        page.mouse.move(x, y)
        page.mouse.down()
        page.mouse.move(tick["x"] + handle["width"] / 2 + 4, y)

        def onset():
            return timing.bounding_box()["x"]

        assert onset() == pytest.approx(tick["x"], abs=1)
        page.keyboard.down("Shift")
        assert onset() > tick["x"] + 2
        page.keyboard.up("Shift")
        assert onset() == pytest.approx(tick["x"], abs=1)
        page.mouse.up()
        page.locator("[data-apply-word]").click(timeout=3000)
        expect(timing).to_be_visible()
        assert onset() == pytest.approx(tick["x"], abs=1)
        page.keyboard.press("Control+z")
        expect(timing).to_be_visible()
        assert onset() == pytest.approx(handle["x"], abs=1)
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
        expect(page.locator("[data-audition-command]")).to_have_text(
            "concert audition production.json --prosody edit.json --line 1 --out line.wav"
        )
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
        assert portable["version"] == 4
        with page.expect_download() as timing:
            page.locator("[data-action=role]").click()
        portable = json.loads(timing.value.path().read_text())
        assert portable["version"] == 2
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
        assert converted["version"] == 4
        syllables = converted["lines"][anchor]["syllables"]
        assert len(syllables) == count
        assert syllables[0]["level"] == "p"
        assert syllables[2]["level"] == "ff"

        for bad, message in (
            (
                legacy | {"version": 5},
                "Expected a version 1, 2, 3 or 4 prosody document.",
            ),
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


def test_packaged_editor_renders_an_edited_mix_offline(playwright, prosody_page):
    """Play a bundled singer and an edited production from the shipped page."""
    with playwright.chromium.launch() as browser:
        page = browser.new_page(offline=True)
        requests = []
        page.on("request", lambda request: requests.append(request.url))
        page.goto(prosody_page.as_uri())
        score = page.get_by_label("Score")
        expect(score).to_have_value("songs/danny-boy/production.json")
        play = page.locator("[data-play-production]")
        status = page.locator("prosody-audition output")
        expect(play).to_be_enabled(timeout=15000)
        play.click()
        expect(status).to_have_text("Playing singer line", timeout=20000)
        play.click()
        expect(status).to_have_text("")
        score.select_option("songs/row-home/production.json")
        mix = page.get_by_label("Render full production mix")
        expect(mix).to_be_visible(timeout=15000)
        expect(play).to_be_enabled()
        timing = page.locator("[data-edge=end]:visible").nth(1)
        timing.press("ArrowLeft")
        expect(page.locator("[data-budget]")).to_contain_text("ms gap")
        page.locator("[data-apply-word]").click()
        mix.check()
        play.click()
        expect(status).to_have_text("Playing production", timeout=20000)
        assert not any(url.startswith(("http:", "https:")) for url in requests)
        assert not list(prosody_page.parent.glob("row-home-editor_*.html"))


def test_edit_sung_span_and_shape_offline(playwright, prosody_page):
    """Drive the audible timing, gain, phrasing and vowel controls on the shipped page."""
    with playwright.chromium.launch() as browser:
        page = browser.new_page(offline=True, viewport={"width": 1080, "height": 900})
        page.goto(prosody_page.as_uri())
        page.locator("select[data-production]").select_option(
            "songs/leaving-of-liverpool/production.json"
        )
        page.locator("[name=anchor]").select_option("7:0")
        page.locator("[data-track] [data-edge=body]:visible").nth(2).click()
        expect(page.locator("[data-budget]")).to_contain_text("543 ms vowel")
        rod = page.locator("[data-level]").nth(3)
        rod.press("ArrowDown")
        expect(page.locator("[data-gain]")).to_have_value("2.4")
        end = page.locator("[data-active] [data-edge=end]")
        end.scroll_into_view_if_needed()
        box = end.bounding_box()
        x, y = box["x"] + box["width"] / 2, box["y"] + box["height"] / 2
        page.mouse.move(x, y)
        page.mouse.down()
        page.mouse.move(x - 12, y)
        page.mouse.up()
        expect(page.locator("[data-budget]")).to_contain_text("ms gap")
        page.locator("[data-shape] summary").click()
        left = page.locator("[data-left]")
        left.press("ArrowRight")
        expect(page.locator("[data-motion-label]")).not_to_contain_text("Suggested")
        page.locator("[data-phrase] summary").click()
        page.locator("[data-phrase-key=tempo_percent]").fill("90")
        page.locator("[data-apply-word]").click()
        page.locator("[data-before]").click()
        status = page.locator("prosody-audition output")
        expect(status).to_have_text("Playing singer line", timeout=15000)
        page.locator("prosody-audition button").click()
        page.locator("[data-action=undo]").click()
        expect(page.locator("[data-phrase-key=tempo_percent]")).to_have_value("")
        expect(page.locator("[data-gain]")).to_have_value("")
        page.locator("[data-action=redo]").click()
        expect(page.locator("[data-phrase-key=tempo_percent]")).to_have_value("90")
        expect(page.locator("[data-gain]")).to_have_value("2.4")


@pytest.mark.parametrize("width", [390, 980])
def test_unified_duration_and_stable_gain(playwright, prosody_page, width):
    """Time belongs to the ruler. A draft gain must leave later controls in place."""
    with playwright.chromium.launch() as browser:
        page = browser.new_page(offline=True, viewport={"width": width, "height": 850})
        page.goto(prosody_page.as_uri())
        page.locator("select[data-production]").select_option(
            "songs/leaving-of-liverpool/production.json"
        )
        page.locator("[name=anchor]").select_option("7:0")
        expect(page.locator("[data-budget]")).to_contain_text("ms vowel")
        expect(page.locator("[data-sung-line],.sound-track")).to_have_count(0)
        bodies = page.locator("[data-track] [data-edge=body]:visible")
        expect(bodies).to_have_count(8)
        bodies.nth(2).click()
        expect(page.locator("[data-budget]")).to_contain_text("543 ms vowel")
        spans = page.locator("[data-track] [data-syllable]:visible")
        widths = spans.evaluate_all("els=>els.map(e=>e.getBoundingClientRect().width)")
        assert widths[2] / widths[0] == pytest.approx(751 / 293, abs=0.03)
        page.locator("[data-precision] summary").click()
        below = page.locator("[data-shape]")
        top = below.bounding_box()["y"] + page.evaluate("scrollY")
        for level in ["-23.9", "0", "12"]:
            page.locator("[data-volume]").fill(level)
            expect(page.locator("[data-effective=gain]")).to_contain_text("Reset")
            assert below.bounding_box()["y"] + page.evaluate(
                "scrollY"
            ) == pytest.approx(top, abs=1)
        page.locator("[data-zoom=in]").click()
        assert spans.nth(2).bounding_box()["width"] > widths[2]
        paper = page.locator("[data-paper]")
        for size in (width, 320):
            page.set_viewport_size({"width": size, "height": 850})
            page.locator("[data-zoom=in]").click()
            paper.evaluate("e => e.scrollLeft = e.scrollWidth")
            assert paper.evaluate("e => e.scrollLeft") > 0
            page.locator("[data-zoom=fit]").click()
            assert paper.evaluate("e => e.scrollWidth - e.clientWidth") == 0
            assert paper.evaluate("e => e.scrollLeft") == 0
            frame = paper.bounding_box()
            assert spans.first.bounding_box()["x"] >= frame["x"]
            end = spans.last.bounding_box()
            assert end["x"] + end["width"] <= frame["x"] + frame["width"]


def test_gap_and_split_on_one_ruler(playwright, prosody_page):
    """Stop a move at its neighbour and edit the internal split on a touch screen."""
    with playwright.chromium.launch() as browser:
        page = browser.new_page(
            offline=True, has_touch=True, viewport={"width": 390, "height": 844}
        )
        page.goto(prosody_page.as_uri())
        page.get_by_label("Score").select_option(
            "songs/leaving-of-liverpool/production.json"
        )
        page.locator("[name=anchor]").select_option("7:0")
        bodies = page.locator("[data-track] [data-edge=body]:visible")
        bodies.nth(2).tap()
        expect(page.locator("[data-budget]")).to_contain_text("543 ms vowel")
        edge = page.locator("[data-active] [data-edge=end]")
        edge.press("ArrowLeft")
        expect(page.locator("[data-budget]")).to_contain_text("10 ms gap")
        body = bodies.nth(2)
        body.scroll_into_view_if_needed()
        box = body.bounding_box()
        x, y = box["x"] + box["width"] / 2, box["y"] + box["height"] / 2
        page.mouse.move(x, y)
        page.mouse.down()
        page.mouse.move(x + 200, y)
        moved = body.bounding_box()
        assert moved["x"] > box["x"]
        assert moved["width"] == pytest.approx(box["width"], abs=0.1)
        assert moved["x"] + moved["width"] == pytest.approx(
            bodies.nth(3).bounding_box()["x"], abs=0.1
        )
        page.mouse.up()
        expect(page.locator("[data-effective=offset]")).to_contain_text("Reset")
        bodies.last.tap()
        page.locator("[data-mapping] > summary").click()
        page.locator("[data-map]").select_option("split")
        divide = page.locator("[data-edge=divide]:visible")
        expect(divide).to_have_count(1)
        second = page.locator("[data-edge=second]:visible")
        second.tap()
        expect(second).to_have_attribute("data-selected", "")
        fraction = page.locator("[data-division]")
        before = int(fraction.input_value())
        divide.press("ArrowRight")
        assert int(fraction.input_value()) > before
        expect(page.locator("[data-apply-word]")).to_be_enabled()
        assert page.evaluate("document.documentElement.scrollWidth === innerWidth")


def test_performance_recovery_and_portable_cast(playwright, prosody_page):
    """Recover a cast, undo across roles and transfer a copy without local state."""
    with playwright.chromium.launch() as browser:
        page = browser.new_page(offline=True)
        page.goto(prosody_page.as_uri())
        ensemble = "songs/wild-rover/ensemble.json"
        page.get_by_label("Score").select_option(ensemble)
        names = page.locator("[data-performance-list]")
        expect(names).to_be_visible(timeout=1500)
        original = names.input_value()
        singer = page.locator("select[data-singer]")

        def edit(level):
            page.locator("[data-edge=body]:visible").nth(1).click()
            if not page.locator("[data-precision]").evaluate("e=>e.open"):
                page.locator("[data-precision] summary").click()
            page.locator("[data-volume]").fill(level)
            page.locator("[data-apply-word]").click()

        edit("3")
        singer.select_option(ensemble + "#low")
        page.get_by_label("Song line").select_option(index=1)
        anchor = page.get_by_label("Song line").input_value()
        edit("-4")
        page.locator("[data-action=duplicate]").click()
        copy = names.input_value()
        assert copy != original
        name = page.locator("[data-performance-name]")
        name.fill("Vienna")
        name.press("Enter")
        edit("6")
        names.select_option(original)
        page.keyboard.press("Control+z")
        expect(page.locator("[data-gain]")).to_have_value("")
        page.get_by_label("Score").select_option(index=0)
        page.reload()
        page.get_by_role("button", name="Resume saved work").click()
        expect(page.locator("[data-storage]")).to_contain_text("Resumed", timeout=10000)
        page.get_by_label("Score").select_option(ensemble)
        expect(names).to_have_value(original)
        expect(singer).to_have_value(ensemble + "#low")
        expect(page.get_by_label("Song line")).to_have_value(anchor)
        expect(page.locator("[data-piece]")).to_have_js_property("selectedIndex", 1)
        page.keyboard.press("Control+Shift+z")
        expect(page.locator("[data-gain]")).to_have_value("-4")
        page.keyboard.press("Control+z")
        page.keyboard.press("Control+z")
        expect(singer).to_have_value(ensemble)
        page.keyboard.press("Control+y")
        expect(page.locator("[data-gain]")).to_have_value("3")
        names.select_option(copy)
        expect(name).to_have_value("Vienna")
        expect(page.locator("[data-gain]")).to_have_value("6")
        with page.expect_download() as pending:
            page.locator("[data-action=download]").click()
        path = pending.value.path()
        doc = json.loads(path.read_text())
        assert doc["performance"] == copy and doc["name"] == "Vienna"
        assert doc["production"] == ensemble and len(doc["cast"]) == 4
        assert (
            doc["cast"][ensemble + "#low"]["lines"][anchor]["articulation"][
                "syllables"
            ][1]["delivery"]["gain_db"]
            == 6
        )
        assert not {"undo", "redo", "positions", "selection"} & doc.keys()
        other = browser.new_page(offline=True)
        other.goto(prosody_page.as_uri())
        other.get_by_label("Open JSON file").set_input_files(path)
        expect(other.locator("[data-performance-list]")).to_have_value(copy)
        expect(other.locator("[data-action=undo]")).to_be_disabled()
        expect(other.locator("[data-gain]")).to_have_value("")
        other.locator("select[data-singer]").select_option(ensemble + "#low")
        other.get_by_label("Song line").select_option(anchor)
        other.locator("[data-edge=body]:visible").nth(1).click()
        expect(other.locator("[data-gain]")).to_have_value("6")


def test_reopen_mapped_history(playwright, prosody_page):
    """Restore joined and split sounds, the selected half and one release drag."""
    with playwright.chromium.launch() as browser:
        context = browser.new_context(offline=True)
        page = context.new_page()
        page.set_default_timeout(6000)
        page.goto(prosody_page.as_uri())
        page.get_by_label("Score").select_option(
            "songs/leaving-of-liverpool/production.json"
        )
        page.locator("[name=anchor]").select_option("7:0")
        bodies = page.locator("[data-edge=body]:visible")
        apply = page.locator("[data-apply-word]")
        bodies.nth(1).click()
        page.locator("[data-mapping] > summary").click()
        page.locator("[data-join]").select_option("separate")
        apply.click()
        expect(bodies).to_have_count(9)
        page.locator("[data-map]").select_option("join")
        page.locator("[data-spelling]").fill("I'm")
        page.locator("[data-displace]").check()
        apply.click()
        expect(bodies).to_have_count(8)
        bodies.nth(2).click()
        expect(page.locator("[data-budget]")).to_contain_text("543 ms vowel")
        edge = page.locator("[data-active] [data-edge=end]")
        edge.scroll_into_view_if_needed()
        box = edge.bounding_box()
        x, y = box["x"] + box["width"] / 2, box["y"] + box["height"] / 2
        page.mouse.move(x, y)
        page.mouse.down()
        page.mouse.move(x - 12, y, steps=4)
        page.mouse.up()
        expect(page.locator("[data-budget]")).to_contain_text("ms gap")
        apply.click()
        bodies.last.click()
        page.locator("[data-map]").select_option("split")
        apply.click()
        page.locator("[data-edge=second]:visible").click()
        expect(page.locator("[data-edge=second][data-selected]")).to_have_count(1)
        page.close()
        page = context.new_page()
        page.goto(prosody_page.as_uri())
        page.locator("[data-resume]").click()
        expect(page.locator("[data-edge=second][data-selected]")).to_have_count(
            1, timeout=15000
        )
        page.locator("[data-action=undo]").click()
        expect(page.locator("[data-edge=second]:visible")).to_have_count(0)
        page.keyboard.press("Control+z")
        expect(page.locator("[data-budget]")).to_contain_text("543 ms vowel")
        page.keyboard.press("Control+z")
        expect(page.locator("[data-edge=body]:visible")).to_have_count(9)
        page.locator("[data-action=redo]").click()
        expect(page.locator("[data-map]")).to_have_value("join")
        page.keyboard.press("Control+y")
        expect(page.locator("[data-budget]")).to_contain_text("ms gap")
        page.keyboard.press("Control+Shift+z")
        expect(page.locator("[data-map]")).to_have_value("split")
