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
    this.#button.addEventListener("click", () => {
      if (this.#operation) this.#stop();
      else this.#play();
    });
  }

  disconnectedCallback() {
    this.#stop();
    this.#audio?.close();
    this.#audio = undefined;
  }

  load(score, line, edit) {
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
    if (!packet) this.#status.textContent = "Playback is available for the bundled score.";
  }

  #stop() {
    this.#operation?.abort();
    this.#operation = undefined;
    this.#source?.stop();
    this.#source?.disconnect();
    this.#source = undefined;
    this.#button.textContent = "Play line";
    this.#status.textContent = "";
  }

  async #play() {
    if (!this.#packet) return;
    const step = Number(this.querySelector("[data-dynamics-comparison] :checked")?.value ?? 2);
    const operation = new AbortController();
    this.#operation = operation;
    this.#button.textContent = "Cancel";
    this.#status.textContent = "Rendering line…";
    try {
      this.#audio ??= new AudioContext();
      await this.#audio.resume();
      operation.signal.throwIfAborted();
      const model = this.#models.get(this.#packet.dataset.modelIndex);
      const parts = await Promise.all([
        decodePayload(this.#packet, operation.signal),
        decodePayload(model, operation.signal),
      ]);
      const packet = await new Blob(parts).arrayBuffer();
      operation.signal.throwIfAborted();
      const edit = auditionEdit(this.#line, this.#edit);
      const pcm = await this.#render(packet, edit, step, operation.signal);
      if (!operation.signal.aborted) this.#playSamples(pcm, operation);
    } catch (error) {
      if (this.#operation === operation) {
        this.#stop();
        this.#status.textContent = `Could not play the line. ${error.message}`;
      }
    }
  }

  async #render(packet, edit, step, signal) {
    const code = bytesFromScript(this.querySelector("[data-audition-engine]")).buffer;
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
          if (data.ready) worker.postMessage({ runs: 1, edit, step }, [edit]);
          if (data.outputs) resolve(data.outputs[0]);
        });
        worker.postMessage({ prepare: true, code, packet, editable: true }, [code, packet]);
      });
    } finally {
      worker?.terminate();
      URL.revokeObjectURL(url);
    }
  }

  #playSamples(pcm, operation) {
    const header = new DataView(pcm);
    const rate = header.getUint32(0, true);
    const frames = header.getUint32(12, true);
    const wave = new Float64Array(pcm, 16, frames);
    const buffer = this.#audio.createBuffer(1, frames, rate);
    const samples = buffer.getChannelData(0);
    // Keep the gain fixed across edits and leave room for louder markings.
    const gain = 10 ** (-12 / 20) / Number(this.#packet.dataset.referencePeak);
    for (let i = 0; i < frames; i += 1) samples[i] = wave[i] * gain;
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
    this.#button.textContent = "Stop";
    this.#status.textContent = "Playing line";
  }
}

customElements.define("prosody-audition", ProsodyAudition);
