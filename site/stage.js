import { playback } from './player.js';

async function mount() {
  const stage = document.querySelector('.stage');
  const canvas = stage.querySelector('canvas');
  const dancer = document.querySelector('#dancer');
  const visuals = document.querySelector('.visuals');
  const scene = document.querySelector('#scene');
  const toggle = document.querySelector('#motion');
  const expand = document.querySelector('#expand');
  const mini = document.querySelector('#mini');
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)');
  const ctx = canvas.getContext('2d');
  if (!ctx || !window.WebAssembly) return;

  const response = await fetch('/stage.wasm');
  if (!response.ok) throw new Error('Could not load the terminal visuals.');
  const { instance } = await WebAssembly.instantiate(await response.arrayBuffer());
  const { memory, draw } = instance.exports;
  // Always open on Grid, even if the browser restored a previous selection.
  scene.selectedIndex = 0;
  let seconds = reduced.matches ? 2.15 : 0.16;
  let enabled = !reduced.matches;
  let running;
  let animation;
  let lastTime;
  let col, row;

  function paint(reset = false) {
    const { width, height } = canvas;
    const { state, mode, time, structure, intensity } = playback();
    const position = state === 'ready' || state === 'loading' ? seconds : time;
    const pulse = mode === 'focus' || mode === 'reading';
    const pointer = draw(width, height, col, row, Number(scene.value), seconds, position, pulse,
      structure, intensity, reset);
    if (!pointer) throw new Error('Unsupported stage size.');
    const pixels = new Uint8ClampedArray(memory.buffer, pointer, width * height * 4);
    ctx.putImageData(new ImageData(pixels, width, height), 0, 0);
  }

  function resize() {
    // Preserve square CLI pixels across the viewport, even in landscape.
    const field = stage.getBoundingClientRect();
    const box = dancer.getBoundingClientRect();
    const scale = Math.max(1, box.height / 26, field.width / 511, field.height / 256);
    canvas.width = Math.max(23, Math.round(field.width / scale) | 1);
    canvas.height = Math.max(26, Math.round(field.height / scale));
    col = Math.max(0, Math.round((box.left + box.width / 2 - field.left) / scale - 11.5));
    row = Math.max(0, Math.round((box.top + box.height / 2 - field.top) / scale - 13));
    paint();
  }

  function tick(time) {
    if (lastTime == null) lastTime = time;
    if (time - lastTime >= 1000 / 30 - 1) {
      seconds += Math.min(0.1, (time - lastTime) / 1000);
      lastTime = time;
      paint();
    }
    animation = requestAnimationFrame(tick);
  }

  function sync() {
    cancelAnimationFrame(animation);
    lastTime = undefined;
    if (running && !document.hidden) animation = requestAnimationFrame(tick);
    toggle.textContent = running ? 'Pause animation' : 'Resume animation';
    mini.textContent = ['playing', 'loading'].includes(playback().state) ? 'Pause sound' : 'Play sound';
  }

  function immersive(active) {
    document.body.classList.toggle('immersive', active);
    resize();
  }

  expand.addEventListener('click', async () => {
    document.querySelector('#help').close();
    immersive(true);
    try {
      if (document.fullscreenEnabled) await document.documentElement.requestFullscreen();
    } catch { /* The CSS view also works when native fullscreen is unavailable. */ }
  });
  function exitFullscreen() {
    immersive(false);
    if (document.fullscreenElement) document.exitFullscreen();
  }
  document.querySelector('#exit').addEventListener('click', exitFullscreen);
  document.addEventListener('fullscreenchange', () => immersive(!!document.fullscreenElement));
  document.addEventListener('keydown', event => {
    if (event.key === 'Escape' && document.body.classList.contains('immersive')) exitFullscreen();
  });
  mini.onclick = () => document.querySelector('#listen').click();
  scene.addEventListener('change', () => paint(!running));
  toggle.addEventListener('click', () => {
    enabled = running = !running;
    sync();
  });
  document.addEventListener('soundel-state', () => {
    running = enabled && playback().state !== 'paused';
    sync();
  });
  document.addEventListener('soundel-mix', () => { if (!running) paint(true); });
  reduced.addEventListener('change', () => {
    enabled = !reduced.matches;
    running = enabled && playback().state !== 'paused';
    sync();
  });
  document.addEventListener('visibilitychange', sync);
  running = enabled && playback().state !== 'paused';
  resize();
  document.querySelector('.fallback').remove();
  canvas.hidden = visuals.hidden = false;
  const observer = new ResizeObserver(resize);
  observer.observe(stage);
  observer.observe(dancer);
  document.fonts.ready.then(resize);
  sync();
}

mount().catch(() => {
  // The player and the bundled GIF remain available without WebAssembly.
});
