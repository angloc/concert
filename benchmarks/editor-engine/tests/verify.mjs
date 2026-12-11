import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const { instance } = await WebAssembly.instantiate(readFileSync(process.argv[2]));
const engine = instance.exports;
const cases = JSON.parse(readFileSync(0, "utf8"));
for (const { label, sources, expected } of cases) {
  const input = new TextEncoder().encode(JSON.stringify(sources));
  const ptr = engine.reserve(input.length);
  new Uint8Array(engine.memory.buffer, ptr, input.length).set(input);
  const ok = engine.resolve_phrase();
  const bytes = new Uint8Array(engine.memory.buffer, engine.phrase_ptr(), engine.phrase_len());
  const result = new TextDecoder().decode(bytes);
  assert.ok(ok, label + ": " + result);
  assert.deepEqual(JSON.parse(result).map(({ phones, notes }) => ({ phones, notes })), expected, label);
}
console.log("Matched Python for %d vocal phrases", cases.length);
