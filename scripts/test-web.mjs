// Tests the browser module (web/chimedrop.js + web/chimedrop.wasm) in Node: FFI round trip,
// limits, failure shape, Wi-Fi string escaping. Run: node scripts/test-web.mjs
import fs from 'node:fs';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';

const web = fileURLToPath(new URL('../web/', import.meta.url));
globalThis.fetch = async () =>
  new Response(fs.readFileSync(web + 'chimedrop.wasm'), { headers: { 'content-type': 'application/wasm' } });
const { load, wavBytes, wifiString, parseWifi } = await import(web + 'chimedrop.js');

const cd = await load();
const enc = new TextEncoder();

// Round trip at the two common browser rates, including Unicode and the empty message.
for (const rate of [44100, 48000]) {
  for (const msg of ['WIFI:S:Cafe;P:hunter2;;', 'ਸਤ ਸ੍ਰੀ ਅਕਾਲ 🎐', '']) {
    const res = cd.decode(cd.encode(enc.encode(msg), rate), rate);
    assert.equal(res.ok, true, `${rate} ${msg}`);
    assert.equal(res.text, msg);
    assert.equal(res.report.outcome, 'ok');
  }
}

// Limits and clean failures.
assert.throws(() => cd.encode(new Uint8Array(201), 48000), /too long/);
const silent = cd.decode(new Float32Array(48000), 48000);
assert.deepEqual([silent.ok, silent.error], [false, 'no_signal']);
assert.ok(silent.hint.length > 10);
assert.equal(cd.decode(new Float32Array(0), 48000).ok, false);
const noisy = Float32Array.from({ length: 96000 }, () => Math.random() * 2 - 1);
assert.equal(cd.decode(noisy, 48000).ok, false);

// Tones: preamble 16..19 then data 0..15.
const tones = cd.tones(enc.encode('hi'));
assert.deepEqual([...tones.slice(0, 4)], [16, 17, 18, 19]);
assert.ok([...tones.slice(4)].every((t) => t < 16));

// Wi-Fi strings: reserved characters are escaped and parse back exactly.
const fields = { ssid: 'Café;Guest', password: 'p\\a:ss"1,', security: 'WPA', hidden: true };
assert.deepEqual(parseWifi(wifiString(fields)), fields);
assert.equal(parseWifi('hello'), null);
assert.equal(wifiString({ ssid: 'Open', password: 'x', security: 'nopass', hidden: false }), 'WIFI:T:nopass;S:Open;;');

// WAV header.
const w = wavBytes(new Float32Array([0, 0.5, -0.5]), 44100);
assert.equal(new TextDecoder().decode(w.slice(0, 4)), 'RIFF');
assert.equal(w.length, 44 + 6);

console.log('web module: all checks passed');
