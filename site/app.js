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
const NOTES = {
  grid: 'Programs only meet others up to two steps away, so life spreads in waves.',
  mixed: 'Any two programs can meet, wherever they are, so life takes over everywhere at once.',
};
const WHY = {
  programs: 'How many programs are in the soup. Each is 64 bytes long. With more of them, life has more chances to appear, but every epoch takes longer.',
  mutation: 'The chance that a byte turns into a random one, per epoch. A little speeds life up, but at 1% it rarely gets going. The paper mostly uses 0.024%.',
  seed: 'The number all the randomness starts from. The same seed and settings always grow exactly the same soup.',
  epoch: 'One round of meetings. In each meeting, two programs run joined together and can rewrite each other.',
  complexity: 'How much structure the soup has. Random bytes score close to 0. As one program fills the soup with copies, the score climbs, and from 1 up the soup counts as alive.',
  paint: 'Code colors each byte by what it does. Lineages gives programs that run the same code the same color, so you can see families spread.',
  common: 'The program whose code appears most often right now. Click any tile in the soup to read that one instead.',
  same: 'Programs with the same instructions in the same places. Their data may differ, because data does nothing by itself.',
  itself: 'We run the program against random partners for a few generations, and check that it keeps coming back.',
  bff: 'The programs are written in BFF, a tiny language with ten instructions. It has two heads that each point at a byte, and it can copy a byte from one head to the other.',
};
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
let given = settings.plants; // plantings that came with the address
let since = null; // when it last came alive
let alive = false;
let theme = null;
let latest = null; // the last frame

