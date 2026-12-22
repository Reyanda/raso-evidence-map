import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const wasmBytes = fs.readFileSync(path.join(__dirname, 'raso_evidence_map_core.wasm'));
const { instance } = await WebAssembly.instantiate(wasmBytes);
const ex = instance.exports;

// Pane geometry exports
const overlap = ex.raso_overlap_ratio(0, 0, 100, 100, 50, 0, 100, 100);
assert.ok(Math.abs(overlap - 0.5) < 1e-12, `expected 0.5 overlap, got ${overlap}`);
assert.equal(ex.raso_clamp_pane_x(-20, 10, 400, 500, 1200, 800), 8);
assert.equal(ex.raso_clamp_pane_y(-20, 10, 400, 500, 1200, 800), 70);
assert.equal(ex.raso_snap_pane_x(23, 83, 300, 200, 1200, 800, 16), 16);
assert.equal(ex.raso_snap_pane_y(23, 83, 300, 200, 1200, 800, 16), 80);

// Navigation & projection exports
assert.equal(ex.raso_step_index(3, 0, -1), 2);
assert.equal(ex.raso_step_index(3, 2, 1), 0);
assert.equal(ex.raso_step_index(0, -1, 1), -1);
assert.ok(Math.abs(ex.raso_project_x(2, 85, 100) - 270) < 1e-12);
const fitScale = ex.raso_fit_scale(-1, 1, -1, 1, 0, 0, 800, 600);
assert.ok(fitScale >= 20 && fitScale <= 200, `unexpected fit scale ${fitScale}`);

// Nutrition RA label-audit exports
const saltA = ex.raso_sodium_mg_to_salt_g(360);
assert.ok(Math.abs(saltA - 0.9) < 1e-12);
assert.ok(Math.abs(ex.raso_salt_per_portion_g(saltA, 400) - 3.6) < 1e-12);
assert.equal(ex.raso_exceeds_threshold(saltA, 0.9), 0);
assert.equal(ex.raso_exceeds_threshold(ex.raso_sodium_mg_to_salt_g(400), 0.9), 1);
assert.ok(Math.abs(ex.raso_percent_change(8.0, 5.6) + 30.0) < 1e-9);

// String memory round-trip URL safety check
const encoder = new TextEncoder();
function checkUrl(str) {
  const bytes = encoder.encode(str);
  const ptr = ex.raso_alloc(bytes.length);
  new Uint8Array(ex.memory.buffer, ptr, bytes.length).set(bytes);
  const ok = ex.raso_is_safe_url(ptr, bytes.length);
  ex.raso_dealloc(ptr, bytes.length);
  return ok;
}
assert.equal(checkUrl('https://doi.org/10.1097/hjh.0000000000003959'), 1);
assert.equal(checkUrl('javascript:alert(1)'), 0);

console.log(`raso_evidence_map_core.wasm smoke test passed (${wasmBytes.length} bytes)`);
