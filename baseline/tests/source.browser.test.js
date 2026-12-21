import { expect, test } from "vitest";
import { commands } from "vitest/browser";
import { frame, script } from "./frame.js";

test("edits a bundled production and plays the selected singer and mix", async () => {
  const win = await frame();
  const html = await commands.bundledEditor();
  const doc = win.document;
  const main = new DOMParser()
    .parseFromString(html, "text/html")
    .querySelector("main");
  doc.body.append(main);
  for (const name of ["editor", "source", "song"]) {
    await script(win, "src/concert/prosody/" + name + ".js");
  }
  const play = doc.querySelector("prosody-audition button");
  const status = doc.querySelector("prosody-audition output");
  const mix = doc.querySelector("[data-full-mix]");
  const score = doc.querySelector("[data-production]");
  const select = (value) => {
    score.value = value;
    score.dispatchEvent(new win.Event("change"));
  };
  expect(score.value).toContain("danny-boy");
  await expect.poll(() => play.disabled).toBe(false);
  play.click();
  await expect
    .poll(() => status.textContent, { timeout: 15000 })
    .toBe("Playing singer line");
  play.click();
  await expect.poll(() => status.textContent, { timeout: 15000 }).toBe("");
  select("songs/row-home/production.json");
  await expect.poll(() => mix.disabled).toBe(false);
  await expect
    .poll(() => play.disabled || mix.parentElement.hidden)
    .toBe(false);
  mix.click();
  play.click();
  await expect
    .poll(() => status.textContent, { timeout: 15000 })
    .toBe("Playing production");
  play.click();
  await expect.poll(() => status.textContent, { timeout: 15000 }).toBe("");
  play.click();
  await expect
    .poll(() => status.textContent, { timeout: 15000 })
    .toBe("Playing production");
  select("songs/wild-rover/ensemble.json");
  const singer = doc.querySelector("[data-singer]");
  await expect.poll(() => singer.options.length).toBeGreaterThan(1);
  singer.selectedIndex = 1;
  singer.dispatchEvent(new win.Event("change"));
  await expect.poll(() => play.disabled).toBe(false);
  expect(mix.parentElement.hidden).toBe(true);
  const audition = doc.querySelector("prosody-audition");
  audition.remove();
  win.frameElement.remove();
});

test("opens source files and retries a failed engine download", async () => {
  const win = await frame(
    '<form id="open-sources"><input name="sources" type="file"><input name="engine" type="file"><input name="entry" value="production.json"><button>Open</button><output></output></form><main id="production"></main><template id="production-template"><p>Loaded</p></template><script id="source-worker" type="application/json">""</script><script id="source-engine" type="application/json">"engine.wasm"</script><script id="catalogues" type="application/json">[]</script>',
  );
  const doc = win.document;
  const form = doc.querySelector("form");
  const output = doc.querySelector("output");
  const sources = new win.DataTransfer();
  const score = new win.File(["score"], "score.abc");
  Object.defineProperty(score, "webkitRelativePath", {
    value: "src/songs/p/score.abc",
  });
  sources.items.add(score);
  form.elements.sources.files = sources.files;
  let ok = false;
  win.fetch = async () =>
    new Response(new Uint8Array(16), { status: ok ? 200 : 404 });
  let reply = { score: { production: "test" } };
  let opening;
  win.Worker = class {
    postMessage(data) {
      opening = data.open;
      queueMicrotask(() => this.onmessage({ data: reply }));
    }
    terminate() {}
  };
  await script(win, "src/concert/prosody/source.js");
  const submit = () =>
    form.dispatchEvent(new win.Event("submit", { cancelable: true }));
  submit();
  await expect.poll(() => output.textContent).toContain("Could not download");
  ok = true;
  submit();
  await expect.poll(() => output.textContent).toBe("Ready to edit offline.");
  expect(opening.files).toEqual({ "songs/p/score.abc": "score" });
  expect(doc.querySelector("main p").textContent).toBe("Loaded");
  const local = new win.DataTransfer();
  local.items.add(new win.File([new Uint8Array(16)], "engine.wasm"));
  form.elements.engine.files = local.files;
  reply = { error: "Invalid score" };
  submit();
  await expect.poll(() => output.textContent).toBe("Invalid score");
  win.frameElement.remove();
});

