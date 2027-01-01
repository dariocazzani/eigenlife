import { View } from './view.js';
import { Chart } from './chart.js';

const $ = (id) => document.getElementById(id);
const number = (n) => n.toLocaleString('en');
const root = document.documentElement;

const CODE = { copy: '.,', loop: '[]', move: '<>{}', math: '+-' };
const KIND = new Map(Object.entries(CODE).flatMap(([kind, chars]) => [...chars].map((c) => [c.charCodeAt(0), kind])));
const MUTATION = [0, 0.0001, 1 / 4096, 0.0005, 0.001, 0.005, 0.01, 0.03];
const SIZES = {
  grid: [['80x45', '3,600 (80 × 45)'], ['160x90', '14,400 (160 × 90)'], ['240x135', '32,400 (240 × 135)']],
  mixed: [['4096', '4,096'], ['16384', '16,384'], ['32768', '32,768'], ['131072', '131,072']],
};
const NOTES = { grid: 'Programs only meet their neighbors.', mixed: 'Every program can meet every other.' };
const CLONES = 0.01; // mention the largest lineage once it holds this much

// ------------------------------------------------------------------ settings

/** Everything that defines a universe. It lives in the address, so a link repeats it. */
function read() {
  const q = new URLSearchParams(location.hash.slice(1));
  const whole = (v, low, high, or) => (/^\d+$/.test(v ?? '') ? Math.min(high, Math.max(low, Number(v))) : or);
  const grid = q.get('world') !== 'mixed';
  const [w, h] = (q.get('size') ?? '').split('x');
  const rate = Number(q.get('mutation') ?? NaN);
  return {
    grid,
    width: grid ? whole(w, 8, 512, 160) : 160,
    height: whole(h, 8, 512, 90),
    programs: grid ? 16384 : whole(w, 64, 131072, 16384) & ~1,
    seed: whole(q.get('seed'), 0, 2 ** 32 - 1, 7),
    mutation: rate >= 0 && rate <= 0.1 ? rate : 1 / 4096,
    plants: (q.get('plant') ?? '').split(',').filter((v) => /^\d+$/.test(v)).map(Number),
  };
}

const sizeOf = (s) => (s.grid ? `${s.width}x${s.height}` : `${s.programs}`);

function write(s) {
  const q = new URLSearchParams({ world: s.grid ? 'grid' : 'mixed', size: sizeOf(s), seed: s.seed, mutation: +s.mutation.toPrecision(8) });
  if (s.plants.length) q.set('plant', s.plants.join(','));
  history.replaceState(null, '', `#${q.toString().replaceAll('%2C', ',')}`);
}

// --------------------------------------------------------------------- state

const worker = new Worker('worker.js', { type: 'module' });
const send = (type, more = {}) => worker.postMessage({ type, ...more });
let settings = read();
let universe = 0; // which one messages from the worker belong to
let running = false;
let bornAt = null;
let complexity = 0;
let theme = null;
let latest = null; // the last frame

let view;
try {
  view = new View($('frame').parentElement, {
    onPick(index) {
      view.choose(index);
      send('watch', { index });
    },
    onMove: scale,
  });
} catch (e) {
  trouble(e.message);
  throw e;
}
const chart = new Chart($('chart'));

function trouble(text) {
  $('trouble').textContent = text;
  $('trouble').hidden = false;
}
worker.onerror = () => trouble('The engine failed to load. Reloading the page usually helps.');

function begin(next = settings) {
  settings = { ...next, id: ++universe };
  bornAt = null;
  complexity = 0;
  latest = null;
  view.choose(null);
  chart.clear();
  settings.plants.forEach((e) => chart.planted(e));
  write(settings);
  controls();
  send('start', settings);
}

function run(on) {
  running = on;
  root.classList.toggle('paused', !on);
  $('play').setAttribute('aria-label', on ? 'Pause' : 'Play');
  send('run', { on });
}

function pace(value) {
  document.querySelector(`[name=pace][value="${value}"]`).checked = true;
  send('pace', { value });
}

worker.onmessage = ({ data }) => {
  if (data.id !== universe) return data.type === 'frame' ? send('drawn') : undefined;
  if (data.type === 'point') {
    complexity = data.complexity;
    if (complexity >= 1) bornAt ??= data.epoch;
    chart.add(data.epoch, complexity);
  } else if (data.type === 'planted') {
    settings.plants.push(data.epoch);
    chart.planted(data.epoch);
    write(settings);
  } else {
    latest = data;
    view.show(data.soup, data.kin, settings.grid ? settings.width : Math.ceil(Math.sqrt(data.kin.length * 1.6)));
    requestAnimationFrame(() => send('drawn'));
    readout();
  }
};