let view;
try {
  view = new View($('frame').parentElement, {
    onPick(index) {
      view.choose(index);
      send('watch', { id: universe, index });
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
worker.onerror = () => stuck('it could not start');
const stuck = (why) => trouble(`The engine stopped: ${why}. Reloading the page should bring it back.`);

function begin(next) {
  settings = { ...next, id: ++universe };
  since = null;
  alive = false;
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
  send('run', { on: on && !document.hidden });
}

function pace(value) {
  document.querySelector(`[name=pace][value="${value}"]`).checked = true;
  send('pace', { value });
}

worker.onmessage = ({ data }) => {
  if (data.type === 'trouble') return stuck(data.text);
  if (data.id !== universe) return data.type === 'frame' ? send('drawn') : undefined;
  if (data.type === 'point') {
    if (data.complexity >= 1 && !alive) since = data.epoch;
    alive = data.complexity >= 1;
    chart.add(data.epoch, data.complexity);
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
  const { epoch, focus, kin, speed } = latest;
  const share = focus.copies / kin.length;
  $('epoch').textContent = number(epoch);
  $('speed').textContent = running && speed >= 1 ? `epochs, ${number(Math.round(speed))}/s` : 'epochs';

  const lead = !focus.chosen && share >= CLONES ? ` One lineage holds ${percent(share)} of the soup.` : '';
  const [head, rest] = alive
    ? [`Alive since epoch ${number(since)}.`, lead]
    : since !== null
      ? ['Quiet again.', ` It came alive at epoch ${number(since)}.${lead}`]
      : ['Before life.', lead || ' Programs rewrite each other, but none has taken over.'];
  const text = head + rest;
  if ($('state').textContent !== text) {
    const b = document.createElement('b');
    b.textContent = head;
    $('state').replaceChildren(b, rest);
  }
  // Screen readers hear about changes of state, and not every new percentage.
  if ($('news').textContent !== head) $('news').textContent = head;

  $('focus-name').textContent = focus.chosen ? `Program ${number(focus.index + 1)}` : 'Most common program';
  $('unpick').hidden = !focus.chosen;
  $('copies').textContent = number(focus.copies);
  $('portion').textContent = percent(share);
  $('replicates').textContent = focus.replicates ? 'Yes' : 'No';
  specimen(focus.program);
}

const percent = (v) => (v && v < 0.001 ? 'under 0.1%' : `${(v * 100).toFixed(v < 0.1 ? 1 : 0)}%`);

function specimen(program) {
  tile($('tile'), program);
  const code = [...program].filter((byte) => KIND.has(byte)).map((byte) => String.fromCharCode(byte)).join('');
  $('code').textContent = code || 'No code at all, only data.';
}

/** Draw one program, character by character. */
function tile(canvas, program) {
  const px = Math.round(((canvas.clientWidth || 136) / 8) * devicePixelRatio);
  canvas.width = canvas.height = px * 8;
  const g = canvas.getContext('2d');
  g.font = `500 ${px * 0.62}px "Martian Mono", monospace`;
  g.textAlign = 'center';
  g.textBaseline = 'middle';
  program.forEach((byte, i) => {
    const [x, y] = [(i % 8) * px, (i >> 3) * px];
    g.fillStyle = theme.css[byte];
    g.fillRect(x, y, px, px);
    if (byte <= 32 || byte > 126) return;
    g.fillStyle = theme.ink[byte];
    g.fillText(String.fromCharCode(byte), x + px / 2, y + px * 0.53);
  });
}

function scale(cell) {
  const box = document.querySelector('.scale');
  const tile = cell * 8;
  const n = [1, 2, 5, 10, 20, 50].find((k) => k * tile >= 56) ?? 100;
  box.firstElementChild.style.width = `${n * tile}px`;
  box.lastElementChild.textContent = n === 1 ? '1 program, 64 bytes' : `${n} programs`;
}

// --------------------------------------------------------------------- theme

const mode = matchMedia('(prefers-color-scheme: dark)');
const dark = () => (root.dataset.theme ? root.dataset.theme === 'dark' : mode.matches);

/** White or near-black, whichever reads better on this color. */
function readable(hex) {
  const [r, g, b] = [1, 3, 5].map((i) => (parseInt(hex.slice(i, i + 2), 16) / 255) ** 2.2);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.2 ? '#170f22' : '#ffffff';
}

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
    ink: colors.map((c, v) => (KIND.has(v) ? readable(c) : token('on-data'))),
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
function change(next) {
  given = [];
  begin({ ...settings, ...next, plants: [] });
}

document.querySelectorAll('[name=world]').forEach((el) => (el.onchange = () => change({ grid: el.value === 'grid' })));
document.querySelectorAll('[name=pace]').forEach((el) => (el.onchange = () => pace(Number(el.value))));
document.querySelectorAll('[name=paint]').forEach((el) => {
  el.onchange = () => {
    view.byLineage = el.value === 'lineages';
    $('key').hidden = view.byLineage;
    $('key-lineages').hidden = !view.byLineage;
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
// Replays what came with the link, without what was planted by hand since.
$('again').onclick = () => begin({ ...settings, plants: [...given] });
$('unpick').onclick = () => {
  view.choose(null);
  send('watch', { id: universe, index: null });
};
$('in').onclick = () => view.zoom(1.6);
$('out').onclick = () => view.zoom(1 / 1.6);
$('fit').onclick = () => view.fit();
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
addEventListener('hashchange', () => {
  const next = read();
  given = next.plants;
  begin({ ...next, plants: [...given] });
});
// A hidden tab has no one to grow for.
document.addEventListener('visibilitychange', () => send('run', { on: running && !document.hidden }));

// -------------------------------------------------------------- explanations

/** A patch of soup, showing which programs the dark one can meet. */
function drawWorld(svg) {
  const [cols, rows, step, me] = [9, 5, 11, [4, 2]];
  const near = (x, y) => Math.abs(x - me[0]) <= 2 && Math.abs(y - me[1]) <= 2;
  const far = [[0, 1], [2, 4], [7, 0], [8, 3], [1, 3], [6, 4]];
  const grid = svg.dataset.world === 'grid';
  const meets = (x, y) => (grid ? near(x, y) : far.some(([a, b]) => a === x && b === y));
  const mid = (v) => v * step + 4;
  let marks = '';
  if (!grid) for (const [x, y] of far) marks += `<path d="M${mid(me[0])} ${mid(me[1])}L${mid(x)} ${mid(y)}"/>`;
  for (let y = 0; y < rows; y++) {
    for (let x = 0; x < cols; x++) {
      const kind = x === me[0] && y === me[1] ? 'me' : meets(x, y) ? 'met' : 'rest';
      marks += `<rect class="${kind}" x="${x * step}" y="${y * step}" width="8" height="8" rx="1"/>`;
    }
  }
  svg.setAttribute('viewBox', `0 0 ${cols * step - 3} ${rows * step - 3}`);
  svg.innerHTML = marks;
}
document.querySelectorAll('svg[data-world]').forEach(drawWorld);

const note = $('why');
let asked = null;
let pinned = false; // a click keeps it open when the mouse leaves
function explain(button) {
  if (asked === button) return;
  hush();
  asked = button;
  note.textContent = WHY[button.dataset.why];
  button.setAttribute('aria-describedby', 'why');
  note.showPopover();
  const at = button.getBoundingClientRect();
  const box = note.getBoundingClientRect();
  const below = at.bottom + 8 + box.height < innerHeight;
  note.style.left = `${Math.max(12, Math.min(innerWidth - box.width - 12, at.left + at.width / 2 - box.width / 2))}px`;
  note.style.top = `${below ? at.bottom + 8 : at.top - box.height - 8}px`;
}
function hush() {
  asked?.removeAttribute('aria-describedby');
  asked = null;
  pinned = false;
  note.hidePopover();
}
document.querySelectorAll('.why').forEach((button) => {
  button.addEventListener('pointerenter', (e) => e.pointerType === 'mouse' && explain(button));
  button.addEventListener('pointerleave', (e) => e.pointerType === 'mouse' && !pinned && hush());
  button.addEventListener('focus', () => explain(button));
  button.addEventListener('blur', hush);
  button.addEventListener('click', () => {
    explain(button);
    pinned = true;
  });
});
addEventListener('keydown', (e) => e.key === 'Escape' && hush());
addEventListener('pointerdown', (e) => !e.target.closest?.('.why') && hush());
addEventListener('scroll', hush, true);

/** The guide's example: a program that copies itself, and one that is only noise. */
let roll = 9;
const random = () => (roll = (Math.imul(roll, 48271) >>> 0) % 2147483647) % 256;
const noise = () => Uint8Array.from({ length: 64 }, () => random() || 1);
const quiet = noise().map((byte) => (KIND.has(byte) ? 75 : byte));
const copier = Uint8Array.from({ length: 64 }, (_, i) => '[{.>]'.charCodeAt(i) || ']>.{['.charCodeAt(i - 59) || quiet[Math.min(i, 63 - i)]);
const TILES = { copier, other: noise() };
$('about').onclick = () => {
  $('story').showModal();
  document.querySelectorAll('[data-tile]').forEach((c) => tile(c, TILES[c.dataset.tile]));
};

// --------------------------------------------------------------------- start

dress();
document.fonts.ready.then(() => view.draw());
begin({ ...settings, plants: [...given] });
run(!matchMedia('(prefers-reduced-motion: reduce)').matches);
