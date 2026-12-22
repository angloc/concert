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

/** Own the song document, line selection and undo history. */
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
    const cast = (ref) =>
      Object.keys(
        Object.values(groups).find((roles) => Object.hasOwn(roles, ref)) ?? {},
      );
    const identities = new Map();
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
    const diction =
      panel &&
      new DictionPanel(panel, (edit) => {
        commit(edit);
        loadLine();
      });
    const undo = [];
    const redo = [];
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
        diction?.load(catalogue, line, data.lines[line.anchor]);
      }
    };
    const loadLine = () => {
      const line = catalogue.lines[select.selectedIndex];
      editor.load(
        line,
        data.lines[line.anchor]?.syllables ? data.lines[line.anchor] : null,
      );
      this.querySelector("[data-audition-command]").textContent =
        "concert audition production.json --build rehearsal --prosody edit.json " +
        "--line " +
        (select.selectedIndex + 1) +
        " --out line.wav";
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
      documents.set(score.production, data);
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
      undo.length = 0;
      redo.length = 0;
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
      loadLine();
    };
    singer?.addEventListener("change", () => {
      importId += 1;
      show(catalogues.get(singer.value), documents.get(singer.value));
      status.textContent = "";
    });
    const set = (anchor, edit) => {
      if (edit) data.lines[anchor] = edit;
      else delete data.lines[anchor];
    };
    const commit = (edit) => {
      importId++;
      const anchor = select.value;
      undo.push({ anchor, before: data.lines[anchor], after: edit });
      redo.length = 0;
      set(anchor, edit);
      controls();
    };
    const restore = (from, to, side) => {
      const entry = from.pop();
      if (!entry) return;
      importId++;
      to.push(entry);
      set(entry.anchor, entry[side]);
      const active = document.activeElement;
      const controlIndex = [...editor.querySelectorAll("button")].indexOf(
        active,
      );
      const sameLine = select.value === entry.anchor;
      select.value = entry.anchor;
      loadLine();
      if (controlIndex >= 0) {
        const control = sameLine
          ? editor.querySelectorAll("button")[controlIndex]
          : select;
        control.focus();
      }
    };
    const open = async (read) => {
      const id = ++importId;
      try {
        const source = await read();
        const raw = JSON.parse(source);
        const candidate = readDocument(raw, catalogues);
        const others = [];
        if (raw.version === 4) {
          const refs = cast(candidate.production);
          if (
            !refs.length ||
            typeof raw.performance !== "string" ||
            !raw.performance ||
            !isObject(raw.cast) ||
            !sameScore(Object.keys(raw.cast).sort(), refs.slice().sort())
          )
            throw Error("Check the performance identity and cast.");
          for (const ref of refs) {
            const member = raw.cast[ref];
            if (member?.revision !== voices[ref].revision)
              throw Error("The score has changed.");
            if (ref === candidate.production) continue;
            const role = readDocument(
              {
                version: 4,
                production: ref,
                score: member.score,
                lines: member.lines,
              },
              catalogues,
            );
            if (!sameScore(role.score, catalogues.get(ref)))
              throw Error("Check the cast score.");
            await validateReadings(role.score, role.lines);
            others.push(role);
          }
          if (!sameScore(candidate.score, catalogues.get(candidate.production)))
            throw Error("Check the performance score.");
        }
        if (id !== importId) return;
        const score = candidate.score;
        if (Object.values(candidate.lines).some((edit) => edit.articulation)) {
          if (!diction)
            throw Error(
              "Open this document in the bundled pronunciation editor.",
            );
          await validateReadings(score, candidate.lines);
          if (id !== importId) return;
        }
        const option = [...production.options].find(
          (item) => item.value === score.production,
        );
        if (
          !option &&
          !Object.values(groups).some((roles) =>
            Object.hasOwn(roles, score.production),
          )
        )
          production.add(new Option(score.title, score.production));
        for (const role of others) documents.set(role.production, role);
        if (raw.version === 4)
          identities.set(cast(score.production)[0], raw.performance);
        catalogues.set(score.production, score);
        show(score, candidate);
        status.textContent = "Opened JSON.";
      } catch (error) {
        if (id === importId)
          status.textContent = `Could not open JSON. ${error.message}`;
      }
    };
    const json = () => {
      const lines = Object.create(null);
      let version = 2;
      for (const [anchor, edit] of Object.entries(data.lines)) {
        lines[anchor] = { ...edit };
        if (edit.articulation) version = 3;
        if (edit.syllables?.some((item) => !item.level)) version = 3;
      }
      if (version === 3) {
        for (const line of catalogue.lines) {
          const edit = lines[line.anchor];
          if (edit?.syllables)
            edit.syllables = edit.syllables.map(({ beat, level }, i) => ({
              ...(beat === line.notation.starts[i] ? {} : { beat }),
              ...(level ? { level } : {}),
            }));
        }
      }
      const refs = cast(data.production);
      if (
        refs.some((ref) =>
          Object.values(documents.get(ref)?.lines ?? {}).some(
            (e) => e.articulation?.mappings?.length,
          ),
        )
      ) {
        const key = refs[0];
        if (!identities.has(key)) identities.set(key, crypto.randomUUID());
        const roles = Object.fromEntries(
          refs.map((ref) => [
            ref,
            {
              revision: voices[ref].revision,
              ...(ref === data.production
                ? {}
                : {
                    score: catalogues.get(ref),
                    lines: documents.get(ref)?.lines ?? {},
                  }),
            },
          ]),
        );
        return (
          JSON.stringify(
            {
              ...data,
              version: 4,
              performance: identities.get(key),
              cast: roles,
              lines,
            },
            null,
            2,
          ) + "\n"
        );
      }
      return JSON.stringify({ ...data, version, lines }, null, 2) + "\n";
    };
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
        event.target.matches("input, textarea, [contenteditable]")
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
      show(catalogues.get(production.value), documents.get(production.value));
      status.textContent = "";
    });
    select.addEventListener("change", loadLine);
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
    action("download").addEventListener("click", () => {
      const link = document.createElement("a");
      link.href = URL.createObjectURL(
        new Blob([json()], { type: "application/json" }),
      );
      const path = catalogue.production.split("/");
      const stem =
        path.at(-1) === "production.json" ? path.at(-2) : path.at(-1);
      link.download = (stem || "score") + "-prosody.json";
      link.click();
      setTimeout(() => URL.revokeObjectURL(link.href), 1000);
      status.textContent = "Downloaded JSON.";
    });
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
    show(catalogues.get(production.value), initial);
  }
}

customElements.define("song-prosody", SongProsody);