test("the source worker returns the score, stereo PCM and render diagnostics", async () => {
  const win = await frame();
  const html = new DOMParser().parseFromString(
    await commands.bundledEditor(),
    "text/html",
  );
  const json = (id) => JSON.parse(html.getElementById(id).textContent);
  const score = json("catalogues").find((item) =>
    item.production.includes("row-home"),
  );
  const entry = score.production;
  const voice = json("voices")[entry];
  const bytes = (text) =>
    win.Uint8Array.from(win.atob(text), (c) => c.charCodeAt(0));
  const code = bytes(html.getElementById("engine").textContent);
  const open = {
    entry,
    voice,
    files: json("sources"),
    compiled: [...bytes(json("compiled-singers")[voice.voice])],
  };
  let reply;
  win.postMessage = (data) => {
    reply = data;
  };
  await script(win, "src/concert/prosody/source-worker.js");
  const send = async (data) => {
    await win.onmessage({ data });
    return reply;
  };
  expect((await send({ code, open })).score.mix).toBe(true);
  const line = score.lines[0];
  const edit = {
    articulation: { syllables: [{ emphasis: "subdued" }, {}, {}] },
  };
  const inspection = await send({ inspect: true, edits: { line, edit } });
  expect(inspection.error).toBeUndefined();
  expect(inspection.syllables[0].articulation.emphasis).toBe("subdued");
  expect(inspection.syllables[0].vowel_ms).toBeGreaterThan(0);
  expect(
    (
      await send({
        inspect: true,
        edits: {
          line,
          edit: { articulation: { syllables: [{ reading: "ro-w" }, {}, {}] } },
        },
      })
    ).error,
  ).toContain("2 syllables");
  const result = await send({ edits: { line, edit } });
  expect(result.rate).toBe(44100);
  expect(result.channels[0].length).toBeGreaterThan(1000);
  voice.guide = [{ marks: [{ stress: "secondary" }] }, {}, {}, {}, {}, {}];
  await send({ code, open });
  const guided = await send({ inspect: true, edits: { line, edit } });
  expect(guided.syllables[0].articulation.stress).toBe("secondary");
  expect(guided.syllables[0].articulation.emphasis).toBe("subdued");
  edit.articulation.syllables[0].stress = "secondary";
  const savedChoice = JSON.stringify(edit);
  voice.guide[0].marks[0].stress = "primary";
  await send({ code, open });
  const reopened = await send({
    inspect: true,
    edits: { line, edit: JSON.parse(savedChoice) },
  });
  expect(reopened.syllables[0].articulation).toMatchObject({
    stress: "secondary",
    stress_source: "override",
    emphasis: "subdued",
  });
  expect((await send({ edits: { line: {} } })).error).toBeTruthy();
  expect((await send({ code, open: {} })).error).toBeTruthy();
  win.frameElement.remove();
});

