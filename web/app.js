import { load, wavBytes, wifiString, parseWifi } from './chimedrop.js';

const $ = (id) => document.getElementById(id);
const enc = new TextEncoder();
const SYMBOL_S = 0.04;
const PAD_S = 0.15;
const reduceMotion = matchMedia('(prefers-reduced-motion: reduce)').matches;

let cd = null;
let audioCtx = null;
const ctx = () => (audioCtx ??= new AudioContext());

// ---------- tabs (WAI-ARIA tab pattern, arrow keys move between tabs) ----------
const tabs = [...document.querySelectorAll('[role="tab"]')];
function selectTab(tab) {
  for (const t of tabs) {
    const on = t === tab;
    t.setAttribute('aria-selected', String(on));
    t.tabIndex = on ? 0 : -1;
    $(t.getAttribute('aria-controls')).hidden = !on;
  }
  tab.focus();
}
tabs.forEach((t, i) => {
  t.addEventListener('click', () => selectTab(t));
  t.addEventListener('keydown', (e) => {
    const d = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (d) selectTab(tabs[(i + d + tabs.length) % tabs.length]);
  });
});

// ---------- chime tubes ----------
const canvas = $('chimes');
const glow = new Float32Array(20);
function css(name) {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}
function sizeCanvas() {
  const dpr = window.devicePixelRatio || 1;
  const w = canvas.clientWidth;
  canvas.width = Math.round(w * dpr);
  canvas.height = Math.round(w * 0.3 * dpr);
}
function drawChimes(time = 0) {
  const g = canvas.getContext('2d');
  const W = canvas.width, H = canvas.height;
  g.clearRect(0, 0, W, H);
  const brass = css('--brass'), line = css('--line'), soft = css('--brass-soft');
  const n = 16, gap = W / (n + 1), tube = Math.max(4, gap * 0.45);
  g.strokeStyle = line;
  g.lineWidth = Math.max(1, W / 400);
  g.beginPath(); g.moveTo(gap * 0.5, H * 0.08); g.lineTo(W - gap * 0.5, H * 0.08); g.stroke();
  const pre = Math.max(glow[16], glow[17], glow[18], glow[19]);
  for (let i = 0; i < n; i++) {
    const x = gap * (i + 1);
    const len = H * (0.82 - 0.5 * (i / (n - 1)));
    const swing = reduceMotion ? 0 : Math.sin(time * 3 + i) * glow[i] * tube * 0.3;
    const top = H * 0.08 + H * 0.06;
    g.strokeStyle = line;
    g.beginPath(); g.moveTo(x, H * 0.08); g.lineTo(x + swing * 0.3, top); g.stroke();
    const lit = Math.min(1, glow[i] + pre * 0.25);
    g.fillStyle = lit > 0.02 ? brass : soft;
    g.globalAlpha = 0.35 + 0.65 * lit;
    g.beginPath();
    g.roundRect(x - tube / 2 + swing, top, tube, len, tube / 2);
    g.fill();
    g.globalAlpha = 1;
  }
}
let animating = false;
function animate(tones, startAt) {
  if (animating) return;
  animating = true;
  const step = () => {
    const t = ctx().currentTime - startAt - PAD_S;
    const idx = Math.floor(t / SYMBOL_S);
    for (let i = 0; i < glow.length; i++) glow[i] *= 0.9;
    if (idx >= 0 && idx < tones.length) glow[tones[idx]] = 1;
    drawChimes(ctx().currentTime);
    if (t < tones.length * SYMBOL_S + 0.6) requestAnimationFrame(step);
    else { glow.fill(0); drawChimes(); animating = false; }
  };
  requestAnimationFrame(step);
}
new ResizeObserver(() => { sizeCanvas(); drawChimes(); }).observe(canvas);

// ---------- send ----------
const kind = () => document.querySelector('input[name="kind"]:checked').value;
function message() {
  if (kind() === 'text') return $('free').value;
  return wifiString({
    ssid: $('ssid').value, password: $('pass').value, security: $('sec').value, hidden: $('hidden').checked,
  });
}
function validate() {
  if (kind() === 'wifi') {
    if (!$('ssid').value.trim()) return 'Enter the network name.';
    if ($('sec').value !== 'nopass' && !$('pass').value) return 'Enter the password, or choose an open network.';
  } else if (!$('free').value) {
    return 'Type a message to send.';
  }
  if (enc.encode(message()).length > 200) return 'That is longer than 200 bytes. Shorten it to send it as a chime.';
  return null;
}
function updateMeter() {
  const n = enc.encode(message()).length;
  const bytes = $('bytes');
  bytes.textContent = `${n} / 200 bytes`;
  bytes.classList.toggle('over', n > 200);
  const symbols = 4 + 15 + 15 * Math.ceil((2 * (n + 4)) / 9);
  $('duration').textContent = `chime length ${(symbols * SYMBOL_S + 2 * PAD_S).toFixed(1)} s`;
}
function setStatus(el, text, tone = '') {
  el.textContent = text;
  el.className = `status ${tone}`;
}
document.querySelectorAll('input[name="kind"]').forEach((r) => r.addEventListener('change', () => {
  $('wifi-form').hidden = kind() !== 'wifi';
  $('text-form').hidden = kind() !== 'text';
  updateMeter();
}));
['ssid', 'pass', 'sec', 'hidden', 'free'].forEach((id) => $(id).addEventListener('input', updateMeter));
$('reveal').addEventListener('click', () => {
  const show = $('pass').type === 'password';
  $('pass').type = show ? 'text' : 'password';
  $('reveal').textContent = show ? 'Hide' : 'Show';
  $('reveal').setAttribute('aria-pressed', String(show));
});
for (const f of ['wifi-form', 'text-form']) $(f).addEventListener('submit', (e) => { e.preventDefault(); $('play').click(); });

