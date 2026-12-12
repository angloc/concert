const worker = new Worker("worker.js", { type: "module" });
const progress = document.querySelector("#progress");
const now = () => performance.timeOrigin + performance.now();
const clicks = [];
const frames = [];
const frame = () => {
  frames.push(now());
  requestAnimationFrame(frame);
};
document.querySelector("#probe").addEventListener("click", (event) => {
  if (event.isTrusted) clicks.push(now());
});
requestAnimationFrame(frame);

window.benchmarkReady = new Promise((resolve, reject) => {
  worker.onerror = (event) => reject(Error(event.message));
  worker.onmessage = ({ data }) =>
    data.error ? reject(Error(data.error)) : resolve();
  worker.postMessage({ prepare: true });
});

window.runBenchmark = async (runs) => {
  await window.benchmarkReady;
  clicks.length = 0;
  frames.length = 0;
  const result = await new Promise((resolve, reject) => {
    worker.onerror = (event) => reject(Error(event.message));
    worker.onmessage = ({ data }) => {
      if (data.started) {
        progress.textContent = "Rendering audio";
      } else if (data.error) {
        reject(Error(data.error));
      } else {
        resolve(data);
      }
    };
    worker.postMessage({ runs });
  });
  progress.textContent = "Render complete";
  const whileRendering = (time) =>
    result.started_at <= time && time <= result.last_render_at;
  await Promise.all(
    result.outputs.map(async (pcm, index) => {
      const response = await fetch(`output/${index}`, {
        method: "POST",
        body: pcm,
      });
      if (!response.ok) throw Error(`Could not save benchmark output ${index}`);
    }),
  );
  return {
    processor_wall_seconds: result.durations,
    peak_wasm_linear_bytes: result.memory,
    animation_frames_during_work: frames.filter(whileRendering).length,
    trusted_clicks_during_work: clicks.filter(whileRendering).length,
  };
};
