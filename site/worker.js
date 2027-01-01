// Grows the universe off the main thread, so the page stays smooth however slow
// an epoch gets.
import init, { Universe, alphabet, languages } from './pkg/eigenlife_wasm.js';

const SLICE = 12; // ms of work before looking at messages again
const ready = init().then(() => {
  const list = languages().split('\n').map((line) => {
    const [name, title, about] = line.split('\t');
    return { name, title, about, alphabet: alphabet(name) };
  });
  postMessage({ type: 'languages', list });
});
ready.catch(fail);
const turn = new MessageChannel();

let universe = null;
let settings = null;
let epoch = 0;
let running = false;
let pace = 0; // epochs per second, 0 for as fast as possible
let due = 0;
let spot = null; // the program being watched, or null for the most typical one
let families = null;
let shown = true; // the page has drawn the last frame
let nextFrame = 0;
let nextCount = 0;
let speed = { since: 0, epochs: 0, value: 0 };
let scheduled = false;

turn.port1.onmessage = () => {
  scheduled = false;
  try {
    work();
  } catch (error) {
    fail(error);
  }
};

function schedule() {
  if (scheduled || !running) return;
  scheduled = true;
  const pause = pace ? due - performance.now() : 0;
  if (pause > 4) setTimeout(() => turn.port2.postMessage(0), pause);
  else turn.port2.postMessage(0);
}

function measure() {
  postMessage({ type: 'point', id: settings.id, epoch, complexity: universe.complexity() });
}

function step() {
  if (settings.plants.includes(epoch)) universe.plant();
  universe.step();
  epoch += 1;
  speed.epochs += 1;
  if (epoch % (epoch <= 512 ? 8 : 32) === 0) measure();
}

function work() {
  if (!universe || !running) return;
  const start = performance.now();
  do {
    if (pace) {
      if (performance.now() < due) break;
      // After a slow epoch, carry on from now and don't rush to catch up.
      due = Math.max(due + 1000 / pace, performance.now() - 1000 / pace);
    }
    step();
  } while (performance.now() - start < SLICE);
  frame();
  schedule();
}

function frame(force = false) {
  const now = performance.now();
  if (!force && (!shown || now < nextFrame)) return;
  let soup = null;
  if (force || now >= nextCount) {
    const packed = universe.families();
    soup = universe.soup();
    const end = packed.length - 4;
    const typical = new DataView(packed.buffer, packed.byteOffset + end).getUint32(0, true);
    const index = spot ?? typical;
    families = {
      kin: packed.slice(0, end),
      focus: {
        index,
        chosen: spot !== null,
        program: soup.slice(index * 64, index * 64 + 64),
        relatives: universe.relatives(index),
        replicates: universe.replicates(index),
      },
    };
    if (now - speed.since > 400) {
      speed = { since: now, epochs: 0, value: (speed.epochs * 1000) / (now - speed.since) };
    }
    nextCount = now + Math.max(200, 6 * (performance.now() - now));
  }
  soup ??= universe.soup();
  const kin = families.kin.slice();
  postMessage(
    { type: 'frame', id: settings.id, epoch, soup, kin, focus: families.focus, speed: running ? speed.value : 0 },
    [soup.buffer, kin.buffer],
  );
  shown = false;
  nextFrame = now + Math.max(33, 3 * (performance.now() - now));
}

const handle = {
  start(next) {
    settings = next;
    universe?.free();
    universe = null;
    const { language, grid, width, height, programs, seed, mutation } = settings;
    universe = new Universe(language, grid ? width : programs, grid ? height : 0, seed, mutation);
    epoch = 0;
    spot = null;
    speed = { since: performance.now(), epochs: 0, value: 0 };
    measure();
    frame(true);
  },
  run({ on }) {
    running = on;
    due = performance.now();
    speed = { since: performance.now(), epochs: 0, value: 0 };
    frame(true);
  },
  pace({ value }) {
    pace = value;
    due = performance.now();
  },
  step() {
    step();
    frame(true);
  },
  plant() {
    if (settings.plants.includes(epoch)) return;
    settings.plants.push(epoch);
    postMessage({ type: 'planted', id: settings.id, epoch });
  },
  watch({ id, index }) {
    if (id !== settings.id) return; // a click on the soup before this one
    spot = index;
    frame(true);
  },
  drawn() {
    shown = true;
  },
};

function fail(error) {
  running = false;
  postMessage({ type: 'trouble', text: String(error?.message ?? error) });
}

onmessage = async ({ data }) => {
  try {
    await ready;
    if (!universe && data.type !== 'start') return; // nothing to talk about yet
    handle[data.type](data);
    schedule();
  } catch (error) {
    fail(error);
  }
};
