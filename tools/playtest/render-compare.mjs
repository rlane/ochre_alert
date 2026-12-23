#!/usr/bin/env node
// Checks that a change to the renderer leaves every pixel as it was.
//
//   node tools/playtest/render-compare.mjs --dist=DIR_BEFORE --out-dir=A
//   node tools/playtest/render-compare.mjs --dist=web/dist --out-dir=B --base=A
//
// Each scene plays a fixed script. The page gets a clock that only moves when the script says so,
// and no isolation headers, so the simulation runs on the main thread: two runs of one build then
// draw the same. The second command compares with the first one's results and names what differs:
//   - the draw calls of each captured frame, exactly: their order, uniforms, per-instance data and
//     small vertex buffers;
//   - the images, except for a few pixels: software rendering of overlapping lines is not repeatable.
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { WEB_DIR, defaultOutDir, launchPlaytestBrowser } from './lib/browser.mjs';
import { BuildingKind } from './lib/generated/enums.mjs';

const VIEWPORT = { width: 640, height: 360 };
const FRAME_MS = 1000 / 30;
const BROWSERS = 2;
/** Of 230,400. */
const MAX_RANDOM_PIXELS = 200;

/** Runs in the page before the game: takes over time, chance and drawing. */
function takeControl() {
  let now = 1000;
  let seed = 12345;
  let callbacks = [];
  let nextId = 1;
  /** 'skip' frames only advance the game. */
  let mode = 'draw';
  let draws = [];
  performance.now = () => now;
  Date.now = () => 1.7e12 + now;
  Math.random = () => {
    seed = (Math.imul(seed, 1103515245) + 12345) & 0x7fffffff;
    return seed / 0x80000000;
  };
  window.requestAnimationFrame = (callback) => {
    callbacks.push({ id: nextId, callback });
    return nextId++;
  };
  window.cancelAnimationFrame = (id) => {
    callbacks = callbacks.filter((c) => c.id !== id);
  };
  // Without antialiasing, software rendering takes half the time.
  const getContext = HTMLCanvasElement.prototype.getContext;
  HTMLCanvasElement.prototype.getContext = function (type, options) {
    return getContext.call(this, type, { ...options, antialias: false });
  };
  const gl = WebGL2RenderingContext.prototype;

  /** The same for 0 and -0, and for numbers that only differ by a rounding error. */
  const hashOf = (floats) => {
    let hash = 7;
    for (const v of floats) hash = (Math.imul(hash, 31) + Math.round(v * 1024)) | 0;
    return hash;
  };

  /** The attributes and uniforms of a program. Asking WebGL every time would be slow. */
  const inputs = new WeakMap();
  const inputsOf = (ctx, program) => {
    let known = inputs.get(program);
    if (!known) {
      const list = (countOf, get) =>
        Array.from({ length: ctx.getProgramParameter(program, countOf) }, (_, i) => get(i));
      known = {
        attributes: list(ctx.ACTIVE_ATTRIBUTES, (i) => {
          const { name, type } = ctx.getActiveAttrib(program, i);
          const slots = type === ctx.FLOAT_MAT4 ? 4 : 1;
          return { name, slots, start: ctx.getAttribLocation(program, name) };
        }).filter(({ start }) => start >= 0), // Not gl_InstanceID and the like
        uniforms: list(ctx.ACTIVE_UNIFORMS, (i) => {
          const { name } = ctx.getActiveUniform(program, i);
          return { name, location: ctx.getUniformLocation(program, name) };
        }).filter(({ name, location }) => location && name !== 'modelMatrix'), // See modelViewMatrix
      };
      inputs.set(program, known);
    }
    return known;
  };

  /** Hashes of the vertex attributes that a draw call reads, by name. */
  const hashAttributes = (ctx, program, first, count, instanceCount) => {
    const hashes = {};
    for (const { name, slots, start } of inputsOf(ctx, program).attributes) {
      for (let slot = start; slot < start + slots; slot++) {
        if (!ctx.getVertexAttrib(slot, ctx.VERTEX_ATTRIB_ARRAY_ENABLED)) continue;
        const isPerInstance = ctx.getVertexAttrib(slot, ctx.VERTEX_ATTRIB_ARRAY_DIVISOR) > 0;
        if (!isPerInstance && count > 4096) continue; // The map
        const isFloat = ctx.getVertexAttrib(slot, ctx.VERTEX_ATTRIB_ARRAY_TYPE) === ctx.FLOAT;
        const size =
          ctx.getVertexAttrib(slot, ctx.VERTEX_ATTRIB_ARRAY_SIZE) * (isFloat ? 4 : 1);
        const stride = ctx.getVertexAttrib(slot, ctx.VERTEX_ATTRIB_ARRAY_STRIDE) || size;
        const buffer = ctx.getVertexAttrib(slot, ctx.VERTEX_ATTRIB_ARRAY_BUFFER_BINDING);
        const before = ctx.getParameter(ctx.COPY_READ_BUFFER_BINDING);
        ctx.bindBuffer(ctx.COPY_READ_BUFFER, buffer);
        const available = ctx.getBufferParameter(ctx.COPY_READ_BUFFER, ctx.BUFFER_SIZE);
        const from = isPerInstance ? 0 : first * stride;
        const length = Math.min((isPerInstance ? instanceCount : count) * stride, available - from);
        const data = isFloat ? new Float32Array(length / 4) : new Uint8Array(length);
        ctx.getBufferSubData(ctx.COPY_READ_BUFFER, from, data);
        ctx.bindBuffer(ctx.COPY_READ_BUFFER, before);
        const key = slots > 1 ? `${name}${slot - start}` : name;
        hashes[key] = hashOf(data);
      }
    }
    return hashes;
  };

  const readUniforms = (ctx, program) => {
    const values = {};
    for (const { name, location } of inputsOf(ctx, program).uniforms) {
      const value = ctx.getUniform(program, location);
      values[name] = ArrayBuffer.isView(value) ? hashOf(value) : value;
    }
    return values;
  };

  const describeDraw = (ctx, primitive, first, count, instanceCount) => {
    const program = ctx.getParameter(ctx.CURRENT_PROGRAM);
    return {
      primitive,
      count,
      instanceCount,
      state: [ctx.BLEND, ctx.DEPTH_TEST, ctx.DEPTH_WRITEMASK, ctx.STENCIL_TEST, ctx.CULL_FACE]
        .map((flag) => Number(ctx.getParameter(flag)))
        .join(''),
      ...hashAttributes(ctx, program, first, count, instanceCount),
      ...readUniforms(ctx, program),
    };
  };

  /** Where each function has its first vertex, vertex count and instance count. */
  const signatures = {
    drawArrays: [1, 2],
    drawArraysInstanced: [1, 2, 3],
    drawElements: [null, 1],
    drawElementsInstanced: [null, 1, 4],
  };
  for (const [name, [first, count, instanceCount]] of Object.entries(signatures)) {
    const original = gl[name];
    gl[name] = function (...args) {
      if (mode === 'skip') return;
      const instances = instanceCount === undefined ? 1 : args[instanceCount];
      if (args[count] === 0 || instances === 0) return;
      const from = first === null ? 0 : args[first];
      draws.push(describeDraw(this, args[0], from, args[count], instances));
      original.apply(this, args);
    };
  }

  const runFrame = (ms, frameMode) => {
    now += ms;
    mode = frameMode;
    const due = callbacks;
    callbacks = [];
    for (const { callback } of due) callback(now);
  };
  window.__FRAMES__ = {
    /** Passes `count` frames and draws the last one, or the next that the game doesn't skip. */
    run(count, ms) {
      draws = [];
      for (let i = 1; i < count; i++) runFrame(ms, 'skip');
      for (let i = 0; i < 10 && draws.length === 0; i++) runFrame(ms, 'draw');
      // Still in the task that drew the frame, so the canvas has its content.
      const png = document.getElementById('viewport').toDataURL('image/png');
      return { png, draws };
    },
  };
}