let playing = null;
$('play').addEventListener('click', async () => {
  const problem = validate();
  if (problem) return setStatus($('send-status'), problem, 'bad');
  try {
    cd ??= await load();
    const bytes = enc.encode(message());
    const ac = ctx();
    await ac.resume();
    const pcm = cd.encode(bytes, ac.sampleRate);
    const buf = ac.createBuffer(1, pcm.length, ac.sampleRate);
    buf.copyToChannel(pcm, 0);
    playing?.stop();
    playing = ac.createBufferSource();
    playing.buffer = buf;
    playing.connect(ac.destination);
    const at = ac.currentTime + 0.05;
    playing.start(at);
    animate(cd.tones(bytes), at);
    $('play').disabled = true;
    playing.onended = () => { $('play').disabled = false; setStatus($('send-status'), 'Done. Play it again if the listener missed it.'); };
    setStatus($('send-status'), `Playing a ${(pcm.length / ac.sampleRate).toFixed(1)} s chime. Keep the listener close to the speaker.`);
  } catch (err) {
    $('play').disabled = false;
    setStatus($('send-status'), err.message, 'bad');
  }
});
$('download').addEventListener('click', async () => {
  const problem = validate();
  if (problem) return setStatus($('send-status'), problem, 'bad');
  try {
    cd ??= await load();
    const rate = 44100;
    const blob = new Blob([wavBytes(cd.encode(enc.encode(message()), rate), rate)], { type: 'audio/wav' });
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = 'chime.wav';
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 5000);
    setStatus($('send-status'), 'Saved chime.wav. Anyone with the file can open it in Receive.', 'ok');
  } catch (err) {
    setStatus($('send-status'), err.message, 'bad');
  }
});

// ---------- receive ----------
const RANK = ['no_signal', 'bad_header', 'header_unrecoverable', 'truncated', 'payload_unrecoverable', 'checksum_mismatch'];
const LABELS = {
  outcome: 'Outcome', sample_rate: 'Sample rate (Hz)', sync_offset_ms: 'Chime starts at (ms)', sync_score: 'Start-signal match',
  snr_db: 'Signal quality (dB)', symbols: 'Notes read', symbols_corrected: 'Notes repaired', erasures_used: 'Uncertain notes used',
  codewords: 'Blocks', codewords_failed: 'Blocks beyond repair', message_len: 'Message bytes',
};

function showReport(report) {
  const dl = $('report');
  dl.replaceChildren();
  for (const [k, label] of Object.entries(LABELS)) {
    if (!(k in report)) continue;
    const dt = document.createElement('dt');
    dt.textContent = label;
    const dd = document.createElement('dd');
    dd.textContent = String(report[k]);
    dl.append(dt, dd);
  }
  $('details').hidden = false;
}

let lastText = '';
let lastFull = '';
function showResult(res) {
  showReport(res.report);
  if (!res.ok) return;
  const text = res.text;
  lastText = text ?? res.hex;
  lastFull = lastText;
  const wifi = parseWifi(text);
  $('result').hidden = false;
  $('wifi-result').hidden = !wifi;
  $('text-result').hidden = !!wifi;
  $('copy-all').hidden = !wifi;
  if (wifi) {
    $('result-title').textContent = 'Wi-Fi details received';
    $('r-ssid').textContent = wifi.ssid;
    $('r-pass').textContent = wifi.password || '(open network, no password)';
    $('copy').textContent = 'Copy password';
    lastText = wifi.password || wifi.ssid;
  } else {
    $('result-title').textContent = text === null ? 'Received (binary, shown as hex)' : 'Message received';
    $('text-result').textContent = text ?? res.hex;
    $('copy').textContent = 'Copy';
  }
  const fixed = res.report.symbols_corrected;
  setStatus($('recv-status'), `Received exactly. Checksum verified${fixed ? `, ${fixed} damaged notes repaired` : ''}.`, 'ok');
  $('result').scrollIntoView({ block: 'nearest', behavior: reduceMotion ? 'auto' : 'smooth' });
}

