import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';

const source = readFileSync(new URL('../crates/intersect-text/tests/general_text.rs', import.meta.url), 'utf8');
const sharedTest = /^#\[cfg_attr\(not\(target_arch = "wasm32"\), test\)\]\s*pub fn (\w+)\(/gm;
const expected = new Set(Array.from(source.matchAll(sharedTest), ([, name]) => name));
assert.ok(expected.size > 0, 'No shared Model/Text tests were found');

const module = await WebAssembly.compile(readFileSync(process.argv[2]));
assert.deepEqual(WebAssembly.Module.imports(module), []);
const {exports: e} = await WebAssembly.instantiate(module, {});
const count = e.intersect_model_text_case_count();
const decoder = new TextDecoder('utf-8', {fatal: true});
const names = Array.from({length: count}, (_, i) => {
  const packed = e.intersect_model_text_case_name(i);
  const pointer = Number(packed & 0xffffffffn);
  const length = Number(packed >> 32n);
  return decoder.decode(new Uint8Array(e.memory.buffer, pointer, length));
});
const registered = new Set(names);
assert.equal(registered.size, count, 'Duplicate WASM test names');
assert.deepEqual(registered, expected, 'WASM must register every shared Model/Text test');
for (const [i, name] of names.entries()) {
  assert.equal(e.intersect_model_text_run_case(i), 0, name);
  console.log(`${i + 1}/${count}: ${name} passed`);
}
assert.equal(e.intersect_model_text_run_case(count), 1);
console.log(`All ${count} shared Model/Text tests passed in zero-import WASM.`);