/** What a scene's script can do. Frames only pass in `shot`. */
class Stage {
  constructor(page, scene) {
    this.page = page;
    this.scene = scene;
    this.shots = [];
  }

  /** Calls a function of `window.__RTS__`. */
  call(name, ...args) {
    return this.page.evaluate(([n, a]) => window.__RTS__[n](...a), [name, args]);
  }

  async shot(label, frames = 6) {
    const { png, draws } = await this.page.evaluate(
      ([n, ms]) => window.__FRAMES__.run(n, ms),
      [frames, FRAME_MS]
    );
    this.shots.push({
      name: `${this.scene}_${label}`,
      png: Buffer.from(png.slice(png.indexOf(',') + 1), 'base64'),
      draws,
    });
  }

  async zooms(label, levels, x, z) {
    for (const h of levels) {
      await this.call('setZoom', h, x, z);
      await this.shot(`${label}_zoom${h}`);
    }
  }

  async screenOf(x, z) {
    const p = await this.call('projectWorldToScreen', x, 1, z);
    return [p.x, p.y];
  }

  /** Centres of the three map squares with the most units. */
  async crowdedSpots() {
    const { mapWidth, mapHeight } = await this.call('getStatus');
    await this.call('setZoom', 142, mapWidth / 2, mapHeight / 2);
    await this.shot(`overview${this.shots.length}`, 2);
    const CELL = 24;
    const cells = new Map();
    for (const u of (await this.call('getVisibleEntitiesSample', 4000)).units) {
      const key = `${Math.floor(u.x / CELL)},${Math.floor(u.z / CELL)}`;
      const cell = cells.get(key) ?? { key, n: 0, x: 0, z: 0 };
      cell.n++;
      cell.x += u.x;
      cell.z += u.z;
      cells.set(key, cell);
    }
    return [...cells.values()]
      .sort((a, b) => b.n - a.n || a.key.localeCompare(b.key))
      .slice(0, 3)
      .map((c, i) => ({ i, x: c.x / c.n, z: c.z / c.n }));
  }

