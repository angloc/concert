// Read authored files, retain the offline renderer, and play a stereo result.
const openSources = document.querySelector("#open-sources");
const productionSlot = document.querySelector("#production");
let worker;
let sourceScore;
let engineDownload;

async function openEngine(file) {
  if (file) return file.arrayBuffer();
  engineDownload ??= (async () => {
    const name = JSON.parse(
      document.querySelector("#source-engine").textContent,
    );
    const response = await fetch(name);
    if (!response.ok)
      throw Error("Could not download the Wasm engine. Select a local copy.");
    return response.arrayBuffer();
  })().catch((error) => {
    engineDownload = undefined;
    throw error;
  });
  return engineDownload;
}

// Keep rapid validation and playback requests paired with their replies.
const pending = new WeakMap();
function exchange(target, data) {
  const send = () => sendRequest(target, data);
  const next = (pending.get(target) ?? Promise.resolve()).then(send, send);
  pending.set(target, next);
  return next;
}

function sendRequest(target, data) {
  return new Promise((resolve, reject) => {
    target.onmessage = ({ data }) =>
      data.error ? reject(Error(data.error)) : resolve(data);
    target.onerror = (event) => reject(Error(event.message));
    target.postMessage(data);
  });
}

function sourceWorker() {
  const script = JSON.parse(
    document.querySelector("#source-worker").textContent,
  );
  const url = URL.createObjectURL(
    new Blob([script], { type: "text/javascript" }),
  );
  try {
    return new Worker(url);
  } finally {
    URL.revokeObjectURL(url);
  }
}

openSources?.addEventListener("submit", async (event) => {
  event.preventDefault();
  const status = openSources.querySelector("output");
  const button = openSources.querySelector("button");
  button.disabled = true;
  status.textContent = "Opening production…";
  let candidate;
  try {
    const files = Object.fromEntries(
      await Promise.all(
        [...openSources.elements.sources.files]
          .filter((file) =>
            /^[^/]+\/(?:songs|singers|accents|instruments)\/.+\.(?:json|abc|txt)$/.test(
              file.webkitRelativePath,
            ),
          )
          .map(async (file) => [
            file.webkitRelativePath.split("/").slice(1).join("/"),
            await file.text(),
          ]),
      ),
    );
    const code = await openEngine(openSources.elements.engine.files[0]);
    candidate = sourceWorker();
    const result = await exchange(candidate, {
      code,
      open: { entry: openSources.elements.entry.value, files },
    });
    worker?.terminate();
    worker = candidate;
    sourceScore = result.score;
    document.querySelector("#catalogues").textContent = JSON.stringify([
      sourceScore,
    ]);
    productionSlot.replaceChildren(
      document.querySelector("#production-template").content.cloneNode(true),
    );
    status.textContent = "Ready to edit offline.";
  } catch (error) {
    candidate?.terminate();
    status.textContent = error.message;
  } finally {
    button.disabled = false;
  }
});

async function openBundle(target, entry) {
  engineDownload ??= Uint8Array.from(
    atob(document.querySelector("#engine").textContent),
    (c) => c.charCodeAt(0),
  );
  const files = JSON.parse(document.querySelector("#sources").textContent);
  const voice = JSON.parse(document.querySelector("#voices").textContent)[
    entry
  ];
  const score = JSON.parse(
    document.querySelector("#catalogues").textContent,
  ).find((s) => s.production === entry);
  if (!voice || !score) throw Error("This vocal part is not bundled.");
  const bank = JSON.parse(
    document.querySelector("#compiled-singers").textContent,
  );
  const compiled = Array.from(atob(bank[voice.voice]), (c) => c.charCodeAt(0));
  const { score: support } = await exchange(target, {
    code: engineDownload,
    open: { entry, files, voice, compiled },
  });
  return { score, support };
}

