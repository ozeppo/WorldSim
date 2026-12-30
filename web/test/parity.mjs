// The WebAssembly build must replay exactly the same history as the native one.
import { readFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
const root = new URL('../../', import.meta.url).pathname;
const { instance } = await WebAssembly.instantiate(readFileSync(root + 'target/wasm32-unknown-unknown/release/worldsim_wasm.wasm'));
const x = instance.exports;
const years = 50;
for (const seed of [1, 2, 9]) {
  const cfg = new TextEncoder().encode(JSON.stringify({ seed }));
  const at = x.input(cfg.length);
  new Uint8Array(x.memory.buffer, at, cfg.length).set(cfg);
  if (!x.create()) throw new Error('create failed');
  const t = performance.now();
  x.step(years * 360);
  const speed = Math.round(years * 360 / (performance.now() - t) * 1000);
  const wasm = BigInt.asUintN(64, x.hash()).toString(16).padStart(16, '0');
  const native = execFileSync(root + 'target/release/worldsim', [`--seed=${seed}`, `--years=${years}`, '--events=none']).toString().match(/hash (\w+)/)[1];
  console.log(`seed ${seed}: wasm ${wasm} native ${native} (${speed} ticks/s in wasm)`);
  if (wasm !== native) process.exit(1);
}