  async drag(from, to, options = {}) {
    await this.page.mouse.move(...from);
    await this.page.mouse.down(options);
    await this.page.mouse.move((from[0] + to[0]) / 2, (from[1] + to[1]) / 2 - 12);
    await this.page.mouse.move(...to);
  }
}

/** Slowest first. */
const SCENES = {
  /** A match between AI players: buildings, garrisons, artillery, fog, wrecks and all weapons. */
  async skirmish(s) {
    await s.call('startSkirmish', 11, 4, 2, undefined, 192, 192);
    await s.shot('start');
    await s.call('stepTicks', 7000);
    await s.call('selectOwnedUnits');
    await s.shot('fog');
    await s.call('setSmokeMode', true);
    await s.page.mouse.move(320, 180);
    await s.shot('smoke_target');
    await s.page.mouse.click(320, 180);
    await s.shot('smoke_called', 30);
    await s.call('setArtilleryMode', true);
    await s.page.mouse.move(400, 150);
    await s.shot('artillery_target');
    await s.page.mouse.click(400, 150);
    for (let i = 0; i < 7; i++) await s.shot(`barrage${i}`, 40);
    await s.page.mouse.move(250, 200);
    await s.call('selectOwnedUnits');
    await s.shot('selected');
    await s.drag([250, 120], [390, 220], { button: 'right' });
    await s.shot('formation');
    await s.page.mouse.up({ button: 'right' });
    await s.shot('formation_ordered');
    const { cameraTargetX: x, cameraTargetZ: z } = await s.call('getStatus');
    await s.zooms('fog', [16, 50, 100], x, z);
    await s.call('setOmniscient', true);
    for (const spot of await s.crowdedSpots()) {
      await s.call('setZoom', 26, spot.x, spot.z);
      for (let i = 0; i < 2; i++) await s.shot(`spot${spot.i}_${i}`, 20);
    }
    await s.zooms('omniscient', [60, 110], 96, 96);
  },

  /** The same without fog or orders, from the opening to the late game. */
  async battle(s) {
    await s.call('startSkirmish', 5, 6, 2, undefined, 128, 128);
    await s.call('setOmniscient', true);
    for (let part = 0; part < 4; part++) {
      await s.call('stepTicks', 3500);
      for (const spot of await s.crowdedSpots()) {
        await s.call('setZoom', 30, spot.x, spot.z);
        await s.shot(`part${part}_spot${spot.i}`, 24);
      }
    }
  },

  /** Icons fade in and details fade out between these zoom levels. */
  async strategic(s) {
    await s.call('loadScenario', 'strategic_zoom_32p');
    for (let i = 0; i < 2; i++) await s.shot(`far${i}`, 25);
    await s.zooms('mid', [26, 44, 48, 52, 56, 68, 80], 128, 128);
  },

  /** Roads, bridges, plazas and the river. */
  async map(s) {
    await s.call('loadScenario', 'bridge_pathing');
    for (let i = 0; i < 2; i++) await s.shot(`crossing${i}`, 60);
    await s.zooms('centre', [14], 128, 128);
    for (const [x, z] of [[60, 60], [128, 60], [190, 190], [60, 190], [128, 190]]) {
      await s.zooms(`x${x}z${z}`, [28], x, z);
    }
  },

  async combat(s) {
    await s.call('loadScenario', 'combat_ui_stress');
    await s.shot('start');
    await s.call('selectOwnedUnits');
    await s.shot('selected');
    await s.call('issueMoveSelected', 128, 128);
    const [spot] = await s.crowdedSpots();
    for (let i = 0; i < 4; i++) {
      await s.call('setZoom', 26, spot.x, spot.z);
      await s.shot(`march${i}`, 25);
    }
    await s.zooms('march', [14, 46, 54, 70, 110], spot.x, spot.z);
    await s.call('setPaused', true);
    await s.shot('paused', 10);
  },

  async ambush(s) {
    await s.call('loadScenario', 'forest_garrison_ambush');
    const [spot] = await s.crowdedSpots();
    await s.call('setZoom', 24, spot.x, spot.z);
    for (let i = 0; i < 6; i++) await s.shot(`fight${i}`, 30);
    await s.zooms('fog', [60, 120], spot.x, spot.z);
  },

  async tools(s) {
    await s.call('loadScenario', 'opening_build');
    await s.call('selectOwnedUnits');
    await s.shot('start');
    const { cameraTargetX: x, cameraTargetZ: z } = await s.call('getStatus');
    const near = await s.screenOf(x + 9, z + 4);
    const far = await s.screenOf(x - 9, z - 5);
    await s.page.keyboard.press('KeyB');
    await s.page.mouse.move(...near);
    await s.shot('ghost');
    await s.page.mouse.click(...near);
    for (let i = 0; i < 3; i++) await s.shot(`build${i}`, 60);
    for (const [i, kind] of ['attack', 'defend', 'scrap', 'repair'].entries()) {
      await s.call('addPing', x + i * 4 - 8, z - 3, kind);
    }
    await s.page.keyboard.down('Alt');
    await s.drag(far, near);
    await s.page.mouse.up();
    await s.page.keyboard.up('Alt');
    await s.shot('pings');
    await s.shot('pings_later', 40);
    await s.call('issueMoveSelected', x - 12, z + 6);
    await s.shot('ripple', 3);
  },

  async heli(s) {
    await s.call('loadScenario', 'heli_reload_micro');
    await s.call('selectOwnedUnits');
    const [spot] = await s.crowdedSpots();
    await s.call('setZoom', 26, spot.x, spot.z);
    for (let i = 0; i < 6; i++) await s.shot(`fight${i}`, 20);
  },

  async derrick(s) {
    await s.call('loadScenario', 'oil_derrick_capture');
    const [spot] = await s.crowdedSpots();
    await s.call('setZoom', 22, spot.x, spot.z);
    for (let i = 0; i < 3; i++) await s.shot(`capture${i}`, 60);
  },
};

