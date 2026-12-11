"""Exercise offline line playback and portable multi-line prosody edits."""

import argparse
import base64
import gzip
import json
import math
import struct
from pathlib import Path
from statistics import median

from playwright.sync_api import expect, sync_playwright

# Capture the played waveform at the Web Audio boundary.
CAPTURE = """
addEventListener("click", (event) => {
  if (event.target.matches("[data-play-line]")) window.playClicked = performance.now();
}, true);
const post = Worker.prototype.postMessage;
Worker.prototype.postMessage = function (message, ...args) {
  if (message.prepare) this.addEventListener("message", ({ data }) => {
    if (data.outputs) window.firstSample = new DataView(data.outputs[0]).getInt32(8, true);
  });
  return post.call(this, message, ...args);
};
const start = AudioBufferSourceNode.prototype.start;
AudioBufferSourceNode.prototype.start = function (...args) {
  let hash = 2166136261;
  let peak = 0;
  let energy = 0;
  const samples = this.buffer.getChannelData(0);
  window.lastSamples = samples;
  for (const sample of samples) {
    energy += sample * sample;
    peak = Math.max(peak, Math.abs(sample));
    hash = Math.imul(hash ^ Math.round(sample * 1e8), 16777619);
  }
  window.lastPlayed = { hash, peak, rms: Math.sqrt(energy / samples.length), frames: samples.length, clock: this.context.currentTime, ms: performance.now() - window.playClicked };
  window.playingContext = this.context;
  return start.apply(this, args);
};
"""


def syllable_window(page) -> tuple[int, tuple[float, float, float]]:
    """Read the authored bounds from the first line's embedded clock."""
    node = page.locator("[data-audition-line]").first
    packet = gzip.decompress(base64.b64decode(node.text_content()))
    count, _ = struct.unpack_from("<II", packet)
    pairs = list(struct.iter_unpack("<dd", packet[104 : 104 + 16 * count]))
    index = min(4, count - 2)
    return index, (pairs[index - 1][1], pairs[index][1], pairs[index + 1][1])


def rms_windows(page, bounds: tuple[float, float, float]) -> list[float]:
    """Measure the selected syllable and the interior of the previous one."""
    a, b, c = bounds
    return page.evaluate(
        """(windows) => windows.map(([start, stop]) => {
          const a = Math.ceil(start * 44100) - window.firstSample;
          const b = Math.floor(stop * 44100) - window.firstSample;
          const samples = window.lastSamples.subarray(a, b);
          return Math.sqrt(samples.reduce((energy, sample) => energy + sample ** 2, 0)
            / samples.length);
        })""",
        [[a + 0.045, b - 0.045], [b + 0.045, c - 0.045]],
    )


def verify(html: Path, executable: Path | None) -> None:
    """Audition every line and reopen edits made on two different lines."""
    with (
        sync_playwright() as playwright,
        playwright.chromium.launch(executable_path=executable) as browser,
    ):
        page = browser.new_page(
            offline=True, accept_downloads=True, viewport={"width": 1280, "height": 900}
        )
        page.add_init_script(CAPTURE)
        requests = []
        errors = []
        page.on("request", lambda request: requests.append(request.url))
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.goto(html.resolve().as_uri())
        select = page.get_by_label("Song line")
        select.wait_for()
        anchors = select.locator("option").evaluate_all(
            "(options) => options.map((option) => option.value)"
        )
        assert len(anchors) > 1
        play = page.locator("[data-play-line]")
        audition = page.locator("prosody-audition output")

        def hear_line(wait_for_clock: bool = False) -> dict:
            play.click()
            expect(audition).to_have_text("Playing line", timeout=8000)
            if wait_for_clock:
                page.wait_for_function(
                    "() => playingContext.currentTime > lastPlayed.clock + 0.1"
                )
            heard = page.evaluate("lastPlayed")
            assert 0 < heard["peak"] < 1.0
            play.click()
            expect(play).to_have_text("Play line")
            return heard

        first_click = hear_line()["ms"]
        repeat_clicks = [hear_line()["ms"] for _ in range(3)]
        print(
            f"{html.stat().st_size:,} bytes, first Play {first_click:.0f} ms, "
            f"median repeat Play {median(repeat_clicks):.0f} ms."
        )
        original = {}
        for anchor in anchors:
            select.select_option(anchor)
            original[anchor] = hear_line()
            assert 0.25 < original[anchor]["peak"] < 0.252

        select.select_option(anchors[0])
        index, bounds = syllable_window(page)
        handle = page.locator("[data-level]").nth(index)
        handle.press("Home")
        soft = hear_line()
        soft_windows = rms_windows(page, bounds)
        handle.scroll_into_view_if_needed()
        box = handle.bounding_box()
        assert box is not None
        x, y = box["x"] + box["width"] / 2, box["y"] + box["height"] / 2
        page.mouse.move(x, y)
        page.mouse.down()
        page.mouse.move(x, y - 168, steps=7)
        page.mouse.up()
        expect(handle).to_have_attribute("aria-valuetext", "fff")
        loud = hear_line()
        loud_windows = rms_windows(page, bounds)
        assert soft["frames"] == loud["frames"] == original[anchors[0]]["frames"]
        untouched, edited = (
            20 * math.log10(high / low)
            for low, high in zip(soft_windows, loud_windows, strict=True)
        )
        assert abs(untouched) < 0.001, untouched
        assert abs(edited - 14.0) < 0.03, edited
        page.get_by_role("button", name="Reset line").click()

        selected = (anchors[0], anchors[-1])
        changed = {}
        for anchor in selected:
            select.select_option(anchor)
            page.get_by_role("slider", name="Timing:", exact=False).nth(1).press(
                "ArrowRight"
            )
            page.get_by_role("slider", name="Loudness:", exact=False).nth(1).press(
                "ArrowDown"
            )
            changed[anchor] = hear_line(wait_for_clock=True)["hash"]
            assert changed[anchor] != original[anchor]["hash"]

        select.select_option(selected[0])
        assert hear_line()["hash"] == changed[selected[0]]
        with page.expect_download() as download:
            page.get_by_role("button", name="Download JSON").click()
        saved = download.value.path()
        document = json.loads(saved.read_text())
        assert document["version"] == 2 and set(document["lines"]) == set(selected)
        page.reload()
        page.get_by_label("Open JSON file").set_input_files(saved)
        expect(page.locator("song-prosody > output")).to_have_text("Opened JSON.")
        for anchor in selected:
            select.select_option(anchor)
            assert hear_line()["hash"] == changed[anchor]
        play.click()
        expect(audition).to_have_text("Playing line")
        select.select_option(selected[0])
        expect(play).to_have_text("Play line")
        assert not errors, errors
        assert not any(url.startswith(("http:", "https:")) for url in requests)
        print(f"Played all {len(anchors)} lines and restored two edits offline.")
        print(
            f"One dragged loudness handle: {edited:.2f} dB selected, {untouched:.3f} dB previous syllable."
        )


def main() -> None:
    """Run the browser regression test against the live HTML artifact."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("html", type=Path)
    parser.add_argument("--chromium", type=Path)
    args = parser.parse_args()
    verify(args.html, args.chromium)


if __name__ == "__main__":
    main()
