function sameScore(a, b) {
  if (a === b) return true;
  if (!a || !b || typeof a !== "object" || typeof b !== "object") return false;
  const keys = Object.keys(a);
  return (
    keys.length === Object.keys(b).length &&
    keys.every((key) => Object.hasOwn(b, key) && sameScore(a[key], b[key]))
  );
}

function validCatalogue(score) {
  if (
    !isObject(score) ||
    typeof score.production !== "string" ||
    !score.production ||
    typeof score.title !== "string" ||
    !Number.isFinite(score.bpm) ||
    score.bpm <= 0 ||
    !Array.isArray(score.lines) ||
    !score.lines.length
  )
    return false;
  const anchors = new Set();
  for (const line of score.lines) {
    if (
      !isObject(line) ||
      typeof line.anchor !== "string" ||
      !line.anchor ||
      anchors.has(line.anchor) ||
      typeof line.text !== "string" ||
      typeof line.section !== "string" ||
      (!Number.isFinite(line.verse) && typeof line.verse !== "string") ||
      !Array.isArray(line.syllables) ||
      !line.syllables.length ||
      !line.syllables.every((syllable) => typeof syllable === "string") ||
      !Array.isArray(line.arc) ||
      line.arc.length !== 4 ||
      !line.arc.every((point) => Number.isFinite(point) && point >= 0) ||
      line.arc[3] > 1
    )
      return false;
    const notation = line.notation;
    if (
      !isObject(notation) ||
      !Number.isFinite(notation.beats) ||
      notation.beats <= 0 ||
      !Array.isArray(notation.starts) ||
      notation.starts.length !== line.syllables.length ||
      !notation.starts.every(
        (beat, i) =>
          Number.isFinite(beat) &&
          beat >= 0 &&
          beat < notation.beats &&
          (i === 0 || beat > notation.starts[i - 1]),
      ) ||
      !Array.isArray(notation.bars) ||
      !notation.bars.length ||
      !notation.bars.every(
        (bar, i) =>
          Array.isArray(bar) &&
          bar.length === 3 &&
          typeof bar[0] === "string" &&
          bar[0] &&
          typeof bar[2] === "string" &&
          Number.isFinite(bar[1]) &&
          bar[1] < notation.beats &&
          (i === 0 ? bar[1] === 0 : bar[1] > notation.bars[i - 1][1]),
      )
    )
      return false;
    anchors.add(line.anchor);
  }
  return true;
}

function convertGuide(line, guide) {
  const low = dynamics.indexOf(guide.soft);
  const high = dynamics.indexOf(guide.loud);
  if (low < 0 || high < low) return null;
  const { starts, beats } = line.notation;
  const peakIndex = guide.peakSyllable;
  const hasPeak =
    Number.isInteger(peakIndex) && peakIndex >= 0 && peakIndex < starts.length;
  const boundaries = guide.boundaries;
  const contour = guide.contour;
  const validAlignment =
    Array.isArray(boundaries) &&
    boundaries.length === starts.length + 1 &&
    boundaries.at(-1) === 1 &&
    boundaries.every(
      (value, i) =>
        Number.isFinite(value) &&
        value >= 0 &&
        (i === 0 || value > boundaries[i - 1]),
    );
  const vocalEnd =
    Array.isArray(contour) && contour.length
      ? (contour.findLastIndex((value) => value >= 0.1) + 1) / contour.length
      : 1;
  const lastBoundary = validAlignment ? boundaries.at(-2) : 0;
  const end = vocalEnd > lastBoundary ? vocalEnd : 1;
  const fractions = validAlignment
    ? boundaries
        .slice(0, -1)
        .map((at) => (at - boundaries[0]) / (end - boundaries[0]))
    : starts.map((beat) => (beat - starts[0]) / (beats - starts[0]));
  const peakAt = hasPeak ? fractions[peakIndex] : 0.5;
  return fractions.map((fraction) => ({
    beat: starts[0] + fraction * (beats - starts[0]),
    level: dynamics[Math.round(phraseLevel(low, high, low, peakAt, fraction))],
  }));
}