const CONTENT_TYPES = {
  '.html': 'text/html',
  '.js': 'text/javascript',
  '.css': 'text/css',
  '.wasm': 'application/wasm',
};

function serve(dist) {
  const server = http.createServer((req, res) => {
    const name = new URL(req.url, 'http://x').pathname;
    const file = path.join(dist, name === '/' ? 'index.html' : path.normalize(name));
    if (!fs.existsSync(file) || !fs.statSync(file).isFile()) {
      res.writeHead(404).end();
      return;
    }
    res.writeHead(200, {
      'content-type': CONTENT_TYPES[path.extname(file)] ?? 'application/octet-stream',
    });
    fs.createReadStream(file).pipe(res);
  });
  return new Promise((resolve) => {
    server.listen(0, '127.0.0.1', () => resolve(server));
  });
}

async function playScene(browser, url, scene) {
  const context = await browser.newContext({
    viewport: VIEWPORT,
    deviceScaleFactor: 1,
    serviceWorkers: 'block',
  });
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', (err) => errors.push(err.stack ?? String(err)));
  page.on('console', (msg) => {
    if (msg.type() === 'error' && !/favicon|404/.test(msg.text())) errors.push(msg.text());
  });
  try {
    await page.addInitScript(takeControl);
    await page.goto(url);
    await page.waitForFunction(() => Boolean(window.__RTS__), null, { polling: 50 });
    await page.evaluate(() => window.__RTS__.setMuted(true));
    const stage = new Stage(page, scene);
    await SCENES[scene](stage);
    if (errors.length > 0) throw new Error(`${scene}: errors in the page:\n${errors.join('\n')}`);
    return stage.shots;
  } finally {
    await context.close();
  }
}

