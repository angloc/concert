// Exercise the actual worker embedded in the offline editor, including the JSON
// transfer boundary and the conversion to Float32 PCM used by Web Audio.
import assert from "node:assert/strict";
import { gunzipSync } from "node:zlib";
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

const native =
  options.includes("--native") && options[options.indexOf("--native") + 1];

async function compare(operation, input, channels, engine) {
  const directory = await mkdtemp(join(tmpdir(), "concert-native-"));
  try {
    const output = join(directory, "audio.f32");
    const events = Array.isArray(operation)
      ? execFileSync(native, [...operation, output])
      : execFileSync(native, [operation, "-", output], { input });
    if (operation === "mix") {
      const bytes = new Uint8Array(
        engine.memory.buffer,
        engine.phrase_ptr(),
        engine.phrase_len(),
      );
      const planned = JSON.parse(new TextDecoder().decode(bytes));
      assert.ok(planned.length && planned.every((line) => line.length));
      assert.deepEqual(JSON.parse(events), planned);
    }
    const pcm = await readFile(output);
    const frames = channels[0].length;
    assert.equal(pcm.length, frames * channels.length * 4);
    let peak = 0;
    for (const [i, samples] of channels.entries()) {
      for (const [j, value] of samples.entries()) {
        peak = Math.max(
          peak,
          Math.abs(value - pcm.readFloatLE(4 * (i * frames + j))),
        );
      }
    }
    console.error(operation, frames, "frames, peak residual", peak);
    assert.ok(peak <= 1e-6);
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}

// Give both hosts the same continuous vocal part, without authored cuts.
async function compareInferredMix(input, engine, writtenFrames) {
  const request = JSON.parse(new TextDecoder().decode(input));
  const count = request.phrases.length;
  request.phrases = [{ ...request.phrases[0], end: null }];
  function render(performance, expected) {
    const raw = new TextEncoder().encode(
      JSON.stringify({ ...request, performance }),
    );
    const ptr = engine.reserve(raw.length);
    new Uint8Array(engine.memory.buffer, ptr, raw.length).set(raw);
    const frames = engine.render_mix();
    const events = Buffer.from(
      engine.memory.buffer,
      engine.phrase_ptr(),
      engine.phrase_len(),
    );
    assert.equal(frames, expected, frames ? undefined : events.toString());
    assert.equal(JSON.parse(events.toString()).length, count);
    const channels = [engine.audio_ptr(), engine.right_ptr()].map((address) =>
      Float32Array.from(
        new Float64Array(engine.memory.buffer, address, frames),
      ),
    );
    const digest = createHash("sha256").update(events);
    for (const channel of channels) digest.update(Buffer.from(channel.buffer));
    return { raw, channels, hash: digest.digest("hex") };
  }
  // Row Home has one quarter-note ending per phrase at 90 bpm.
  const defaults = {
    format_version: 1,
    rules: {
      weights: {
        final_ritard: 0.055,
        phrase_arch: 1,
        punctuation: 0.012,
        duration_contrast: 0.008,
        high_loud: 0.18,
        melodic_charge: 0.12,
      },
    },
  };
  const expressiveFrames =
    writtenFrames + Math.round((count * 0.055 * 44100 * 60) / 90);
  const automatic = render(undefined, expressiveFrames);
  assert.equal(render(defaults, expressiveFrames).hash, automatic.hash);
  const versionOnly = render({ format_version: 1 }, expressiveFrames);
  assert.equal(versionOnly.hash, automatic.hash);
  await compare("mix", versionOnly.raw, versionOnly.channels, engine);
  // Exercise the other plucked body in the existing straight-tempo render.
  request.instrument = JSON.parse(
    files["instruments/acoustic-guitar/model.json"],
  );
  const guitar = render(
    { format_version: 1, rules: { weights: { final_ritard: 0 } } },
    writtenFrames,
  );
  await compare("mix", guitar.raw, guitar.channels, engine);
}

// Compress the score reader’s existing duet for both offline hosts.
if (native) {
  const mxl = execFileSync("uv", [
    "run",
    "--locked",
    "python",
    "-c",
    `import io, sys, zipfile
data = io.BytesIO()
with zipfile.ZipFile(data, "w", zipfile.ZIP_DEFLATED) as archive:
    archive.writestr("META-INF/container.xml", "<container><rootfiles><rootfile full-path='duet.xml'/></rootfiles></container>")
    archive.write("benchmarks/score-readers/cases/duet.musicxml", "duet.xml")
sys.stdout.buffer.write(data.getvalue())`,
  ]);
  const module = new WebAssembly.Module(gunzipSync(code));
  assert.deepEqual(WebAssembly.Module.imports(module), []);
  const engine = new WebAssembly.Instance(module).exports;
  const ptr = engine.reserve(mxl.length);
  new Uint8Array(engine.memory.buffer, ptr, mxl.length).set(mxl);
  assert.ok(engine.score_catalogue());
  const catalogue = Buffer.from(
    engine.memory.buffer,
    engine.phrase_ptr(),
    engine.phrase_len(),
  );
  assert.deepEqual(
    catalogue,
    execFileSync(native, ["catalogue", "-"], { input: mxl, env: {} }),
  );
  const { parts } = JSON.parse(catalogue.toString());
  assert.deepEqual(
    parts.map((part) => part.notes),
    [5, 2],
  );
}

const results = {};
const automatic = options.includes("--automatic");
for (const { production: entry, lines } of data("catalogues")) {
  const self = {};
  let input;
  // Observe the actual worker boundary without duplicating request assembly.
  const context = {
    self,
    TextEncoder: class extends TextEncoder {
      encode(text) {
        input = super.encode(text);
        return input;
      }
    },
    TextDecoder,
    performance,
    WebAssembly,
    Blob,
    Response,
    DecompressionStream,
  };
  runInNewContext(worker, context);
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
  // Preserve the catalogue's phrase boundaries and section selectors.
  const sources = { ...files };
  if (automatic) {
    const { phrases, instrumental_sections } = JSON.parse(
      files[voice.performance],
    );
    sources[voice.performance] = JSON.stringify({
      format_version: 1,
      // Cues still refer to written instrumental spans without tempo overrides.
      instrumental_sections: instrumental_sections?.map(
        ({ name, before, duration_quarters }) => ({
          name,
          before,
          duration_quarters,
        }),
      ),
      phrases: phrases.map(({ start, verse, mood }) => ({
        start,
        verse,
        mood,
      })),
    });
  }
  const { score } = await request({
    code,
    open: {
      entry,
      voice,
      files: sources,
      compiled: Array.from(Buffer.from(compiled[voice.voice], "base64")),
    },
  });
  async function render(label, edits) {
    const start = performance.now();
    const { channels, rate } = await request({ edits });
    if (native && automatic) {
      await compare("preview", input, [channels[0]]);
    } else if (native && label.startsWith("line ")) {
      const role = member ?? plan.lead;
      const phrases = plan.structure.voices[role].phrases;
      const index = phrases.findIndex((p) => p.start === edits.line.anchor);
      assert.ok(index >= 0);
      await compare(["audition", file, role, String(index)], undefined, [
        channels[0],
      ]);
    }
    if (!automatic && score.mix && native && !label.startsWith("changed")) {
      console.error(label, (performance.now() - start).toFixed(1), "ms");
      if (label !== "replay" && label !== "reset") {
        await compare(
          edits.line ? "preview" : "mix",
          input,
          edits.line ? [channels[0]] : channels,
          runInNewContext("engine", context),
        );
      }
    }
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
  const [file, member] = entry.split("#");
  const plan =
    !automatic &&
    native &&
    JSON.parse(
      execFileSync(native, ["plan", "--production", file], {
        maxBuffer: 10_000_000,
      }),
    );
  for (const [i, line] of lines.entries()) {
    if (
      i &&
      !options.includes("--all-lines") &&
      !(entry.includes("leaving-of-liverpool") && [2, 8].includes(i))
    )
      continue;
    const label = "line " + line.anchor + " " + i;
    await render(label, { line });
  }
  if (automatic) continue;
  if (native && entry.includes("leaving-of-liverpool")) {
    const line = lines.find((l) => l.anchor === "7:0");
    const syllables = line.syllables.map(() => ({}));
    const { syllables: base } = await request({
      inspect: true,
      edits: { line },
    });
    const positions = base[0].positions;
    const mappings = [
      { source: positions.slice(1, 3), reading: "i'm" },
      {
        source: positions.slice(-1),
        reading: "ni-a",
        division: [2, 5],
        targets: ["FLEECE", "PALM"],
      },
    ];
    const edits = { line, edit: { articulation: { syllables, mappings } } };
    const { syllables: updated } = await request({ inspect: true, edits });
    assert.equal(updated[1].notes, 2);
    assert.equal(updated[1].joined, positions[2]);
    assert.equal(updated.at(-1).units.length, 2);
    const { channels } = await request({ edits });
    await compare("preview", input, [channels[0]]);
    if (options.includes("--all-lines")) {
      for (const anchor of ["7:0", "19:0"]) {
        const phrase = lines.find((item) => item.anchor === anchor);
        const bound = phrase.syllables.indexOf("bound");
        assert.ok(bound > 0);
        const inspect = async (edit) =>
          (await request({ inspect: true, edits: { line: phrase, edit } }))
            .syllables;
        const original = await inspect();
        assert.equal(original.at(-2).articulation.stress, "primary");
        assert.equal(original.at(-5).articulation.stress, "unstressed");
        const variants = new Set();
        for (const delivery of [
          { release_seconds: -0.16 },
          { movement: [0.15, 0.4] },
          { movement: [0.6, 0.85] },
          null,
        ]) {
          const articulation = { syllables: phrase.syllables.map(() => ({})) };
          if (delivery) articulation.syllables[bound] = { delivery };
          else
            articulation.mappings = [
              { ...mappings[1], source: original[0].positions.slice(-1) },
            ];
          const edit = { articulation };
          const proposed = await inspect(edit);
          assert.equal(proposed[bound + 1].begin, original[bound + 1].begin);
          if (delivery?.release_seconds)
            assert.ok(proposed[bound].finish < original[bound].finish);
          if (!delivery) {
            assert.equal(proposed.at(-1).units.length, 2);
            assert.equal(proposed.at(-1).finish, original.at(-1).finish);
          }
          const { channels } = await request({ edits: { line: phrase, edit } });
          await compare("preview", input, [channels[0]]);
          variants.add(createHash("sha256").update(channels[0]).digest("hex"));
        }
        assert.equal(variants.size, 4);
      }
    }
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
    if (native) {
      assert.equal(await render("replay", {}), normal);
      delete results[entry + " replay"];
    }
    const line = lines[0];
    const syllables = line.notation.starts.map((beat, i) => ({
      beat: i === 1 ? beat + 0.125 : beat,
      level: i === 1 ? "f" : "mp",
    }));
    assert.notEqual(
      await render("edited mix", { [line.anchor]: { syllables } }),
      normal,
    );
    if (native) {
      assert.equal(await render("reset", {}), normal);
      delete results[entry + " reset"];
      await compareInferredMix(
        input,
        runInNewContext("engine", context),
        results[entry + " mix"].frames,
      );
    }
  }
}
console.log(JSON.stringify(results, null, 2));
