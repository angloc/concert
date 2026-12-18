// Measure the packaged page from navigation or button click to Web Audio start.
import { chromium } from "playwright";
import { pathToFileURL } from "node:url";
import assert from "node:assert/strict";

const browser = await chromium.launch({
  executablePath: process.env.CONCERT_CHROMIUM,
});
try {
  const page = await browser.newPage({ offline: true });
  await page.goto(pathToFileURL(process.argv[2]).href);
  await page.waitForSelector("prosody-audition button:enabled");
  const results = await page.evaluate(async () => {
    const find = (selector) => document.querySelector(selector);
    const play = find("prosody-audition button");
    const status = find("prosody-audition output");
    const mix = find("[data-full-mix]");
    const results = { cold: performance.now() };
    async function until(condition) {
      const start = performance.now();
      while (!condition()) {
        if (performance.now() - start > 30000)
          throw Error(status.textContent || "Timed out");
        await new Promise(requestAnimationFrame);
      }
    }
    function select(selector, value) {
      const menu = find(selector);
      menu.value = value;
      menu.dispatchEvent(new Event("change"));
    }
    async function listen(key) {
      const start = performance.now();
      play.click();
      await until(() => status.textContent.startsWith("Playing"));
      results[key] = performance.now() - start;
      play.click();
      await until(() => !status.textContent);
    }
    const start = performance.now();
    select("[data-production]", "songs/row-home/production.json");
    await until(() => !play.disabled && !mix.parentElement.hidden);
    results.open = performance.now() - start;
    mix.click();
    await listen("first");
    await listen("replay");
    document
      .querySelectorAll("[data-level]")[1]
      .dispatchEvent(
        new KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true }),
      );
    const reset = find('[data-action="reset"]');
    if (reset.disabled) throw Error("Edit did not apply");
    await listen("edited");
    reset.click();
    await listen("reset");
    select("[data-production]", "songs/wild-rover/ensemble.json");
    const singers = find("[data-singer]");
    select("[data-singer]", singers.options[1].value);
    await until(() => !play.disabled);
    await listen("singer");
    return results;
  });
  assert.ok(Object.values(results).every(Number.isFinite));
  console.log("Milliseconds", results);
} finally {
  await browser.close();
}
