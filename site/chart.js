// Complexity over time: one line, the level where life starts, and what you can
// read by pointing at it.

const ALIVE = 1;
const NS = 'http://www.w3.org/2000/svg';
const ROOM = { left: 30, right: 46, top: 12, bottom: 20 };

const make = (tag, attrs, parent, text) => {
  const el = document.createElementNS(NS, tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
  if (text !== undefined) el.textContent = text;
  parent?.append(el);
  return el;
};

/** A round step that gives about `n` ticks up to `max`. */
function stepFor(max, n) {
  const raw = max / n;
  const base = 10 ** Math.floor(Math.log10(raw));
  return [1, 2, 5, 10].map((m) => m * base).find((s) => s >= raw);
}

export class Chart {
  constructor(host) {
    this.host = host;
    this.svg = make('svg', { role: 'img' }, host);
    this.tip = Object.assign(document.createElement('div'), { className: 'tip', hidden: true });
    host.append(this.tip);
    this.clear();
    new ResizeObserver(() => this.draw()).observe(host);
    host.addEventListener('pointermove', (e) => this.point(e.clientX - host.getBoundingClientRect().left));
    host.addEventListener('pointerleave', () => this.point(null));
  }

  clear() {
    this.points = [];
    this.plants = [];
    this.at = null;
    this.draw();
  }

  add(epoch, complexity) {
    this.points.push([epoch, complexity]);
    this.draw();
  }

  planted(epoch) {
    this.plants.push(epoch);
    this.draw();
  }

  point(x) {
    this.at = x;
    this.draw();
  }

  draw() {
    if (this.queued) return;
    this.queued = requestAnimationFrame(() => {
      this.queued = 0;
      this.paint();
    });
  }

  paint() {
    const { svg, points } = this;
    const { width, height } = this.host.getBoundingClientRect();
    svg.replaceChildren();
    if (width < 80 || !points.length) return;
    svg.setAttribute('viewBox', `0 0 ${width} ${height}`);

    const last = points[points.length - 1];
    const maxX = Math.max(64, last[0]);
    const maxY = Math.max(2, Math.ceil(points.reduce((m, p) => Math.max(m, p[1]), 0)));
    const right = width - ROOM.right;
    const base = height - ROOM.bottom;
    const x = (v) => ROOM.left + ((right - ROOM.left) * v) / maxX;
    const y = (v) => base - ((base - ROOM.top) * Math.max(0, v)) / maxY;

    const stepY = maxY > 4 ? 2 : 1;
    for (let v = 0; v <= maxY; v += stepY) {
      make('line', { class: 'grid', x1: ROOM.left, x2: right, y1: y(v), y2: y(v) }, svg);
      make('text', { x: ROOM.left - 8, y: y(v) + 4, 'text-anchor': 'end' }, svg, v);
    }
    const stepX = stepFor(maxX, Math.max(2, Math.floor(width / 130)));
    for (let v = 0; v <= maxX; v += stepX) {
      make('text', { x: x(v), y: height - 4, 'text-anchor': v ? 'middle' : 'start' }, svg, v.toLocaleString('en'));
    }
    make('line', { class: 'alive', x1: ROOM.left, x2: right, y1: y(ALIVE), y2: y(ALIVE) }, svg);
    make('text', { x: right + 6, y: y(ALIVE) + 4 }, svg, Math.abs(y(last[1]) - y(ALIVE)) < 14 ? '' : 'alive');

    for (const e of this.plants) {
      if (e > maxX) continue; // a link can plant later than now
      make('line', { class: 'plant', x1: x(e), x2: x(e), y1: ROOM.top, y2: base }, svg);
      const nearEnd = x(e) > right - 60;
      make('text', { x: x(e) + (nearEnd ? -5 : 5), y: ROOM.top + 8, 'text-anchor': nearEnd ? 'end' : 'start' }, svg, 'planted');
    }

    const every = Math.max(1, Math.floor(points.length / (right - ROOM.left)));
    const kept = points.filter((_, i) => i % every === 0 || i === points.length - 1);
    const line = kept.map(([e, c], i) => `${i ? 'L' : 'M'}${x(e).toFixed(1)},${y(c).toFixed(1)}`).join('');
    make('path', { class: 'wash', d: `${line}L${x(last[0])},${base}L${x(kept[0][0])},${base}Z` }, svg);
    make('path', { class: 'line', d: line }, svg);

    let mark = last;
    if (this.at !== null) {
      const e = ((this.at - ROOM.left) / (right - ROOM.left)) * maxX;
      mark = points.reduce((best, p) => (Math.abs(p[0] - e) < Math.abs(best[0] - e) ? p : best));
      make('line', { class: 'cross', x1: x(mark[0]), x2: x(mark[0]), y1: ROOM.top, y2: base }, svg);
      this.tip.textContent = `Epoch ${mark[0].toLocaleString('en')}: ${mark[1].toFixed(2)}`;
      const side = x(mark[0]) > width / 2 ? 'translateX(calc(-100% - 10px))' : 'translateX(10px)';
      Object.assign(this.tip.style, { left: `${x(mark[0])}px`, top: `${ROOM.top}px`, transform: side });
    } else {
      make('text', { class: 'value', x: x(last[0]) + 9, y: y(last[1]) + 4 }, svg, last[1].toFixed(2));
    }
    this.tip.hidden = this.at === null;
    make('circle', { class: 'dot', cx: x(mark[0]), cy: y(mark[1]), r: 4.5 }, svg);
    svg.setAttribute('aria-label', `Complexity at epoch ${last[0]}: ${last[1].toFixed(2)}. A soup counts as alive from ${ALIVE} up.`);
  }
}
