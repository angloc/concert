function sameScore(a, b) {
  if (a === b) return true;
  if (!a || !b || typeof a !== "object" || typeof b !== "object") return false;
  const keys = Object.keys(a);
  return (
    keys.length === Object.keys(b).length &&
    keys.every((key) => Object.hasOwn(b, key) && sameScore(a[key], b[key]))
  );
}

function bytesFromScript(script) {
  return Uint8Array.from(atob(script.textContent.trim()), (c) => c.charCodeAt(0));
}

async function decodePayload(node, signal) {
  const stream = new Blob([bytesFromScript(node)])
    .stream()
    .pipeThrough(new DecompressionStream("gzip"), { signal });
  return new Response(stream).arrayBuffer();
}

function auditionEdit(line, edit) {
  const defaults = writtenDefaults(line);
  const items = edit?.syllables ?? defaults;
  const data = new DataView(new ArrayBuffer(items.length * 24));
  items.forEach(({ beat, level }, i) => {
    data.setFloat64(i * 24, beat, true);
    data.setFloat64(i * 24 + 8, dynamics.indexOf(defaults[i].level), true);
    data.setFloat64(i * 24 + 16, dynamics.indexOf(level), true);
  });
  return data.buffer;
}

/** Audition a selected line from the bundled production in a worker. */
class ProsodyAudition extends HTMLElement {
  #button;
  #status;
  #productionButton;
  #activeButton;
  #productionEdits;
  #score;
  #packets;
  #models;
  #packet;
  #line;
  #edit;
  #operation;
  #audio;
  #source;