// ------------------------------------------------------------------- readout

function readout() {
  const { epoch, focus, kin, soup, speed } = latest;
  const share = focus.copies / kin.length;
  $('epoch').textContent = number(epoch);
  $('speed').textContent = running && speed >= 1 ? `epochs, ${number(Math.round(speed))}/s` : 'epochs';

  const alive = complexity >= 1;
  const lead = !focus.chosen && share >= CLONES ? ` One lineage holds ${percent(share)} of the soup.` : '';
  const [head, rest] = alive
    ? [`Alive since epoch ${number(bornAt)}.`, lead]
    : bornAt !== null
      ? ['Quiet again.', ` It came alive at epoch ${number(bornAt)}.${lead}`]
      : ['Before life.', lead || ' Programs rewrite each other, but none has taken over.'];
  const text = head + rest;
  if ($('state').textContent !== text) {
    const b = document.createElement('b');
    b.textContent = head;
    $('state').replaceChildren(b, rest);
  }

  $('focus-name').textContent = focus.chosen ? `Program ${number(focus.index + 1)}` : 'Most common program';
  $('unpick').hidden = !focus.chosen;
  $('copies').textContent = number(focus.copies);
  $('portion').textContent = percent(share);
  $('replicates').textContent = focus.replicates ? 'Yes' : 'No';
  specimen(soup.subarray(focus.index * 64, focus.index * 64 + 64));
}

const percent = (v) => (v && v < 0.001 ? 'under 0.1%' : `${(v * 100).toFixed(v < 0.1 ? 1 : 0)}%`);

function specimen(program) {
  const canvas = $('tile');
  const px = Math.round((136 / 8) * devicePixelRatio);
  canvas.width = canvas.height = px * 8;
  const g = canvas.getContext('2d');
  g.font = `500 ${px * 0.62}px "Martian Mono", monospace`;
  g.textAlign = 'center';
  g.textBaseline = 'middle';
  const code = document.createDocumentFragment();
  program.forEach((byte, i) => {
    const [x, y] = [(i % 8) * px, (i >> 3) * px];
    g.fillStyle = theme.css[byte];
    g.fillRect(x, y, px, px);
    if (byte > 32 && byte < 127) {
      g.fillStyle = theme.isCode(byte) ? theme.onStain : theme.onData;
      g.fillText(String.fromCharCode(byte), x + px / 2, y + px * 0.53);
    }
    if (KIND.has(byte)) code.append(String.fromCharCode(byte));
  });
  $('code').replaceChildren(code.childNodes.length ? code : 'No code at all, only data.');
}

function scale(cell, fitted) {
  const box = document.querySelector('.scale');
  const tile = cell * 8;
  const n = [1, 2, 5, 10, 20, 50].find((k) => k * tile >= 56) ?? 100;
  box.firstElementChild.style.width = `${n * tile}px`;
  box.lastElementChild.textContent = n === 1 ? '1 program, 64 bytes' : `${n} programs`;
  $('fit').disabled = $('out').disabled = fitted;
}

// --------------------------------------------------------------------- theme

const mode = matchMedia('(prefers-color-scheme: dark)');
const dark = () => (root.dataset.theme ? root.dataset.theme === 'dark' : mode.matches);

function dress() {
  const css = getComputedStyle(root);
  const token = (name) => css.getPropertyValue(`--${name}`).trim();
  const rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
  const [a, b] = [rgb(token('data-a')), rgb(token('data-b'))];
  const swatch = new OffscreenCanvas(256, 2).getContext('2d', { willReadFrequently: true });
  const colors = Array.from({ length: 256 }, (_, v) => {
    if (v === 0) return token('zero');
    const kind = KIND.get(v);
    return kind ? token(kind) : `rgb(${a.map((c, i) => Math.round(c + ((b[i] - c) * v) / 255)).join()})`;
  });
  colors.forEach((c, v) => {
    swatch.fillStyle = c;
    swatch.fillRect(v, 0, 1, 1);
    // Golden-angle steps keep neighbouring numbers far apart in hue.
    swatch.fillStyle = v ? `oklch(${dark() ? 0.68 : 0.58} 0.17 ${(v * 137.508) % 360})` : token('data-b');
    swatch.fillRect(v, 1, 1, 1);
  });
  theme = {
    css: colors,
    stain: new Uint8Array(swatch.getImageData(0, 0, 256, 2).data.buffer),
    ground: rgb(token('ground')).map((c) => c / 255),
    mark: rgb(token('ink')).map((c) => c / 255),
    onStain: token('on-stain'),
    onData: token('on-data'),
    isCode: (byte) => KIND.has(byte),
  };
  $('theme').textContent = dark() ? 'Light' : 'Dark';
  $('theme').setAttribute('aria-label', `Switch to the ${dark() ? 'light' : 'dark'} theme`);
  view.dress(theme);
  if (latest) readout();
}

