// Only the CLI's pixel renderer is compiled for the web. No audio or account.
(async () => {
  const stage = document.querySelector('.stage');
  const canvas = stage.querySelector('canvas');
  const controls = document.querySelector('.controls');
  const toggle = document.querySelector('#motion');
  const scenes = [...document.querySelectorAll('.scenes button')];
  const sound = document.querySelector('#mode');
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)');
  const ctx = canvas.getContext('2d');
  if (!ctx || !window.WebAssembly) return;

  const response = await fetch('/stage.wasm');
  if (!response.ok) throw new Error('Could not load the terminal preview.');
  const { instance } = await WebAssembly.instantiate(await response.arrayBuffer());
  const { memory, draw } = instance.exports;
  let seconds = reduced.matches ? 2.15 : 0.16;
  let scene = Number(sound.selectedOptions[0].dataset.scene);
  let running = !reduced.matches;
  let visible = true;
  let animation = 0;
  let lastTime;

  function paint(reset = false) {
    const { width, height } = canvas;
    const pointer = draw(width, height, scene, seconds, reset);
    if (!pointer) throw new Error('Unsupported preview size.');
    const pixels = new Uint8ClampedArray(memory.buffer, pointer, width * height * 4);
    ctx.putImageData(new ImageData(pixels, width, height), 0, 0);
  }

  function resize() {
    // Keep the dancer centered on whole terminal pixels at every width.
    canvas.height = 50;
    const columns = Math.round(stage.clientWidth * canvas.height / stage.clientHeight);
    canvas.width = Math.min(511, Math.max(23, columns | 1));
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
    if (running && visible && !document.hidden) animation = requestAnimationFrame(tick);
    const label = running ? 'Pause animation' : 'Resume animation';
    toggle.title = label;
    toggle.setAttribute('aria-label', label);
    toggle.classList.toggle('stopped', !running);
  }

  function selectScene(id) {
    scene = id;
    const selected = [0, 4].includes(id) ? 0 : [1, 3, 7].includes(id) ? 1 : 2;
    scenes.forEach((button, i) => button.setAttribute('aria-pressed', String(i === selected)));
    // When the clock is stopped, show the destination without a crossfade.
    paint(!running || !visible);
  }

  resize();
  selectScene(scene);
  stage.querySelector('.fallback').remove();
  canvas.hidden = controls.hidden = false;
  toggle.addEventListener('click', () => { running = !running; sync(); });
  scenes.forEach(button => button.addEventListener('click', () => selectScene(Number(button.dataset.scene))));
  sound.addEventListener('change', () => selectScene(Number(sound.selectedOptions[0].dataset.scene)));
  reduced.addEventListener('change', () => { running = !reduced.matches; sync(); });
  document.addEventListener('visibilitychange', sync);
  new ResizeObserver(resize).observe(stage);
  new IntersectionObserver(([entry]) => {
    visible = entry.isIntersecting;
    sync();
  }).observe(stage);
  sync();
})().catch(() => {
  // The bundled GIF, installer and session builder also work without WebAssembly.
});
