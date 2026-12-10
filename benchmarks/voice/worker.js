const now = () => performance.timeOrigin + performance.now();
let wasm;

async function load(path) {
  const response = await fetch(path);
  if (!response.ok) throw Error(`Could not load ${path}`);
  return response.arrayBuffer();
}

async function prepare({ code, packet, editable }) {
  code ??= await load("engine.wasm");
  wasm = (await WebAssembly.instantiate(code)).instance.exports;
  const bytes = new Uint8Array(packet ?? (await load("request/0")));
  const pointer = wasm.reserve(bytes.length);
  new Uint8Array(wasm.memory.buffer, pointer, bytes.length).set(bytes);
  if (!editable && !wasm.prepare()) throw Error("Invalid voice request");
  postMessage({ ready: true });
}

function render(runs, edit, step) {
  if (edit) {
    const pointer = wasm.reserve_edits(edit.byteLength);
    new Uint8Array(wasm.memory.buffer, pointer, edit.byteLength).set(new Uint8Array(edit));
  }
  const durations = [];
  const startedAt = now();
  postMessage({ started: true });
  let frames;
  for (let run = 0; run < runs; run += 1) {
    const start = performance.now();
    frames = edit ? wasm.render_edit(step ?? 2) : wasm.render();
    durations.push((performance.now() - start) / 1000);
    if (!frames) throw Error(edit ? "The edit falls outside the saved line clock." : "The voice renderer returned no samples");
  }
  const lastRenderAt = now();
  const length = frames * Float64Array.BYTES_PER_ELEMENT;
  const pcm = new ArrayBuffer(16 + length);
  const header = new DataView(pcm, 0, 16);
  header.setUint32(0, wasm.sample_rate(), true);
  header.setUint32(4, 1, true);
  header.setInt32(8, wasm.first_sample(), true);
  header.setUint32(12, frames, true);
  new Uint8Array(pcm, 16).set(
    new Uint8Array(wasm.memory.buffer, wasm.samples_ptr(), length),
  );
  postMessage(
    {
      outputs: [pcm],
      durations,
      memory: wasm.memory.buffer.byteLength,
      started_at: startedAt,
      last_render_at: lastRenderAt,
    },
    [pcm],
  );
}

self.onmessage = async ({ data }) => {
  try {
    if (data.prepare) await prepare(data);
    else render(data.runs, data.edit, data.step);
  } catch (error) {
    postMessage({ error: String(error) });
  }
};
