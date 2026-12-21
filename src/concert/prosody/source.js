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

// A guide is an input method. Once the planner accepts it, keep each mark
// as a single explicit stress and leave the score's spelling alone.
function plainReading(text) {
  return text
    .normalize("NFD")
    .replace(/[\u0300\u0301]/gu, "")
    .normalize("NFC");
}

function acceptMarks(choices, result) {
  for (const [i, choice] of choices.entries()) {
    if (choice.reading) choice.reading = plainReading(choice.reading);
    const art = result[i].articulation;
    if (
      art?.stress_source === "reading" &&
      result[i].source === result[0].positions[i]
    )
      choice.stress = art.stress;
  }
}

function accented(label, stress) {
  const mark =
    stress === "primary" ? "\u0301" : stress === "secondary" ? "\u0300" : "";
  return plainReading(label)
    .replace(/[aeiouy]/iu, "$&" + mark)
    .normalize("NFC");
}

function withoutChoice(list, key, first, index) {
  const next = list.slice();
  const at = ["word_emphasis", "reading"].includes(key) ? first : index;
  const item = (next[at] = { ...next[at] });
  const deliveryKeys = {
    gain: ["gain_db"],
    offset: ["late_seconds"],
    join: ["join_next_as"],
    vowels: ["vowel_pair", "single_vowel"],
  }[key];
  if (deliveryKeys) {
    item.delivery = { ...item.delivery };
    for (const name of deliveryKeys) delete item.delivery[name];
    if (!Object.keys(item.delivery).length) delete item.delivery;
  } else delete item[key];
  return next;
}

