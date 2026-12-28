// Own one offline engine and the authored inputs for the selected vocal part.
let engine;
let selection;
let production;
let context;
function relative(file, path) {
  const parts = file.split("/").slice(0, -1);
  for (const part of path.split("/")) {
    if (part === "..") parts.pop();
    else if (part !== ".") parts.push(part);
  }
  return parts.join("/");
}

function backing(open) {
  const { files, entry } = open;
  if (!files[entry] || open.voice.seconds > 16) return;
  const manifest = JSON.parse(files[entry]);
  const instruments = Object.entries(manifest.cast).filter(
    ([, role]) => role.instrument,
  );
  if (instruments.length !== 1) return;
  const [part, role] = instruments[0];
  const model = JSON.parse(
    files["instruments/" + role.instrument + "/model.json"],
  );
  if (!["harp", "guitar"].includes(model.family)) return;
  const song = "songs/" + manifest.song + "/song.json";
  const arrangementPath = relative(
    song,
    "arrangements/" + manifest.arrangement + ".json",
  );
  const arrangement = JSON.parse(files[arrangementPath]);
  return {
    instrument_part: arrangement.cast[part].part,
    variation: role.variation ?? arrangement.cast[part].variation,
    instrument: model,
    arrangement: files[relative(arrangementPath, arrangement.score)],
    performance: JSON.parse(
      files[relative(song, JSON.parse(files[song]).performance)],
    ),
  };
}
const encoder = new TextEncoder();
const decoder = new TextDecoder();

function coordinate(anchor) {
  const [bar, offset] = anchor.split(":");
  const [whole, divisor = 1] = offset.split("/").map(Number);
  return [Number(bar), whole / divisor];
}

function performanceEdit(edit) {
  return {
    edit: edit?.syllables ? { syllables: edit.syllables } : undefined,
    articulation: edit?.articulation,
  };
}

self.onmessage = async ({ data }) => {
  try {
    if (data.open) {
      let code = data.code;
      if (
        new Uint8Array(code.buffer ?? code, code.byteOffset ?? 0, 1)[0] === 31
      ) {
        const stream = new Blob([code])
          .stream()
          .pipeThrough(new DecompressionStream("gzip"));
        code = await new Response(stream).arrayBuffer();
      }
      engine = (await WebAssembly.instantiate(code)).instance.exports;
      const { voice, files, compiled } = data.open;
      selection = {
        guide: voice.guide,
        variation: voice.variation,
        abc: files[voice.score],
        voice: voice.part,
        lexicon: files[voice.lexicon],
        accent: JSON.parse(files[voice.accent]),
        profile: JSON.parse(files["singers/" + voice.voice + "/profile.json"]),
        compiled,
        transpose: voice.transpose,
      };
      context = {
        lead: voice.lead,
        cues: voice.cues,
        performance: JSON.parse(files[voice.performance]),
        sections: voice.sections,
        selectors: voice.selectors,
        offset_ms: voice.offset_ms,
      };
      production = backing(data.open);
      self.postMessage({ score: { mix: !!production } });
      return;
    }
    const { line, edit } = data.edits;
    const request = line
      ? {
          ...selection,
          production: { ...context, anchor: line.anchor },
          compiled: data.inspect ? [] : selection.compiled,
          ...performanceEdit(edit),
          start: coordinate(line.anchor),
          arc: line.arc,
          syllable_count: line.syllables.length,
        }
      : {
          ...production,
          phrases: production.performance.phrases.map((phrase, i, phrases) => ({
            ...selection,
            ...performanceEdit(data.edits[phrase.start]),
            start: coordinate(phrase.start),
            end: phrases[i + 1] ? coordinate(phrases[i + 1].start) : null,
            arc: [0, 0, 0, 0],
            syllable_count: 0,
          })),
        };
    const input = encoder.encode(JSON.stringify(request));
    const pointer = engine.reserve(input.length);
    new Uint8Array(engine.memory.buffer, pointer, input.length).set(input);
    if (data.inspect) {
      const ok = engine.inspect_preview();
      const text = decoder.decode(
        new Uint8Array(
          engine.memory.buffer,
          engine.phrase_ptr(),
          engine.phrase_len(),
        ),
      );
      if (!ok) throw Error(text);
      self.postMessage({ syllables: JSON.parse(text) });
      return;
    }
    const start = performance.now();
    const frames = line ? engine.render_preview() : engine.render_mix();
    if (!frames)
      throw Error(
        decoder.decode(
          new Uint8Array(
            engine.memory.buffer,
            engine.phrase_ptr(),
            engine.phrase_len(),
          ),
        ),
      );
    const mono = Float32Array.from(
      new Float64Array(engine.memory.buffer, engine.audio_ptr(), frames),
    );
    const channels = [
      mono,
      line
        ? mono.slice()
        : Float32Array.from(
            new Float64Array(engine.memory.buffer, engine.right_ptr(), frames),
          ),
    ];
    self.postMessage(
      { channels, rate: 44100, seconds: (performance.now() - start) / 1000 },
      channels.map((c) => c.buffer),
    );
  } catch (error) {
    self.postMessage({ error: error.message });
  }
};
