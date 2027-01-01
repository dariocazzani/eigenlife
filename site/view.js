// Draws the soup on the graphics card. Each program is a tile of 8 by 8 bytes.
// Zoomed in far enough, the bytes turn into the characters they are.

const PER_ROW = 64; // programs per row of the data texture
const KIN_ROW = 2048;
const GLYPH_SIZE = 12; // show characters once a byte is this many pixels wide
const MAX_CELL = 36;

const VERTEX = `#version 300 es
void main() {
  vec2 p = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}`;

const FRAGMENT = `#version 300 es
precision highp float;
precision highp int;
precision highp usampler2D;
uniform usampler2D soup;
uniform usampler2D kin;
uniform sampler2D stain;
uniform vec2 origin;
uniform float cell;
uniform float high;
uniform int cols;
uniform int count;
uniform int chosen;
uniform int byLineage;
uniform vec3 ground;
uniform vec3 mark;
out vec4 color;

vec3 at(vec2 b) {
  ivec2 tile = ivec2(floor(b / 8.0));
  int p = tile.y * cols + tile.x;
  if (b.x < 0.0 || b.y < 0.0 || tile.x >= cols || p >= count) return ground;
  if (byLineage == 1) {
    uint k = texelFetch(kin, ivec2(p % ${KIN_ROW}, p / ${KIN_ROW}), 0).r;
    return texelFetch(stain, ivec2(int(k), 1), 0).rgb;
  }
  ivec2 c = ivec2(b) - tile * 8;
  uint v = texelFetch(soup, ivec2((p % ${PER_ROW}) * 64 + c.y * 8 + c.x, p / ${PER_ROW}), 0).r;
  return texelFetch(stain, ivec2(int(v), 0), 0).rgb;
}

void main() {
  vec2 px = vec2(gl_FragCoord.x, high - gl_FragCoord.y);
  vec2 b = (px - origin) / cell;
  vec3 c;
  if (cell < 2.0) {
    c = vec3(0.0);
    for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) c += at(b + vec2(x, y) / (3.0 * cell));
    c /= 9.0;
  } else {
    c = at(b);
    vec2 edge = mod(b, 8.0) * cell;
    if (min(edge.x, edge.y) < 1.0) c = mix(c, ground, 0.7);
  }
  if (chosen >= 0) {
    vec2 q = abs(b - (vec2(chosen % cols, chosen / cols) * 8.0 + 4.0)) * cell;
    float ring = max(q.x, q.y) - 4.0 * cell;
    if (ring > 0.0 && ring < max(2.0, cell * 0.25)) c = mark;
  }
  color = vec4(c, 1.0);
}`;

export class View {
  constructor(stage, { onPick, onMove }) {
    this.stage = stage;
    this.onPick = onPick;
    this.onMove = onMove;
    this.canvas = stage.querySelector('#soup');
    this.text = stage.querySelector('#glyphs').getContext('2d');
    this.data = null;
    this.byLineage = false;
    this.chosen = -1;
    this.cell = 0; // css pixels per byte; 0 until first fitted
    this.x = 0; // where the soup's corner sits, in css pixels
    this.y = 0;
    this.fitted = true;
    this.gl = this.canvas.getContext('webgl2', { antialias: false, alpha: false });
    if (!this.gl) throw new Error('This page needs WebGL 2, which this browser has turned off or does not support.');
    this.prepare();
    // The graphics card can drop everything, for example when a laptop sleeps.
    this.canvas.addEventListener('webglcontextlost', (e) => e.preventDefault());
    this.canvas.addEventListener('webglcontextrestored', () => {
      this.prepare();
      this.dress(this.theme);
      if (this.data) this.show(this.data.soup, this.data.kin, this.data.cols);
    });
    new ResizeObserver(() => this.resize()).observe(stage);
    this.listen();
  }