async function validateReadings(score, lines) {
  const chosen = score.lines.filter((line) => lines[line.anchor]?.articulation);
  if (!chosen.length) return;
  const target = sourceWorker();
  try {
    const bundle = await openBundle(target, score.production);
    if (!sameScore(score, bundle.score))
      throw Error(
        "The pronunciation choices need their original bundled score.",
      );
    for (const line of chosen) {
      await exchange(target, {
        inspect: true,
        edits: { line, edit: lines[line.anchor] },
      });
    }
  } finally {
    target.terminate();
  }
}

class SourceAudition extends HTMLElement {
  #button;
  #status;
  #audio;
  #node;
  #edits = {};
  #prepared = false;
  #working = false;
  #matched = true;
  #entry;
  #score;
  #label;
  #line;
  #cached;
  #mix;

  async #openBundle(entry) {
    worker?.terminate();
    const target = (worker = sourceWorker());
    sourceScore = undefined;
    this.#cached = undefined;
    this.#prepared = this.#working = false;
    this.#node?.stop();
    const status = this.querySelector("output");
    const mix = this.querySelector("[data-full-mix]");
    mix.disabled = mix.checked = false;
    this.querySelector("button").textContent = "Preview singer line";
    mix.parentElement.hidden = true;
    status.textContent = "Opening production…";
    try {
      const { score, support } = await openBundle(target, entry);
      if (worker !== target) return;
      mix.parentElement.hidden = !support.mix;
      sourceScore = score;
      status.textContent = "";
      this.load(this.#score, this.#line, null, this.#edits);
    } catch (error) {
      if (worker === target)
        status.textContent =
          "Singer rendering unavailable for this score. " + error.message;
    }
  }