test("checks pronunciation before committing and preserves portable choices", async () => {
  const win = await frame();
  const doc = win.document;
  doc.body.append(
    new DOMParser()
      .parseFromString(await commands.bundledEditor(), "text/html")
      .querySelector("main"),
  );
  for (const name of ["editor", "source", "song"])
    await script(win, "src/concert/prosody/" + name + ".js");
  const find = (s) => doc.querySelector(s);
  const change = (s, value) => {
    const el = find(s);
    el.value = value;
    el.dispatchEvent(
      new win.Event(el.tagName === "INPUT" ? "input" : "change", {
        bubbles: true,
      }),
    );
  };
  const action = (name) => find('[data-action="' + name + '"]').click();
  change("[data-production]", "songs/leaving-of-liverpool/production.json");
  change("[name=anchor]", "7:0");
  expect(find("[data-diction]")).toBeTruthy();
  const summary = () => find("[data-diction] output").textContent;
  const apply = find("[data-apply-word]");
  await expect.poll(() => find("[data-piece]").options.length).toBe(9);
  doc
    .querySelectorAll("[data-syllable]")[7]
    .querySelector("[role=slider]")
    .dispatchEvent(new win.Event("focusin", { bubbles: true }));
  expect(find("[data-piece]").selectedIndex).toBe(7);
  await expect.poll(summary).toContain("primary");
  const stress = "[data-choice=stress]";
  const wordFocus = "[data-choice=word_emphasis]";
  const syllable = "[data-choice=emphasis]";
  const effective = () => find("[data-effective-word]").textContent;
  const selectSound = (n) =>
    find("[data-effective-word]").querySelectorAll("button")[n].click();
  const hint = (key) => find('[data-effective="' + key + '"]').textContent;
  expect(find("[data-effective-word]")).toBeTruthy();
  expect(effective()).toBe("Cal-i-fór-nia");
  change(wordFocus, "strongly-emphasised");
  await expect.poll(() => hint("emphasis")).toContain("strongly-emphasised");
  change(syllable, "subdued");
  await expect
    .poll(() => hint("emphasis"))
    .toContain("Reset → strongly-emphasised");
  expect(effective()).toBe("Cal-i-fór-nia");
  change(wordFocus, "emphasised");
  await expect.poll(() => hint("emphasis")).toContain("Reset → emphasised");
  find("[data-inherit=emphasis]").click();
  await expect.poll(() => hint("emphasis")).toContain("emphasised · word");
  selectSound(0);
  await expect.poll(() => find("[data-piece]").selectedIndex).toBe(5);
  change(stress, "primary");
  await expect.poll(effective).toBe("Cál-i-for-nia");
  expect(
    find("[data-effective-word] [aria-pressed=true]").getAttribute(
      "aria-label",
    ),
  ).toContain("primary");
  expect(find("[data-effective-word] [data-local]")).toBeTruthy();
  await expect.poll(() => hint("stress")).toContain("Reset → unstressed");
  selectSound(2);
  await expect.poll(() => hint("stress")).toContain("moved primary");
  change(stress, "primary");
  await expect.poll(summary).toContain("conflicting primary");
  expect(apply.disabled).toBe(true);
  change(stress, "unstressed");
  await expect.poll(() => apply.disabled).toBe(false);
  selectSound(0);
  await expect.poll(() => find(stress).value).toBe("primary");
  find("[data-inherit=stress]").click();
  await expect.poll(effective).toBe("Cal-i-for-nia");
  selectSound(2);
  await expect.poll(() => find(stress).value).toBe("unstressed");
  change(stress, "primary");
  await expect.poll(() => hint("stress")).toContain("Reset → primary");
  expect(
    find("[data-effective-word] [aria-pressed=true]").hasAttribute(
      "data-local",
    ),
  ).toBe(true);
  apply.click();
  await expect.poll(() => find(stress).value).toBe("primary");
  action("undo");
  await expect.poll(() => find(stress).value).toBe("");
  change("[data-piece]", "2");
  await expect.poll(() => hint("stress")).toContain("joined");
  expect(find(stress).disabled).toBe(true);
  selectSound(0);
  await expect.poll(() => find("[data-piece]").selectedIndex).toBe(1);
  await expect.poll(summary).toContain("i'm");
  change("[data-join]", "separate");
  await expect.poll(() => apply.disabled).toBe(false);
  apply.click();
  await expect.poll(summary).toContain("ms vowel");
  change("[data-map]", "join");
  change("[data-spelling]", "I'm");
  await expect.poll(summary).toContain("set aside");
  find("[data-displace]").click();
  await expect.poll(() => apply.disabled).toBe(false);
  expect(find("[data-assignment]").textContent).toContain("1 sung");
  find("[data-listen]").click();
  await expect
    .poll(() => find("prosody-audition output").textContent, { timeout: 15000 })
    .toBe("Playing singer line");
  find("prosody-audition button").click();
  apply.click();
  await expect.poll(() => find("[data-map]").value).toBe("join");
  action("undo");
  await expect.poll(summary).toContain("ms vowel");
  expect(summary()).not.toContain("i'm");
  action("undo");
  await expect.poll(summary).toContain("i'm");
  change("[data-piece]", "3");
  await expect.poll(summary).toContain("543 ms");
  change("[data-offset]", "0");
  change("[data-gain]", "0");
  await expect.poll(() => hint("offset")).toContain("Reset → -490 ms");
  await expect.poll(() => hint("gain")).toContain("Reset → 2.5 dB");
  await expect.poll(() => apply.disabled).toBe(false);
  apply.click();
  await expect.poll(summary).toContain("136 ms");
  find("[data-inherit=gain]").click();
  expect(find("[data-gain]").value).toBe("");
  expect(find("[data-offset]").value).toBe("0");
  await expect.poll(() => apply.disabled).toBe(false);
  apply.click();
  action("undo");
  expect(find("[data-gain]").value).toBe("0");
  action("undo");
  change("[data-piece]", "8");
  await expect.poll(summary).toContain("262 + 347 ms");
  change("[data-vowels]", "pair");
  change("[data-turn]", "60");
  await expect.poll(summary).toContain("365 + 243 ms");
  find("[data-turn]").dispatchEvent(new win.Event("change"));
  expect(apply.disabled).toBe(false);
  apply.click();
  change("[data-piece]", "7");
  change("[data-reading]", "Cal-i-fór-ni-a");
  await expect.poll(summary).toContain("5 syllables");
  expect(apply.disabled).toBe(true);
  change("[data-reading]", "Cal-i-for-nia");
  const word = find("[data-reading]");
  word.setSelectionRange(1, 2);
  find("[data-letter=a]").click();
  find("[data-accent=grave]").click();
  expect(word.value).toBe("Càl-i-for-nia");
  expect(word.selectionStart).toBe(2);
  word.setSelectionRange(7, 8);
  find("[data-letter=o]").click();
  find("[data-accent=acute]").click();
  expect(word.value).toBe("Càl-i-fór-nia");
  expect(doc.activeElement).toBe(word);
  change("[data-choice=emphasis]", "subdued");
  await expect.poll(() => apply.disabled).toBe(false);
  apply.click();
  await expect.poll(summary).toContain("primary");
  action("undo");
  expect(find("[data-reading]").value).toBe("");
  action("redo");
  expect(find("[data-reading]").value).toBe("Cal-i-for-nia");
  await expect.poll(effective).toBe("Càl-i-fór-nia");
  const play = find("prosody-audition button");
  await expect.poll(() => play.disabled).toBe(false);
  play.click();
  await expect
    .poll(() => find("prosody-audition output").textContent, { timeout: 15000 })
    .toBe("Playing singer line");
  play.click();
  const timing = find("[data-timing]");
  timing.dispatchEvent(
    new win.KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true }),
  );
  const docText = () => find("textarea").value;
  Object.defineProperty(win.navigator, "clipboard", {
    value: undefined,
    configurable: true,
  });
  action("copy");
  const saved = JSON.parse(docText());
  expect(saved.lines["7:0"].articulation.syllables[5].stress).toBe("secondary");
  expect(saved.lines["7:0"].articulation.syllables[7].stress).toBe("primary");
  expect(saved.lines["7:0"].articulation.syllables[7].emphasis).toBe("subdued");
  expect(
    saved.lines["7:0"].articulation.syllables[8].delivery.vowel_pair.turn,
  ).toBe(0.6);
  expect(saved.lines["7:0"].syllables[0].beat).toBeGreaterThan(0);
  expect(saved.lines["7:0"].syllables[0]).not.toHaveProperty("level");
  expect(saved.lines["7:0"].syllables[1]).toEqual({});
  change("[data-piece]", "0");
  find("[data-reset-beat]").click();
  action("copy");
  expect(JSON.parse(docText()).lines["7:0"].syllables).toBeUndefined();
  action("undo");
  const legacy = JSON.parse(JSON.stringify(saved));
  const oldChoices = legacy.lines["7:0"].articulation.syllables;
  oldChoices[5].reading = "Càl-i-fór-nia";
  delete oldChoices[5].stress;
  delete oldChoices[7].stress;
  find("textarea").value = JSON.stringify(legacy);
  action("reset");
  expect(find("[data-reading]").value).toBe("");
  action("paste");
  await expect
    .poll(() => find("song-prosody > output").textContent, { timeout: 15000 })
    .toBe("Opened JSON.");
  change("[name=anchor]", "7:0");
  change("[data-piece]", "7");
  expect(find("[data-reading]").value).toBe("Cal-i-for-nia");
  await expect.poll(effective).toBe("Càl-i-fór-nia");
  change("[data-piece]", "8");
  await expect.poll(summary).toContain("365 + 243 ms");
  expect(find("[data-map]")).toBeTruthy();
  change("[data-map]", "split");
  await expect.poll(summary).toContain("set aside");
  expect(apply.disabled).toBe(true);
  find("[data-displace]").click();
  await expect.poll(() => apply.disabled).toBe(false);
  expect(find("[data-assignment]").textContent).toContain("ni-a");
  change("[data-division]", "1");
  await expect.poll(summary).toContain("40 ms");
  expect(apply.disabled).toBe(true);
  change("[data-division]", "45");
  await expect.poll(() => apply.disabled).toBe(false);
  apply.click();
  action("copy");
  const split = JSON.parse(docText());
  expect(split.version).toBe(4);
  expect(split.lines["7:0"].articulation.mappings[0].division).toEqual([
    45, 100,
  ]);
  action("undo");
  await expect.poll(summary).toContain("365 + 243 ms");
  action("redo");
  action("reset");
  action("paste");
  await expect
    .poll(() => find("song-prosody > output").textContent, { timeout: 15000 })
    .toBe("Opened JSON.");
  change("[name=anchor]", "7:0");
  change("[data-piece]", "8");
  await expect.poll(() => find("[data-map]").value).toBe("split");
  await expect.poll(effective).toBe("Càl-i-fór-ni-a");
  selectSound(4);
  await expect
    .poll(() => find("[data-effective-word] [aria-pressed=true]")?.textContent)
    .toBe("a");
  change("[data-division]", "55");
  await expect.poll(() => apply.disabled).toBe(false);
  apply.click();
  await expect.poll(() => find("[data-map]").value).toBe("split");
  change("[data-map]", "restore");
  await expect.poll(() => apply.disabled).toBe(false);
  apply.click();
  await expect.poll(summary).toContain("365 + 243 ms");
  action("copy");
  expect(JSON.parse(docText())).toEqual(saved);
  change("[data-piece]", "7");
  saved.lines["7:0"].articulation.syllables[7].transition = "later";
  find("textarea").value = JSON.stringify(saved);
  action("paste");
  await expect
    .poll(() => find("song-prosody > output").textContent, { timeout: 15000 })
    .toContain("Could not open");
  expect(find("[data-choice=emphasis]").value).toBe("subdued");
  find("[data-reset-word]").click();
  expect(find("[data-reading]").value).toBe("");
  change("[data-production]", "songs/wild-rover/ensemble.json");
  await expect.poll(() => find("[data-map]").disabled).toBe(false);
  change("[data-map]", "move");
  change("[data-division]", "46");
  await expect.poll(() => apply.disabled).toBe(false);
  apply.click();
  action("copy");
  const ensemble = JSON.parse(docText());
  expect(Object.keys(ensemble.cast).length).toBeGreaterThan(1);
  action("paste");
  await expect
    .poll(() => find("song-prosody > output").textContent, { timeout: 15000 })
    .toBe("Opened JSON.");
  for (const bad of [
    { ...ensemble, cast: {} },
    {
      ...ensemble,
      cast: { ...ensemble.cast, [ensemble.production]: { revision: "old" } },
    },
  ]) {
    find("textarea").value = JSON.stringify(bad);
    action("paste");
    await expect
      .poll(() => find("song-prosody > output").textContent, { timeout: 15000 })
      .toContain("Could not open");
    action("copy");
    expect(JSON.parse(docText())).toEqual(ensemble);
  }
  win.frameElement.remove();
});