// Derive labels from the same resolved assignment used for playback.
function describeChoice(key, items, list, first, last, index, line) {
  const selected = items[index];
  const art = selected.articulation;
  const d = selected.delivery ?? {};
  const choice = list[index];
  const local = choice.delivery ?? {};
  const origin = (field) =>
    field in local ? "syllable" : field in d ? "performance" : "default";
  const pair = d.vowel_pair;
  const number = (value) => Math.round(value * 1000) / 1000;
  switch (key) {
    case "reading":
      return [
        list[first].reading ?? line.syllables.slice(first, last).join(""),
        list[first].reading ? "local" : "score",
      ];
    case "stress":
      return [art.stress, choice.stress ? "syllable" : art.stress_source];
    case "word_emphasis":
      return [
        list[first].word_emphasis ?? "normal",
        list[first].word_emphasis ? "word" : "default",
      ];
    case "emphasis":
      return [art.emphasis, art.emphasis_source];
    case "connection":
      return [
        art.glide ? "glide" : "separate",
        choice.connection ? "syllable" : art.connection_source,
        selected.can_glide ? null : "no glide",
      ];
    case "transition":
      return [
        art.transition ?? "automatic",
        choice.transition ? "syllable" : "default",
        selected.can_turn ? null : "no diphthong",
      ];
    case "offset":
      return [
        number(1000 * (selected.ruler_offset ?? d.late_seconds ?? 0)) + " ms",
        selected.ruler_offset != null ? "ruler" : origin("late_seconds"),
      ];
    case "gain":
      return [number(d.gain_db ?? 0) + " dB", origin("gain_db")];
    case "join":
      return [
        d.join_next_as ?? "separate",
        origin("join_next_as"),
        !d.join_next_as &&
        (first !== index ||
          last !== index + 1 ||
          last >= items.length ||
          line.syllables[last].endsWith("-"))
          ? "no adjacent word"
          : null,
      ];
    case "vowels":
      return [
        pair
          ? pair.from + " → " + pair.to + " at " + number(100 * pair.turn) + "%"
          : "original vowel",
        local.single_vowel ? "syllable" : origin("vowel_pair"),
      ];
  }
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
      const stored = lines[line.anchor];
      let source;
      if (stored.articulation.mappings) {
        source = await exchange(target, {
          inspect: true,
          edits: {
            line,
            edit: {
              ...stored,
              articulation: { syllables: stored.articulation.syllables },
            },
          },
        });
      }
      const result = await exchange(target, {
        inspect: true,
        edits: { line, edit: stored },
      });
      acceptMarks(stored.articulation.syllables, (source ?? result).syllables);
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

  preview(edit) {
    return this.#play({ edit });
  }

  async #play(draft) {
    if (this.#node) {
      this.#node.stop();
      return;
    }
    this.#working = this.#button.disabled = true;
    const target = worker;
    const full = !draft && (openSources || this.#mix?.checked);
    const edits = structuredClone(this.#edits);
    if (draft) edits[this.#line.anchor] = draft.edit;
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
    labels.word_emphasis = labels.emphasis;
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
      const hint = document.createElement("small");
      hint.id = "effective-" + key;
      hint.dataset.effective = key;
      control.setAttribute("aria-describedby", hint.id);
      button.setAttribute("aria-describedby", hint.id);
      group.append(label, button, hint);
      button.addEventListener("click", () => {
        control.value = "";
        control.focus();
        check();
      });
      resets.set(control, button);
    }
    let line, edit, first, last, index, current, pendingEdit;
    let revision = 0;
    let working;
    const choices = () => working.map((item) => ({ ...item }));
    const operation = find("[data-map]");
    const spelling = find("[data-spelling]");
    const division = find("[data-division]");
    const displace = find("[data-displace]");
    const sounds = [find("[data-left-sound]"), find("[data-right-sound]")];
    const listen = find("[data-listen]");
    let original, mapping, positions;
    const mappings = () => edit?.articulation?.mappings ?? [];
    const summary = (items) => {
      const units = items.flatMap((item, i) =>
        i && item.source === items[i - 1].source ? [] : item.units,
      );
      const labels = units
        .map((u) => u.reading)
        .join("-")
        .replaceAll("--", "-");
      const pitches = units
        .map((u) => u.notes.map((n) => n.midi).join(" → "))
        .join(" / ");
      return labels + " · " + units.length + " sung · MIDI " + pitches;
    };
    const loadMap = (result) => {
      original = result.syllables;
      positions = original[0].positions;
      mapping = mappings().find((m) => m.source.includes(positions[index]));
      const item = original[index];
      const buttons = panel
        .closest("song-prosody")
        .querySelectorAll("[data-timing]");
      for (const [i, el] of buttons.entries()) {
        const sung = original[i];
        const continuation = i > 0 && sung.source === original[i - 1].source;
        el.textContent = continuation
          ? "↳"
          : sung.sung_as
            ? sung.units.map((u) => u.reading).join("-")
            : line.syllables[i];
        el.title = line.syllables[i] + " · " + summary([sung]);
        el.toggleAttribute("data-mapped", !!sung.sung_as);
      }
      const pair = item.delivery?.vowel_pair;
      operation.disabled = false;
      operation.value = !mapping
        ? ""
        : !mapping.division
          ? "join"
          : mapping.reading
            ? "split"
            : "move";
      operation.querySelector('[value="restore"]').disabled = !mapping;
      const fraction = mapping?.division;
      division.value = fraction
        ? (100 * fraction[0]) / fraction[1]
        : Math.round(100 * (pair?.turn ?? 0.5));
      displace.checked = mapping?.set_aside ?? false;
      for (const [i, menu] of sounds.entries()) {
        menu.replaceChildren(
          new Option("Automatic", ""),
          ...original[0].targets.map((t) => new Option(t, t)),
        );
        menu.value = mapping?.targets?.[i] ?? (i ? pair?.to : pair?.from) ?? "";
      }
      spelling.value = mapping?.reading ?? "";
      showMap();
    };
    const showMap = () => {
      const mode = operation.value;
      const split = mode === "split";
      spelling.parentElement.hidden = !(split || mode === "join");
      division.parentElement.hidden = !(split || mode === "move");
      for (const menu of sounds) menu.parentElement.hidden = !split;
      displace.parentElement.hidden = !mode || mode === "restore";
      for (const el of [
        ...fields,
        ...inputs,
        reading,
        reset,
        ...resets.values(),
      ]) {
        if (mode) el.disabled = true;
      }
    };
    const draft = () => {
      const mode = operation.value;
      const at = mapping ? positions.indexOf(mapping.source[0]) : index;
      const source = positions.slice(
        at,
        at +
          (mode === "split"
            ? 1
            : mode === "restore"
              ? mapping.source.length
              : 2),
      );
      if (mode !== "split" && mode !== "restore" && source.length !== 2)
        throw Error("Select a syllable with a neighbour in this phrase.");
      const next = mappings().filter((m) => m !== mapping);
      const displaced = current
        .slice(at, at + source.length)
        .flatMap((c) =>
          Object.keys(c).flatMap((k) =>
            k === "delivery" ? Object.keys(c.delivery) : [k],
          ),
        );
      const before = original.slice(at, at + source.length);
      const written = line.syllables.slice(at, at + source.length).join(" ");
      displace.parentElement.hidden = !displaced.length || mode === "restore";
      const changes = displaced.length
        ? " · " +
          (mode === "restore" ? "restore " : "set aside ") +
          displaced.join(", ")
        : "";
      const description =
        written +
        " (" +
        source.length +
        " written) · " +
        summary(before) +
        changes;
      find("[data-assignment]").textContent = description;
      if (mode !== "restore") {
        const m = { source };
        if (displaced.length && displace.checked) m.set_aside = true;
        if (mode !== "move")
          m.reading = spelling.value.trim().replaceAll("’", "'");
        if (mode !== "join") {
          if (!division.value || !division.validity.valid)
            throw Error("Choose a division from 1 to 99%.");
          m.division = [Number(division.value), 100];
        }
        if (mode === "split" && sounds.some((menu) => menu.value)) {
          if (!sounds.every((menu) => menu.value))
            throw Error("Choose both vowel sounds or leave both automatic.");
          m.targets = sounds.map((menu) => menu.value);
        }
        next.push(m);
      }
      return {
        candidate: proposed(current, next),
        at,
        count: source.length,
        description,
      };
    };
    operation.addEventListener("change", () => {
      if (!operation.value) {
        select();
        return;
      }
      const at = mapping ? positions.indexOf(mapping.source[0]) : index;
      const word = line.syllables[at].replace(/[-,.!?]+$/, "");
      if (operation.value === "split") {
        const cut = Math.max(1, Math.ceil(word.length / 2));
        spelling.value = word.slice(0, cut) + "-" + word.slice(cut);
      }
      if (operation.value === "move") {
        const start = line.notation.starts;
        division.value = Math.round(
          (100 * (start[at + 1] - start[at])) /
            ((start[at + 2] ?? line.notation.beats) - start[at]),
        );
      }
      if (operation.value === "join") {
        spelling.value =
          original[at].sung_as ?? original[0].suggestions[at] ?? "";
      }
      showMap();
      check();
    });
    for (const control of [spelling, division, displace, ...sounds])
      control.addEventListener(
        control.tagName === "INPUT" ? "input" : "change",
        () => check(),
      );
    listen.addEventListener("click", () =>
      panel
        .closest("song-prosody")
        .querySelector("prosody-audition")
        .preview(pendingEdit),
    );
    const proposed = (list, maps = mappings()) => {
      const next = { ...edit };
      if (maps.length || list.some((c) => Object.keys(c).length))
        next.articulation = {
          syllables: list,
          ...(maps.length ? { mappings: maps } : {}),
        };
      else delete next.articulation;
      return Object.keys(next).length ? next : null;
    };
    const wordView = find("[data-effective-word]");
    const stressField = find("[data-choice=stress]");
    let selectedUnit = 0;
    const showWord = (items, list) => {
      if (!items[index].units[selectedUnit]) selectedUnit = 0;
      const focus = wordView.contains(document.activeElement);
      wordView.replaceChildren();
      const parts = list[first].reading?.split("-");
      if (operation.value) {
        const unit = items[index].units[selectedUnit];
        for (const button of resets.values()) {
          const hint = button.nextElementSibling;
          hint.textContent =
            button.dataset.inherit === "stress"
              ? unit.stress + " · sung assignment"
              : "Unavailable during reassignment";
        }
      }
      for (let i = first; i < last; i++) {
        const item = items[i];
        const owner = items[0].positions.indexOf(item.source);
        for (const [n, unit] of item.units.entries()) {
          const button = document.createElement("button");
          button.type = "button";
          const label = item.sung_as
            ? unit.reading
            : (parts?.[i - first] ?? line.syllables[i].replace(/-$/, ""));
          const chosen = i === index && n === selectedUnit;
          const local =
            item.units.length > 1
              ? plainReading(label) !== label
              : !!list[owner].stress &&
                !mappings().some((m) => m.source.includes(item.source));
          button.textContent = accented(label, unit.stress);
          button.toggleAttribute("data-local", local);
          button.setAttribute("aria-pressed", String(chosen));
          button.setAttribute(
            "aria-label",
            label +
              ", " +
              unit.stress +
              ", " +
              (local ? "local" : "inherited") +
              (chosen ? ", selected" : ""),
          );
          button.addEventListener("click", () => {
            if (owner === index) {
              selectedUnit = n;
              showWord(items, list);
            } else {
              piece.selectedIndex = owner;
              select(n);
            }
          });
          if (wordView.childNodes.length) wordView.append("-");
          wordView.append(button);
          if (focus && chosen) button.focus({ preventScroll: true });
        }
      }
    };
    const showSettings = async (id, items, list) => {
      const predictions = [];
      const joined = items[index].source !== items[0].positions[index];
      for (const [control, button] of resets) {
        const key = button.dataset.inherit;
        const hint = button.nextElementSibling;
        if (joined) {
          control.disabled = button.disabled = true;
          hint.textContent = "Edit the joined word above";
          continue;
        }
        const [value, source, limit] = describeChoice(
          key,
          items,
          list,
          first,
          last,
          index,
          line,
        );
        hint.textContent =
          value + " · " + source + (limit ? " · " + limit : "");
        const local = !!control.value;
        button.disabled = !!operation.value || !local;
        button.textContent = local ? "Reset" : "Inherited";
        control.disabled = !!operation.value || (!!limit && !local);
        if (!button.disabled) predictions.push([key, hint]);
      }
      // A later keystroke cancels any remaining work for this draft.
      for (const [key, hint] of predictions) {
        const reduced = withoutChoice(list, key, first, index);
        try {
          const reset = await exchange(worker, {
            inspect: true,
            edits: { line, edit: proposed(reduced) },
          });
          if (id !== revision) return;
          const [value, source] = describeChoice(
            key,
            reset.syllables,
            reduced,
            first,
            last,
            index,
            line,
          );
          hint.textContent += " · Reset → " + value + " (" + source + ")";
        } catch (error) {
          if (id !== revision) return;
          hint.textContent += " · Reset conflict · " + error.message;
        }
      }
    };
    const check = async () => {
      for (const [control, button] of resets) {
        button.nextElementSibling.textContent = "";
        button.disabled = !!operation.value || !control.value;
        button.textContent = control.value ? "Reset" : "Inherited";
      }
      const id = ++revision;
      listen.disabled = apply.disabled = true;
      if (operation.value) {
        output.removeAttribute("aria-invalid");
        output.textContent = "Checking the assignment…";
        try {
          const { candidate, at, count, description } = draft();
          const result = await exchange(worker, {
            inspect: true,
            edits: { line, edit: candidate },
          });
          if (id !== revision) return;
          showWord(result.syllables, current);
          const proposedUnits = result.syllables.slice(at, at + count);
          const cues = Object.keys(result.syllables[0].cues ?? {}).filter(
            (name) => result.syllables[0].cues[name] !== original[0].cues[name],
          );
          find("[data-assignment]").textContent =
            description +
            " → " +
            summary(proposedUnits) +
            (cues.length ? " · Moved cues " + cues.join(", ") : "");
          output.textContent =
            proposedUnits.map((item) => item.vowels.join(" + ")).join(" / ") +
            " ms vowel";
          pendingEdit = candidate;
          listen.disabled = false;
          apply.disabled = sameScore(candidate, edit);
        } catch (error) {
          if (id === revision) {
            output.setAttribute("aria-invalid", "true");
            output.textContent = line.anchor + " · " + error.message;
          }
        }
        return;
      }
      const list = choices();
      list[index] = {};
      for (const field of fields) {
        const key = field.dataset.choice;
        const choice = list[key === "word_emphasis" ? first : index];
        if (field.value) choice[key] = field.value;
        else delete choice[key];
      }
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
      working = list;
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
        if (!original) loadMap(result);
        if (!mapping) {
          acceptMarks(list, result.syllables);
          if (
            reading.value.trim() !== list[first].reading &&
            list[first].reading
          ) {
            const caret = reading.selectionStart;
            reading.value = list[first].reading;
            reading.setSelectionRange(caret, caret);
          }
          stressField.value = list[index].stress ?? "";
        }
        showWord(result.syllables, list);
        if (!operation.value) showSettings(id, result.syllables, list);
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
        listen.disabled = false;
        apply.disabled = sameScore(list, current);
        if (mapping) {
          find("[data-assignment]").textContent = summary(
            result.syllables.slice(
              positions.indexOf(mapping.source[0]),
              positions.indexOf(mapping.source[0]) + mapping.source.length,
            ),
          );
          apply.disabled = true;
        }
      } catch (error) {
        if (id === revision) {
          output.setAttribute("aria-invalid", "true");
          output.textContent = line.anchor + " · " + error.message;
        }
      }
    };
    const select = (unit = 0) => {
      selectedUnit = unit;
      clearAccent();
      original = mapping = undefined;
      operation.disabled = true;
      operation.value = "";
      for (const el of [...fields, ...inputs, reading]) el.disabled = false;
      showMap();
      if (piece.selectedIndex < first || piece.selectedIndex >= last) {
        working = current;
        wordView.replaceChildren();
      }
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
      reading.value = working[first].reading ?? "";
      const d = working[index].delivery ?? {};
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
        field.value =
          working[field.dataset.choice === "word_emphasis" ? first : index][
            field.dataset.choice
          ] ?? "";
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
      working = current;
      wordView.replaceChildren();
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
    piece.addEventListener("change", () => select());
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
