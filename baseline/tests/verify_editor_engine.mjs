// Exercise the actual worker embedded in the offline editor, including the JSON
// transfer boundary and the conversion to Float32 PCM used by Web Audio.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { mkdtemp, writeFile, rm, readFile } from "node:fs/promises";
import { runInNewContext } from "node:vm";

const [page, ...options] = process.argv.slice(2);
const html = await readFile(page, "utf8");
function script(id) {
  const match = html.match(
    new RegExp('<script id="' + id + '"[^>]*>([\\s\\S]*?)</script>'),
  );
  assert.ok(match, id);
  return match[1];
}
const data = (id) => JSON.parse(script(id));
const voices = data("voices");
const compiled = data("compiled-singers");
const files = data("sources");
const code = Buffer.from(script("engine"), "base64");
const worker = data("source-worker");

const results = {};
for (const { production: entry, lines } of data("catalogues")) {
  const self = {};
  runInNewContext(worker, {
    self,
    TextEncoder,
    TextDecoder,
    performance,
    WebAssembly,
    Blob,
    Response,
    DecompressionStream,
  });
  let reply;
  self.postMessage = (message) => {
    reply = message;
  };
  async function request(data) {
    reply = undefined;
    await self.onmessage({ data });
    assert.ok(reply && !reply.error, entry + ": " + reply?.error);
    return reply;
  }
  const voice = voices[entry];
  const { score } = await request({
    code,
    open: {
      entry,
      voice,
      files,
      compiled: Array.from(Buffer.from(compiled[voice.voice], "base64")),
    },
  });
  async function render(label, edits) {
    const { channels, rate } = await request({ edits });
    assert.equal(rate, 44100);
    assert.equal(channels.length, 2);
    assert.ok(channels[0].length > 0);
    const digest = createHash("sha256");
    for (const channel of channels) {
      assert.equal(channel.length, channels[0].length);
      assert.ok(channel.every(Number.isFinite));
      assert.ok(channel.some((x) => Math.abs(x) > 1e-5));
      digest.update(Buffer.from(channel.buffer));
    }
    const hash = digest.digest("hex");
    results[entry + " " + label] = { frames: channels[0].length, hash };
    return hash;
  }
  for (const [i, line] of lines.entries()) {
    if (i && !options.includes("--all-lines")) break;
    await render("line " + line.anchor + " " + i, { line });
  }
  if (score.mix && options.includes("--compiler")) {
    const directory = await mkdtemp(join(tmpdir(), "concert-singer-"));
    try {
      const singer = "singers/" + voice.voice + "/";
      const design = JSON.parse(files[singer + "profile.json"]);
      const targets = JSON.parse(
        await readFile(singer + "targets.json", "utf8"),
      );
      // Change the resonance of the sustained vowel in “home”.
      targets.O.formants[0] *= 1.2;
      await writeFile(join(directory, "targets.json"), JSON.stringify(targets));
      await writeFile(join(directory, "profile.json"), JSON.stringify(design));
      const output = join(directory, "compiled.voice");
      execFileSync(options[options.indexOf("--compiler") + 1], [
        join(directory, "profile.json"),
        output,
      ]);
      const changed = await readFile(output);
      assert.notDeepEqual(
        changed,
        Buffer.from(compiled[voice.voice], "base64"),
      );
      await request({
        code,
        open: { entry, files, voice, compiled: Array.from(changed) },
      });
      const label = "changed singer";
      const changedHash = await render(label, { line: lines[0] });
      assert.notEqual(
        changedHash,
        results[entry + " line " + lines[0].anchor + " 0"].hash,
      );
      delete results[entry + " " + label];
      await request({
        code,
        open: {
          entry,
          files,
          voice,
          compiled: Array.from(Buffer.from(compiled[voice.voice], "base64")),
        },
      });
    } finally {
      await rm(directory, { recursive: true, force: true });
    }
  }
  if (score.mix) {
    const normal = await render("mix", {});
    const line = lines[0];
    const syllables = line.notation.starts.map((beat, i) => ({
      beat: i === 1 ? beat + 0.125 : beat,
      level: i === 1 ? "f" : "mp",
    }));
    assert.notEqual(
      await render("edited mix", { [line.anchor]: { syllables } }),
      normal,
    );
  }
}
console.log(JSON.stringify(results, null, 2));
