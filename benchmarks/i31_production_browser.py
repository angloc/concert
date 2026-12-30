"""Verify the complete production editor with the network disabled."""

from base64 import b64decode
from pathlib import Path

import numpy as np
from playwright.sync_api import expect, sync_playwright

CAPTURE = """
const post = Worker.prototype.postMessage;
Worker.prototype.postMessage = function(data, ...args) {
  if (data.prepare) window.productionRequest = data.packet.slice(0);
  return post.call(this, data, ...args);
};
const apply = AudioBufferSourceNode.prototype.start;
AudioBufferSourceNode.prototype.start = function(...args) {
  window.played = Array.from({length: this.buffer.numberOfChannels},
    (_, channel) => this.buffer.getChannelData(channel).slice());
  window.playedRate = this.buffer.sampleRate;
  window.timeToListen = performance.now() - window.clicked;
  return apply.apply(this, args);
};
addEventListener("click", event => {
  if (event.target.matches("[data-play-production]")) window.clicked = performance.now();
}, true);
"""


def verify(
    html: Path,
    reference: np.ndarray,
    *,
    tolerance: float = 1e-6,
    edited_packet: Path | None = None,
) -> np.ndarray:
    """Render the prepared production, then replan and play an offline timing edit."""
    with sync_playwright() as playwright, playwright.chromium.launch() as browser:
        page = browser.new_page(offline=True)
        page.add_init_script(CAPTURE)
        errors, requests = [], []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.on("request", lambda request: requests.append(request.url))
        page.goto(html.resolve().as_uri())
        play = page.locator("[data-play-production]")
        status = page.locator("prosody-audition output")

        def hear():
            play.click()
            expect(status).to_have_text("Playing production", timeout=30000)
            assert page.evaluate("playedRate") == 44100
            elapsed = page.evaluate("timeToListen")
            if play.inner_text() == "Stop":
                play.click()
            expect(play).to_have_text("Play production")
            channels = page.evaluate("""played.map(channel => {
                const bytes = new Uint8Array(channel.buffer);
                let binary = "";
                for (let i = 0; i < bytes.length; i += 8192) {
                    binary += String.fromCharCode(...bytes.subarray(i, i + 8192));
                }
                return btoa(binary);
            })""")
            waveform = np.stack(
                [np.frombuffer(b64decode(channel), dtype="<f4") for channel in channels]
            )
            return waveform, elapsed

        original, elapsed = hear()
        if (
            original.shape != reference.shape
            or np.max(np.abs(original - reference)) > tolerance
        ):
            raise ValueError("Offline playback differs from the stereo reference")
        page.get_by_role("slider", name="Timing:", exact=False).nth(1).press(
            "ArrowRight"
        )
        edited, edited_elapsed = hear()
        if edited_packet is not None:
            encoded = page.evaluate("""async () => {
                const blob = new Blob([window.productionRequest]);
                const reader = new FileReader();
                return new Promise((resolve, reject) => {
                    reader.onload = () => resolve(reader.result.split(",")[1]);
                    reader.onerror = reject;
                    reader.readAsDataURL(blob);
                });
            }""")
            edited_packet.write_bytes(b64decode(encoded))
        assert edited.shape == original.shape
        assert np.isfinite(edited).all()
        assert np.max(np.abs(edited - original)) > 1e-4
        assert not errors, errors
        assert not any(url.startswith(("http:", "https:")) for url in requests)
        print(
            f"Offline click-to-play: {elapsed:.0f} ms original, {edited_elapsed:.0f} ms edited",
            flush=True,
        )
        return edited
