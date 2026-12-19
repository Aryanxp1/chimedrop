// Thin wrapper over the raw wasm exports. All encoding and decoding runs on this device.

let api = null;

export async function load(url = './chimedrop.wasm') {
  if (api) return api;
  const res = await fetch(url);
  const { instance } = WebAssembly.instantiateStreaming
    ? await WebAssembly.instantiateStreaming(res, {}).catch(async () =>
        WebAssembly.instantiate(await (await fetch(url)).arrayBuffer(), {}))
    : await WebAssembly.instantiate(await res.arrayBuffer(), {});
  const e = instance.exports;

  const put = (bytes) => {
    if (bytes.length === 0) return 0;
    const p = e.cd_alloc(bytes.length);
    if (!p) throw new Error('input too large');
    new Uint8Array(e.memory.buffer, p, bytes.length).set(bytes);
    return p;
  };
  const out = () => new Uint8Array(e.memory.buffer, e.cd_out_ptr(), e.cd_out_len()).slice();

  api = {
    MAX_BYTES: 200,

    /** Message bytes -> Float32Array PCM at `rate`. Throws a friendly Error on failure. */
    encode(bytes, rate) {
      const n = bytes.length === 0 ? e.cd_encode_empty(rate) : e.cd_encode(put(bytes), bytes.length, rate);
      if (n === -1) throw new Error('That message is too long. The limit is 200 bytes.');
      if (n < 0) throw new Error('This device uses an unsupported audio sample rate.');
      return new Float32Array(out().buffer);
    },

    /** Tone sequence for the chime animation (16..19 = preamble). */
    tones(bytes) {
      const n = e.cd_tones(put(bytes), bytes.length);
      return n < 0 ? new Uint8Array(0) : out();
    },

    /** Float32Array PCM -> { ok, bytes?, text?, error?, hint?, report }. */
    decode(samples, rate) {
      if (samples.length === 0) return { ok: false, error: 'no_signal', hint: 'Nothing was recorded.', report: {} };
      const p = e.cd_alloc(samples.length * 4);
      if (!p) return { ok: false, error: 'audio_too_long', hint: 'The recording is too long.', report: {} };
      new Float32Array(e.memory.buffer, p, samples.length).set(samples);
      const len = e.cd_decode(p, samples.length, rate);
      if (len < 0) return { ok: false, error: 'internal', hint: 'Something went wrong. Try again.', report: {} };
      const result = JSON.parse(new TextDecoder().decode(out()));
      if (result.ok) {
        result.bytes = new Uint8Array(result.hex.match(/../g)?.map((h) => parseInt(h, 16)) ?? []);
        try {
          result.text = new TextDecoder('utf-8', { fatal: true }).decode(result.bytes);
        } catch {
          result.text = null;
        }
      }
      return result;
    },
  };
  return api;
}

/** Mono 16-bit PCM WAV bytes for download. */
export function wavBytes(samples, rate) {
  const buf = new ArrayBuffer(44 + samples.length * 2);
  const v = new DataView(buf);
  const str = (o, s) => [...s].forEach((c, i) => v.setUint8(o + i, c.charCodeAt(0)));
  str(0, 'RIFF'); v.setUint32(4, 36 + samples.length * 2, true); str(8, 'WAVEfmt ');
  v.setUint32(16, 16, true); v.setUint16(20, 1, true); v.setUint16(22, 1, true);
  v.setUint32(24, rate, true); v.setUint32(28, rate * 2, true); v.setUint16(32, 2, true);
  v.setUint16(34, 16, true); str(36, 'data'); v.setUint32(40, samples.length * 2, true);
  samples.forEach((s, i) => v.setInt16(44 + i * 2, Math.round(Math.max(-1, Math.min(1, s)) * 32767), true));
  return new Uint8Array(buf);
}

/** Build a Wi-Fi QR-style string, escaping the characters the format reserves. */
export function wifiString({ ssid, password, security, hidden }) {
  const esc = (s) => s.replace(/([\\;,:"])/g, '\\$1');
  let s = `WIFI:T:${security};S:${esc(ssid)};`;
  if (security !== 'nopass') s += `P:${esc(password)};`;
  if (hidden) s += 'H:true;';
  return s + ';';
}

/** Parse a WIFI: string back into fields, or null if it is not one. */
export function parseWifi(text) {
  if (!text || !text.startsWith('WIFI:')) return null;
  const fields = {};
  let key = '', val = '', inKey = true, esc = false;
  for (const c of text.slice(5)) {
    if (esc) { (inKey ? (key += c) : (val += c)); esc = false; continue; }
    if (c === '\\') { esc = true; continue; }
    if (inKey && c === ':') { inKey = false; continue; }
    if (!inKey && c === ';') { fields[key] = val; key = ''; val = ''; inKey = true; continue; }
    if (inKey && c === ';') continue;
    inKey ? (key += c) : (val += c);
  }
  if (!('S' in fields)) return null;
  return { ssid: fields.S, password: fields.P ?? '', security: fields.T ?? 'nopass', hidden: fields.H === 'true' };
}
