import { test, expect, vi } from "vitest";
import { commands } from "vitest/browser";
const find = (selector) => document.querySelector(selector);
const press = (el, key, extra) =>
  el.dispatchEvent(
    new KeyboardEvent("keydown", { key, bubbles: true, ...extra }),
  );
const click = (action) => find(`[data-action="${action}"]`).click();
const status = () => find("song-prosody > output").textContent;

async function loadPage() {
  const html = await commands.productionEditor();
  const view = new DOMParser().parseFromString(html, "text/html");
  document.head.append(...view.querySelectorAll("style"));
  document.body.append(view.querySelector("main"));
  for (const name of ["editor", "audition", "song"]) {
    const path = `web/prosody/${name}.js`;
    const script = document.createElement("script");
    const source = await commands.source(path);
    script.textContent =
      source.text +
      `
//# sourceURL=${location.origin}${source.path}
`;
    document.body.append(script);
  }
  const [score] = JSON.parse(find("#catalogues").textContent);
  return score;
}

test("previews, reverses and imports edits to a prepared score", async () => {
  const score = await loadPage();
  const editor = find("prosody-editor");
  const read = () =>
    [...editor.querySelectorAll("[aria-label^=Timing]")].map((el, index) => ({
      beat: Number(el.getAttribute("aria-valuenow")),
      level: editor
        .querySelectorAll("[aria-label^=Loudness]")
        [index].getAttribute("aria-valuetext"),
    }));
  expect(find("song-prosody h2").textContent).toBe("Row Home");
  const second = () => document.querySelectorAll('[aria-label^="Timing:"]')[1];
  const before = read();
  second().focus();
  press(second(), "ArrowRight");
  expect(read()[1].beat).toBeGreaterThan(before[1].beat);
  press(second(), "z", { ctrlKey: true });
  expect(read()[1].beat).toBe(before[1].beat);
  press(second(), "y", { ctrlKey: true });
  expect(read()[1].beat).toBeGreaterThan(before[1].beat);
  click("reset");
  expect(read()[1].beat).toBe(before[1].beat);
  click("undo");
  click("redo");
  editor
    .closest("form")
    .dispatchEvent(new Event("submit", { cancelable: true }));
  const track = find("[data-track]");
  vi.spyOn(Element.prototype, "setPointerCapture").mockImplementation(() => {});
  vi.spyOn(Element.prototype, "hasPointerCapture").mockReturnValue(false);
  const pointer = (el, type, x, y) =>
    el.dispatchEvent(
      new PointerEvent(type, {
        pointerId: 1,
        bubbles: true,
        button: 0,
        clientX: x,
        clientY: y,
      }),
    );
  const target = second().getBoundingClientRect();
  pointer(track, "pointermove", target.x, target.y);
  pointer(track, "pointerup", target.x, target.y);
  press(second(), "Escape");
  press(second(), "k", { ctrlKey: true });
  pointer(second(), "pointerdown", target.x, target.y);
  pointer(second(), "pointerdown", target.x, target.y);
  pointer(track, "pointermove", target.x + 30, target.y);
  press(second(), "Shift", { shiftKey: true });
  pointer(track, "pointerup", target.x + 30, target.y);
  const loud = document.querySelectorAll('[aria-label^="Loudness:"]')[1];
  pointer(loud, "pointerdown", target.x, target.y);
  pointer(track, "pointermove", target.x, target.y - 30);
  pointer(track, "pointercancel", target.x, target.y - 30);
  press(loud, "ArrowUp");
  expect(read()[1].level).not.toBe(before[1].level);

  const production = find("[data-production]");
  const line = find("select[name=anchor]");
  line.selectedIndex = 1;
  line.dispatchEvent(new Event("change"));
  expect(find("[data-audition-command]").textContent).toContain("--line 2");
  production.dispatchEvent(new Event("change"));
  click("download");
  expect(status()).toBe("Downloaded JSON.");
  const clipboard = vi.spyOn(navigator.clipboard, "writeText");
  clipboard
    .mockResolvedValueOnce()
    .mockRejectedValueOnce(new Error("permission"));
  click("copy");
  await expect.poll(status).toBe("Copied JSON.");
  click("copy");
  await expect.poll(status).toContain("JSON selected");

  const [first] = score.lines;
  const edit = { syllables: first.syllables.map(() => ({})) };
  const paste = find("textarea");
  const importDoc = async (doc, message) => {
    paste.value = JSON.stringify(doc);
    click("paste");
    await expect.poll(status).toContain(message);
  };
  const current = {
    version: 5,
    score,
    production: score.production,
    lines: { [first.anchor]: edit },
  };
  await importDoc(current, "Opened JSON.");
  press(second(), "ArrowRight");
  press(second(), "ArrowLeft");
  expect(find('[data-action="reset"]').disabled).toBe(true);
  for (const shift of [0.5, -24000]) {
    const syllables = edit.syllables.slice();
    syllables[0] = { shift };
    await importDoc(
      { ...current, lines: { [first.anchor]: { syllables } } },
      "Invalid syllable",
    );
  }
  await importDoc(
    { ...current, score: { ...score, lines: [null] } },
    "valid score",
  );
  const invalidNotation = structuredClone(score);
  invalidNotation.lines[0].notation.starts = [];
  await importDoc({ ...current, score: invalidNotation }, "valid score");
  await importDoc({ ...current, version: 99 }, "Expected a version 5");
  await importDoc({ ...current, production: "missing" }, "valid score");
  await importDoc(
    { ...current, lines: { unknown: edit } },
    "Invalid song line",
  );
  await importDoc(
    {
      ...current,
      lines: { [first.anchor]: { syllables: [{ level: "quiet" }] } },
    },
    "Invalid syllable",
  );
  const alternate = structuredClone(score);
  alternate.title = "New score";
  alternate.production = "other/production.json";
  const transfer = new DataTransfer();
  transfer.items.add(
    new File(
      [
        JSON.stringify({
          score: alternate,
          production: alternate.production,
          version: 5,
          lines: {},
        }),
      ],
      "score.json",
    ),
  );
  const file = find('input[type="file"]');
  file.files = transfer.files;
  file.dispatchEvent(new Event("change"));
  await expect
    .poll(() => find("song-prosody h2").textContent)
    .toBe("New score");
  expect(find("[data-play-production]").disabled).toBe(true);
  production.selectedIndex = 0;
  production.dispatchEvent(new Event("change"));

  const audio = () => find("prosody-audition output").textContent;
  const solo = find("[data-play-line]");
  solo.click();
  await expect.poll(audio, { timeout: 15000 }).toBe("Playing line");
  solo.click();
  const mix = find("[data-play-production]");
  mix.click();
  await expect.poll(audio, { timeout: 15000 }).toBe("Playing production");
  mix.click();
  mix.click();
  expect(mix.textContent).toBe("Cancel");
  mix.click();
  expect(mix.textContent).toBe("Play production");
  const savedLine = find("[data-audition-line]");
  const encodedLine = savedLine.textContent;
  const malformed = new Blob([new Uint8Array([1])])
    .stream()
    .pipeThrough(new CompressionStream("gzip"));
  const bytes = new Uint8Array(await new Response(malformed).arrayBuffer());
  savedLine.textContent = btoa(String.fromCharCode(...bytes));
  solo.click();
  await expect.poll(audio).toContain("Could not play");
  savedLine.textContent = encodedLine;
  find("[data-production-packet]").textContent = "corrupt packet";
  mix.click();
  await expect.poll(audio).toContain("Could not play");
  editor.closest("main").remove();
});
