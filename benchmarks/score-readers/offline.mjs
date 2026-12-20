// Run the same compressed score through the raw Wasm boundary used by Concert.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const [modulePath, archive, expected] = process.argv.slice(2);
const module = new WebAssembly.Module(readFileSync(modulePath));
const imports = WebAssembly.Module.imports(module);
console.log("Wasm imports", imports.length);
assert.deepEqual(imports, []);
const reader = new WebAssembly.Instance(module).exports;
const bytes = readFileSync(archive);
const offset = reader.reserve(bytes.length);
new Uint8Array(reader.memory.buffer, offset, bytes.length).set(bytes);
assert.equal(reader.notes(), Number(expected));
console.log("MXL note elements", expected);