  connectedCallback() {
    if (this.#button) return;
    this.#button = this.querySelector("[data-play-line]");
    this.#status = this.querySelector("output");
    this.#productionButton = this.querySelector("[data-play-production]");
    this.#score = JSON.parse(this.querySelector("[data-audition-score]").textContent);
    this.#packets = new Map(
      Array.from(this.querySelectorAll("[data-audition-line]"), (script) => [
        script.dataset.auditionLine,
        script,
      ]),
    );
    this.#models = new Map(
      Array.from(this.querySelectorAll("[data-audition-model]"), (script) => [
        script.dataset.auditionModel,
        script,
      ]),
    );
    this.querySelector("[data-dynamics-comparison]")?.addEventListener("change", () => {
      this.#stop();
    });
    for (const button of [this.#button, this.#productionButton].filter(Boolean)) {
      button.addEventListener("click", () => {
        const same = this.#activeButton === button;
        if (this.#operation) this.#stop();
        if (!same) this.#play(button);
      });
    }
  }

  disconnectedCallback() {
    this.#stop();
    this.#audio?.close();
    this.#audio = undefined;
  }

  load(score, line, edit, edits) {
    const packet = sameScore(this.#score, score)
      ? this.#packets.get(line.anchor)
      : undefined;
    if (packet !== this.#packet || line !== this.#line || edit !== this.#edit) {
      this.#stop();
    }
    this.#packet = packet;
    this.#line = line;
    this.#edit = edit;
    this.#button.disabled = !packet;
    this.#productionEdits = edits;
    if (this.#productionButton) this.#productionButton.disabled = !packet;
    if (!packet) this.#status.textContent = "Playback is available for the bundled score.";
  }

  #stop() {
    this.#operation?.abort();
    this.#operation = undefined;
    this.#source?.stop();
    this.#source?.disconnect();
    this.#source = undefined;
    if (this.#activeButton)
      this.#activeButton.textContent = this.#activeButton === this.#button ? "Play line" : "Play production";
    this.#activeButton = undefined;
    this.#status.textContent = "";
  }

  async #packetForLine(node, signal) {
    const model = this.#models.get(node.dataset.modelIndex);
    const parts = await Promise.all([decodePayload(node, signal), decodePayload(model, signal)]);
    return new Blob(parts).arrayBuffer();
  }

  async #packetForProduction(step, signal) {
    const source = await decodePayload(this.querySelector("[data-production-packet]"), signal);
    const selected = this.#score.lines.flatMap((line, index) => {
      const edit = this.#productionEdits[line.anchor];
      return edit ? [{ line, index, edit }] : [];
    });
    const edits = await Promise.all(selected.map(async ({ line, index, edit }) => {
      const saved = await this.#packetForLine(this.#packets.get(line.anchor), signal);
      const controls = auditionEdit(line, edit);
      const entry = new DataView(new ArrayBuffer(12));
      entry.setUint32(0, index, true);
      entry.setUint32(4, saved.byteLength, true);
      entry.setUint32(8, controls.byteLength, true);
      return [entry.buffer, saved, controls];
    }));
    const header = new DataView(new ArrayBuffer(12));
    header.setUint32(0, 0x54494445, true); // "EDIT"
    header.setUint32(4, step, true);
    header.setUint32(8, edits.length, true);
    return new Blob([source, header.buffer, ...edits.flat()]).arrayBuffer();
  }

  async #play(button) {
    if (!this.#packet) return;
    const production = button === this.#productionButton;
    const label = production ? "production" : "line";
    const step = Number(this.querySelector("[data-dynamics-comparison] :checked")?.value ?? 2);
    const operation = new AbortController();
    this.#operation = operation;
    this.#activeButton = button;
    button.textContent = "Cancel";
    this.#status.textContent = `Rendering ${label}…`;
    try {
      this.#audio ??= new AudioContext();
      await this.#audio.resume();
      operation.signal.throwIfAborted();
      const packet = production
        ? await this.#packetForProduction(step, operation.signal)
        : await this.#packetForLine(this.#packet, operation.signal);
      operation.signal.throwIfAborted();
      const edit = production ? undefined : auditionEdit(this.#line, this.#edit);
      const pcm = await this.#render(packet, edit, step, operation.signal);
      if (!operation.signal.aborted) this.#playSamples(pcm, operation, label);
    } catch (error) {
      if (this.#operation === operation) {
        this.#stop();
        this.#status.textContent = `Could not play the ${label}. ${error.message}`;
      }
    }
  }

  async #render(packet, edit, step, signal) {
    const code = bytesFromScript(
      this.querySelector(edit ? "[data-audition-engine]" : "[data-production-engine]"),
    ).buffer;
    const script = JSON.parse(this.querySelector("[data-audition-worker]").textContent);
    const url = URL.createObjectURL(new Blob([script], { type: "text/javascript" }));
    let worker;
    try {
      worker = new Worker(url);
      return await new Promise((resolve, reject) => {
        signal.addEventListener("abort", () => reject(signal.reason), { once: true });
        worker.addEventListener("error", (event) => reject(new Error(event.message)));
        worker.addEventListener("message", ({ data }) => {
          if (data.error) reject(new Error(data.error));
          if (data.ready) worker.postMessage({ runs: 1, edit, step }, edit ? [edit] : []);
          if (data.outputs) resolve(data.outputs[0]);
        });
        worker.postMessage({ prepare: true, code, packet, editable: Boolean(edit) }, [code, packet]);
      });
    } finally {
      worker?.terminate();
      URL.revokeObjectURL(url);
    }
  }

  #playSamples(pcm, operation, label) {
    const header = new DataView(pcm);
    const rate = header.getUint32(0, true);
    const frames = header.getUint32(12, true);
    const channels = header.getUint32(4, true);
    const wave = new Float64Array(pcm, 16, frames * channels);
    const buffer = this.#audio.createBuffer(channels, frames, rate);
    // Keep mono line audition gain fixed across edits. The stereo production is mastered.
    const gain = channels === 1 ? 10 ** (-12 / 20) / Number(this.#packet.dataset.referencePeak) : 1;
    for (let channel = 0; channel < channels; channel += 1) {
      const samples = buffer.getChannelData(channel);
      for (let i = 0; i < frames; i += 1) samples[i] = wave[channel * frames + i] * gain;
    }
    const source = this.#audio.createBufferSource();
    source.buffer = buffer;
    source.connect(this.#audio.destination);
    source.addEventListener("ended", () => {
      source.disconnect();
      if (this.#operation === operation) {
        this.#source = undefined;
        this.#stop();
      }
    }, { once: true });
    source.start();
    this.#source = source;
    this.#activeButton.textContent = "Stop";
    this.#status.textContent = `Playing ${label}`;
  }
}

customElements.define("prosody-audition", ProsodyAudition);
