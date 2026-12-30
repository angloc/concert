const prosodyVersion = 5;
const ticksPerSpan = 12000;
const dynamics = ["ppp", "pp", "p", "mp", "mf", "f", "ff", "fff"];
const levelStep = 24;
const barSnapPixels = 9;
const beatSnapPixels = 6;
const clamp = (value, min, max) => Math.min(max, Math.max(min, value));
const isObject = (value) =>
  value !== null && typeof value === "object" && !Array.isArray(value);

// Signed ticks relative to the written syllable, independent of tempo.
function span({ starts, beats }, i) {
  return (starts[i + 1] ?? beats) - starts[i];
}

function shiftTicks(notation, i, beat) {
  return Math.round(
    ((beat - notation.starts[i]) * ticksPerSpan) / span(notation, i),
  );
}

function onset(notation, i, shift) {
  return notation.starts[i] + (span(notation, i) * shift) / ticksPerSpan;
}

function rulerMarks(notation) {
  const marks = [];
  for (const [index, [bar, start, metre]] of notation.bars.entries()) {
    marks.push({ beat: start, bar, metre });
    if (!/^\d+\/\d+(?:\+\d+\/\d+)*$/.test(metre)) continue;
    const end = notation.bars[index + 1]?.[1] ?? notation.beats;
    let beat = start;
    for (const group of metre.split("+")) {
      const [count, denominator] = group.split("/").map(Number);
      if (
        !Number.isSafeInteger(count) ||
        !Number.isSafeInteger(denominator) ||
        count > 128 ||
        denominator < 1 ||
        denominator > 128
      )
        break;
      for (let unit = 0; unit < count && beat < end - 1e-9; unit += 1) {
        if (beat > start) marks.push({ beat });
        beat += 4 / denominator;
      }
    }
  }
  return marks;
}

function phraseLevel(start, peak, end, peakAt, fraction) {
  if (fraction === peakAt) return peak;
  if (fraction < peakAt) return start + ((peak - start) * fraction) / peakAt;
  return peak + ((end - peak) * (fraction - peakAt)) / (1 - peakAt);
}

function writtenDefaults(line) {
  const { beats, starts } = line.notation;
  return starts.map((beat) => {
    const progress = (beat - starts[0]) / (beats - starts[0]);
    const level = Math.round(
      7 * clamp(phraseLevel(...line.arc, progress), 0, 1),
    );
    return { beat, level: dynamics[level] };
  });
}

// Project the written ticks onto the same clock as the singer's actual sounds.
// Interpolate between written anchors, including notes spanned by a contraction.
function sungScale(items, notation) {
  const points = items.flatMap((s, i) =>
    i && items[i - 1].source === s.source
      ? []
      : [[notation.starts[i], s.written_start]],
  );
  points.push([notation.beats, items.at(-1).written_end]);
  function time(beat) {
    let i = 1;
    while (i < points.length - 1 && points[i][0] < beat) i++;
    const [b, t] = points[i - 1],
      [next, end] = points[i];
    return t + ((beat - b) * (end - t)) / (next - b);
  }
  const origin = Math.min(time(0), items[0].begin);
  const span = Math.max(items.at(-1).finish, points.at(-1)[1]) - origin;
  const width = (duration) => (100 * duration) / span + "%";
  return {
    time,
    span,
    width,
    position: (t) => t - origin,
    left: (t) => width(t - origin),
  };
}

