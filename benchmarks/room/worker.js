const now = () => performance.timeOrigin + performance.now();
let wasm;
let count;

async function load(path) {
  const response = await fetch(path);
  if (!response.ok) throw Error(`Could not load ${path}`);
  return response;
}

async function prepare() {
  count = (await (await load("requests.json")).json()).count;
  const code = await (await load("concert_room.wasm")).arrayBuffer();
  wasm = (await WebAssembly.instantiate(code)).instance.exports;
  for (let i = 0; i < count; i += 1) {
    const bytes = new Uint8Array(
      await (await load(`request/${i}`)).arrayBuffer(),
    );
    const pointer = wasm.reserve(bytes.length);
    new Uint8Array(wasm.memory.buffer, pointer, bytes.length).set(bytes);
    if (!wasm.prepare()) throw Error(`Invalid room request ${i}`);
  }
  postMessage({ ready: true });
}

function render(runs) {
  const outputs = [];
  const durations = [];
  const startedAt = now();
  let lastRenderAt = startedAt;
  postMessage({ started: true });
  for (let run = 0; run < runs; run += 1) {
    let elapsed = 0;
    for (let index = 0; index < count; index += 1) {
      const start = performance.now();
      const frames = wasm.render(index);
      elapsed += performance.now() - start;
      lastRenderAt = now();
      if (run === runs - 1) {
        const bytes = frames * Float64Array.BYTES_PER_ELEMENT;
        const pcm = new Uint8Array(2 * bytes);
        for (let side = 0; side < 2; side += 1) {
          pcm.set(
            new Uint8Array(wasm.memory.buffer, wasm.channel_ptr(side), bytes),
            side * bytes,
          );
        }
        outputs.push(pcm.buffer);
      }
    }
    durations.push(elapsed / 1000);
  }
  postMessage(
    {
      outputs,
      durations,
      memory: wasm.memory.buffer.byteLength,
      started_at: startedAt,
      last_render_at: lastRenderAt,
    },
    outputs,
  );
}

self.onmessage = async ({ data }) => {
  try {
    if (data.prepare) await prepare();
    else render(data.runs);
  } catch (error) {
    postMessage({ error: String(error) });
  }
};
