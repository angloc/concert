// The portable score contains authored music. Navigation and both history
// stacks belong to the local performance, even when a step changes singer.
function portablePerformance(take, voices) {
  const { root, roles, id, name } = take;
  const cast = {};
  for (const [ref, role] of Object.entries(roles)) {
    cast[ref] = { revision: voices[ref].revision };
    if (ref !== root)
      Object.assign(cast[ref], { score: role.score, lines: sparseLines(role) });
  }
  return {
    version: 4,
    performance: id,
    name,
    production: root,
    score: roles[root].score,
    lines: sparseLines(roles[root]),
    cast,
  };
}

function requireState(valid) {
  if (!valid)
    throw Error("Check the performance identity, cast and saved selections.");
}

async function readPerformance(raw, catalogues, groups, voices) {
  const root = Object.keys(groups).find((key) =>
    Object.hasOwn(groups[key], raw.production),
  );
  requireState(
    raw.version === 4 &&
      root &&
      typeof raw.performance === "string" &&
      raw.performance.trim() &&
      (raw.name === undefined ||
        (typeof raw.name === "string" && raw.name.trim())) &&
      isObject(raw.cast) &&
      sameScore(Object.keys(raw.cast).sort(), Object.keys(groups[root]).sort()),
  );
  const roles = {};
  for (const ref of Object.keys(groups[root])) {
    const member = raw.cast[ref];
    const source = ref === raw.production ? raw : member;
    if (
      member?.revision !== voices[ref].revision ||
      !sameScore(source.score, catalogues.get(ref))
    )
      throw Error("The score has changed.");
    if (ref === raw.production && ("lines" in member || "score" in member))
      throw Error("The same role appears twice.");
    const role = readDocument(
      { version: 4, production: ref, score: source.score, lines: source.lines },
      catalogues,
    );
    await validateReadings(role.score, role.lines);
    roles[ref] = role;
  }
  return {
    root,
    roles,
    id: raw.performance,
    name: raw.name ?? "Imported",
    ref: root,
    positions: {},
    undo: [],
    redo: [],
  };
}

function checkPosition(take, ref, pos) {
  requireState(Object.hasOwn(take.roles, ref));
  const line = take.roles[ref].score.lines.find((l) => l.anchor === pos.anchor);
  requireState(
    line &&
      Number.isInteger(pos.index) &&
      pos.index >= 0 &&
      pos.index < line.syllables.length &&
      [0, 1].includes(pos.unit),
  );
}

// Replay each path backwards on a scratch copy to reject disconnected or
// invalid history before any part of the recovered library becomes active.
async function checkHistory(take, stack, side, other, catalogues) {
  requireState(Array.isArray(stack));
  const current = structuredClone(take.roles);
  const edits = new Map();
  for (const step of stack.slice().reverse()) {
    const { ref, anchor } = step;
    checkPosition(take, ref, step);
    const role = current[ref];
    requireState(sameScore(step[side], role.lines[anchor] ?? null));
    const edit = step[other];
    if (edit === null) delete role.lines[anchor];
    else {
      const checked = readDocument(
        { version: 4, production: ref, lines: { [anchor]: edit } },
        catalogues,
      );
      role.lines[anchor] = step[other] = checked.lines[anchor];
      if (!edits.has(ref)) edits.set(ref, []);
      edits.get(ref).push(checked.lines);
    }
  }
  for (const [ref, lines] of edits)
    await validateReadings(current[ref].score, lines);
}

async function readLibrary(text, catalogues, groups, voices) {
  const raw = JSON.parse(text);
  requireState(raw.version === 1 && Array.isArray(raw.records));
  const takes = new Map();
  for (const record of raw.records) {
    const take = await readPerformance(
      record.document,
      catalogues,
      groups,
      voices,
    );
    requireState(
      !takes.has(take.id) &&
        Object.hasOwn(take.roles, record.ref) &&
        isObject(record.positions) &&
        Object.hasOwn(record.positions, record.ref),
    );
    for (const [ref, pos] of Object.entries(record.positions))
      checkPosition(take, ref, pos);
    await checkHistory(take, record.undo, "after", "before", catalogues);
    await checkHistory(take, record.redo, "before", "after", catalogues);
    const { ref, positions, undo, redo } = record;
    takes.set(take.id, { ...take, ref, positions, undo, redo });
  }
  const last = new Map(raw.last);
  requireState(
    last.size === new Set([...takes.values()].map((t) => t.root)).size,
  );
  for (const take of takes.values())
    requireState(takes.get(last.get(take.root))?.root === take.root);
  requireState(
    takes.has(raw.active) &&
      last.get(takes.get(raw.active).root) === raw.active,
  );
  return { takes, last, active: takes.get(raw.active) };
}

function localPerformances(host, voices, resume) {
  const key = "concert.performances:" + location.pathname;
  const notice = host.querySelector("[data-storage]");
  const dialog = host.querySelector("[data-recover]");
  let previous;
  const warn = (message) => {
    notice.textContent =
      message + " Changes are in memory only. Download JSON to keep them.";
  };
  const stop = (message) => {
    previous = undefined;
    warn(message);
  };
  try {
    previous = localStorage.getItem(key);
    if (previous !== null) {
      dialog.showModal();
      dialog.oncancel = (e) => e.preventDefault();
      dialog.querySelector("[data-resume]").onclick = async () => {
        const buttons = dialog.querySelectorAll("button");
        for (const b of buttons) b.disabled = true;
        dialog.querySelector("p").textContent = "Checking saved performances…";
        try {
          await resume(previous);
          notice.textContent = "Resumed saved performances.";
        } catch {
          stop(
            "Saved work is incompatible or incomplete. The previous save is untouched.",
          );
        }
        dialog.close();
      };
      dialog.querySelector("[data-skip]").onclick = () => {
        stop("Keeping the previous save.");
        dialog.close();
      };
    }
  } catch {
    stop("Browser storage unavailable.");
  }
  return (takes, last, active) => {
    if (previous === undefined || dialog.open) return;
    try {
      if (localStorage.getItem(key) !== previous) {
        stop("Another window changed the saved performances.");
        return;
      }
      const records = Array.from(takes.values(), (take) => ({
        document: portablePerformance(take, voices),
        ref: take.ref,
        positions: take.positions,
        undo: take.undo,
        redo: take.redo,
      }));
      const text = JSON.stringify({
        version: 1,
        records,
        last: [...last],
        active: active.id,
      });
      if (text !== previous) localStorage.setItem(key, text);
      previous = text;
      notice.textContent = "Saved in this browser.";
    } catch (error) {
      warn(
        error.name === "QuotaExceededError"
          ? "Browser storage full."
          : "Could not save locally.",
      );
    }
  };
}