function parseArgs() {
  const args = { dist: path.join(WEB_DIR, 'dist'), 'out-dir': defaultOutDir('render-compare') };
  for (const arg of process.argv.slice(2)) {
    const [, name, value] = /^--(dist|out-dir|base|scenes)=(.+)$/.exec(arg) ?? [];
    if (!name) throw new Error(`Unknown argument ${arg}`);
    args[name] = value;
  }
  return args;
}

/** What changed between two versions of a frame's draw calls, or null. */
function compareDraws(before, after) {
  if (before.length !== after.length) return `${before.length} draw calls became ${after.length}`;
  for (const [i, draw] of after.entries()) {
    const names = new Set([...Object.keys(before[i]), ...Object.keys(draw)]);
    const changed = [...names].filter((n) => before[i][n] !== draw[n]);
    if (changed.length > 0) {
      const shape = `${draw.instanceCount} x ${draw.count} vertices`;
      return `draw call ${i} (${shape}) has another ${changed.join(', ')}`;
    }
  }
  return null;
}

/** Runs in the page. */
async function countDifferentPixels(sources) {
  const [a, b] = await Promise.all(
    sources.map(async (src) => {
      const image = new Image();
      image.src = src;
      await image.decode();
      const canvas = new OffscreenCanvas(image.width, image.height);
      const context = canvas.getContext('2d');
      context.drawImage(image, 0, 0);
      return new Uint32Array(context.getImageData(0, 0, image.width, image.height).data.buffer);
    })
  );
  let different = 0;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) different++;
  return different;
}

const dataUrl = (png) => `data:image/png;base64,${png.toString('base64')}`;

/** Prints what differs from the results in `baseDir`, and returns how many shots do. */
async function compareWith(baseDir, shots, page) {
  let failures = 0;
  for (const { name, png, draws } of shots) {
    const problems = [];
    if (!fs.existsSync(path.join(baseDir, `${name}.png`))) {
      problems.push('is new');
    } else {
      const baseDraws = JSON.parse(fs.readFileSync(path.join(baseDir, `${name}.json`), 'utf8'));
      const change = compareDraws(baseDraws, draws);
      if (change) problems.push(change);
      const basePng = fs.readFileSync(path.join(baseDir, `${name}.png`));
      if (!png.equals(basePng)) {
        const pixels = await page.evaluate(countDifferentPixels, [dataUrl(basePng), dataUrl(png)]);
        if (pixels > MAX_RANDOM_PIXELS) problems.push(`${pixels} pixels differ`);
      }
    }
    if (problems.length > 0) {
      failures++;
      console.log(`DIFFERENT ${name}: ${problems.join('; ')}`);
    }
  }
  return failures;
}

async function main() {
  const args = parseArgs();
  const outDir = args['out-dir'];
  const waiting = args.scenes?.split(',') ?? Object.keys(SCENES);
  fs.mkdirSync(outDir, { recursive: true });
  const server = await serve(path.resolve(args.dist));
  const url = `http://127.0.0.1:${server.address().port}/`;
  let shotCount = 0;
  let failures = 0;

  const playWaiting = async () => {
    // Pages of one browser would take turns drawing.
    const browser = await launchPlaytestBrowser();
    try {
      const comparer = await browser.newPage();
      for (let scene = waiting.shift(); scene; scene = waiting.shift()) {
        const started = Date.now();
        const shots = await playScene(browser, url, scene);
        for (const { name, png, draws } of shots) {
          fs.writeFileSync(path.join(outDir, `${name}.png`), png);
          fs.writeFileSync(path.join(outDir, `${name}.json`), JSON.stringify(draws));
        }
        shotCount += shots.length;
        if (args.base) failures += await compareWith(args.base, shots, comparer);
        const seconds = ((Date.now() - started) / 1000).toFixed(0);
        console.log(`${scene}: ${shots.length} shots in ${seconds} s`);
      }
    } finally {
      await browser.close();
    }
  };
  try {
    await Promise.all(Array.from({ length: BROWSERS }, playWaiting));
  } finally {
    server.close();
  }
  if (args.base) console.log(`${failures} of ${shotCount} shots differ from ${args.base}`);
  else console.log(`${shotCount} shots in ${outDir}`);
  process.exit(failures > 0 ? 1 : 0);
}

await main();
