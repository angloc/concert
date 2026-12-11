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

function exchange(target, data) {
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
      const compiled = Array.from(atob(bank[voice.voice]), (c) =>
        c.charCodeAt(0),
      );
      const { score: support } = await exchange(target, {
        code: engineDownload,
        open: { entry, files, voice, compiled },
      });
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
