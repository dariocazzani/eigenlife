// Does the engine grow the same soups in a browser as it does natively? Build the
// page with scripts/build-web.sh first.
import { readFileSync } from 'node:fs';
import init, { Universe, languages } from '../site/pkg/eigenlife_wasm.js';

const file = (path) => readFileSync(new URL(`../${path}`, import.meta.url));
await init({ module_or_path: file('site/pkg/eigenlife_wasm_bg.wasm') });

let hash = 0xcbf29ce484222325n;
for (const line of languages().split('\n')) {
  const universe = new Universe(line.split('\t')[0], 64, 32, 3, 0.001);
  for (let epoch = 0; epoch < 40; epoch++) {
    if (epoch === 5) universe.plant();
    universe.step();
  }
  for (const byte of [...universe.soup(), ...universe.families()]) {
    hash = BigInt.asUintN(64, (hash ^ BigInt(byte)) * 0x100000001b3n);
  }
}

const [, digits] = String(file('crates/eigenlife-wasm/src/lib.rs')).match(/GROWN: u64 = (0x[0-9a-f_]+)/);
const native = BigInt(digits.replaceAll('_', ''));
if (hash !== native) throw new Error(`0x${hash.toString(16)} here, 0x${native.toString(16)} natively`);
console.log('the browser grows the same soups as the native engine');