  prepare() {
    const { gl } = this;
    const program = gl.createProgram();
    for (const [kind, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]]) {
      const shader = gl.createShader(kind);
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(shader));
      gl.attachShader(program, shader);
    }
    gl.linkProgram(program);
    gl.useProgram(program);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    this.at = (name) => gl.getUniformLocation(program, name);
    ['soup', 'kin', 'stain'].forEach((name, unit) => {
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      gl.uniform1i(this.at(name), unit);
    });
  }

  /** The colours of a theme: 256 bytes, then 256 lineages. */
  dress(theme) {
    this.theme = theme;
    const { gl } = this;
    gl.activeTexture(gl.TEXTURE2);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, 256, 2, 0, gl.RGBA, gl.UNSIGNED_BYTE, theme.stain);
    this.draw();
  }

  show(soup, kin, cols) {
    const { gl } = this;
    const count = kin.length;
    const pad = (data, size) => {
      if (data.length === size) return data;
      const full = new Uint8Array(size);
      full.set(data);
      return full;
    };
    const load = (unit, width, height, data) => {
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8UI, width, height, 0, gl.RED_INTEGER, gl.UNSIGNED_BYTE, pad(data, width * height));
    };
    load(0, PER_ROW * 64, Math.ceil(count / PER_ROW), soup);
    load(1, KIN_ROW, Math.ceil(count / KIN_ROW), kin);
    const resized = !this.data || this.data.cols !== cols || this.data.count !== count;
    this.data = { soup, kin, cols, count, rows: Math.ceil(count / cols) };
    if (resized) this.fit();
    else this.draw();
  }

  resize() {
    const { width, height } = this.stage.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    for (const c of [this.canvas, this.text.canvas]) {
      c.width = Math.round(width * dpr);
      c.height = Math.round(height * dpr);
    }
    this.size = { width, height, dpr };
    if (!this.data) return;
    if (this.fitted) this.cell = this.fitCell();
    this.paint(); // at once: resizing cleared the canvas, and waiting would flash
  }

  fitCell() {
    const { width, height } = this.size;
    const { cols, rows } = this.data;
    return Math.min(width / (cols * 8), height / (rows * 8));
  }

  fit() {
    if (!this.data || !this.size) return;
    this.cell = this.fitCell();
    this.fitted = true;
    this.draw();
  }

  zoom(factor, cx = this.size.width / 2, cy = this.size.height / 2) {
    if (!this.data) return;
    const least = this.fitCell();
    const cell = Math.min(MAX_CELL, Math.max(least, this.cell * factor));
    this.x = cx - ((cx - this.x) * cell) / this.cell;
    this.y = cy - ((cy - this.y) * cell) / this.cell;
    this.cell = cell;
    this.fitted = cell === least;
    this.draw();
  }

  pan(dx, dy) {
    this.x += dx;
    this.y += dy;
    this.draw();
  }

  /** Keep the soup in the frame: centred when it fits, edge to edge when not. */
  settle() {
    const { width, height } = this.size;
    const w = this.data.cols * 8 * this.cell;
    const h = this.data.rows * 8 * this.cell;
    const hold = (at, size, room) => (size <= room + 0.5 ? (room - size) / 2 : Math.min(0, Math.max(room - size, at)));
    this.x = hold(this.x, w, width);
    this.y = hold(this.y, h, height);
  }

  draw() {
    if (this.queued) return;
    this.queued = requestAnimationFrame(() => {
      this.queued = 0;
      this.paint();
    });
  }

  paint() {
    if (!this.data || !this.size || !this.theme) return;
    this.settle();
    const { gl, data, cell, theme } = this;
    const { dpr } = this.size;
    gl.viewport(0, 0, this.canvas.width, this.canvas.height);
    gl.uniform2f(this.at('origin'), this.x * dpr, this.y * dpr);
    gl.uniform1f(this.at('cell'), cell * dpr);
    gl.uniform1f(this.at('high'), this.canvas.height);
    gl.uniform1i(this.at('cols'), data.cols);
    gl.uniform1i(this.at('count'), data.count);
    gl.uniform1i(this.at('chosen'), this.chosen);
    gl.uniform1i(this.at('byLineage'), this.byLineage ? 1 : 0);
    gl.uniform3fv(this.at('ground'), theme.ground);
    gl.uniform3fv(this.at('mark'), theme.mark);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    this.letter();
    this.canvas.style.touchAction = this.fitted ? 'pan-y' : 'none';
    this.onMove(cell);
  }

  /** Write the characters over the dots. */
  letter() {
    const { text, cell, data, theme, size } = this;
    text.setTransform(size.dpr, 0, 0, size.dpr, 0, 0);
    text.clearRect(0, 0, size.width, size.height);
    if (cell < GLYPH_SIZE || this.byLineage) return;
    text.font = `500 ${cell * 0.62}px "Martian Mono", monospace`;
    text.textAlign = 'center';
    text.textBaseline = 'middle';
    const x0 = Math.max(0, Math.floor(-this.x / cell));
    const y0 = Math.max(0, Math.floor(-this.y / cell));
    const x1 = Math.min(data.cols * 8, Math.ceil((size.width - this.x) / cell));
    const y1 = Math.min(data.rows * 8, Math.ceil((size.height - this.y) / cell));
    for (let y = y0; y < y1; y++) {
      for (let x = x0; x < x1; x++) {
        const p = (y >> 3) * data.cols + (x >> 3);
        const byte = data.soup[p * 64 + (y & 7) * 8 + (x & 7)];
        if (p >= data.count || byte <= 32 || byte > 126) continue;
        text.fillStyle = theme.ink[byte];
        text.fillText(String.fromCharCode(byte), this.x + (x + 0.5) * cell, this.y + (y + 0.53) * cell);
      }
    }
  }

  pick(px, py) {
    const col = Math.floor((px - this.x) / this.cell / 8);
    const row = Math.floor((py - this.y) / this.cell / 8);
    const index = row * this.data.cols + col;
    const hit = col >= 0 && row >= 0 && col < this.data.cols && index < this.data.count;
    this.onPick(hit && index !== this.chosen ? index : null);
  }

  choose(index) {
    this.chosen = index ?? -1;
    this.draw();
  }

  listen() {
    const { canvas } = this;
    const down = new Map();
    let moved = 0;
    const local = (e) => {
      const box = canvas.getBoundingClientRect();
      return { x: e.clientX - box.left, y: e.clientY - box.top };
    };
    const spread = () => {
      const [a, b] = [...down.values()];
      return { gap: Math.hypot(a.x - b.x, a.y - b.y), x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
    };
    canvas.addEventListener('pointerdown', (e) => {
      if (e.button) return;
      canvas.setPointerCapture(e.pointerId);
      down.set(e.pointerId, local(e));
      if (down.size === 1) moved = 0;
    });
    canvas.addEventListener('pointermove', (e) => {
      const from = down.get(e.pointerId);
      if (!from || !this.data) return;
      const to = local(e);
      moved += Math.hypot(to.x - from.x, to.y - from.y);
      if (down.size === 2) {
        const before = spread();
        down.set(e.pointerId, to);
        const after = spread();
        this.pan(after.x - before.x, after.y - before.y);
        this.zoom(after.gap / before.gap, after.x, after.y);
      } else {
        down.set(e.pointerId, to);
        this.pan(to.x - from.x, to.y - from.y);
      }
    });
    canvas.addEventListener('pointerup', (e) => {
      if (down.size === 1 && moved < 5 && this.data) this.pick(local(e).x, local(e).y);
      down.delete(e.pointerId);
    });
    canvas.addEventListener('pointercancel', (e) => down.delete(e.pointerId));
    canvas.addEventListener(
      'wheel',
      (e) => {
        e.preventDefault();
        const { x, y } = local(e);
        const lines = e.deltaMode === 1 ? 16 : 1;
        this.zoom(Math.exp(-e.deltaY * lines * (e.ctrlKey ? 0.01 : 0.002)), x, y);
      },
      { passive: false },
    );
    canvas.addEventListener('keydown', (e) => {
      const act = {
        ArrowLeft: () => this.pan(60, 0),
        ArrowRight: () => this.pan(-60, 0),
        ArrowUp: () => this.pan(0, 60),
        ArrowDown: () => this.pan(0, -60),
        '+': () => this.zoom(1.5),
        '=': () => this.zoom(1.5),
        '-': () => this.zoom(1 / 1.5),
        0: () => this.fit(),
        Enter: () => this.pick(this.size.width / 2, this.size.height / 2),
      }[e.key];
      if (!act || !this.data || e.metaKey || e.ctrlKey) return;
      e.preventDefault();
      act();
    });
  }
}
