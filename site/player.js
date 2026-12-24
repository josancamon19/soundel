// The only audio sources are the existing Soundel recordings hosted here.
const byId = id => document.getElementById(id);
const buttons = Array.from(document.querySelectorAll('[data-mode]'));
const colors = ['Deep', 'Brown', 'Pink', 'Grey', 'White', 'Blue'];
const listen = byId('listen');
const timer = byId('timer');
const status = byId('status');
const clock = byId('clock');
const intensity = byId('intensity');
const structure = byId('structure');
const volume = byId('volume');
const cache = new Map();
let mode = 'focus';
let definition = 50;
let color = 1;
let context, tilt, detail, master, envelope, active;
let startedAt = 0;
let held = 0;
let deadline = 0;
let request = 0;
let state = 'ready';

export function playback() {
  const time = state === 'playing' ? Math.max(0, context.currentTime - startedAt) : held;
  return { state, time, mode, intensity: intensity.valueAsNumber / 100,
    structure: mode === 'noise' ? color / (colors.length - 1) : definition / 100 };
}

function setState(value, message = '') {
  state = value;
  const playing = state === 'playing';
  const loading = state === 'loading';
  const label = loading ? 'Cancel loading' : playing ? 'Pause' : state === 'paused' ? 'Resume' : 'Play';
  listen.classList.toggle('active', playing || loading);
  listen.setAttribute('aria-busy', String(loading));
  listen.title = label + ' (Space)';
  listen.setAttribute('aria-label', label);
  status.textContent = message;
  if ('mediaSession' in navigator) navigator.mediaSession.playbackState = playing ? 'playing' : 'paused';
  document.dispatchEvent(new Event('soundel-state'));
}

function updateMix() {
  const { intensity: y, structure: x } = playback();
  for (const input of [intensity, structure, volume]) {
    const value = input === structure && mode === 'noise' ? colors[color] : input.value + '%';
    byId(input.id + 'Value').textContent = value;
    input.setAttribute('aria-valuetext', value);
    input.style.setProperty('--fill', (100 * input.valueAsNumber / (input.max || 100)) + '%');
  }
  if (context) {
    const now = context.currentTime;
    // Gradual EQ changes keep the sliders quiet while dragging.
    tilt.gain.setTargetAtTime((y - 0.5) * 20, now, 0.035);
    detail.gain.setTargetAtTime(mode === 'noise' ? 0 : (x - 0.5) * 14, now, 0.05);
    master.gain.setTargetAtTime(volume.valueAsNumber / 100, now, 0.025);
  }
  document.dispatchEvent(new Event('soundel-mix'));
}

function setupAudio() {
  context = new AudioContext();
  detail = context.createBiquadFilter();
  detail.type = 'peaking';
  detail.frequency.value = 750;
  detail.Q.value = 0.68;
  tilt = context.createBiquadFilter();
  tilt.type = 'highshelf';
  tilt.frequency.value = 1650;
  const guard = context.createDynamicsCompressor();
  guard.threshold.value = -5;
  guard.knee.value = 6;
  guard.ratio.value = 10;
  guard.attack.value = 0.003;
  guard.release.value = 0.15;
  envelope = context.createGain();
  master = context.createGain();
  detail.connect(tilt).connect(guard).connect(envelope).connect(master).connect(context.destination);
  updateMix();
}

function recording(key) {
  if (!cache.has(key)) {
    const loading = fetch('/audio/' + key + '.wav').then(async response => {
      if (!response.ok) throw new Error('Recording unavailable');
      return context.decodeAudioData(await response.arrayBuffer());
    }).catch(error => {
      cache.delete(key);
      throw error;
    });
    cache.set(key, loading);
  }
  return cache.get(key);
}

function retire(at, fade) {
  if (!active) return;
  const { source, gain } = active;
  gain.gain.cancelScheduledValues(at);
  gain.gain.setTargetAtTime(0, at, fade / 5);
  source.stop(at + fade);
  active = null;
}

function scheduleEnd() {
  if (!context) return;
  const now = context.currentTime;
  envelope.gain.cancelScheduledValues(now);
  envelope.gain.setValueAtTime(1, now);
  if (state === 'playing' && deadline) {
    const end = startedAt + deadline;
    envelope.gain.setValueAtTime(1, Math.max(now, end - 3));
    envelope.gain.linearRampToValueAtTime(0, Math.max(now, end));
  }
}

async function start() {
  const id = ++request;
  const switching = state === 'playing';
  try {
    if (!context) setupAudio();
    // Autoplay can stay suspended until a gesture. Leave Play usable and
    // the grid moving while we wait, and let a later Play or Stop win.
    if (context.state !== 'running') await context.resume();
    if (id !== request) return;
    if (switching) status.textContent = '';
    else setState('loading');
    const key = mode === 'noise' ? colors[color].toLowerCase() : mode;
    const buffer = await recording(key);
    if (id !== request) return;
    const at = context.currentTime + 0.025;
    if (!switching) startedAt = at - held;
    const source = context.createBufferSource();
    source.buffer = buffer;
    source.loop = true;
    const gain = context.createGain();
    gain.gain.value = 0;
    source.connect(gain).connect(detail);
    source.onended = () => { source.disconnect(); gain.disconnect(); };
    // Both 16-second takes stay phase-aligned through a Focus / Reading switch.
    const fade = switching ? 0.34 : 0.065;
    retire(at, fade);
    gain.gain.setTargetAtTime(1, at, fade / 5);
    source.start(at, Math.max(0, at - startedAt) % buffer.duration);
    active = { source, gain };
    setState('playing');
    scheduleEnd();
    if ('mediaSession' in navigator && window.MediaMetadata) {
      navigator.mediaSession.metadata = new MediaMetadata({
        title: mode === 'noise' ? colors[color] + ' noise' : mode[0].toUpperCase() + mode.slice(1),
        artist: 'Soundel'
      });
    }
  } catch (error) {
    if (id !== request || error.name === 'NotAllowedError') return;
    pause(!switching && !held, 'Couldn’t load this sound. Press Play to retry.');
  }
}