const keep = {
  get: () => { try { return localStorage.getItem('theme'); } catch { return null; } },
  set: (v) => { try { localStorage.setItem('theme', v); } catch { /* private window */ } },
};
if (keep.get()) root.dataset.theme = keep.get();
mode.addEventListener('change', dress);
$('theme').onclick = () => {
  root.dataset.theme = dark() ? 'light' : 'dark';
  keep.set(root.dataset.theme);
  dress();
};

// ------------------------------------------------------------------ controls

function controls() {
  const world = settings.grid ? 'grid' : 'mixed';
  document.querySelector(`[name=world][value=${world}]`).checked = true;
  $('world-note').textContent = NOTES[world];
  const size = sizeOf(settings);
  const sizes = SIZES[world].some(([v]) => v === size) ? SIZES[world] : [...SIZES[world], [size, size.replace('x', ' × ')]];
  $('size').replaceChildren(...sizes.map(([v, label]) => new Option(label, v, false, v === size)));
  const nearest = MUTATION.reduce((best, r, i) => (Math.abs(r - settings.mutation) < Math.abs(MUTATION[best] - settings.mutation) ? i : best), 0);
  $('mutation').value = nearest;
  $('mutation-value').textContent = rate(settings.mutation);
  $('seed').value = settings.seed;
}

const rate = (r) => (r ? `${+(r * 100).toPrecision(2)}%` : 'None');

/** A changed setting is a different universe, so planting starts over too. */
const change = (next) => begin({ ...settings, plants: [], ...next });

document.querySelectorAll('[name=world]').forEach((el) => (el.onchange = () => change({ grid: el.value === 'grid' })));
document.querySelectorAll('[name=pace]').forEach((el) => (el.onchange = () => pace(Number(el.value))));
document.querySelectorAll('[name=paint]').forEach((el) => {
  el.onchange = () => {
    view.byLineage = el.value === 'lineages';
    view.draw();
  };
});
$('size').onchange = (e) => {
  const [w, h] = e.target.value.split('x').map(Number);
  change(settings.grid ? { width: w, height: h } : { programs: w });
};
$('mutation').oninput = (e) => ($('mutation-value').textContent = rate(MUTATION[e.target.value]));
$('mutation').onchange = (e) => change({ mutation: MUTATION[e.target.value] });
$('seed').onchange = (e) => {
  const seed = Math.floor(Number(e.target.value));
  if (e.target.value !== '' && seed >= 0 && seed < 2 ** 32) change({ seed });
  else e.target.value = settings.seed;
};
$('roll').onclick = () => change({ seed: Math.floor(Math.random() * 1e6) });
$('plant').onclick = () => {
  pace(6);
  if (!running) run(true);
  send('plant');
};
$('play').onclick = () => run(!running);
$('step').onclick = () => {
  if (running) run(false);
  send('step');
};
$('again').onclick = () => change({});
$('unpick').onclick = () => {
  view.choose(null);
  send('watch', { index: null });
};
$('in').onclick = () => view.zoom(1.6);
$('out').onclick = () => view.zoom(1 / 1.6);
$('fit').onclick = () => view.fit();
$('about').onclick = () => $('story').showModal();
$('story').onclick = (e) => e.target === $('story') && $('story').close();
$('share').onclick = async () => {
  try {
    await navigator.clipboard.writeText(location.href);
    $('share').textContent = 'Copied';
  } catch {
    $('share').textContent = 'Copy it from the address bar';
  }
  setTimeout(() => ($('share').textContent = 'Copy link'), 1800);
};
addEventListener('keydown', (e) => {
  if (e.key !== ' ' || e.target.closest('button, input, select, a, dialog')) return;
  e.preventDefault();
  run(!running);
});
addEventListener('hashchange', () => begin(read()));
// A hidden tab has no one to grow for.
document.addEventListener('visibilitychange', () => send('run', { on: running && !document.hidden }));

// --------------------------------------------------------------------- start

dress();
document.fonts.ready.then(() => view.draw());
begin();
run(!matchMedia('(prefers-reduced-motion: reduce)').matches);
