const dynamics = ["ppp", "pp", "p", "mp", "mf", "f", "ff", "fff"];
const levelStep = 24;
const barSnapPixels = 9;
const beatSnapPixels = 6;
const clamp = (value, min, max) => Math.min(max, Math.max(min, value));
const isObject = (value) =>
  value !== null && typeof value === "object" && !Array.isArray(value);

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
  performance(items, onGain) {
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
    this.#line = line;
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
      if (event.button !== 0 || this.#drag) return;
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
    if (!this.#items || this.#track.clientWidth === 0) return;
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
      : end;
    return [min, max];
  }

  #draw() {
    this.#controls.forEach(({ group, timing, loudness }, index) => {
      const { beat, level } = this.#items[index];
      const number = this.#gains?.[index] ?? dynamics.indexOf(level);
      const [min, max] = this.#limits(index);
      group.style.setProperty("--position", this.#percent(beat));
      group.style.setProperty(
        "--reach",
        (this.#gains ? (number + 24) * 4.5 : number * levelStep) + "px",
      );
      for (const [control, from, to, now, label] of [
        [
          timing,
          min,
          max,
          beat,
          `${Number(beat.toFixed(2))} beats from first bar`,
        ],
        this.#gains
          ? [loudness, -24, 12, number, number + " dB"]
          : [loudness, 0, 7, number, level],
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
    if (after.beat === before.beat && after.level === before.level)
      return false;
    this.#items[index] = after;
    this.#draw();
    return true;
  }

  #move(event) {
    const drag = this.#drag;
    if (!drag || event.pointerId !== drag.id) return;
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
    if (drag.axis === "level" && this.#gains) {
      if (!commit) {
        this.#gains[drag.index] = drag.gain;
        this.#draw();
      } else if (this.#gains[drag.index] !== drag.gain)
        this.#gain(drag.index, this.#gains[drag.index]);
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