function pause(reset = false, message = '') {
  ++request;
  held = reset ? 0 : playback().time;
  if (context) retire(context.currentTime, 0.065);
  if (reset) deadline = Number(timer.value) * 60;
  setState(reset ? 'ready' : 'paused', message);
  renderClock();
}

function toggle() {
  if (state === 'playing' || state === 'loading') pause();
  else start();
}

function choose(next) {
  if (next === mode) return;
  mode = next;
  for (const button of buttons) button.setAttribute('aria-pressed', String(button.dataset.mode === mode));
  const noise = mode === 'noise';
  structure.labels[0].textContent = noise ? 'Color' : 'Structure';
  structure.max = noise ? colors.length - 1 : 100;
  structure.value = noise ? color : definition;
  updateMix();
  if (state === 'playing' || state === 'loading') start();
  else status.textContent = '';
}
function step(direction) {
  const index = buttons.findIndex(b => b.dataset.mode === mode);
  choose(buttons[(index + direction + buttons.length) % buttons.length].dataset.mode);
}

function renderClock() {
  const elapsed = playback().time;
  if (state === 'playing' && deadline && elapsed >= deadline) {
    pause(true, 'Timer finished');
    return;
  }
  const seconds = deadline ? Math.max(0, Math.ceil(deadline - elapsed)) : Math.floor(elapsed);
  const text = [Math.floor(seconds / 60), seconds % 60].map(n => String(n).padStart(2, '0')).join(':');
  if (text !== clock.textContent) clock.textContent = text;
}

timer.addEventListener('change', () => {
  const duration = Number(timer.value) * 60;
  deadline = duration ? playback().time + duration : 0;
  clock.setAttribute('aria-label', deadline ? 'Time left' : 'Elapsed time');
  timer.parentElement.classList.toggle('counting', Boolean(deadline));
  byId('timerLabel').textContent = deadline ? timer.value + 'm' : 'Timer';
  scheduleEnd();
  renderClock();
});
listen.addEventListener('click', toggle);
byId('previous').addEventListener('click', () => step(-1));
byId('next').addEventListener('click', () => step(1));
buttons.forEach(button => button.addEventListener('click', () => choose(button.dataset.mode)));
for (const control of [intensity, structure, volume]) {
  control.addEventListener('input', () => {
    if (control === structure && mode === 'noise') {
      color = structure.valueAsNumber;
      if (state === 'playing' || state === 'loading') start();
    } else if (control === structure) definition = structure.valueAsNumber;
    updateMix();
  });
}

function adjust(input, delta) {
  input.valueAsNumber += delta;
  input.dispatchEvent(new Event('input'));
}
document.addEventListener('keydown', event => {
  if (event.ctrlKey || event.altKey || event.metaKey || document.querySelector('dialog[open]')) return;
  const key = event.key.toLowerCase();
  if (event.target.matches('select,input') && key.startsWith('arrow')) return;
  if (key === ' ' && event.target.closest('button,a,select')) return;
  const actions = {
    ' ': toggle, p: toggle, q: () => pause(true),
    n: () => step(1), b: () => step(-1),
    r: () => choose(mode === 'reading' ? 'focus' : 'reading'),
    arrowdown: () => adjust(intensity, -10), arrowup: () => adjust(intensity, 10),
    arrowleft: () => adjust(structure, mode === 'noise' ? -1 : -10),
    arrowright: () => adjust(structure, mode === 'noise' ? 1 : 10),
    '-': () => adjust(volume, -5), '+': () => adjust(volume, 5), '=': () => adjust(volume, 5)
  };
  if (!Object.hasOwn(actions, key)) return;
  event.preventDefault();
  if (!event.repeat || key.startsWith('arrow') || '+-='.includes(key)) actions[key]();
});
if ('mediaSession' in navigator) {
  const actions = { play: start, pause: () => pause(), stop: () => pause(true),
    previoustrack: () => step(-1), nexttrack: () => step(1) };
  for (const [action, handler] of Object.entries(actions)) {
    try { navigator.mediaSession.setActionHandler(action, handler); } catch { /* Optional platform action. */ }
  }
}
// Browsers can restore form values independently of the audio session.
timer.value = '0';
structure.value = definition;
updateMix();
setInterval(renderClock, 250);
if (window.AudioContext && !['#install', '#source'].includes(location.hash) &&
    navigator.getAutoplayPolicy?.('audiocontext') !== 'disallowed') {
  start();
}