/** Edit the timing and loudness of one written vocal line. */
class ProsodyEditor extends HTMLElement {
  static formAssociated = true;
  #form = this.attachInternals();
  #line;
  #marks;
  #items;
  #track;
  #lanes;
  #regularWidth = 1;
  #compactWidth = 1;
  #fit = 1;
  #resize = new ResizeObserver(() => this.#layout());
  #controls;
  #drag;
  #gains;
  #changeGain;
  #sung;
  #clock;
  #zoom = 1;
  #pending;
  #changeSpan;
  #showZoom() {
    const paper = this.#track.parentElement;
    const before = paper.scrollLeft;
    const anchor = this.#track.querySelector("[data-active]");
    const centre = () =>
      anchor ? anchor.offsetLeft + anchor.offsetWidth / 2 : 0;
    const was = centre();
    const fit = this.#zoom === 1;
    this.#track.style.width = fit
      ? ""
      : `calc(${100 * this.#zoom}% - 2 * var(--gutter))`;
    paper.scrollLeft = fit ? 0 : before + centre() - was;
    this.querySelector("[data-zoom=out]").disabled = this.#zoom === 1;
    this.querySelector("[data-zoom=in]").disabled = this.#zoom === 8;
  }

  #edges(control, index) {
    const { group, timing } = control;
    if (control.start) return;
    const handle = (key, label) => {
      const b = document.createElement("button");
      b.type = "button";
      b.dataset.edge = key;
      b.title = label;
      group.append(b);
      return b;
    };
    control.start = handle("start", "Move onset");
    control.end = handle("end", "Move release");
    control.divider = handle("divide", "Move division");
    control.second = handle("second", "Select second sound");
    timing.dataset.edge = "body";
    const written = document.createElement("i");
    written.dataset.written = "";
    this.#track.append(written);
    control.written = written;
    for (const b of [control.start, control.end, control.divider, timing]) {
      const edge = b.dataset.edge;
      b.onpointerdown = (e) => {
        if (this.#drag || e.button !== 0) return;
        e.preventDefault();
        b.focus({ preventScroll: true });
        b.setPointerCapture(e.pointerId);
        this.#drag = { id: e.pointerId, index, edge, x: e.clientX };
      };
      b.onkeydown = (e) => {
        if (this.#drag || !["ArrowLeft", "ArrowRight"].includes(e.key)) return;
        e.preventDefault();
        const delta =
          (e.key === "ArrowLeft" ? -1 : 1) * (e.shiftKey ? 0.001 : 0.01);
        this.#shift({ index, edge }, delta, true, true);
      };
    }
  }

  #place(index, begin, end) {
    const { group } = this.#controls[index];
    group.style.left = this.#clock.left(begin);
    group.style.width = this.#clock.width(end - begin);
  }

  #shift(drag, delta, free, commit) {
    const { index, edge } = drag;
    const items = this.#sung;
    const item = items[index];
    const { begin, finish, vowel_start: vowel } = item;
    const control = this.#controls[index];
    if (control.group.hasAttribute("data-fixed") && edge !== "divide") return;
    if (edge === "divide") {
      const [n, d] = control.fraction;
      const length = item.written_end - item.written_start;
      const ratio = clamp(Math.round(100 * (n / d + delta / length)), 1, 99);
      if (!commit) {
        const boundary = item.units[0].finish + (ratio / 100 - n / d) * length;
        control.group.style.setProperty(
          "--split",
          clamp((100 * (boundary - begin)) / (finish - begin), 1, 99) + "%",
        );
      }
      if (commit) this.#changeSpan(index, { ratio });
      return;
    }
    const earlier = index - 1;
    const previous = items[earlier];
    const next = items.slice(index + 1).find((x) => x.source !== item.source);
    const shared =
      edge === "start" &&
      previous &&
      !this.#controls[earlier].group.hasAttribute("data-fixed") &&
      Math.abs(previous.finish - begin) < 0.0001 &&
      previous.delivery?.release_seconds == null;
    const lower = shared
      ? previous.finish - (previous.vowel_ms - 40) / 1000
      : (previous?.finish ?? this.#clock.time(0));
    const floor = Math.min(begin, lower);
    const ceiling = Math.max(
      finish,
      Math.min(next?.begin ?? item.written_end, item.written_end),
    );
    const spare = Math.max(0, (item.vowel_ms - 40) / 1000);
    const lo = edge === "end" ? -spare : floor - begin;
    const hi = edge === "start" ? spare : ceiling - finish;
    const origin = edge === "end" ? finish : vowel;
    if (!free) {
      const px = this.#track.clientWidth / this.#clock.span;
      let best = Infinity;
      for (const { bar, beat } of this.#marks) {
        const snap = this.#clock.time(beat) - origin;
        const distance = Math.abs(snap - delta) * px;
        if (
          snap >= lo &&
          snap <= hi &&
          distance < best &&
          distance <= (bar ? barSnapPixels : beatSnapPixels)
        ) {
          delta = snap;
          best = distance;
        }
      }
    }
    delta = clamp(delta, lo, hi);
    const a = edge === "end" ? begin : begin + delta;
    const b = edge === "start" ? finish : finish + delta;
    if (!commit) this.#place(index, a, b);
    if (!commit && shared) {
      const owner = items.findIndex((x) => x.source === previous.source);
      this.#place(owner, previous.begin, a);
    }
    if (commit && Math.abs(delta) > 0.00001) {
      const change = {};
      if (edge !== "end")
        change.start = Math.round((vowel + delta - item.written_start) * 1000);
      if (edge !== "start")
        change.end = Math.floor((b - item.written_end) * 1000 + 0.00001);
      this.#changeSpan(index, change);
    }
  }

  #drawSounds() {
    const clock = this.#clock;
    this.#track
      .querySelectorAll("[data-bar],[data-beat-tick]")
      .forEach((el, i) => {
        el.style.setProperty(
          "--position",
          clock.left(clock.time(this.#marks[i].beat)),
        );
      });
    this.#controls.forEach((c, i) => {
      const item = this.#sung[i];
      const { group, timing, loudness, written, start, end, second, divider } =
        c;
      const hidden = i > 0 && item.source === this.#sung[i - 1].source;
      group.hidden = written.hidden = hidden;
      if (hidden) return;
      written.style.left = clock.left(item.written_start);
      written.style.width = clock.width(item.written_end - item.written_start);
      this.#place(i, item.begin, item.finish);
      const split = item.units.length > 1;
      second.hidden = divider.hidden = !split;
      group.toggleAttribute("data-split", split);
      if (split)
        group.style.setProperty(
          "--split",
          (100 * (item.units[0].finish - item.begin)) /
            (item.finish - item.begin) +
            "%",
        );
      const label = item.units.map((u) => u.reading).join("-");
      timing.title =
        label + " · " + Math.round((item.finish - item.begin) * 1000) + " ms";
      for (const b of [start, end, divider])
        b.setAttribute("aria-label", b.title + ": " + label);
      const db = this.#gains[i];
      group.style.setProperty("--reach", (db + 24) * 4.5 + "px");
      loudness.setAttribute("aria-valuemin", -24);
      loudness.setAttribute("aria-valuemax", 12);
      loudness.setAttribute("aria-valuenow", db);
      loudness.setAttribute("aria-valuetext", Number(db.toFixed(1)) + " dB");
      loudness.title = label + " · " + Number(db.toFixed(1)) + " dB";
      timing.setAttribute("aria-valuemin", 0);
      timing.setAttribute("aria-valuemax", Math.round(clock.span * 1000));
      timing.setAttribute(
        "aria-valuenow",
        Math.round(clock.position(item.begin) * 1000),
      );
      timing.setAttribute(
        "aria-valuetext",
        Math.round(clock.position(item.begin) * 1000) +
          " ms from ruler start · " +
          timing.title,
      );
      loudness.setAttribute("aria-label", "Loudness: " + label);
    });
  }

  performance(items, onGain, onSpan, active, unit, labels, maps) {
    if (this.#drag) {
      this.#pending = () =>
        this.performance(items, onGain, onSpan, active, unit, labels, maps);
      return;
    }
    const loading = !this.#sung;
    this.#sung = items;
    this.#track.inert = false;
    this.#clock = sungScale(items, this.#line.notation);
    this.#changeSpan = onSpan;
    this.#lanes.toggleAttribute("data-performance", true);
    this.#lanes.removeAttribute("data-compact");
    this.querySelector("[data-zoom-controls]").hidden = false;
    this.querySelector("[data-instructions]").hidden = false;
    this.querySelector("[data-written-help]").hidden = true;
    this.#controls.forEach((c, i) => {
      this.#edges(c, i);
      const map = maps.find((m) => m.source.includes(items[0].positions[i]));
      c.start.hidden = c.end.hidden = c.loudness.disabled = !!map;
      c.group.toggleAttribute("data-fixed", !!map);
      c.fraction = map?.division;
      const selected = items[i].source === items[active].source;
      c.group.toggleAttribute("data-active", selected);
      c.timing.toggleAttribute("data-selected", selected && !unit);
      c.second.toggleAttribute("data-selected", selected && unit === 1);
      c.timing.textContent = labels[i][0];
      c.second.textContent = labels[i][1] ?? "";
      c.timing.setAttribute("aria-label", "Timing: " + labels[i][0]);
      c.timing.dataset.unit = "0";
      c.second.dataset.unit = "1";
    });
    this.#showZoom();
    this.#changeGain = onGain;
    this.#gains = items.map((x) => x.delivery?.gain_db ?? 0);
    const scale = this.querySelector("[data-dynamics]");
    for (const [i, label] of [...scale.children].entries()) {
      label.textContent = ["−24", "−18", "−12", "−6", "0", "+6", "+12", "dB"][
        i
      ];
      label.style.setProperty("--reach", i * 27 + "px");
    }
    this.#draw();
    if (loading && active) {
      const paper = this.#track.parentElement;
      const selected = this.#track.querySelector("[data-active]:not([hidden])");
      paper.scrollLeft =
        this.#track.offsetLeft +
        selected.offsetLeft +
        (selected.offsetWidth - paper.clientWidth) / 2;
    }
  }
  #gain(index, value) {
    const next = clamp(Math.round(value * 10) / 10, -24, 12);
    this.#gains[index] = next;
    this.#draw();
    this.#changeGain(index, next);
  }
  #value = null;

  connectedCallback() {
    if (this.#track) {
      this.#resize.observe(this.#track);
      return;
    }
    this.append(document.querySelector("#line-editor").content.cloneNode(true));
    this.#track = this.querySelector("[data-track]");
    this.#lanes = this.querySelector("[data-lanes]");
    for (const b of this.querySelectorAll("[data-zoom]"))
      b.onclick = () => {
        this.#zoom =
          b.dataset.zoom === "fit"
            ? 1
            : clamp(this.#zoom * (b.dataset.zoom === "in" ? 2 : 0.5), 1, 8);
        this.#showZoom();
      };
    this.#resize.observe(this.#track);
    const labels = this.querySelector("[data-dynamics]");
    for (const [index, name] of dynamics.entries()) {
      const label = document.createElement("span");
      label.textContent = name;
      label.style.setProperty("--reach", `${index * levelStep}px`);
      labels.append(label);
    }
    this.#track.addEventListener("pointermove", (event) => this.#move(event));
    const shift = (event) => {
      const drag = this.#drag;
      if (event.key === "Shift" && drag?.edge && drag.delta) {
        drag.free = event.shiftKey;
        this.#shift(drag, drag.delta, drag.free, false);
      }
      if (
        event.key === "Shift" &&
        drag?.axis === "timing" &&
        drag.currentX !== undefined
      ) {
        this.#moveTiming(drag, event.shiftKey);
      }
    };
    this.addEventListener("keydown", shift);
    this.addEventListener("keyup", shift);
    this.#track.addEventListener("pointerup", (event) =>
      this.#end(event, true),
    );
    this.#track.addEventListener("pointercancel", (event) =>
      this.#end(event, false),
    );
    this.#track.addEventListener("lostpointercapture", (event) =>
      this.#end(event, false),
    );
  }

  disconnectedCallback() {
    this.#resize.disconnect();
  }

  /** Return the committed line JSON, with null representing the production defaults. */
  get value() {
    return this.#value;
  }

  /** Display one line and its stored edit. */
  load(line, edit) {
    if (this.#line !== line) {
      this.#zoom = 1;
      this.#track.parentElement.scrollLeft = 0;
    }
    this.#line = line;
    this.#sung = null;
    this.#pending = null;

    this.#track.style.width = "";
    this.#lanes.removeAttribute("data-performance");
    for (const el of this.querySelectorAll(
      "[data-zoom-controls],[data-instructions]",
    ))
      el.hidden = true;
    this.querySelector("[data-written-help]").hidden = false;
    if (this.#gains) {
      for (const [i, label] of [
        ...this.querySelector("[data-dynamics]").children,
      ].entries()) {
        label.textContent = dynamics[i];
        label.style.setProperty("--reach", i * levelStep + "px");
      }
      this.#gains = null;
    }
    this.#items = writtenDefaults(line).map((item, i) => ({
      ...item,
      ...edit?.syllables[i],
    }));
    this.#drag = null;
    this.querySelector("h3").textContent = line.text;
    this.#track.replaceChildren();
    this.#marks = rulerMarks(line.notation);
    for (const { bar, beat, metre } of this.#marks) {
      const mark = document.createElement("span");
      mark.style.setProperty("--position", this.#percent(beat));
      if (bar) {
        mark.dataset.bar = bar;
        mark.textContent = bar;
        mark.title = "Bar " + bar + (metre ? ", " + metre : "");
        if (metre) {
          const signature = document.createElement("small");
          signature.textContent = metre;
          mark.append(signature);
        }
      } else {
        mark.dataset.beatTick = "";
        mark.setAttribute("aria-hidden", "true");
      }
      this.#track.append(mark);
    }
    this.#controls = line.syllables.map((label, index) => {
      const group = document.createElement("div");
      group.dataset.syllable = "";
      const timing = this.#slider(label, index, "timing");
      const loudness = this.#slider(label, index, "level");
      timing.textContent = label;
      group.append(timing, loudness);
      this.#track.append(group);
      return { group, timing, loudness };
    });
    this.#lanes.removeAttribute("data-compact");
    this.#regularWidth = this.#measureLine();
    this.#lanes.setAttribute("data-compact", "");
    this.#compactWidth = this.#measureLine();
    this.#layout();
    this.#value = edit ? JSON.stringify(edit) : null;
    this.#form.setFormValue(this.#value);
  }

  #slider(label, index, axis) {
    const button = document.createElement("button");
    button.type = "button";
    button.dataset[axis] = "";
    button.setAttribute("role", "slider");
    const timing = axis === "timing";
    button.setAttribute("aria-orientation", timing ? "horizontal" : "vertical");
    button.setAttribute(
      "aria-label",
      `${timing ? "Timing" : "Loudness"}: ${label}`,
    );
    button.addEventListener("pointerdown", (event) => {
      if ((timing && this.#sung) || event.button !== 0 || this.#drag) return;
      event.preventDefault();
      button.focus({ preventScroll: true });
      button.setPointerCapture(event.pointerId);
      this.#drag = {
        index,
        axis,
        id: event.pointerId,
        x: event.clientX,
        y: event.clientY,
        before: this.#items[index],
        gain: this.#gains?.[index],
      };
    });
    button.addEventListener("keydown", (event) =>
      this.#key(event, index, axis),
    );
    return button;
  }

  #measureLine() {
    const { beats } = this.#line.notation;
    let width = 0;
    for (let index = 1; index < this.#items.length; index += 1) {
      const distance = this.#items[index].beat - this.#items[index - 1].beat;
      width = Math.max(
        width,
        (beats * this.#clearance(index - 1, index)) / distance,
      );
    }
    // Leave a little room for timing edits at the tightest written pair.
    return Math.max(1, width * 1.15);
  }

  #layout() {
    if (!this.#items || this.#sung || this.#track.clientWidth === 0) return;
    const width = this.#track.clientWidth;
    const compact = width / this.#regularWidth < 0.6;
    this.#lanes.toggleAttribute("data-compact", compact);
    this.#fit = Math.min(
      1,
      width / (compact ? this.#compactWidth : this.#regularWidth),
    );
    this.#track.style.setProperty("--fit", this.#fit);
    this.#draw();
  }

  #percent(beat) {
    return `${(100 * beat) / this.#line.notation.beats}%`;
  }

  #clearance(left, right) {
    return (
      (Math.max(22, this.#controls[left].timing.offsetWidth) +
        Math.max(22, this.#controls[right].timing.offsetWidth)) /
        2 +
      4
    );
  }

  #limits(index) {
    const end = this.#line.notation.beats;
    const beatPerPixel = (end * this.#fit) / this.#track.clientWidth;
    const previous = this.#items[index - 1];
    const next = this.#items[index + 1];
    const beat = this.#items[index].beat;
    const min = previous
      ? Math.min(
          beat,
          previous.beat + beatPerPixel * this.#clearance(index - 1, index),
        )
      : 0;
    const max = next
      ? Math.max(
          beat,
          next.beat - beatPerPixel * this.#clearance(index, index + 1),
        )
      : onset(this.#line.notation, index, ticksPerSpan - 1);
    return [min, max];
  }

  #draw() {
    if (this.#sung) return this.#drawSounds();
    this.#controls.forEach(({ group, timing, loudness }, index) => {
      const { beat, level } = this.#items[index];
      const number = dynamics.indexOf(level);
      const [min, max] = this.#limits(index);
      group.style.setProperty("--position", this.#percent(beat));
      group.style.setProperty("--reach", number * levelStep + "px");
      for (const [control, from, to, now, label] of [
        [
          timing,
          min,
          max,
          beat,
          `${Number(beat.toFixed(2))} beats from first bar`,
        ],
        [loudness, 0, 7, number, level],
      ]) {
        control.setAttribute("aria-valuemin", Number(from.toFixed(5)));
        control.setAttribute("aria-valuemax", Number(to.toFixed(5)));
        control.setAttribute("aria-valuenow", Number(now.toFixed(5)));
        control.setAttribute("aria-valuetext", label);
      }
    });
  }

  #adjust(index, axis, value) {
    const before = this.#items[index];
    const after =
      axis === "timing"
        ? { ...before, beat: clamp(value, ...this.#limits(index)) }
        : { ...before, level: dynamics[clamp(Math.round(value), 0, 7)] };
    if (axis === "timing") {
      const { notation } = this.#line;
      after.beat = onset(
        notation,
        index,
        shiftTicks(notation, index, after.beat),
      );
    }
    if (after.beat === before.beat && after.level === before.level)
      return false;
    this.#items[index] = after;
    this.#draw();
    return true;
  }

  #move(event) {
    const drag = this.#drag;
    if (!drag || event.pointerId !== drag.id) return;
    if (drag.edge) {
      drag.delta =
        ((event.clientX - drag.x) * this.#clock.span) / this.#track.clientWidth;
      drag.free = event.shiftKey;
      this.#shift(drag, drag.delta, drag.free, false);
      return;
    }
    if (drag.axis === "timing") {
      drag.currentX = event.clientX;
      this.#moveTiming(drag, event.shiftKey);
    } else {
      if (this.#gains) {
        this.#gains[drag.index] = clamp(
          drag.gain + (drag.y - event.clientY) / 4.5,
          -24,
          12,
        );
        this.#draw();
        return;
      }
      const value =
        dynamics.indexOf(drag.before.level) +
        (drag.y - event.clientY) / levelStep;
      this.#adjust(drag.index, drag.axis, value);
    }
  }

  #moveTiming(drag, free) {
    const beatPerPixel = this.#line.notation.beats / this.#track.clientWidth;
    const wanted = drag.before.beat + (drag.currentX - drag.x) * beatPerPixel;
    let target = wanted;
    if (!free) {
      const [min, max] = this.#limits(drag.index);
      let closest = Infinity;
      for (const { bar, beat } of this.#marks) {
        const distance = Math.abs(beat - wanted);
        const radius = (bar ? barSnapPixels : beatSnapPixels) * beatPerPixel;
        if (
          beat >= min &&
          beat <= max &&
          distance <= radius &&
          (distance < closest || (distance === closest && bar))
        ) {
          closest = distance;
          target = beat;
        }
      }
    }
    this.#adjust(drag.index, drag.axis, target);
  }

  #end(event, commit) {
    const drag = this.#drag;
    if (!drag || event.pointerId !== drag.id) return;
    const { beat, level } = this.#items[drag.index];
    this.#drag = null;
    const gain = this.#gains?.[drag.index];
    this.#pending?.();
    this.#pending = null;
    if (drag.edge) {
      this.#drawSounds();
      if (commit && drag.delta) this.#shift(drag, drag.delta, drag.free, true);
      return;
    }
    if (drag.axis === "level" && this.#gains) {
      if (!commit) {
        this.#gains[drag.index] = drag.gain;
        this.#draw();
      } else if (gain !== drag.gain) this.#gain(drag.index, gain);
      return;
    }
    if (!commit) {
      this.#items[drag.index] = drag.before;
      this.#draw();
    } else if (beat !== drag.before.beat || level !== drag.before.level) {
      this.#commit();
    }
  }

  #key(event, index, axis) {
    if (this.#drag || event.ctrlKey || event.metaKey || event.altKey) return;
    const timing = axis === "timing";
    const { beat, level } = this.#items[index];
    if (timing && this.#sung) return;
    if (!timing && this.#gains) {
      const v = this.#gains[index],
        step = event.shiftKey ? 1 : 0.1;
      const target = {
        ArrowDown: v - step,
        ArrowUp: v + step,
        Home: -24,
        End: 12,
      }[event.key];
      if (target !== undefined) {
        event.preventDefault();
        this.#gain(index, target);
      }
      return;
    }
    const now = timing ? beat : dynamics.indexOf(level);
    const [min, max] = timing ? this.#limits(index) : [0, 7];
    const step = timing ? (event.shiftKey ? 0.25 : 0.0625) : 1;
    const targets = timing
      ? { ArrowLeft: now - step, ArrowRight: now + step, Home: min, End: max }
      : { ArrowDown: now - step, ArrowUp: now + step, Home: min, End: max };
    if (!Object.hasOwn(targets, event.key)) return;
    event.preventDefault();
    if (this.#adjust(index, axis, targets[event.key])) this.#commit();
  }

  #commit() {
    this.#value = JSON.stringify({ syllables: this.#items });
    this.#form.setFormValue(this.#value);
    this.dispatchEvent(new Event("input", { bubbles: true }));
  }
}

customElements.define("prosody-editor", ProsodyEditor);
