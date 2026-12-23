// Urban Desert, Farmland for any team count and size, and MAPS: every shipped layout by map, team count and size.
(function (g) {
  const { seed, rnd, rot, road, placer, spots, polar, DERRICKS, sized, inMap } = g.kit;
  const H = Math.hypot, PI = Math.PI, BLOCK = 32;
  const BASE_R = { 2: 117.7, 3: 92.2, 4: 115.9 };
  const group = (n) => [...Array(n)].map((_, i) => (i ? rot((i * 2 * PI) / n) : (p) => p));
  const baseAngle = (n) => (n === 3 ? -PI / 2 : PI);
  const empty = (bases) => ({ bases, cliffs: [], forests: [], rivers: [], bridges: [], roads: [], civ: [], fields: [] });
  const shuffled = (a) => a.map((v) => [rnd(), v]).sort((x, y) => x[0] - y[0]).map((e) => e[1]);
  const orbit = (G, p) => G.map((T) => T(p));
  const apart = (list, orb, gap) =>
    !orb.some((q, i) => orb.some((r, j) => j > i && H(q[0] - r[0], q[1] - r[1]) < gap) || list.some((f) => H(q[0] - f[0], q[1] - f[1]) < gap));

  // ---------- Urban Desert
  // Streets every 32 tiles, every second one an avenue. Two and four teams share a square grid. Three teams
  // get a ring city instead: a square grid cannot look the same from three sides, a hexagonal one can.
  function city(n, N) {
    const s = sized(N), original = n === 2 && N === 256, half = N / 2, G = group(n);
    seed(original ? 77 : 77 + n * 1000 + N);
    const bases = G.map((T) => T(polar(BASE_R[n] * s, baseAngle(n)))), o = empty(bases);
    const zone = s > 1 ? s ** 0.7 : s, TOWERS = 72 * zone, BLOCKS = 104 * zone;
    const nearHill = (p, r) => o.hills.some((h) => H(p[0] - h.p[0], p[1] - h.p[1]) < r);
    const nearBase = (p, r) => bases.some((b) => H(p[0] - b[0], p[1] - b[1]) < r);
    o.squares = [];
    o.squareAngles = [];

    // Draws a street along f(t), leaving out hills and bases. Ends that stop short of a hill go back to the
    // last crossing. Avenues only stop for a hill or base standing right on them.
    const line = (f, avenue, t0, t1) => {
      const ts = [t0];
      for (let t = Math.floor(t0) + 1; t < t1; t++) ts.push(t);
      ts.push(t1);
      const reach = avenue && !ts.some((t) => nearHill(f(t), 14) || nearBase(f(t), 14)) ? 0 : 26.95;
      const why = (t) => (!inMap(f(t), 0.9) ? 'edge' : nearHill(f(t), reach) ? 'hill' : nearBase(f(t), reach) ? 'base' : '');
      for (let i = 0; i < ts.length; i++) {
        if (why(ts[i])) continue;
        let j = i;
        while (j + 1 < ts.length && !why(ts[j + 1])) j++;
        let [a, b] = [ts[i], ts[j]];
        if (i > 0 && why(ts[i - 1]) === 'hill') a = Math.ceil(a / BLOCK) * BLOCK;
        if (j + 1 < ts.length && why(ts[j + 1]) === 'hill') b = Math.floor(b / BLOCK) * BLOCK;
        const stub = (i > 0 && why(ts[i - 1]) === 'base') || (j + 1 < ts.length && why(ts[j + 1]) === 'base') ? 19 : 8;
        if (b - a > stub) o.roads.push(road([f(a), f(b)], avenue ? 4.6 : 2.6, avenue ? 'avenue' : 'street'));
        i = j;
      }
    };
    const addHill = (p, dir, length, width, kind) => {
      o.hills.push({ p, dir });
      o.cliffs.push({ T: (q) => q, u: p[0], v: p[1], rx: 19, rz: 19, a: 0, ramp: Math.atan2(dir[1], dir[0]), h: 3.8 });
      const at = (d) => [p[0] + dir[0] * d, p[1] + dir[1] * d];
      return () => o.roads.push(road([at(6), at(length)], width, kind));
    };
    o.hills = [];
    const ramps = [];
    // Hill distance from the centre where neighbouring teams meet, on a crossing
    const outer = { 192: 64, 256: 96, 320: 96, 384: 128 }[N];

    // Blocks of one team's share of the city, as { p: centre, at: block coordinates -> map, angle }
    let blocks = [];
    if (n === 3) {
      const tan = Math.tan(PI / 6), side = (j) => {
        const e = polar(1, -PI / 2 + (j * PI) / 3);
        return (a, c) => [a * e[0] - c * e[1], a * e[1] + c * e[0]];
      };
      for (const j of [1, 3, 5]) ramps.push(addHill(side(j)(outer, 0), side(j)(-1, 0), BLOCK, 2.6, 'street'));
      const far = half * Math.SQRT2; // to the corners of the map
      for (let j = 0; j < 6; j++) {
        const f = side(j);
        for (let a = BLOCK; a < far; a += BLOCK) line((t) => f(a, t), a % 64 === 0, -a * tan, a * tan);
        for (let c = 0; c * 1.8 < far; c += BLOCK)
          for (const q of c ? [c, -c] : [0])
            line((t) => f(t, q), false, Math.max(BLOCK, Math.ceil(c / tan / BLOCK) * BLOCK), Math.ceil(far));
        const corner = polar(1, -PI / 3 + (j * PI) / 3);
        line((t) => [corner[0] * t, corner[1] * t], true, BLOCK / Math.cos(PI / 6), Math.ceil(far));
        if (j < 2)
          for (let a = 48; a < far; a += BLOCK)
            for (let c = 16; c + 8 < (a - 6) * tan; c += BLOCK)
              for (const q of [c, -c])
                blocks.push({ p: f(a, q), angle: -PI / 2 + (j * PI) / 3, at: (x, z) => f(a + x, q + z), jog: [0, 0] });
      }
      o.squares.push([0, 0]);
      o.squareAngles.push(-PI / 2);
    } else {
      const w = (x, z) => g.toUV(half + x, half + z), dir = (x, z) => w(x, z).map((v) => v / H(x, z));
      if (n === 2) {
        for (const k of [1, -1]) ramps.push(addHill(w(32 * k, 32 * k), dir(k, k), 45, 2.6, 'street'));
        if (N === 384) for (const k of [1, -1]) ramps.push(addHill(w(96 * k, 96 * k), dir(-k, -k), 45, 2.6, 'street'));
      } else
        for (const [x, z] of [[0, 1], [1, 0], [0, -1], [-1, 0]])
          ramps.push(addHill(w(x * outer, z * outer), dir(-x, -z), BLOCK, 4.6, 'avenue'));
      const lines = [];
      for (let c = -half + BLOCK; c < half; c += BLOCK) lines.push(c);
      for (const avenue of [true, false])
        for (const c of lines.filter((c) => (c % 64 === 0) === avenue)) {
          line((t) => w(c, t), avenue, 1 - half, half - 1);
          line((t) => w(t, c), avenue, 1 - half, half - 1);
        }
      const parity = (x) => (((x % 64) + 64) % 64 === 16 ? 1 : -1);
      for (let x = 16 - half; x < half; x += BLOCK)
        for (let z = 16 - half; z < half; z += BLOCK)
          if (n === 2 ? z > 0 : x > 0 && z > 0)
            blocks.push({ p: w(x, z), angle: null, key: `${x},${z}`, at: (a, b) => w(x + a, z + b), jog: [parity(x), parity(z)] });
    }
    for (const addRamp of ramps) addRamp();

    let paving = false;
    o.keep = (q) =>
      o.hills.some((h) => {
        const x = q[0] - h.p[0], y = q[1] - h.p[1], along = x * h.dir[0] + y * h.dir[1];
        return along > 0 && along < 44 && Math.abs(x * h.dir[1] - y * h.dir[0]) < 6 + along * 0.35;
      }) || (!paving && !original && o.squares.some((p) => H(p[0] - q[0], p[1] - q[1]) < 19.5));
    const put = placer(o, G);
    const derrick = (p) => {
      paving = true;
      const placed = put('D', p);
      paving = false;
      return placed;
    };

    const derrickYards = new Set(), squares = new Set();
    const addSquare = (b) => {
      squares.add(b);
      for (const [i, p] of orbit(G, b.p).entries()) {
        if (!inMap(p, 15.5)) continue; // a third turn can carry a square near the edge off the map
        o.squares.push(p);
        o.squareAngles.push(b.angle === null ? null : b.angle + (i * 2 * PI) / n);
      }
    };
    if (original) {
      const block = (x, z) => blocks.find((b) => b.key === (z > 0 ? `${x},${z}` : `${-x},${-z}`));
      const w = (x, z) => g.toUV(half + x, half + z);
      for (const [x, z] of [[48, -16], [16, 80], [-80, -48], [-112, -16]]) {
        derrick(H(x, z) < 60 ? w(x - 6.5, z + 6.5) : w(x, z));
        if (H(x, z) > 60) derrickYards.add(block(x, z));
      }
      const listed = [[-48, 16], [80, 48], [16, -80], [48, 112], [112, 16]].map(([x, z]) => block(x, z));
      for (const b of blocks) if (listed.includes(b)) addSquare(b);
    } else {
      const derricks = n === 3 && N === 192 ? 1 : DERRICKS[N][n] + 1, taken = o.squares.slice();
      let wanted = Math.max(derricks, Math.round((10 * s * s) / n)), left = derricks;
      const yards = Math.floor(derricks / 2);
      // Small cities have few open blocks, so there the hill between two teams holds a derrick
      if (N === 192 ? n > 2 : n === 3 && N === 256) {
        const { p, dir } = o.hills[0];
        if (!derrick([p[0] - dir[0] * 3, p[1] - dir[1] * 3])) throw Error('no room on the hill');
        left--;
      }
      const order = shuffled(blocks);
      // Well spread out if possible, closer together on small maps
      for (const [keepOut, gap, b] of [[42, 44], [36, 44], [32, 31]].flatMap((r) => order.map((b) => [...r, b]))) {
        const orb = orbit(G, b.p);
        if (!inMap(b.p, 15) || nearHill(b.p, keepOut) || nearBase(b.p, keepOut) || !apart(taken, orb, gap)) continue;
        if (left === 0 && (wanted === 0 || gap < 44)) break;
        if (left > 0 && !derrick(b.p)) continue;
        if (left > 0 && left <= yards) derrickYards.add(b);
        else if (wanted > 0) addSquare(b), wanted--;
        else continue;
        left = Math.max(0, left - 1);
        taken.push(...orb);
      }
      if (left) throw Error('too few derricks');
      if (n === 3) for (const j of [0, 1]) put('T', polar(21.5, -PI / 2 + (j * PI) / 3));
    }

    for (const b of blocks) {
      if (squares.has(b)) continue;
      const fill = (kind, x, z) => put(kind, b.at(x, z), { loose: n === 3 });
      if (derrickYards.has(b)) {
        for (const x of [-8.5, 8.5]) for (const z of [-8.5, 8.5]) fill('S', x, z);
        continue;
      }
      const d = H(...b.p), [jx, jz] = b.jog;
      if (d < TOWERS) {
        const m = rnd() < 0.5 ? 1 : -1;
        fill('T', jx - 4.75, jz - 4.75 * m);
        fill('T', jx + 4.75, jz + 4.75 * m);
        for (const q of [-1, 1])
          fill('M', 6.4 * q, -6.4 * q * m) || fill('L', 6.4 * q, -6.4 * q * m) || fill('S', 7.4 * q, -7.4 * q * m);
        if (nearHill(b.p, 24)) for (let i = 0; i < 30; i++) fill(i < 12 ? 'L' : 'S', rnd(-9, 9), rnd(-9, 9));
      } else if (d < BLOCKS) {
        for (const x of [-5.8, 5.8])
          for (const z of [-5.8, 5.8]) fill(rnd() < 0.6 ? 'M' : 'L', x, z) || fill('S', x * 1.2, z * 1.2);
      } else
        for (const x of [-7.6, 0, 7.6])
          for (const z of [-7.6, 0, 7.6])
            if ((x || z) && rnd() < 0.96) fill(rnd() < 0.3 ? 'L' : 'S', x + rnd(-0.5, 0.5), z + rnd(-0.5, 0.5));
    }
    // The engine holds 1,024 buildings and a full lobby needs its share, hence the cap.
    // The ring city has wedges beside its radial avenues that hold no whole block
    if (n === 3)
      for (let i = 0; i < 4000 * s * s && o.civ.length < 540; i++) {
        const p = polar(half * 1.42 * Math.sqrt(rnd()), -PI / 2 + rnd(-PI / 3, PI / 3)), d = H(...p), k = rnd();
        put(d < TOWERS ? (k < 0.4 ? 'M' : k < 0.8 ? 'L' : 'S') : d < BLOCKS ? (k < 0.5 ? 'L' : 'S') : 'S', p, { loose: true, gap: 3.4 }); // a Tank fits between them
      }
    return { id: original ? 'city' : `city${n}`, size: N, name: 'Urban Desert', G, bases, o, biome: 'city' };
  }

  // ---------- Farmland, except the hand-placed medium map for two teams
  function farm(n, N) {
    if (n === 2 && N === 256) return g.farm();
    const s = sized(N), G = group(n), b0 = baseAngle(n), h = PI / n, corner = 181 * s;
    seed(19 + n * 1000 + N);
    const at = (r, a) => polar(r * s, b0 + a), br = BASE_R[n];
    const bases = G.map((T) => T(at(br, 0))), o = empty(bases);
    const lane = (points, w) => G.forEach((T) => o.roads.push(road(points, w, 'dirt', T)));
    const reach = (a) => corner / (Math.abs(Math.cos(b0 + a)) + Math.abs(Math.sin(b0 + a))) / s;
    // Every base to the centre, to both neighbours, and lanes from there to the map edge
    lane([at(br, 0), at(br * 0.72, 0.13), at(br * 0.45, -0.12), at(br * 0.2, 0.2), [0, 0]], 3.4);
    const mid = n === 2 ? 74.3 : n === 3 ? 78 : 88;
    lane([at(br, 0), at((br + mid) * 0.52, h * 0.35), at(mid, h), at((br + mid) * 0.5, h * 1.62), at(br, h * 2)], 2.8);
    lane([at(mid, h), at((mid + reach(h)) / 2, h * 0.94), at(reach(h) * 0.985, h)], 2.4);
    if (s > 1) lane([at(br * 0.45, -0.12), at(br * 0.42, h * 0.6), at(br * 0.5, h * 1.3), at(br * 0.45, 2 * h - 0.12)], 2.4);

    const random = (m) => { for (;;) { const p = [rnd(-corner, corner), rnd(-corner, corner)]; if (inMap(p, m)) return p; } };
    const per = (count) => Math.max(1, Math.round((count * s * s) / n));
    const place = (count, tries, make) => { for (let i = 0, c = 0; i < tries && c < count; i++) if (make(c)) c++; };

    const lakes = [];
    place(per(6), 5000, (c) => {
      const p = random(20), a = rnd(2 * PI), w = c % 3 === 0 ? rnd(9, 11) : rnd(6, 8), len = w * rnd(0.9, 1.5);
      const point = (t, side, half) => [p[0] + Math.cos(a) * t - Math.sin(a) * side, p[1] + Math.sin(a) * t + Math.cos(a) * side, half];
      const lake = g.smooth([point(-len, 0, w * 0.55), point(-len * 0.3, 2, w), point(len * 0.5, -1, w), point(len * 1.2, 1, w * 0.6)]);
      if (!apart(lakes, orbit(G, p), 52) || lake.some((q) => g.roadD(o, q) < q[2] + 4 || g.baseD(o, q) < q[2] + 34)) return false;
      lakes.push(...orbit(G, p));
      for (const T of G) o.rivers.push(lake.map((q) => [...T(q), q[2]]));
      return true;
    });

    const put = placer(o, G);
    const pumps = spots(o, G, DERRICKS[N][n], (p) => g.riverSdf(o, p) > 7 && g.baseD(o, p) > 42 && g.baseD(o, p) < 105 && g.roadD(o, p) > 8, 38);
    for (const p of pumps) if (!put('D', p)) throw Error('no room for a derrick');
    const farms = [];
    place(per(12), 3000, (c) => {
      const p = random(16), orb = orbit(G, p), d = g.roadD(o, p);
      if (d > 26 || !apart(farms, orb, 32) || !put('L', p)) return false;
      farms.push(...orb);
      put('S', [p[0] + 8, p[1] + 4]);
      put('S', [p[0] - 4, p[1] - 9]);
      if (c % 2) put('S', [p[0] + 4, p[1] + 10]);
      return true;
    });
    place(per(18), 3000, () => put('S', random(8)));

    const woods = [];
    place(per(20), 6000, () => {
      const p = random(4), orb = orbit(G, p), r = rnd(6.5, 12);
      if (!apart([], orb, r * 2 + 10) || woods.some((f) => H(f[0] - p[0], f[1] - p[1]) < f[2] + r + 12)) return false;
      if (g.baseD(o, p) < 30 + r || o.civ.some((b) => H(b.p[0] - p[0], b.p[1] - p[1]) < r + 4) || g.riverSdf(o, p) < r) return false;
      orb.forEach((q, j) => woods.push([...q, r, (-j * 2 * PI) / n]));
      return true;
    });
    const nearCiv = (p, d) => o.civ.some((b) => Math.abs(p[0] - b.p[0]) < d && Math.abs(p[1] - b.p[1]) < d);
    o.forestFn = (p) => {
      const f = woods.find((f) => H(p[0] - f[0], p[1] - f[1]) < f[2] * 1.3);
      if (!f || g.baseD(o, p) < 27 || g.roadD(o, p) < 5 || g.riverSdf(o, p) < 2.3 || nearCiv(p, 6)) return false;
      const x = p[0] - f[0], y = p[1] - f[1], a = Math.atan2(y, x) + f[3];
      return H(x, y) < f[2] * (1 + 0.16 * Math.sin(3 * a + f[2]) + 0.1 * Math.cos(5 * a));
    };

    const inField = (f, p, m) => {
      const x = p[0] - f[0], y = p[1] - f[1], c = Math.cos(f[4]), k = Math.sin(f[4]);
      return Math.abs(x * c + y * k) < f[2] * 0.8 + m && Math.abs(-x * k + y * c) < f[3] * 0.82 + m;
    };
    const clear = (p) => g.baseD(o, p) >= 27 && g.roadD(o, p) >= 4.4 && g.riverSdf(o, p) >= 4 && !nearCiv(p, 5) && !o.forestFn(p);
    place(per(38), 5000, (c) => {
      const p = random(2), f = [...p, rnd(14, 25), rnd(10, 16), rnd(-PI / 2, PI / 2), (c % 5) % 2 ? 'corn' : 'grain'];
      const samples = [];
      for (let x = -1; x <= 1; x += 0.25)
        for (let y = -1; y <= 1; y += 0.25) {
          const a = x * f[2] * 0.8, b = y * f[3] * 0.82;
          samples.push([p[0] + a * Math.cos(f[4]) - b * Math.sin(f[4]), p[1] + a * Math.sin(f[4]) + b * Math.cos(f[4])]);
        }
      const orb = G.map((T, j) => [...T(p), f[2], f[3], f[4] + (j * 2 * PI) / n, f[5]]);
      if (samples.some((q) => o.fields.some((e) => inField(e, q, 4)) || orb.some((e, j) => j && inField(e, q, 4)))) return false;
      if (samples.filter((q) => inMap(q, 0) && clear(q)).length < samples.length * 0.72) return false;
      o.fields.push(...orb);
      return true;
    });
    o.crop = (p) => {
      const f = o.fields.find((f) => inField(f, p, 0));
      return f && clear(p) ? [f[5], 0] : null;
    };
    return { id: `farm${n}`, size: N, name: 'Farmland', G, bases, o, biome: 'temp' };
  }

  g.LAYOUTS.push(city(2, 256));
  g.MAPS = [192, 256, 320, 384].flatMap((N) =>
    [2, 3, 4].flatMap((n) =>
      [['alpine_village', g.alpine], ['urban_desert', city], ['farmland', farm]].map(([map, make]) => ({
        file: `${map}_${n}t_${N}`, teams: n, size: N, make: () => make(n, N),
      }))
    )
  );
  g.kit.sized(256);
})(typeof window === 'undefined' ? globalThis : window);
