import { playback } from './player.js';

async function mount() {
  const stage = document.querySelector('.stage');
  const canvas = stage.querySelector('canvas');
  const dancer = document.querySelector('#dancer');
  const controls = document.querySelector('.controls');
  const toggle = document.querySelector('#motion');
  const expand = document.querySelector('#expand');
  const mini = document.querySelector('#mini');
  const scenes = [...document.querySelectorAll('.scenes button')];
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)');
  const ctx = canvas.getContext('2d');
  if (!ctx || !window.WebAssembly) return;

  const response = await fetch('/stage.wasm');
  if (!response.ok) throw new Error('Could not load the terminal visuals.');
  const { instance } = await WebAssembly.instantiate(await response.arrayBuffer());
  const { memory, draw } = instance.exports;
  let seconds = reduced.matches ? 2.15 : 0.16;
  let scene = 1;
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
    const pointer = draw(width, height, col, row, scene, seconds, position, pulse,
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
    const label = running ? 'Pause animation' : 'Resume animation';
    toggle.title = label;
    toggle.setAttribute('aria-label', label);
    toggle.classList.toggle('stopped', !running);
    mini.textContent = ['playing', 'loading'].includes(playback().state) ? 'Pause sound' : 'Play sound';
  }

  function immersive(active) {
    document.body.classList.toggle('immersive', active);
    expand.title = active ? 'Exit full screen' : 'Full screen';
    expand.setAttribute('aria-label', expand.title);
    resize();
  }

  expand.addEventListener('click', async () => {
    const enter = !document.body.classList.contains('immersive');
    immersive(enter);
    try {
      if (enter && document.fullscreenEnabled) await document.documentElement.requestFullscreen();
      if (!enter && document.fullscreenElement) await document.exitFullscreen();
    } catch { /* The CSS view also works when native fullscreen is unavailable. */ }
  });
  document.addEventListener('fullscreenchange', () => immersive(!!document.fullscreenElement));
  document.addEventListener('keydown', event => {
    if (event.key === 'Escape' && document.body.classList.contains('immersive')) immersive(false);
  });
  mini.onclick = () => document.querySelector('#listen').click();
  scenes.forEach(button => button.addEventListener('click', () => {
    scene = Number(button.dataset.scene);
    scenes.forEach(item => item.setAttribute('aria-pressed', String(item === button)));
    paint(!running);
  }));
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
  canvas.hidden = controls.hidden = false;
  const observer = new ResizeObserver(resize);
  observer.observe(stage);
  observer.observe(dancer);
  document.fonts.ready.then(resize);
  sync();
}

mount().catch(() => {
  // The player and the bundled GIF remain available without WebAssembly.
});
