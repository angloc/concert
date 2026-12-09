const button = document.querySelector("#play");
const status = document.querySelector("#status");
let context;
let playing;

function embedded(id) {
  const encoded = document.getElementById(id).textContent.trim();
  return Uint8Array.from(atob(encoded), (character) => character.charCodeAt(0))
    .buffer;
}

async function render() {
  const script = JSON.parse(document.querySelector("#worker-code").textContent);
  const url = URL.createObjectURL(
    new Blob([script], { type: "text/javascript" }),
  );
  let worker;
  try {
    worker = new Worker(url);
    const code = embedded("engine");
    const packet = embedded("controls");
    return await new Promise((resolve, reject) => {
      worker.addEventListener("error", (event) =>
        reject(new Error(event.message)),
      );
      worker.addEventListener("message", ({ data }) => {
        if (data.error) reject(new Error(data.error));
        if (data.ready) worker.postMessage({ runs: 1 });
        if (data.outputs) resolve(data.outputs[0]);
      });
      worker.postMessage({ prepare: true, code, packet }, [code, packet]);
    });
  } finally {
    worker?.terminate();
    URL.revokeObjectURL(url);
  }
}

function startPlayback(rendered) {
  const header = new DataView(rendered, 0, 16);
  const rate = header.getUint32(0, true);
  const frames = header.getUint32(12, true);
  const waveform = new Float64Array(rendered, 16, frames);
  const buffer = context.createBuffer(1, frames, rate);
  const samples = buffer.getChannelData(0);
  let peak = 0;
  for (const sample of waveform) peak = Math.max(peak, Math.abs(sample));
  const gain = peak > 0 ? 10 ** (-3 / 20) / peak : 1;
  for (let i = 0; i < frames; i += 1) samples[i] = waveform[i] * gain;

  const source = context.createBufferSource();
  source.buffer = buffer;
  source.connect(context.destination);
  source.addEventListener(
    "ended",
    () => {
      source.disconnect();
      playing = undefined;
      button.textContent = "Play";
      status.value = "Ready to play again.";
    },
    { once: true },
  );
  source.start();
  playing = source;
  button.textContent = "Stop";
  status.value = "Playing";
}

button.addEventListener("click", async () => {
  if (playing) {
    playing.stop();
    return;
  }
  button.disabled = true;
  status.value = "Rendering…";
  try {
    context ??= new AudioContext();
    await context.resume();
    startPlayback(await render());
  } catch (error) {
    status.value = `Could not play the phrase. ${error.message}`;
  } finally {
    button.disabled = false;
    button.focus();
  }
});