  connectedCallback() {
    this.#button = this.querySelector("button");
    this.#status = this.querySelector("output");
    this.#label = this.#button.textContent;
    this.#mix = this.querySelector("[data-full-mix]");
    this.#mix?.addEventListener("change", () => {
      this.#node?.stop();
      this.#button.textContent = this.#mix.checked
        ? "Render production"
        : this.#label;
    });
    this.#button.addEventListener("click", () => this.#play());
  }

  disconnectedCallback() {
    this.#node?.stop();
    this.#audio?.close();
  }

  load(score, line, _edit, edits) {
    this.#score = score;
    this.#line = line;
    this.#edits = edits;
    if (!openSources && this.#entry !== score.production) {
      this.#entry = score.production;
      this.#openBundle(this.#entry);
    }
    this.#matched = sameScore(score, sourceScore);
    this.querySelector("button").disabled = this.#working || !this.#matched;
  }

  async #play() {
    if (this.#node) {
      this.#node.stop();
      return;
    }
    this.#working = this.#button.disabled = true;
    const target = worker;
    const full = openSources || this.#mix?.checked;
    const edits = structuredClone(this.#edits);
    const line = full ? undefined : this.#score.lines.indexOf(this.#line);
    const request = full
      ? edits
      : { line: this.#line, edit: edits[this.#line.anchor] };
    const key = JSON.stringify([line, request]);
    this.#status.textContent = full
      ? this.#prepared || !openSources
        ? "Rendering production…"
        : "Fitting the singer and rendering production…"
      : "Rendering singer line…";
    if (this.#mix) this.#mix.disabled = true;
    try {
      this.#audio ??= new AudioContext();
      await this.#audio.resume();
      if (target !== worker) return;
      if (openSources || this.#cached?.key !== key) {
        const { channels, rate } = await exchange(target, { edits: request });
        if (!this.isConnected || target !== worker) return;
        if (full) this.#prepared = true;
        const buffer = this.#audio.createBuffer(
          channels.length,
          channels[0].length,
          rate,
        );
        channels.forEach((channel, i) => buffer.copyToChannel(channel, i));
        this.#cached = { key, buffer };
      }
      const node = this.#audio.createBufferSource();
      node.buffer = this.#cached.buffer;
      node.connect(this.#audio.destination);
      node.onended = () => {
        node.disconnect();
        this.#node = undefined;
        this.#button.textContent = this.#mix?.checked
          ? "Render production"
          : this.#label;
        this.#status.textContent = "";
      };
      this.#node = node;
      node.start();
      this.#button.textContent = "Stop";
      this.#status.textContent = full
        ? "Playing production"
        : "Playing singer line";
    } catch (error) {
      this.#status.textContent = error.message;
    } finally {
      if (this.#mix) this.#mix.disabled = false;
      this.#working = false;
      this.#button.disabled = !this.#matched;
    }
  }
}

customElements.define("prosody-audition", SourceAudition);

// Keep the text selection while the author chooses a vowel and a stress.
function accentPicker(panel, reading) {
  const letters = panel.querySelector("[data-letters]");
  const acute = panel.querySelector("[data-accent=acute]");
  const grave = panel.querySelector("[data-accent=grave]");
  const clear = () => {
    for (const button of letters.children)
      button.setAttribute("aria-pressed", "false");
    acute.disabled = grave.disabled = true;
    acute.textContent = "´ Main stress";
    grave.textContent = "` Lighter stress";
  };
  for (const vowel of "aeiouyAEIOUY") {
    const button = document.createElement("button");
    button.type = "button";
    button.dataset.letter = vowel;
    button.textContent = vowel;
    button.addEventListener("click", () => {
      clear();
      button.setAttribute("aria-pressed", "true");
      for (const [key, mark] of [
        [acute, "\u0301"],
        [grave, "\u0300"],
      ]) {
        const glyph = (vowel + mark).normalize("NFC");
        key.disabled = false;
        key.textContent =
          glyph + (key === acute ? " Main stress" : " Lighter stress");
        key.onclick = () => {
          reading.setRangeText(
            glyph,
            reading.selectionStart,
            reading.selectionEnd,
            "end",
          );
          reading.focus();
          clear();
          reading.dispatchEvent(new Event("input", { bubbles: true }));
        };
      }
    });
    letters.append(button);
  }
  return clear;
}

// Keep proposed readings outside the undo history until the engine accepts them.
class DictionPanel {
  constructor(panel, save) {
    const find = (selector) => panel.querySelector(selector);
    const piece = find("[data-piece]");
    const reading = find("[data-reading]");
    const clearAccent = accentPicker(panel, reading);
    const fields = [...panel.querySelectorAll("[data-choice]")];
    const gain = find("[data-gain]");
    const offset = find("[data-offset]");
    const join = find("[data-join]");
    const as = find("[data-as]");
    const vowels = find("[data-vowels]");
    const from = find("[data-from]");
    const to = find("[data-to]");
    const turn = find("[data-turn]");
    const inputs = [...panel.querySelectorAll("[data-delivery]")];
    const apply = find("[data-apply-word]");
    const reset = find("[data-reset-word]");
    const output = find("output");
    const labels = {
      stress: ["unstressed", "secondary", "primary"],
      emphasis: ["subdued", "normal", "emphasised", "strongly-emphasised"],
      connection: ["glide", "separate"],
      transition: ["earlier", "later"],
    };
    for (const field of fields) {
      field.add(new Option("Automatic", ""));
      for (const key of labels[field.dataset.choice])
        field.add(
          new Option(
            key[0].toUpperCase() + key.slice(1).replaceAll("-", " "),
            key,
          ),
        );
    }
    const resets = new Map();
    for (const [key, control] of [
      ["reading", reading],
      ["gain", gain],
      ["offset", offset],
      ["join", join],
      ["vowels", vowels],
      ...fields.map((field) => [field.dataset.choice, field]),
    ]) {
      const label = control.parentElement;
      const button = document.createElement("button");
      button.type = "button";
      button.dataset.inherit = key;
      button.textContent = "Reset";
      button.setAttribute(
        "aria-label",
        "Reset " + label.firstChild.textContent.trim(),
      );
      const group = document.createElement("div");
      label.replaceWith(group);
      group.append(label, button);
      button.addEventListener("click", () => {
        control.value = "";
        control.focus();
        check();
      });
      resets.set(control, button);
    }
    let line, edit, first, last, index, current, pendingEdit;
    let revision = 0;
    const choices = () => current.map((item) => ({ ...item }));
    const proposed = (list) => {
      const next = { ...edit };
      if (list.some((c) => Object.keys(c).length))
        next.articulation = { syllables: list };
      else delete next.articulation;
      return Object.keys(next).length ? next : null;
    };
    const check = async () => {
      for (const [control, button] of resets) {
        button.disabled = !control.value;
        button.textContent = control.value ? "Reset" : "Inherited";
      }
      const id = ++revision;
      apply.disabled = true;
      const list = choices();
      list[index] = {};
      for (const field of fields)
        if (field.value) list[index][field.dataset.choice] = field.value;
      if (reading.value.trim()) list[first].reading = reading.value.trim();
      else delete list[first].reading;
      const pair = vowels.value === "pair";
      const contracted = join.value === "join";
      for (const control of [from, to, turn])
        control.parentElement.hidden = !pair;
      as.parentElement.hidden = !contracted;
      const delivery = {};
      if (offset.value) delivery.late_seconds = Number(offset.value) / 1000;
      if (gain.value) delivery.gain_db = Number(gain.value);
      if (join.value)
        delivery.join_next_as = contracted
          ? as.value.trim().toLowerCase().replaceAll("’", "'")
          : "";
      if (vowels.value === "single") delivery.single_vowel = true;
      if (pair)
        delivery.vowel_pair = {
          from:
            from.value || current[index].delivery?.vowel_pair?.from || "FLEECE",
          to: to.value || current[index].delivery?.vowel_pair?.to || "PALM",
          turn: Number(turn.value) / 100,
        };
      if (Object.keys(delivery).length) list[index].delivery = delivery;
      const candidate = proposed(list);
      output.textContent = "Checking the notes…";
      output.removeAttribute("aria-invalid");
      try {
        if (contracted && !delivery.join_next_as)
          throw Error("Enter the joined word.");
        if (
          inputs.some(
            (input) => !input.parentElement.hidden && !input.validity.valid,
          )
        )
          throw Error("Check the highlighted value and its range.");
        const result = await exchange(worker, {
          inspect: true,
          edits: { line, edit: candidate },
        });
        if (id !== revision) return;
        const selected = result.syllables[index];
        if (!from.options.length) {
          for (const menu of [from, to]) {
            for (const set of result.syllables[0].targets)
              menu.add(new Option(set, set));
          }
          from.value = delivery.vowel_pair?.from ?? "FLEECE";
          to.value = delivery.vowel_pair?.to ?? "PALM";
        }
        const a = selected.articulation;
        const effective = selected.delivery ?? {};
        offset.placeholder = String(
          Math.round((effective.late_seconds ?? 0) * 1000),
        );
        gain.placeholder = String(effective.gain_db ?? 0);
        if (!pair) {
          from.value = effective.vowel_pair?.from ?? "FLEECE";
          to.value = effective.vowel_pair?.to ?? "PALM";
          turn.value = String(
            Math.round((effective.vowel_pair?.turn ?? 0.5) * 10000) / 100,
          );
        }
        if (!contracted) as.value = selected.sung_as ?? "";
        const labels =
          list[first].reading?.split("-") ?? line.syllables.slice(first, last);
        const parts = labels.map((label, i) => {
          const n = result.syllables[first + i].notes;
          return (
            label.replace(/-$/, "") + " · " + n + (n === 1 ? " note" : " notes")
          );
        });
        find("[data-assignment]").textContent = parts.join("   /   ");
        output.textContent =
          "Syllable " +
          (index + 1) +
          " · " +
          (a
            ? a.stress +
              " (" +
              a.stress_source +
              ") · " +
              a.emphasis +
              " emphasis"
            : "original timing") +
          " · " +
          selected.vowels.join(" + ") +
          " ms vowel" +
          (selected.sung_as
            ? " · sung as " +
              selected.sung_as +
              " across " +
              selected.notes +
              " notes"
            : "") +
          (effective.vowel_pair
            ? " · " +
              effective.vowel_pair.from +
              " → " +
              effective.vowel_pair.to +
              " at " +
              Math.round(effective.vowel_pair.turn * 100) +
              "%"
            : "") +
          (a?.glide ? " · glide" : "") +
          (a?.transition ? " · " + a.transition + " change" : "");
        pendingEdit = candidate;
        apply.disabled = sameScore(list, current);
      } catch (error) {
        if (id === revision) {
          output.setAttribute("aria-invalid", "true");
          output.textContent = line.anchor + " · " + error.message;
        }
      }
    };
    const select = () => {
      clearAccent();
      index = piece.selectedIndex;
      const items = edit?.syllables;
      const beat = line.notation.starts[index];
      find("[data-reset-beat]").disabled =
        !items ||
        items[index].beat === beat ||
        items[index - 1]?.beat >= beat ||
        items[index + 1]?.beat <= beat;
      find("[data-reset-level]").disabled = !items?.[index].level;
      first = index;
      while (first > 0 && line.syllables[first - 1].endsWith("-")) first--;
      last = index + 1;
      while (
        last < line.syllables.length &&
        line.syllables[last - 1].endsWith("-")
      )
        last++;
      reading.placeholder = line.syllables.slice(first, last).join("");
      reading.value = current[first].reading ?? "";
      const d = current[index].delivery ?? {};
      gain.value = d.gain_db ?? "";
      offset.value =
        d.late_seconds == null ? "" : String(d.late_seconds * 1000);
      join.value =
        d.join_next_as == null ? "" : d.join_next_as ? "join" : "separate";
      as.value = d.join_next_as ?? "";
      vowels.value = d.vowel_pair ? "pair" : d.single_vowel ? "single" : "";
      from.value = d.vowel_pair?.from ?? "FLEECE";
      to.value = d.vowel_pair?.to ?? "PALM";
      turn.value = String((d.vowel_pair?.turn ?? 0.5) * 100);
      for (const field of fields)
        field.value = current[index][field.dataset.choice] ?? "";
      reset.disabled = !current
        .slice(first, last)
        .some((c) => Object.keys(c).length);
      find("[data-assignment]").textContent = reading.placeholder;
      check();
    };
    this.load = (score, selected, stored) => {
      const prior = line === selected ? piece.selectedIndex : 0;
      ++revision;
      panel.disabled = !sameScore(
        score,
        sourceScore ??
          JSON.parse(document.querySelector("#catalogues").textContent).find(
            (s) => s.production === score.production,
          ),
      );
      panel.hidden = panel.disabled;
      if (panel.disabled) return;
      if (panel.dataset.production !== score.production) {
        panel.dataset.production = score.production;
        from.replaceChildren();
        to.replaceChildren();
      }
      line = selected;
      edit = stored;
      current = edit?.articulation?.syllables ?? line.syllables.map(() => ({}));
      piece.replaceChildren(
        ...line.syllables.map((s, i) => new Option(i + 1 + " · " + s, i)),
      );
      piece.selectedIndex = prior;
      select();
    };
    for (const key of ["beat", "level"]) {
      find("[data-reset-" + key + "]").addEventListener("click", () => {
        const syllables = edit.syllables.map((item) => ({ ...item }));
        if (key === "beat") syllables[index].beat = line.notation.starts[index];
        else delete syllables[index].level;
        const next = { ...edit, syllables };
        if (
          syllables.every(
            (item, i) => !item.level && item.beat === line.notation.starts[i],
          )
        )
          delete next.syllables;
        save(Object.keys(next).length ? next : null);
      });
    }
    piece.addEventListener("change", select);
    reading.addEventListener("input", check);

    // A second check on blur would disable Apply between pointer down and click.
    for (const field of [...fields, ...inputs])
      field.addEventListener(
        field.tagName === "INPUT" ? "input" : "change",
        check,
      );
    apply.addEventListener("click", () => save(pendingEdit));
    reset.addEventListener("click", () => {
      const list = choices();
      for (let i = first; i < last; i++) list[i] = {};
      save(proposed(list));
    });
    this.focus = (i) => {
      if (!panel.disabled && piece.selectedIndex !== i) {
        piece.selectedIndex = i;
        select();
      }
    };
  }
}
