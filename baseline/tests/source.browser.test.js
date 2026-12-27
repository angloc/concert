import { expect, test } from "vitest";
import { commands } from "vitest/browser";
import { frame, script } from "./frame.js";

function storage() {
  return {
    value: null,
    getItem() {
      return this.value;
    },
    setItem(key, text) {
      this.value = text;
    },
  };
}

async function bundled(store = storage()) {
  const win = await frame();
  Object.defineProperty(win, "localStorage", {
    get: () => {
      if (!store) throw new Error("Disabled");
      return store;
    },
  });
  const doc = win.document;
  doc.body.append(
    new DOMParser()
      .parseFromString(await commands.bundledEditor(), "text/html")
      .querySelector("main"),
  );
  for (const name of ["editor", "source", "performances", "song"])
    await script(win, "src/concert/prosody/" + name + ".js");
  return win;
}

test("saves across singers and preserves the last good snapshot when storage fails", async () => {
  const store = storage();
  const win = await bundled(store);
  const find = (s) => win.document.querySelector(s);
  const change = (s, value) => {
    find(s).value = value;
    find(s).dispatchEvent(new win.Event("change"));
  };
  const ensemble = "songs/wild-rover/ensemble.json";
  change("[data-production]", ensemble);
  const first = find("[data-performance-list]").value;
  const gain = async (value) => {
    const input = find("[data-gain]");
    await expect.poll(() => find("[data-map]").disabled).toBe(false);
    input.value = value;
    input.dispatchEvent(new win.Event("input"));
    const apply = find("[data-apply-word]");
    await expect.poll(() => apply.disabled).toBe(false);
    apply.click();
  };
  await gain("4");
  change("select[data-singer]", ensemble + "#low");
  await gain("-2");
  find("[data-action=undo]").click();
  find("[data-action=duplicate]").click();
  const name = find("[data-performance-name]");
  name.value = "Cantabile";
  name.dispatchEvent(new win.KeyboardEvent("keydown", { key: "Enter" }));
  change("[data-performance-name]", "Cantabile");
  await gain("1");
  expect(find("[data-action=redo]").disabled).toBe(true);
  change("[data-performance-list]", first);
  expect(find("[data-action=redo]").disabled).toBe(false);
  const key = (node, k) =>
    node.dispatchEvent(
      new win.KeyboardEvent("keydown", {
        key: k,
        bubbles: true,
        ctrlKey: true,
      }),
    );
  key(name, "y");
  expect(find("[data-action=redo]").disabled).toBe(false);
  key(win.document.body, "y");
  expect(find("[data-gain]").value).toBe("-2");
  key(win.document.body, "z");
  key(win.document.body, "z");
  expect(find("[data-singer]").value).toBe(ensemble);
  key(win.document.body, "y");
  expect(find("[data-gain]").value).toBe("4");
  const good = store.value;
  const write = store.setItem;
  store.setItem = () => {
    throw new DOMException("Full", "QuotaExceededError");
  };
  find("[data-action=reset]").click();
  expect(find("[data-storage]").textContent).toContain("storage full");
  expect(store.value).toBe(good);
  expect(find("[data-gain]").value).toBe("");
  store.setItem = write;
  win.frameElement.remove();
  const recovered = await bundled(store);
  const get = (s) => recovered.document.querySelector(s);
  get("[data-resume]").click();
  await expect
    .poll(() => get("[data-storage]").textContent, { timeout: 15000 })
    .toContain("Resumed");
  expect(get("[data-gain]").value).toBe("4");
  expect(get("[data-performance-list]").options[1].textContent).toBe(
    "Cantabile",
  );
  get("[data-action=redo]").click();
  expect(get("[data-singer]").value).toBe(ensemble + "#low");
  expect(get("[data-gain]").value).toBe("-2");
  get("[data-action=undo]").click();
  get("[data-singer]").value = ensemble;
  get("[data-singer]").dispatchEvent(new recovered.Event("change"));
  get("[data-action=reset]").click();
  expect(get("[data-action=redo]").disabled).toBe(true);
  store.value = good + " ";
  get("[data-action=duplicate]").click();
  expect(get("[data-storage]").textContent).toContain("Another window");
  expect(store.value).toBe(good + " ");
  recovered.frameElement.remove();
  const bad = JSON.parse(good);
  bad.records.find((r) => r.document.performance === first).undo[0].after =
    null;
  store.value = JSON.stringify(bad);
  const invalid = await bundled(store);
  invalid.document.querySelector("[data-resume]").click();
  await expect
    .poll(() => invalid.document.querySelector("[data-storage]").textContent)
    .toContain("incompatible");
  expect(store.value).toBe(JSON.stringify(bad));
  invalid.frameElement.remove();
});