function readDocument(data, catalogues) {
  if (
    !isObject(data) ||
    ![1, 2, 3, 4].includes(data.version) ||
    !isObject(data.lines)
  ) {
    throw new Error("Expected a version 1, 2, 3 or 4 prosody document.");
  }
  const catalogue = data.score ?? catalogues.get(data.production);
  if (!validCatalogue(catalogue) || catalogue.production !== data.production) {
    throw new Error(
      "The document must include a valid score for this production.",
    );
  }
  const lines = Object.create(null);
  for (const [anchor, edit] of Object.entries(data.lines)) {
    const line = catalogue.lines.find((item) => item.anchor === anchor);
    if (!line || !isObject(edit))
      throw new Error(`Invalid song line ${anchor}.`);
    if (data.version >= 3 && "articulation" in edit) {
      const a = edit.articulation;
      if (
        !isObject(a) ||
        Object.keys(a).some(
          (key) =>
            key !== "syllables" &&
            !(key === "phrase" && isObject(a.phrase)) &&
            !(
              data.version === 4 &&
              key === "mappings" &&
              Array.isArray(a.mappings)
            ),
        ) ||
        !Array.isArray(a.syllables) ||
        a.syllables.length !== line.syllables.length ||
        !a.syllables.every(isObject)
      )
        throw Error("Invalid pronunciation for line " + anchor);
      lines[anchor] = { articulation: a };
      if (!("syllables" in edit)) continue;
    }
    let syllables =
      data.version === 1 ? convertGuide(line, edit) : edit.syllables;
    if (data.version >= 3 && Array.isArray(syllables))
      syllables = syllables.map((item, i) =>
        isObject(item) ? { beat: line.notation.starts[i], ...item } : item,
      );
    if (
      !Array.isArray(syllables) ||
      syllables.length !== line.syllables.length ||
      !syllables.every(
        (item, i) =>
          isObject(item) &&
          Number.isFinite(item.beat) &&
          item.beat >= 0 &&
          item.beat <= line.notation.beats &&
          (i === 0 || item.beat > syllables[i - 1].beat) &&
          ((data.version >= 3 && !("level" in item)) ||
            dynamics.includes(item.level)),
      )
    ) {
      throw new Error(
        `Invalid syllable timing or loudness for line ${anchor}.`,
      );
    }
    lines[anchor] = {
      ...lines[anchor],
      syllables: syllables.map(({ beat, level }) =>
        level ? { beat, level } : { beat },
      ),
    };
  }
  return { version: 2, production: data.production, score: catalogue, lines };
}

function sparseLines(role) {
  const lines = Object.create(null);
  for (const line of role.score.lines) {
    const edit = role.lines[line.anchor];
    if (!edit) continue;
    lines[line.anchor] = { ...edit };
    if (edit.syllables)
      lines[line.anchor].syllables = edit.syllables.map(
        ({ beat, level }, i) => ({
          ...(beat === line.notation.starts[i] ? {} : { beat }),
          ...(level ? { level } : {}),
        }),
      );
  }
  return lines;
}

