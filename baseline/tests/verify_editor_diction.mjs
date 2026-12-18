import { execFileSync } from "node:child_process";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const { instance } = await WebAssembly.instantiate(
  readFileSync(process.argv[2]),
);
const engine = instance.exports;
const cases = JSON.parse(readFileSync(0, "utf8"));

function run(operation, input, label) {
  const ptr = engine.reserve(input.length);
  new Uint8Array(engine.memory.buffer, ptr, input.length).set(input);
  const ok = operation();
  const bytes = new Uint8Array(
    engine.memory.buffer,
    engine.phrase_ptr(),
    engine.phrase_len(),
  );
  const result = new TextDecoder().decode(bytes);
  assert.ok(ok, label + ": " + result);
  const resolved = JSON.parse(result);
  if (process.env.CONCERT_NATIVE) {
    const command = operation === engine.resolve_phrase ? "resolve" : "plan";
    const native = execFileSync(process.env.CONCERT_NATIVE, [command, "-"], {
      input,
    });
    assert.deepEqual(JSON.parse(native), resolved, label);
  }
  return resolved;
}

let segments = 0;
for (const { label, sources, expected, timing } of cases) {
  const input = new TextEncoder().encode(JSON.stringify(sources));
  const phrase = run(engine.resolve_phrase, input, label);
  assert.deepEqual(
    phrase.map(({ phones, notes }) => ({ phones, notes })),
    expected,
    label,
  );
  assert.deepEqual(run(engine.plan_phrase, input, label), timing, label);
  segments += timing.length;
}
console.log(
  "Matched Python for %d vocal phrases and %d timed phones",
  cases.length,
  segments,
);