test("works without storage and leaves declined recovery untouched", async () => {
  const store = storage();
  store.value = "interrupted";
  for (const mode of ["unavailable", "skip", "resume"]) {
    const win = await bundled(mode === "unavailable" ? null : store);
    const find = (s) => win.document.querySelector(s);
    if (mode !== "unavailable") find("[data-" + mode + "]").click();
    await expect
      .poll(() => find("[data-storage]").textContent)
      .toContain("memory only");
    find("[data-action=duplicate]").click();
    Object.defineProperty(win.navigator, "clipboard", {
      value: undefined,
      configurable: true,
    });
    find("[data-action=copy]").click();
    expect(JSON.parse(find("textarea").value).name).toContain("copy");
    expect(store.value).toBe("interrupted");
    win.frameElement.remove();
  }
});

test("edits a bundled production and plays the selected singer and mix", async () => {
  const win = await bundled();
  const doc = win.document;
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
  const cut = await send({
    inspect: true,
    edits: {
      line,
      edit: {
        articulation: {
          syllables: [{ delivery: { release_seconds: -0.16 } }, {}, {}],
        },
      },
    },
  });
  expect(cut.error).toBeUndefined();
  expect(cut.syllables[0].finish).toBeLessThan(inspection.syllables[0].finish);
  expect(cut.syllables[1].begin).toBe(inspection.syllables[1].begin);
  const timed = await send({
    inspect: true,
    edits: {
      line,
      edit: {
        articulation: {
          ...edit.articulation,
          phrase: { tempo_percent: 80, end_percent: 120, gain_db: -2 },
        },
      },
    },
  });
  expect(timed.error).toBeUndefined();
  const duration = (item) => item.written_end - item.written_start;
  expect(
    duration(timed.syllables[0]) / duration(inspection.syllables[0]),
  ).toBeCloseTo(1.25);
  expect(
    duration(timed.syllables[2]) / duration(inspection.syllables[2]),
  ).toBeCloseTo(1.5);
  expect(timed.syllables[0].articulation.emphasis).toBe("subdued");
  const shape = async (width) =>
    send({
      edits: {
        line,
        edit: {
          articulation: {
            syllables: [
              {
                delivery: {
                  vowel_pair: { from: "FLEECE", to: "PALM", turn: 0.5, width },
                },
              },
              {},
              {},
            ],
          },
        },
      },
    });
  const narrow = await shape(0.12);
  expect(narrow.error).toBeUndefined();
  const broad = await shape(0.62);
  expect(broad.channels[0].length).toBe(narrow.channels[0].length);
  expect(
    broad.channels[0].some(
      (v, i) => Math.abs(v - narrow.channels[0][i]) > 0.0001,
    ),
  ).toBe(true);
  expect((await shape(1.2)).error).toContain("movement");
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
  // Measure the opening vowel in the actual offline singer output.
  const danny = json("catalogues").find(
    (s) => s.production === "songs/danny-boy/production.json",
  );
  const singer = json("voices")[danny.production];
  await send({
    code,
    open: {
      ...open,
      entry: danny.production,
      voice: singer,
      compiled: [...bytes(json("compiled-singers")[singer.voice])],
    },
  });
  const firstLine = danny.lines[0];
  const render = async (choice) => {
    const syllables = firstLine.syllables.map((_, i) => (i ? {} : choice));
    return (
      await send({
        edits: { line: firstLine, edit: { articulation: { syllables } } },
      })
    ).channels[0];
  };
  const level = (pcm) =>
    10 *
    Math.log10(
      pcm.slice(28000, 39000).reduce((sum, v) => sum + v * v, 0) / 11000,
    );
  const original = await render({});
  const strong = await render({
    stress: "primary",
    word_emphasis: "strongly-emphasised",
    emphasis: "strongly-emphasised",
  });
  expect(strong.length).toBe(original.length);
  expect(level(strong) - level(original)).toBeGreaterThan(4);
  expect(level(strong) - level(original)).toBeLessThan(7);
  const quiet = await render({
    stress: "primary",
    word_emphasis: "strongly-emphasised",
    emphasis: "subdued",
  });
  expect(level(quiet) - level(original)).toBeLessThan(-2);
  expect(
    strong
      .slice(88200)
      .every((v, i) => Math.abs(v - original[i + 88200]) < 1e-6),
  ).toBe(true);
  expect((await send({ edits: { line: {} } })).error).toBeTruthy();
  expect((await send({ code, open: {} })).error).toBeTruthy();
  win.frameElement.remove();
});