/** Own the active performance and the legacy single-score editor. */
class SongProsody extends HTMLElement {
  connectedCallback() {
    if (this.querySelector("[data-production] option")) return;
    const catalogues = new Map(
      JSON.parse(document.querySelector("#catalogues").textContent).map(
        (score) => [score.production, score],
      ),
    );
    const documents = new Map();
    const production = this.querySelector("[data-production]");
    const singer = this.querySelector("[data-singer]");
    const groups = JSON.parse(
      document.querySelector("#singers")?.textContent ?? "{}",
    );
    const voices = JSON.parse(
      document.querySelector("#voices")?.textContent ?? "{}",
    );
    const library = this.querySelector("[data-library]");
    const list = this.querySelector("[data-performance-list]");
    const name = this.querySelector("[data-performance-name]");
    let takes = new Map(),
      last = new Map(),
      active,
      saveLocal;
    const persist = () => {
      if (active) saveLocal(takes, last, active);
    };
    const title = (root, label) => {
      const used = new Set(
        [...takes.values()].filter((t) => t.root === root).map((t) => t.name),
      );
      let value = label;
      for (let i = 2; used.has(value); i++) value = label + " " + i;
      return value;
    };
    const fresh = (root) => {
      const roles = Object.fromEntries(
        Object.keys(groups[root]).map((ref) => [
          ref,
          {
            version: 2,
            production: ref,
            score: catalogues.get(ref),
            lines: Object.create(null),
          },
        ]),
      );
      return {
        id: crypto.randomUUID(),
        root,
        roles,
        name: "Original",
        ref: root,
        positions: {},
        undo: [],
        redo: [],
      };
    };
    const scores = [...catalogues.values()].filter(
      (score) => !singer || groups[score.production],
    );
    for (const score of scores) {
      const variants = scores.filter((item) => item.title === score.title);
      const variant = score.production
        .split("/")
        .at(-1)
        .replace(/\.json$/, "");
      const label =
        variants.length > 1 ? score.title + " (" + variant + ")" : score.title;
      production.add(new Option(label, score.production));
    }
    const status = this.querySelector(":scope > output");
    const form = this.querySelector("form");
    const select = form.elements.anchor;
    const editor = this.querySelector("prosody-editor");
    const audition = this.querySelector("prosody-audition");
    const file = this.querySelector('input[type="file"]');
    const paste = this.querySelector("textarea");
    const action = (name) => this.querySelector(`[data-action="${name}"]`);
    const panel = this.querySelector("[data-diction]");
    let position;
    const remember = (index, unit) => {
      if (position.index === index && position.unit === unit) return;
      position.index = index;
      position.unit = unit;
      persist();
    };
    const diction =
      panel &&
      new DictionPanel(
        panel,
        (edit) => {
          commit(edit);
          loadLine();
        },
        remember,
      );
    let undo = [],
      redo = [];
    let data;
    let catalogue;
    let importId = 0;
    const controls = () => {
      action("undo").disabled = undo.length === 0;
      action("redo").disabled = redo.length === 0;
      action("reset").disabled = !data.lines[select.value];
      if (audition) {
        const line = catalogue.lines[select.selectedIndex];
        audition.load(catalogue, line, data.lines[line.anchor], data.lines);
        diction?.load(catalogue, line, data.lines[line.anchor], position);
      }
    };
    const loadLine = () => {
      const line = catalogue.lines[select.selectedIndex];
      if (position?.anchor !== line.anchor)
        position = { anchor: line.anchor, index: 0, unit: 0 };
      if (active) active.positions[data.production] = position;
      editor.load(
        line,
        data.lines[line.anchor]?.syllables ? data.lines[line.anchor] : null,
      );
      const role = data.production.split("#")[1];
      this.querySelector("[data-audition-command]").textContent =
        "concert audition production.json --prosody edit.json " +
        "--line " +
        (select.selectedIndex + 1) +
        " --out line.wav" +
        (role ? " --performer '" + role.replaceAll("'", "'\\''") + "'" : "");
      controls();
      editor.querySelector("[data-track]").inert = !!panel && !panel.disabled;
    };
    const show = (score, edits) => {
      data = edits ?? {
        version: 2,
        production: score.production,
        score,
        lines: Object.create(null),
      };
      if (!active) documents.set(score.production, data);
      catalogue = data.score;
      const group = Object.keys(groups).find((key) =>
        Object.hasOwn(groups[key], catalogue.production),
      );
      production.value = group ?? catalogue.production;
      if (singer) {
        const roles = Object.entries(groups[group] ?? {});
        singer.replaceChildren(
          ...roles.map(([ref, label]) => new Option(label, ref)),
        );
        singer.value = catalogue.production;
        singer.parentElement.hidden = roles.length < 2;
      }
      undo = active?.undo ?? [];
      redo = active?.redo ?? [];
      position = active?.positions[data.production];
      if (library) library.hidden = !active;
      this.querySelector("h2").textContent = catalogue.title;
      editor.querySelector("[data-tempo]").textContent =
        "Written tempo " + catalogue.bpm + " quarter notes per minute";
      select.replaceChildren();
      catalogue.lines.forEach((line, index) => {
        const label =
          line.section +
          " " +
          line.verse +
          " · Line " +
          (index + 1) +
          " · " +
          line.text;
        select.add(new Option(label, line.anchor));
      });
      if (position) select.value = position.anchor;
      loadLine();
    };
    const updateList = () => {
      list.replaceChildren(
        ...[...takes.values()]
          .filter((t) => t.root === active.root)
          .map((t) => new Option(t.name, t.id)),
      );
      list.value = active.id;
      name.value = active.name;
    };
    const activate = (take, save = true) => {
      importId++;
      active = take;
      takes.set(take.id, take);
      last.set(take.root, take.id);
      updateList();
      show(catalogues.get(take.ref), take.roles[take.ref]);
      status.textContent = "";
      if (save) persist();
    };
    if (library) {
      saveLocal = localPerformances(this, voices, async (text) => {
        const saved = await readLibrary(text, catalogues, groups, voices);
        takes = saved.takes;
        last = saved.last;
        activate(saved.active, false);
      });
      list.onchange = () => activate(takes.get(list.value));
      name.onkeydown = (event) => {
        if (event.key === "Enter") name.blur();
      };
      name.onchange = () => {
        const label = name.value.trim();
        if (label && label !== active.name) {
          importId++;
          active.name = title(active.root, label);
          persist();
        }
        updateList();
      };
      action("duplicate").onclick = () => {
        const copy = structuredClone({ ...active, undo: [], redo: [] });
        copy.id = crypto.randomUUID();
        copy.name = title(copy.root, copy.name + " copy");
        activate(copy);
        name.select();
      };
    }
    singer?.addEventListener("change", () => {
      active.ref = singer.value;
      activate(active);
    });
    const set = (anchor, edit) => {
      if (edit) data.lines[anchor] = edit;
      else delete data.lines[anchor];
    };
    const commit = (edit) => {
      importId++;
      const anchor = select.value;
      undo.push({
        ...position,
        ref: data.production,
        before: data.lines[anchor] ?? null,
        after: edit,
      });
      redo.length = 0;
      set(anchor, edit);
      persist();
      if (!active) controls();
    };
    const restore = (from, to, side) => {
      const entry = from.pop();
      if (!entry) return;
      importId++;
      to.push(entry);
      position = { anchor: entry.anchor, index: entry.index, unit: entry.unit };
      if (active) {
        active.ref = entry.ref;
        active.positions[entry.ref] = position;
        data = active.roles[entry.ref];
        set(entry.anchor, entry[side]);
        activate(active);
        return;
      }
      set(entry.anchor, entry[side]);
      const controlIndex = [...editor.querySelectorAll("button")].indexOf(
        document.activeElement,
      );
      const sameLine = select.value === entry.anchor;
      select.value = entry.anchor;
      loadLine();
      if (controlIndex >= 0)
        (sameLine
          ? editor.querySelectorAll("button")[controlIndex]
          : select
        ).focus();
    };
    const open = async (read) => {
      const id = ++importId;
      try {
        const source = await read();
        const raw = JSON.parse(source);
        if (raw?.version === 4) {
          if (!library)
            throw Error("Open this performance in the bundled editor.");
          const take = await readPerformance(raw, catalogues, groups, voices);
          if (id !== importId) return;
          const collision = takes.has(take.id);
          if (collision) take.id = crypto.randomUUID();
          take.name = title(
            take.root,
            take.name + (collision ? " imported" : ""),
          );
          activate(take);
          status.textContent = collision
            ? "Opened JSON as an independent copy."
            : "Opened JSON.";
          return;
        }
        const candidate = readDocument(raw, catalogues);
        const score = candidate.score;
        if (Object.values(candidate.lines).some((edit) => edit.articulation)) {
          if (!diction)
            throw Error(
              "Open this document in the bundled pronunciation editor.",
            );
          await validateReadings(score, candidate.lines);
        }
        if (id !== importId) return;
        const root = Object.keys(groups).find((key) =>
          Object.hasOwn(groups[key], score.production),
        );
        if (root) {
          if (!sameScore(score, catalogues.get(score.production)))
            throw Error("The score has changed.");
          const take = fresh(root);
          take.name = title(root, "Imported");
          take.ref = score.production;
          take.roles[take.ref] = candidate;
          activate(take);
        } else {
          if (!catalogues.has(score.production))
            production.add(new Option(score.title, score.production));
          active = null;
          catalogues.set(score.production, score);
          show(score, candidate);
        }
        status.textContent = "Opened JSON.";
      } catch (error) {
        if (id === importId)
          status.textContent = "Could not open JSON. " + error.message;
      }
    };
    const timing = () => {
      const lines = Object.fromEntries(
        Object.entries(data.lines)
          .filter(([, e]) => e.syllables)
          .map(([k, e]) => [k, { syllables: e.syllables }]),
      );
      const sparse = Object.values(lines).some((e) =>
        e.syllables.some((item) => !item.level),
      );
      return {
        ...data,
        version: sparse ? 3 : 2,
        lines: sparse ? sparseLines({ ...data, lines }) : lines,
      };
    };
    const json = (single = false) =>
      JSON.stringify(
        active && !single ? portablePerformance(active, voices) : timing(),
        null,
        2,
      ) + "\n";
    const goBack = () => restore(undo, redo, "before");
    const goForward = () => restore(redo, undo, "after");
    action("undo").addEventListener("click", goBack);
    action("redo").addEventListener("click", goForward);
    action("reset").addEventListener("click", () => {
      commit(null);
      loadLine();
      action("undo").focus();
    });
    document.addEventListener("keydown", (event) => {
      if (
        !this.isConnected ||
        !(event.ctrlKey || event.metaKey) ||
        event.altKey ||
        event.target.matches(
          "input:not([type=range]):not([type=checkbox]), textarea, [contenteditable]",
        )
      )
        return;
      const key = event.key.toLowerCase();
      if (key !== "z" && key !== "y") return;
      event.preventDefault();
      if (key === "y" || event.shiftKey) goForward();
      else goBack();
    });
    production.addEventListener("change", () => {
      importId += 1;
      const root = production.value;
      if (Object.hasOwn(groups, root))
        activate(takes.get(last.get(root)) ?? fresh(root));
      else {
        active = null;
        show(catalogues.get(root), documents.get(root));
      }
      status.textContent = "";
    });
    select.addEventListener("change", () => {
      importId++;
      loadLine();
      persist();
    });
    if (diction)
      editor.addEventListener("focusin", (event) => {
        const group = event.target.closest("[data-syllable]");
        if (group)
          diction.focus(
            [...editor.querySelectorAll("[data-syllable]")].indexOf(group),
            event.target.dataset.unit == null
              ? undefined
              : Number(event.target.dataset.unit),
          );
      });
    editor.addEventListener("input", (event) => {
      if (event.target !== editor) return;
      const edit = { ...data.lines[select.value] };
      const { syllables } = JSON.parse(editor.value);
      if (diction) {
        const defaults = writtenDefaults(catalogue.lines[select.selectedIndex]);
        for (const [i, item] of syllables.entries())
          if (item.level === defaults[i].level && !edit.syllables?.[i].level)
            delete item.level;
        if (
          syllables.every(
            (item, i) => !item.level && item.beat === defaults[i].beat,
          )
        ) {
          delete edit.syllables;
          commit(edit.articulation ? edit : null);
          return;
        }
      }
      commit({ ...edit, syllables });
    });
    form.addEventListener("submit", (event) => event.preventDefault());
    file.addEventListener("change", () => {
      const selected = file.files[0];
      if (selected) open(() => selected.text());
      file.value = "";
    });
    action("paste").addEventListener("click", () => open(() => paste.value));
    const download = (single) => {
      const link = document.createElement("a");
      link.href = URL.createObjectURL(
        new Blob([json(single)], { type: "application/json" }),
      );
      const path = (
        active && !single ? active.root : catalogue.production
      ).split("/");
      const stem =
        path.at(-1) === "production.json" ? path.at(-2) : path.at(-1);
      link.download =
        (stem || "score") +
        (single ? "-timing" : active ? "-" + active.name : "") +
        "-prosody.json";
      link.click();
      setTimeout(() => URL.revokeObjectURL(link.href), 1000);
      status.textContent = "Downloaded JSON.";
    };
    action("download").onclick = () => download(false);
    if (library) action("role").onclick = () => download(true);
    action("copy").addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(json());
        status.textContent = "Copied JSON.";
      } catch {
        paste.closest("details").open = true;
        paste.value = json();
        paste.focus();
        paste.select();
        status.textContent = "JSON selected. Use your browser’s copy command.";
      }
    });
    const example = this.querySelector("[data-prosody-example]");
    const initial = example
      ? readDocument(JSON.parse(example.textContent), catalogues)
      : undefined;
    if (library) activate(fresh(production.value), false);
    else show(catalogues.get(production.value), initial);
  }
}

customElements.define("song-prosody", SongProsody);