async function copy(text, button) {
  try {
    await navigator.clipboard.writeText(text);
    const old = button.textContent;
    button.textContent = 'Copied';
    setTimeout(() => (button.textContent = old), 1500);
  } catch {
    setStatus($('recv-status'), 'Copy was blocked by the browser. Select the text and copy it by hand.', 'bad');
  }
}
$('copy').addEventListener('click', () => copy(lastText, $('copy')));
$('copy-all').addEventListener('click', () => copy(lastFull, $('copy-all')));

function resetResult() {
  $('result').hidden = true;
  $('details').hidden = true;
}

$('file').addEventListener('change', async (e) => {
  const f = e.target.files?.[0];
  e.target.value = '';
  if (!f) return;
  resetResult();
  if (f.size > 16 * 1024 * 1024) return setStatus($('recv-status'), 'That file is larger than 16 MB.', 'bad');
  try {
    cd ??= await load();
    setStatus($('recv-status'), `Decoding ${f.name}…`);
    const audio = await ctx().decodeAudioData(await f.arrayBuffer());
    const mono = new Float32Array(audio.length);
    for (let c = 0; c < audio.numberOfChannels; c++) {
      const ch = audio.getChannelData(c);
      for (let i = 0; i < ch.length; i++) mono[i] += ch[i] / audio.numberOfChannels;
    }
    const res = cd.decode(mono, audio.sampleRate);
    showResult(res);
    if (!res.ok) setStatus($('recv-status'), res.hint, 'bad');
  } catch {
    setStatus($('recv-status'), 'That file could not be read as audio.', 'bad');
  }
});

let mic = null;
async function stopListening(message, tone) {
  if (!mic) return;
  clearInterval(mic.timer);
  mic.stream.getTracks().forEach((t) => t.stop());
  mic.node.disconnect();
  mic = null;
  $('listen').textContent = 'Listen';
  $('level-bar').style.width = '0';
  if (message) setStatus($('recv-status'), message, tone);
}

$('listen').addEventListener('click', async () => {
  if (mic) return stopListening('Stopped listening.');
  resetResult();
  try {
    cd ??= await load();
    const ac = ctx();
    await ac.resume();
    const stream = await navigator.mediaDevices.getUserMedia({
      audio: { echoCancellation: false, noiseSuppression: false, autoGainControl: false },
    });
    await ac.audioWorklet.addModule('capture-worklet.js');
    const src = ac.createMediaStreamSource(stream);
    const node = new AudioWorkletNode(ac, 'chimedrop-capture');
    const sink = ac.createGain();
    sink.gain.value = 0;
    src.connect(node).connect(sink).connect(ac.destination);
    const maxSamples = Math.round(ac.sampleRate * 35);
    const chunks = [];
    let total = 0, heard = false, best = null;
    const started = Date.now();
    node.port.onmessage = ({ data }) => {
      chunks.push(data);
      total += data.length;
      while (total - chunks[0].length > maxSamples) total -= chunks.shift().length;
      let sum = 0;
      for (const v of data) sum += v * v;
      const rms = Math.sqrt(sum / data.length);
      if (rms > 0.01) heard = true;
      $('level-bar').style.width = `${Math.min(100, rms * 400)}%`;
    };
    mic = { stream, node, timer: 0 };
    $('listen').textContent = 'Stop';
    setStatus($('recv-status'), 'Listening… play the chime now.');
    mic.timer = setInterval(() => {
      if (!heard) {
        if (Date.now() - started > 15000) stopListening('No sound reached the microphone. Check the volume and try again.', 'bad');
        return;
      }
      const all = new Float32Array(total);
      let o = 0;
      for (const c of chunks) { all.set(c, o); o += c.length; }
      const res = cd.decode(all, ac.sampleRate);
      if (res.ok) {
        stopListening();
        showResult(res);
        return;
      }
      if (!best || RANK.indexOf(res.error) > RANK.indexOf(best.error)) best = res;
      if (Date.now() - started > 45000) {
        showReport(best.report);
        stopListening(best.hint, 'bad');
      } else if (best.error !== 'no_signal') {
        setStatus($('recv-status'), 'Hearing a chime… keep still until it finishes.');
      }
    }, 1500);
  } catch (err) {
    stopListening();
    const denied = err && (err.name === 'NotAllowedError' || err.name === 'SecurityError');
    setStatus($('recv-status'), denied
      ? 'Microphone access was blocked. Allow it in the browser, or open a recording instead.'
      : 'This browser cannot listen here. Open a recording instead.', 'bad');
  }
});

updateMeter();