test("checks pronunciation before committing and preserves portable choices", async () => {
  const win = await bundled();
  const doc = win.document;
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
  expect(find("[data-reading]")).toBeNull();
  expect(find("[data-before]")).toBeTruthy();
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
  expect(
    find("[data-track]").querySelectorAll("[data-syllable]:not([hidden])")
      .length,
  ).toBe(8);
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
  find("[data-before]").click();
  await expect
    .poll(() => find("[data-before]").getAttribute("aria-pressed"), {
      timeout: 15000,
    })
    .toBe("true");
  find("[data-listen]").click();
  await expect
    .poll(() => find("[data-listen]").getAttribute("aria-pressed"), {
      timeout: 15000,
    })
    .toBe("true");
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
  const gesture = (selector, dx, dy, cancel = false) => {
    const el = find(selector);
    el.setPointerCapture = () => {};
    for (const type of [
      "pointerdown",
      "pointermove",
      cancel ? "pointercancel" : "pointerup",
    ]) {
      el.dispatchEvent(
        new win.PointerEvent(type, {
          pointerId: 42,
          bubbles: true,
          clientX: type === "pointerdown" ? 30 : 30 + dx,
          clientY: type === "pointerdown" ? 30 : 30 + dy,
        }),
      );
    }
  };
  const rod = "[data-syllable] [data-selected] + [data-level]";
  gesture(rod, 0, -9, true);
  expect(find("[data-gain]").value).toBe("");
  gesture(rod, 0, -9);
  await expect.poll(() => hint("gain")).toContain("4.5 dB");
  find(rod).dispatchEvent(
    new win.KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }),
  );
  await expect.poll(() => hint("gain")).toContain("4.4 dB");
  change("[data-volume]", "-1");
  await expect.poll(() => hint("gain")).toContain("-1 dB");
  find("[data-inherit=gain]").click();
  gesture("[data-active] [data-edge=body]", -2, 0, true);
  await expect.poll(() => apply.disabled).toBe(true);
  gesture("[data-active] [data-edge=start]", 8, 0);
  await expect.poll(() => hint("offset")).toContain("Reset");
  find("[data-inherit=offset]").click();
  await expect.poll(summary).toContain("543 ms");
  change("[data-phrase-key=tempo_percent]", "75");
  await expect.poll(() => apply.disabled).toBe(false);
  change("[data-phrase-key=tempo_percent]", "");
  await expect.poll(summary).toContain("543 ms");
  change("[data-to]", "none");
  await expect.poll(() => find("[data-motion]").hidden).toBe(true);
  expect(find("[data-from]").value).toBe("START");
  find("[data-inherit=vowels]").click();
  await expect.poll(() => apply.disabled).toBe(true);
  await expect.poll(() => find("[data-solo]").disabled).toBe(false);
  find("[data-solo]").click();
  await expect
    .poll(() => find("[data-solo]").getAttribute("aria-pressed"), {
      timeout: 15000,
    })
    .toBe("true");
  find("prosody-audition button").click();
  change("[data-from]", "FLEECE");
  await expect.poll(() => hint("vowels")).toContain("FLEECE");
  change("[data-to]", "PALM");
  await expect.poll(() => hint("vowels")).toContain("PALM");
  change("[data-to]", "none");
  await expect.poll(() => find("[data-motion]").hidden).toBe(true);
  change("[data-from]", "");
  await expect.poll(() => apply.disabled).toBe(true);
  find("[data-shape]").open = true;
  gesture("[data-window]", 5, 0, true);
  await expect.poll(summary).toContain("543 ms");
  const band = find("[data-window]");
  const touch = (type, pointerId, clientX) =>
    band.dispatchEvent(
      new win.PointerEvent(type, { pointerId, pointerType: "touch", clientX }),
    );
  const initial = find("[data-left]").value;
  const handles = () =>
    ["left", "right"].map((side) => find(`[data-${side}]`).disabled);
  touch("pointerdown", 1, 50);
  expect(handles()).toEqual([true, true]);
  touch("pointermove", 1, 30);
  const moved = find("[data-left]").value;
  expect(moved).not.toBe(initial);
  touch("pointerdown", 2, 30);
  touch("pointermove", 2, 70);
  touch("pointerup", 2, 70);
  expect(find("[data-left]").value).toBe(moved);
  touch("lostpointercapture", 1, 30);
  expect(handles()).toEqual([false, false]);
  await expect.poll(() => find("[data-left]").value).toBe(initial);
  expect(apply.disabled).toBe(true);
  gesture("[data-window]", -6, 0);
  await expect.poll(() => hint("vowels")).toContain("Reset");
  find("[data-inherit=vowels]").click();
  await expect.poll(() => apply.disabled).toBe(true);
  find("[data-active] [data-edge=end]").dispatchEvent(
    new win.KeyboardEvent("keydown", { key: "ArrowLeft" }),
  );
  await expect.poll(summary).toContain("533 ms");
  expect(find("[data-budget]").textContent).toContain("10 ms gap");
  change("[data-release]", "-5000");
  await expect.poll(summary).toContain("release");
  find("[data-inherit=release]").click();
  await expect.poll(summary).toContain("543 ms");
  change("[data-left]", "15");
  change("[data-right]", "65");
  await expect
    .poll(() => find("[data-motion-label]").textContent)
    .toContain("Centre 40%");
  find("[data-inherit=vowels]").click();
  await expect.poll(() => apply.disabled).toBe(true);
  change("[data-start]", "0");
  change("[data-gain]", "0");
  await expect.poll(() => hint("offset")).toContain("Reset → -490 ms");
  await expect.poll(() => hint("gain")).toContain("Reset → 2.5 dB");
  await expect.poll(() => apply.disabled).toBe(false);
  apply.click();
  await expect.poll(summary).toContain("136 ms");
  find("[data-inherit=gain]").click();
  expect(find("[data-gain]").value).toBe("");
  expect(find("[data-start]").value).toBe("0");
  await expect.poll(() => apply.disabled).toBe(false);
  apply.click();
  action("undo");
  expect(find("[data-gain]").value).toBe("0");
  action("undo");
  change("[data-piece]", "8");
  await expect.poll(summary).toContain("262 + 347 ms");
  expect(find("[data-motion]")).toBeTruthy();
  change("[data-left]", "45");
  change("[data-right]", "75");
  await expect
    .poll(() => find("[data-motion-label]").textContent)
    .toContain("Centre 60%");
  await expect.poll(summary).toContain("365 + 243 ms");

  expect(apply.disabled).toBe(false);
  apply.click();
  change("[data-piece]", "7");
  change(stress, "primary");
  await expect.poll(() => apply.disabled).toBe(false);
  selectSound(0);
  change(stress, "secondary");
  await expect.poll(effective).toBe("Càl-i-fór-nia");
  selectSound(2);
  change("[data-choice=emphasis]", "subdued");
  await expect.poll(() => apply.disabled).toBe(false);
  apply.click();
  await expect.poll(summary).toContain("primary");
  action("undo");
  action("redo");
  await expect.poll(effective).toBe("Càl-i-fór-nia");
  const play = find("prosody-audition button");
  await expect.poll(() => play.disabled).toBe(false);
  play.click();
  await expect
    .poll(() => find("prosody-audition output").textContent, { timeout: 15000 })
    .toBe("Playing singer line");
  play.click();
  const docText = () => find("textarea").value;
  Object.defineProperty(win.navigator, "clipboard", {
    value: undefined,
    configurable: true,
  });
  action("copy");
  const prior = JSON.parse(docText());
  prior.version = 3;
  for (const key of ["cast", "performance", "name"]) delete prior[key];
  prior.lines["7:0"].syllables = Array.from({ length: 9 }, (_, i) =>
    i ? {} : { beat: 0.0625 },
  );
  find("textarea").value = JSON.stringify(prior);
  action("paste");
  await expect
    .poll(() => find("song-prosody > output").textContent)
    .toBe("Opened JSON.");
  change("[name=anchor]", "7:0");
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
  legacy.version = 3;
  for (const key of ["cast", "performance", "name"]) delete legacy[key];
  const oldChoices = legacy.lines["7:0"].articulation.syllables;
  oldChoices[5].reading = "Càl-i-fór-nia";
  delete oldChoices[5].stress;
  delete oldChoices[7].stress;
  find("textarea").value = JSON.stringify(legacy);
  action("reset");
  action("paste");
  await expect
    .poll(() => find("song-prosody > output").textContent, { timeout: 15000 })
    .toBe("Opened JSON.");
  change("[name=anchor]", "7:0");
  change("[data-piece]", "7");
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
  const divisionHandle = find("[data-active] [data-edge=divide]");
  expect(divisionHandle.hidden).toBe(false);
  const fraction = Number(find("[data-division]").value);
  divisionHandle.dispatchEvent(
    new win.KeyboardEvent("keydown", { key: "ArrowRight" }),
  );
  expect(Number(find("[data-division]").value)).toBeGreaterThan(fraction);
  await expect.poll(() => apply.disabled).toBe(false);
  find("[data-zoom=in]").click();
  expect(find("[data-zoom=out]").disabled).toBe(false);
  find("[data-zoom=fit]").click();
  expect(find("[data-zoom=out]").disabled).toBe(true);
  const spelling = find("[data-spelling]");
  spelling.setSelectionRange(1, 2);
  find("[data-letter=i]").click();
  find("[data-accent=grave]").click();
  expect(spelling.value).toBe("nì-a");
  change("[data-spelling]", "ni-a");
  change("[data-division]", "1");
  await expect.poll(summary).toContain("40 ms");
  expect(apply.disabled).toBe(true);
  change("[data-divider]", "45");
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
    .toBe("Opened JSON as an independent copy.");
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
  expect(JSON.parse(docText()).lines).toEqual(saved.lines);
  change("[data-piece]", "7");
  saved.lines["7:0"].articulation.syllables[7].transition = "later";
  find("textarea").value = JSON.stringify(saved);
  action("paste");
  await expect
    .poll(() => find("song-prosody > output").textContent, { timeout: 15000 })
    .toContain("Could not open");
  expect(find("[data-choice=emphasis]").value).toBe("subdued");
  find("[data-reset-word]").click();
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
    .toBe("Opened JSON as an independent copy.");
  action("copy");
  const imported = JSON.parse(docText());
  expect(imported.performance).not.toBe(ensemble.performance);
  for (const bad of [
    { ...ensemble, cast: {} },
    {
      ...ensemble,
      cast: {
        ...ensemble.cast,
        [ensemble.production]: {
          ...ensemble.cast[ensemble.production],
          lines: {},
        },
      },
    },
    {
      ...ensemble,
      cast: {
        ...ensemble.cast,
        [ensemble.production + "#low"]: {
          ...ensemble.cast[ensemble.production + "#low"],
          lines: { stale: {} },
        },
      },
    },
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
    expect(JSON.parse(docText())).toEqual(imported);
  }
  win.frameElement.remove();
});
