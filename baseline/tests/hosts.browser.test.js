import { expect, test } from "vitest";
import { commands } from "vitest/browser";

async function script(win, path) {
  const tag = win.document.createElement("script");
  const source = await commands.source(path);
  tag.textContent =
    source.text +
    `
//# sourceURL=${location.origin}${source.path}
`;
  win.document.body.append(tag);
}

async function frame(markup = "") {
  const element = document.createElement("iframe");
  element.srcdoc = markup;
  const ready = new Promise((resolve) =>
    element.addEventListener("load", resolve, { once: true }),
  );
  document.body.append(element);
  await ready;
  return element.contentWindow;
}

test("workers transfer complete responses and report bad inputs", async () => {
  const room = await frame();
  const voice = await frame();
  async function worker(win, file, isVoice) {
    const messages = [];
    win.postMessage = (value) => messages.push(value);
    win.fetch = async (url) =>
      new Response(
        url === "requests.json" ? '{"count":1}' : new ArrayBuffer(24),
      );
    const memory = new win.WebAssembly.Memory({ initial: 1 });
    let valid = true;
    const engine = {
      memory,
      reserve: () => 128,
      prepare: () => valid,
      render: () => (valid ? 3 : 0),
      channel_ptr: (side) => side * 24,
    };
    if (isVoice)
      Object.assign(engine, {
        sample_rate: () => 44100,
        first_sample: () => 5,
        channel_count: () => 2,
        reserve_edits: () => 256,
        render_edit: () => (valid ? 3 : 0),
      });
    win.WebAssembly.instantiate = async () => ({
      instance: { exports: engine },
    });
    await script(win, file);
    const send = (data) => win.onmessage({ data });
    await send({ prepare: true });
    expect(messages.at(-1)).toEqual({ ready: true });
    await send({ runs: 2 });
    expect(messages.at(-1).outputs[0].byteLength).toBe(isVoice ? 64 : 48);
    if (isVoice) {
      const edit = new ArrayBuffer(24);
      await send({ runs: 1, edit, step: 3 });
      expect(new DataView(messages.at(-1).outputs[0]).getInt32(8, true)).toBe(
        5,
      );
      delete engine.channel_count;
      delete engine.channel_ptr;
      engine.samples_ptr = () => 0;
      await send({ runs: 1, edit });
      expect(messages.at(-1).outputs[0].byteLength).toBe(40);
      valid = false;
      await send({ runs: 1, edit });
      expect(messages.at(-1).error).toContain("saved line clock");
      await send({ runs: 1 });
      expect(messages.at(-1).error).toContain("no samples");
    }
    valid = false;
    await send({ prepare: true });
    expect(messages.at(-1).error).toContain("Invalid");
    win.fetch = async () => new Response(null, { status: 404 });
    await send({ prepare: true });
    expect(messages.at(-1).error).toContain("Could not load");
  }
  await worker(room, "benchmarks/room/worker.js", false);
  await worker(voice, "benchmarks/voice/worker.js", true);
});

test("benchmark browser host publishes timing and fails on a rejected upload", async () => {
  const win = await frame(
    '<output id="progress"></output><button id="probe">Probe</button>',
  );
  let fail = false;
  let upload = true;
  let fault = false;
  let received = null;
  win.fetch = async (url, options) => {
    received = [url, options];
    return new Response(null, { status: upload ? 200 : 500 });
  };
  win.Worker = class {
    postMessage(request) {
      queueMicrotask(() => {
        if (request.prepare) {
          this.onmessage({ data: { ready: true } });
        } else {
          this.onmessage({ data: { started: true } });
          if (fault) {
            this.onerror({ message: "worker unavailable" });
            return;
          }
          this.onmessage({
            data: fail
              ? { error: "failed" }
              : {
                  started_at: 0,
                  last_render_at: Infinity,
                  durations: [0.01],
                  memory: 65536,
                  outputs: [new ArrayBuffer(16)],
                },
          });
        }
      });
    }
  };
  await script(win, "benchmarks/room/page.js");
  const answer = await win.runBenchmark(1);
  expect(answer.processor_wall_seconds).toEqual([0.01]);
  expect(received[0]).toBe("output/0");
  expect(received[1].method).toBe("POST");
  upload = false;
  await expect(win.runBenchmark(1)).rejects.toThrow("Could not save");
  fail = true;
  await expect(win.runBenchmark(1)).rejects.toThrow("failed");
  fault = true;
  await expect(win.runBenchmark(1)).rejects.toThrow("worker unavailable");
});

test("phrase browser host plays and stops audio and handles worker failure", async () => {
  const win = await frame(
    '<button id="play">Play</button><output id="status"></output>' +
      '<script id="worker-code" type="application/json">""</script>' +
      '<script id="engine" type="application/octet-stream">AAAA</script>' +
      '<script id="controls" type="application/octet-stream">AAAA</script>',
  );
  const wave = new ArrayBuffer(32);
  const header = new DataView(wave);
  header.setUint32(0, 44100, true);
  header.setUint32(12, 2, true);
  new Float64Array(wave, 16).set([0.25, -0.25]);
  let fail = false;
  win.Worker = class extends EventTarget {
    postMessage(request) {
      queueMicrotask(() =>
        this.dispatchEvent(
          new MessageEvent("message", {
            data: request.prepare
              ? { ready: true }
              : fail
                ? { error: "failed" }
                : { outputs: [wave] },
          }),
        ),
      );
    }
    terminate() {}
  };
  const button = win.document.querySelector("#play");
  const status = win.document.querySelector("#status");
  await script(win, "benchmarks/voice/audition.js");
  button.click();
  await expect.poll(() => status.value).toBe("Ready to play again.");
  fail = true;
  button.click();
  await expect.poll(() => status.value).toContain("Could not play the phrase");
});
