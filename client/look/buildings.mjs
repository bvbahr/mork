// The look study's buildings (task/look-study, never merged): homes, utility and military ones, two or more of each,
// and a few pieces to dress a yard with. Each is made the way the game would hold it: `blocks` lays foundation, walls,
// floors and openings on the world's half-metre grid, and everything else (roofs, porches, frames, doors, pipes,
// railings, signs, sandbags) is a model fastened to them. A building's entrance looks toward +z.
import {
  STATIC, pose, sub, add, scale, dot, cross, unit, random, mean, blend, facing, seed, stuff, toward, facet, sheet,
  loft, hull, moved, block, finish, stance, carry, ghost, vertices, poses,
} from './modelling.mjs';

const lerp = (a, b, k) => a + (b - a) * k;
const between = (a, b) => a + (b - a) * random();
const pick = ([a, b]) => a + Math.floor(random() * (b - a + 1));
/** Evenly spread: `n` numbers from `a` to `b`. */
const spread = (a, b, n) => Array.from({ length: n }, (_, i) => (n === 1 ? (a + b) / 2 : lerp(a, b, i / (n - 1))));

// --- What things are made of. ---

const low = (clean, foul, most = 0.8, least = 0.05) => (at) => Math.max(least, most * toward(1, clean, foul)(at));
const timber = stuff(0x6f6251, { shift: 0.17, dirt: 0x463c30, soiled: () => 0.2 });
const bleached = stuff(0x8d8470, { shift: 0.13, dirt: 0x5f5646, soiled: () => 0.2 });
const boarding = stuff(0x7f6b4f, { shift: 0.2, dirt: 0x54483a, soiled: () => 0.3 });
const dark = stuff(0x1c1916, { shift: 0.1 });
const deck = stuff(0x352c24, { shift: 0.12 });
const iron = stuff(0x4c4b47, { shift: 0.15, dirt: 0x5f4132, soiled: () => 0.3 });
const rust = stuff(0x6f4a37, { shift: 0.2, dirt: 0x49342a, soiled: () => 0.3 });
const tin = stuff(0x7d827e, { shift: 0.06, dirt: 0x74513e, soiled: () => 0.13 });
const concrete = stuff(0x8b887d, { shift: 0.07, dirt: 0x5f594c, soiled: low(1.3, 0, 0.7, 0.07) });
const brick = stuff(0x71503f, { shift: 0.17, dirt: 0x54403a, soiled: () => 0.25 });
const plaster = stuff(0xaba189, { shift: 0.065, dirt: 0x81765f, soiled: low(2.4, 0.6, 0.75, 0.10) });
const stone = stuff(0x706d65, { shift: 0.17, dirt: 0x4c473b, soiled: low(1.0, -0.2) });
const stain = stuff(0x857a65, { shift: 0.05 });
const damp = stuff(0x5f5a49, { shift: 0.08 });
const yellow = stuff(0xb48d2f, { shift: 0.10, dirt: 0x6b5636, soiled: () => 0.12 });
const black = stuff(0x24211e, { shift: 0.10 });
const red = stuff(0x8c4437, { shift: 0.10, dirt: 0x6e4a3c, soiled: () => 0.15 });
const white = stuff(0xa9a392, { shift: 0.08, dirt: 0x7a705d, soiled: () => 0.2 });
const canvas = stuff(0x807558, { shift: 0.13, dirt: 0x5b523d, soiled: low(0.6, 0, 0.6, 0.1) });
const earth = stuff(0x5f5641, { shift: 0.12 });
const slate = stuff(0x4d5054, { shift: 0.13, dirt: 0x5c5a45, soiled: () => 0.18 });
const teal = stuff(0x50706c, { shift: 0.12, dirt: 0x7b7563, soiled: () => 0.25 });

// --- What the game would hold as blocks. ---

const GRID = 0.5;
/** Which way each side looks: its axis, which way along it, and the turn that takes +z there. */
const SIDES = { '+z': [2, 1, 0], '+x': [0, 1, 90], '-z': [2, -1, 180], '-x': [0, -1, -90] };
/** A kind of block. Its faces are drawn as panels of `run` cells along a course of `course` cells, or `upright`: one
    cell wide and `run` high. A panel's corners slide along the wall by up to `slide`, the wall's own go in by `chip`. */
const kind = (paint, { run = [2, 5], course = [1, 2], upright = false, slide = 0.07, chip = 0.09 } = {}) => ({ paint, run, course, upright, slide, chip });

/** Where the world holds a building's walls as real blocks, its model is `bare`: everything but them. */
let bare = false;
/** When set, the farmhouse's roof is blocks and its model drops the roof, gables and gutter: `'steps'`, `'slants'`, or
    `'slates'`, the same slants with the study's plaster and boards on the walls' and gables' own blocks beneath them. */
let roofMode = null;
/** What the last building's `lay` held, for the world's blocks (walls.mjs). */
let laid;

/** An empty building ground. Ranges are [from, to] in metres and must lie on the grid. */
function blocks() {
  const cells = new Map(), rooms = [], marks = [], lights = [];
  const key = ([i, j, k]) => ((i + 64) * 128 + j + 64) * 128 + k + 64;
  const cell = (n) => [(n >> 14) - 64, (n >> 7 & 127) - 64, (n & 127) - 64];
  const step = (v) => {
    if (Math.abs(Math.round(v / GRID) * GRID - v) > 1e-6) throw new Error(`${v} m is off the half-metre grid`);
    return Math.round(v / GRID);
  };
  const each = (ranges, act) => {
    const [[x0, x1], [y0, y1], [z0, z1]] = ranges.map((range) => range.map(step));
    for (let j = y0; j < y1; j++) for (let k = z0; k < z1; k++) for (let i = x0; i < x1; i++) act(key([i, j, k]));
  };
  const fill = (of, ...ranges) => each(ranges, (n) => cells.set(n, of));
  const clear = (...ranges) => each(ranges, (n) => cells.delete(n));
  /** Four walls, half a metre thick. */
  const ring = (of, [x0, x1], y, [z0, z1]) => {
    fill(of, [x0, x1], y, [z0, z0 + GRID]); fill(of, [x0, x1], y, [z1 - GRID, z1]);
    fill(of, [x0, x0 + GRID], y, [z0, z1]); fill(of, [x1 - GRID, x1], y, [z0, z1]);
  };
  /** Says that the air there is indoors: its walls and floor are painted so, and dark away from the openings. */
  const inside = (x, y, z, walls, floor) => rooms.push({ ranges: [x, y, z], walls, floor });
  /** Cuts an opening through the wall whose outer face is at `face` on `side`, its middle `along` the wall. What is
      fitted to it (`fit`) stands in its own frame: x to the right as seen from outside, y up from its foot, z out. */
  const opening = (side, face, along, foot, wide, high, { deep = GRID, light = 1 } = {}) => {
    const [axis, sign, yaw] = SIDES[side];
    const across = [along - wide / 2, along + wide / 2], through = [face, face - sign * deep].sort((a, b) => a - b);
    clear(axis === 0 ? through : across, [foot, foot + high], axis === 0 ? across : through);
    const by = axis === 0 ? [face, foot, along] : [along, foot, face];
    if (light > 0) lights.push({ at: add(by, [0, high / 2, 0]), light });
    return { by, yaw, wide, high };
  };
  const roomAt = (at) => rooms.findIndex(({ ranges }) => ranges.every(([from, to], i) => at[i] > from - 1e-3 && at[i] < to + 1e-3));
  /** How much light comes in as far as `at`. */
  const dim = (at) => 0.10 + 0.50 * lights.reduce((most, l) => Math.max(most, l.light * Math.exp(-Math.hypot(...sub(at, l.at)) / 1.9)), 0);
  /** `paint` as it looks indoors. */
  const within = (paint) => (info) => scale(paint(info), dim(info.at));

  /** Lays `paint` on the wall at `face` of `side`, within the convex `points` [along, y]. The first of two wins. */
  const mark = (side, face, points, paint) => {
    const turn = points.reduce((sum, [a, b], i) => { const [c, d] = points[(i + 1) % points.length]; return sum + a * d - b * c; }, 0);
    marks.push({ axis: SIDES[side][0], sign: SIDES[side][1], level: step(face), points: turn > 0 ? points : [...points].reverse(), paint });
  };
  /** Where the plaster is gone: a patch about so wide and high round [along, y], its courses of brick bare and broken
      off in steps. */
  const scar = (side, face, along, y, wide, high, paint) => {
    const from = marks.length;
    const rows = Math.max(Math.round(high / 0.25), 2), tall = high / rows, lean = wide * between(0.3, 0.6) * (random() < 0.5 ? -1 : 1), at = SIDES[side][0] === 0 ? (u, v) => [face, v, u] : (u, v) => [u, v, face];
    for (let r = 0; r < rows; r++) {
      const up = (r + 0.5) / rows * 2 - 1, y0 = y - high / 2 + r * tall;
      const [from, to] = [-1, 1].map((s) => along + lean * up / 2 + s * wide / 2 * (1 - 0.5 * up * up) * between(0.6, 1.3) + (r % 2 ? 0.07 : -0.07));
      const n = Math.max(Math.round((to - from) / 0.48), 1), cuts = spread(from, to, n + 1).map((v, i) => v + (i > 0 && i < n ? (r % 2 ? 0.1 : -0.1) : 0));
      for (let i = 0; i < n; i++) {
        const colour = scale(paint({ at: at((cuts[i] + cuts[i + 1]) / 2, y0) }), between(0.92, 1.08)), slants = [i === 0, i === n - 1].map((end) => (end ? between(-0.05, 0.05) : 0));
        mark(side, face, [[cuts[i], y0], [cuts[i + 1], y0], [cuts[i + 1] + slants[1], y0 + tall], [cuts[i] + slants[0], y0 + tall]], () => colour);
      }
    }
    // A bare patch's cells are blocks of what shows there.
    for (let i = from; i < marks.length; i++) marks[i].bare = paint;
  };
  /** What fills each cell, as [at, the kind's paint]: a room's floor under it, and what a scar lays bare. */
  const filled = () => [...cells].map(([n, of]) => {
    const at = cell(n), middle = at.map((v) => (v + 0.5) * GRID), above = add(middle, [0, GRID, 0]);
    let paint = of.paint;
    if (roomAt(middle) < 0 && roomAt(above) >= 0) paint = rooms[roomAt(above)].floor;
    for (let axis = 0; axis < 3; axis++) for (const sign of [-1, 1]) {
      if (cells.has(key(at.map((v, i) => v + (i === axis ? sign : 0))))) continue;
      const level = at[axis] + (sign > 0 ? 1 : 0), [u, v] = axis === 0 ? [2, 1] : [0, 1];
      const within = ({ points }) => points.every(([a, b], i) => {
        const [c, d] = points[(i + 1) % points.length];
        return (c - a) * (middle[v] - b) - (d - b) * (middle[u] - a) >= 0;
      });
      const patch = axis === 1 ? undefined : marks.find((m) => m.bare && m.axis === axis && m.sign === sign && m.level === level && within(m));
      if (patch) paint = patch.bare;
    }
    return [at, paint];
  });
  /** What water left, running down from `top` in two tongues. */
  const streak = (side, face, along, top, wide, long, paint = stain) => {
    for (const [from, to, share] of [[-0.5, between(-0.1, 0.15), between(0.55, 1)], [between(0.12, 0.2), 0.5, between(0.55, 1)]]) {
      mark(side, face, [[along + from * wide, top], [along + to * wide, top], [along + lerp(from, to, 0.8) * wide, top - long * share], [along + lerp(from, to, 0.25) * wide, top - long * share * between(0.86, 1)]], paint);
    }
  };

  /** Draws the blocks: each side of the walls in panels of a slightly different tone. */
  const lay = () => {
    laid = filled();
    const planes = new Map(), courses = new Map();
    for (const [n, of] of cells) {
      const at = cell(n);
      for (let axis = 0; axis < 3; axis++) for (const sign of [-1, 1]) {
        const beside = at.map((v, i) => v + (i === axis ? sign : 0));
        if (cells.has(key(beside))) continue;
        if (!courses.has(of)) courses.set(of, new Set());
        const level = at[axis] + (sign > 0 ? 1 : 0), room = roomAt(beside.map((v) => (v + 0.5) * GRID));
        const id = [axis, sign, level, [...courses.keys()].indexOf(of), room].join();
        if (!planes.has(id)) planes.set(id, { axis, sign, level, of, room, faces: [] });
        const [u, v] = axis === 0 ? [2, 1] : axis === 1 ? [0, 2] : [0, 1];
        planes.get(id).faces.push([at[u], at[v]]);
      }
    }
    // Where each kind's courses begin, the same all round the building.
    for (const [of, starts] of courses) for (let y = -2; y < 40; y += pick(of.course)) starts.add(y);

    const nodes = new Map(), panels = [];
    /** A corner of the grid as drawn: slid along the wall it is on, chipped inward where walls meet. */
    const node = (at) => {
      if (nodes.has(key(at))) return nodes.get(key(at));
      const around = [], toSolid = [0, 0, 0], same = [true, true, true];
      let of;
      for (let c = 0; c < 8; c++) {
        const off = [c & 1, c >> 1 & 1, c >> 2 & 1];
        const here = cells.get(key(at.map((v, i) => v + off[i] - 1)));
        around.push(here !== undefined);
        if (here !== undefined) { of ??= here; off.forEach((v, i) => { toSolid[i] += v * 2 - 1; }); }
      }
      for (let c = 0; c < 8; c++) for (let i = 0; i < 3; i++) if (around[c] !== around[c ^ 1 << i]) same[i] = false;
      const count = around.filter(Boolean).length, bends = same.filter((s) => !s).length;
      const broken = random(), chip = of.chip * (broken < 0.22 ? between(0.6, 1) : 0.15 * random());
      const p = at.map((v, i) => {
        if (same[i]) return v * GRID + of.slide * (2 * random() - 1);
        if (bends === 1) return v * GRID + 0.018 * (2 * random() - 1);
        return v * GRID + (bends === 2 && count === 2 || count === 1 ? Math.sign(toSolid[i]) * chip : 0);
      });
      nodes.set(key(at), { at, p });
      return nodes.get(key(at));
    };
    for (const { axis, sign, level, of, room, faces } of planes.values()) {
      const free = new Set(faces.map(([u, v]) => u * 256 + v)), starts = courses.get(of), upright = of.upright && axis !== 1 && room < 0;
      for (const [u0, v0] of faces.sort((a, b) => a[1] - b[1] || a[0] - b[0])) {
        if (!free.has(u0 * 256 + v0)) continue;
        let long = pick(of.run), tall = 1;
        if (room >= 0) [long, tall] = [pick([4, 7]), 4];
        else if (axis === 1) [long, tall] = [pick([3, 6]), pick([3, 6])];
        else if (upright) [long, tall] = [1, pick(of.run)];
        else while (!starts.has(v0 + tall)) tall++;
        let wide = 1, high = 1;
        while (wide < long && free.has((u0 + wide) * 256 + v0)) wide++;
        while (high < tall && Array.from({ length: wide }, (_, i) => free.has((u0 + i) * 256 + v0 + high)).every(Boolean)) high++;
        for (let u = 0; u < wide; u++) for (let v = 0; v < high; v++) free.delete((u0 + u) * 256 + v0 + v);
        const corner = (u, v) => node(axis === 0 ? [level, v, u] : axis === 1 ? [u, level, v] : [u, v, level]);
        const corners = [corner(u0, v0), corner(u0 + wide, v0), corner(u0 + wide, v0 + high), corner(u0, v0 + high)];
        if (facing(corners.map((c) => c.at))[axis] * sign < 0) corners.reverse();
        panels.push({ axis, sign, level, of, room, corners });
      }
    }
    // A corner on another panel's edge stays on that edge as drawn, so that no crack opens.
    const ties = panels.flatMap(({ corners }) => corners.flatMap((a, i) => {
      const b = corners[(i + 1) % 4], t = a.at.findIndex((v, k) => v !== b.at[k]), way = Math.sign(b.at[t] - a.at[t]), found = [];
      for (let v = a.at[t] + way; v !== b.at[t]; v += way) {
        const on = nodes.get(key(a.at.map((w, k) => (k === t ? v : w))));
        if (on !== undefined) found.push({ on, a, b, t });
      }
      return found;
    }));
    for (let i = 0; i < 40; i++) for (const { on, a, b, t } of ties) {
      const along = on.p[t];
      on.p = blend(a.p, b.p, (along - a.p[t]) / (b.p[t] - a.p[t]));
      on.p[t] = along;
    }

    for (const { axis, sign, level, of, room, corners } of panels) {
      const quad = corners.map((c) => c.p), n = unit(facing(quad)), at = mean(quad);
      const paint = room < 0 ? of.paint : within(n[1] > 0.5 ? rooms[room].floor : rooms[room].walls);
      const colour = paint({ at, n }), [u, v] = axis === 0 ? [2, 1] : axis === 1 ? [0, 2] : [0, 1];
      const over = marks.filter((m) => m.axis === axis && m.sign === sign && m.level === level && room < 0
        && [[u, 0], [v, 1]].every(([k, j]) => Math.max(...m.points.map((q) => q[j])) > Math.min(...quad.map((q) => q[k])) && Math.min(...m.points.map((q) => q[j])) < Math.max(...quad.map((q) => q[k]))));
      const flat = Math.abs(dot(n, sub(quad[2], quad[0]))) + Math.abs(dot(n, sub(quad[1], quad[0]))) < 0.004;
      // The wall itself is a ghost in a bare model; what water left on it stays, just off it.
      const wall = (points, c) => { const put = () => facet(points, STATIC, c, 0, false); if (bare) ghost(put); else put(); };
      // A bare model's walls are still cut as the study cuts them, so that everything after them is painted as there;
      // what is left on them lies just off the blocks' own flat faces.
      const lifted = (p) => p.map((w, k) => (k === axis ? level * GRID + 0.004 * sign : w));
      const mark = (points, c, patch) => { if (bare && patch) return; facet(bare ? points.map(lifted) : points, STATIC, c, 0, false); };
      if (flat && over.length === 0) { wall(quad, colour); continue; }
      const cut = random() < 0.5 ? [[0, 1, 2], [0, 2, 3]] : [[0, 1, 3], [1, 2, 3]];
      cut.forEach((of3, half) => {
        let left = [of3.map((i) => quad[i])];
        const own = scale(colour, half ? between(0.95, 1.04) : 1);
        for (const { points, paint: marked, bare: patch } of over) {
          left = left.flatMap((piece) => {
            let rest = piece;
            const outside = [];
            points.forEach(([a, b], i) => {
              const [c, d] = points[(i + 1) % points.length];
              const [kept, gone] = parted(rest, (p) => (c - a) * (p[v] - b) - (d - b) * (p[u] - a));
              if (gone.length > 2) outside.push(gone);
              rest = kept;
            });
            if (rest.length > 2) mark(rest, marked({ at: mean(rest), n }), patch);
            else return [piece];
            return outside;
          });
        }
        for (const piece of left) wall(piece, own);
      });
    }
  };
  return { fill, clear, ring, inside, opening, within, dim, mark, scar, streak, lay };
}
/** The convex face `points` in two: where `side` of a point is positive, and the rest. */
function parted(points, side) {
  const kept = [], gone = [];
  points.forEach((p, i) => {
    const q = points[(i + 1) % points.length], a = side(p), b = side(q);
    if (a > -1e-9) kept.push(p);
    if (a < 1e-9) gone.push(p);
    if (a > 1e-9 && b < -1e-9 || a < -1e-9 && b > 1e-9) { const m = blend(p, q, a / (a - b)); kept.push(m); gone.push(m); }
  });
  return [kept, gone];
}

// --- What is fastened to them. ---

/** A box round `at`, half its size each way, turned by degrees. */
const box = (at, half, paint, turn = [0, 0, 0], layer = 0) => hull(moved(block([0, 0, 0], half), at, turn), STATIC, paint, { layer });
/** The four corners of a beam's end at `p`, for a beam that runs `way`. */
function beamEnd(p, way, wide, high, up = [0, 1, 0]) {
  const side = unit(cross(Math.abs(dot(way, up)) > 0.98 ? [0, 0, 1] : up, way)), top = cross(way, side);
  return [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([a, b]) => add(p, add(scale(side, a * wide / 2), scale(top, b * high / 2))));
}
/** A beam from `a` to `b`, `wide` across and `high`. */
function beam(a, b, wide, high, paint, { up, ends = [0, 0], thin = 1 } = {}) {
  const way = unit(sub(b, a));
  loft([beamEnd(a, way, wide, high, up), beamEnd(b, way, wide * thin, high * thin, up)], STATIC, paint, { ends });
}
/** A beam in `n` stripes of the paints in turn, their edges slanted. */
function striped(a, b, wide, high, paints, n, slant = 0.6) {
  const way = unit(sub(b, a)), long = Math.hypot(...sub(b, a));
  const rings = spread(0, long, n + 1).map((t, i) => beamEnd(add(a, scale(way, t)), way, wide, high).map((p, k) => add(p, scale(way, i % n === 0 ? 0 : (k > 1 ? 1 : -1) * slant * high / 2))));
  loft(rings, STATIC, Array.from({ length: n }, (_, i) => paints[i % paints.length]));
}
/** A round bar or a pipe along `path`, bent where the path bends. `flat` is square to the path all along. */
function pipe(path, r, sides, paint, { flat = [1, 0, 0], ends = [0, 0] } = {}) {
  loft(path.map((p, i) => {
    const way = unit(sub(path[Math.min(i + 1, path.length - 1)], path[Math.max(i - 1, 0)])), up = unit(cross(way, flat));
    const from = i > 0 ? unit(sub(p, path[i - 1])) : way, wide = Array.isArray(r) ? r[i] : r;
    return Array.from({ length: sides }, (_, k) => {
      const angle = (k + 0.5) / sides * 2 * Math.PI;
      return add(p, add(scale(flat, Math.cos(angle) * wide), scale(up, Math.sin(angle) * wide / Math.max(dot(from, way), 0.5))));
    });
  }), STATIC, paint, { ends });
}
/** A drum standing on `at`, or lying along `way`. */
const drum = (at, r, long, sides, paint, way = [0, 1, 0]) => pipe([at, add(at, scale(way, long))], r, sides, paint, { flat: Math.abs(way[0]) > 0.5 ? [0, 0, 1] : [1, 0, 0] });

/** Sheets or slates over the surface `at(u, v)`, u along the ridge and v from the eaves, 0, up to 1: thin slabs in
    `rows` and `cols`, each row lapping the one below. With `waves` they are corrugated. `gone` and `mended` name some
    by [row, col]; the mended are of `other`. */
function roofing(at, { rows, cols, thick = 0.05, lap = 0.2, waves = 0, paint, gone = [], mended = [], other = paint, ragged = 0.1 }) {
  const has = (list, r, c) => list.some(([a, b]) => a === r && b === c);
  for (let r = 0; r < rows; r++) for (let c = 0; c < cols; c++) {
    const tone = between(0.86, 1.12), slip = ragged * (random() - 0.6), lift = 0.035 * random();
    if (has(gone, r, c)) continue;
    const colour = scale((has(mended, r, c) ? other : paint)({ at: at((c + 0.5) / cols, (r + 0.5) / rows) }), tone), own = () => scale(colour, between(0.94, 1.06));
    const foot = (r - (r > 0 ? lap : 0) + slip) / rows, head = (r + 1) / rows, [u0, u1] = [(c - 0.02) / cols, (c + 1.02) / cols];
    let out = unit(cross(sub(at(u1, foot), at(u0, foot)), sub(at(u0, head), at(u0, foot))));
    if (out[1] < 0) out = scale(out, -1);
    const edge = (v, by) => {
      const tops = spread(u0, u1, waves * 2 + (waves ? 1 : 2)).map((u, i) => add(at(u, v), scale(out, by + (waves && i % 2 ? 0.055 : 0))));
      return [...tops, add(at(u1, v), scale(out, by - thick)), add(at(u0, v), scale(out, by - thick))];
    };
    loft([edge(foot, thick * 2 + lift), edge(head, thick)], STATIC, own);
  }
}
/** The caps along a ridge from `a` to `b`, sagging by `sag`. */
function ridge(a, b, n, wide, paint, sag = 0) {
  const at = (u) => add(blend(a, b, u), [0, -sag * Math.sin(Math.PI * u), 0]), across = unit(cross([0, 1, 0], sub(b, a)));
  for (let i = 0; i < n; i++) {
    const lift = 0.03 * random();
    hull([i / n - 0.006, (i + 1) / n + 0.006].flatMap((u) => [[-1, -0.72], [1, -0.72], [0, 0.10], [-0.92, -0.86], [0.92, -0.86]].map(([s, y]) => add(at(u), add(scale(across, s * wide), [0, y * wide + lift, 0])))), STATIC, paint);
  }
}
/** Upright boards in the frame of a wall, from `from` to `to` across, `foot` up to `top(x)`; `peaks` are where the
    slope of the top changes. */
function boards(from, to, foot, top, paint, { wide = [0.38, 0.6], proud = 0.05, peaks = [], z = 0 } = {}) {
  let x = from;
  while (x < to - 0.01) {
    let next = Math.min(x + between(...wide), to);
    if (to - next < 0.2) next = to;
    const peak = peaks.find((p) => p > x + 0.12 && p < next - 0.12), out = z + proud * between(0.6, 1.3), tone = between(0.86, 1.1);
    const tops = (peak === undefined ? [x, next] : [x, peak, next]).map((a) => [a, top(a)]);
    if (Math.max(...tops.map(([, y]) => y)) > foot + 0.05) {
      hull([[x, foot - 0.04 * random()], [next - 0.012, foot - 0.04 * random()], ...tops.map(([a, y]) => [a === next ? a - 0.012 : a, Math.max(y, foot + 0.02)])].flatMap(([a, y]) => [[a, y, out], [a, y, z - 0.03]]), STATIC, (info) => scale(paint(info), tone));
    }
    x = next;
  }
}

/** Puts what `build` lays in an opening's own frame, or in that of a place { by, yaw } on a wall. */
const fit = (o, build) => carry(build, STATIC, o.by, [0, o.yaw, 0]);
const glass = [stuff(0x262d31, { shift: 0.12 }), stuff(0x56646a, { shift: 0.10 }), stuff(0x323b40, { shift: 0.12 })];
const glow = [[0.80, 0.36, 0.09], [1.0, 0.55, 0.19], [0.88, 0.43, 0.12]];
/** A window: its frame, `bars` across and up, a sill and a lintel. Its glass is whole, or `broken` with teeth of it left
    in the corners; `nailed` boards lie over it, and `lit` it shines. */
function window(o, { frame = bleached, bars = [1, 1], sill = stone, lintel = stone, broken = false, nailed = 0, lit = false, set = -0.15, bar = 0.05 } = {}) {
  fit(o, () => {
    const w = o.wide / 2, h = o.high, t = 0.055;
    for (const s of [-1, 1]) box([s * (w - t + 0.02), h / 2, set], [t, h / 2, 0.07], frame);
    for (const y of [t - 0.02, h - t + 0.02]) box([0, y, set], [w, t, 0.075], frame);
    const [up, across] = bars;
    for (let i = 1; i <= up; i++) box([-w + i * o.wide / (up + 1), h / 2, set + 0.01], [bar / 2 + 0.01, h / 2, 0.04], frame);
    for (let i = 1; i <= across; i++) box([0, i * h / (across + 1), set + 0.005], [w, bar / 2 + 0.005, 0.04], frame);
    if (sill) box([0, -0.03, 0.05], [w + 0.12, 0.065, 0.15], sill, [between(2, 6), 0, between(-0.6, 0.6)]);
    if (lintel) box([0, h + 0.09, 0.01], [w + 0.2, 0.12, 0.05], lintel);
    if (broken) {
      for (const [x, y, a, b, c, d] of [[-w, 0, 0.45, 0.1, 0.1, 0.55], [w, 0, -0.6, 0, -0.12, 0.35], [w, h, -0.35, -0.05, 0, -0.6], [-w, h, 0.2, 0, 0.05, -0.3]]) {
        const tooth = [[x, y, set], [x + a * w, y + b * h, set], [x + c * w, y + d * h, set]];
        facet(facing(tooth)[2] > 0 ? tooth : tooth.reverse(), STATIC, glass[1]({ at: tooth[0] }));
      }
    } else {
      // The pane, behind its bars, a lighter band leaning across it.
      const lean = between(0.25, 0.5) * h, from = between(-0.7, 0.1) * w, wide = between(0.35, 0.6) * w;
      const pane = [[-w, 0], [w, 0], [w, h], [-w, h]].map((p) => [...p, set - 0.045]), side = (by) => (p) => p[0] - from - by - (p[1] / h - 0.5) * lean;
      const [right, left] = parted(pane, side(0)), [rest, band] = parted(right, side(wide));
      [left, band, rest].forEach((points, i) => { if (points.length < 3) return; const cold = glass[i]({ at: mean(points) }); facet(points, STATIC, lit ? glow[i] : cold, lit ? -1 : 0); });
    }
    for (let i = 0; i < nailed; i++) {
      const y = h * (i + 0.5 + 0.25 * (random() - 0.5)) / nailed, tilt = between(-8, 8);
      box([between(-0.05, 0.05), y, 0.045 + 0.01 * (i % 2)], [w + between(0.1, 0.24), between(0.075, 0.115), 0.022], boarding, [0, between(-1.5, 1.5), tilt]);
    }
  });
}
/** A door's leaf for an opening `w` metres to either side and `h` high, hung on the left or right (`hand` -1 or 1) and
    open by `angle` degrees outward. */
function leafOf(w, h, { leaf, ledges, angle = 105, hand = -1, window: pane = false }) {
  carry(() => {
    const wide = 2 * w - 0.08, x = -hand * wide / 2;
    box([x, h / 2, 0], [wide / 2, h / 2 - 0.03, 0.03], leaf);
    for (const y of [0.2, 0.55, 0.88]) box([x, y * h, 0], [wide / 2 - 0.08, 0.075, 0.055], ledges);
    box([x * 1.80, 0.47 * h, 0], [0.03, 0.03, 0.11], iron);
    if (pane) box([x, 0.72 * h, 0], [wide * 0.26, 0.17, 0.034], glass[0]);
  }, STATIC, [hand * (w - 0.04), 0.01, 0.05], [0, hand * angle, between(-0.8, 0.8)]);
}
/** A door's frame, and its leaf. */
function door(o, { frame = bleached, leaf, ledges = frame, step = true, ...hung } = {}) {
  fit(o, () => {
    const w = o.wide / 2, h = o.high;
    for (const s of [-1, 1]) box([s * (w + 0.02), h / 2 + 0.03, 0.0], [0.075, h / 2 + 0.03, 0.07], frame);
    box([0, h + 0.05, 0.005], [w + 0.14, 0.09, 0.085], frame);
    if (step) box([0, -0.02, 0.10], [w + 0.05, 0.05, 0.14], stone);
    if (leaf !== undefined) leafOf(w, h, { leaf, ledges, ...hung });
  });
}
/** Steps down from `top` before a door, going 1 m into the ground. */
function steps(x, z, wide, top, n, paint, { rise = 0.25, tread = 0.32 } = {}) {
  for (let i = 0; i < n; i++) box([x + 0.01 * i, (top - (i + 1) * rise - 1) / 2, z + tread / 2 + i * tread], [wide / 2 + 0.03 * i, (top - (i + 1) * rise + 1) / 2, tread / 2 + 0.02], paint);
}
/** A gutter from `a` to `b`, open to the sky, on brackets. */
function gutter(a, b, paint = iron) {
  beam(a, b, 0.15, 0.11, paint);
  const way = unit(sub(b, a)), side = scale(unit(cross([0, 1, 0], way)), 0.05);
  const [c, d] = [add(a, scale(way, 0.04)), sub(b, scale(way, 0.04))].map((p) => add(p, [0, 0.062, 0]));
  const strip = [add(c, side), add(d, side), sub(d, side), sub(c, side)];
  facet(facing(strip)[1] > 0 ? strip : strip.reverse(), STATIC, dark({ at: c }));
}
/** A ladder's two rails and its rungs. `up` is the way from its foot to its head, `out` the way it faces. */
function ladder(foot, head, wide, n, paint, out = [0, 0, 1]) {
  const side = scale(unit(cross(out, sub(head, foot))), wide / 2);
  for (const s of [-1, 1]) beam(add(foot, scale(side, s)), add(head, scale(side, s)), 0.07, 0.07, paint, { up: out });
  for (let i = 0; i < n; i++) {
    const at = blend(foot, head, (i + 0.6) / n);
    beam(sub(at, side), add(at, side), 0.045, 0.045, paint, { ends: [false, false] });
  }
}
/** A filled sandbag lying along x at `at`, turned by degrees. */
function bag(at, turn, size = 1) {
  const [l, h, d] = [0.33 * size, 0.115 * size, 0.20 * size];
  const end = (x, k) => [[x, -h * 0.8 * k, -d * k], [x, h * k, -d * 0.75 * k], [x, h * k, d * 0.75 * k], [x, -h * 0.8 * k, d * k]];
  loft([end(-l, 0.45), end(-l * 0.62, 1), end(l * 0.62, between(0.9, 1.05)), end(l, 0.45)].map((r) => moved(r, at, turn)), STATIC, canvas);
}
/** Sandbags along `path` of [x, z], in `courses` over a bank of earth that goes into the ground; `gone` is how many of the
    top course are missing. */
function sandbags(path, courses, { foot = 0, gone = 0.3, bank = true } = {}) {
  for (let i = 0; i + 1 < path.length; i++) {
    const [[x0, z0], [x1, z1]] = [path[i], path[i + 1]], long = Math.hypot(x1 - x0, z1 - z0), yaw = Math.atan2(-(z1 - z0), x1 - x0) * 180 / Math.PI;
    if (bank) {
      const slab = (y, more) => [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([x, z]) => [x * (long / 2 + 0.10 + more), y, z * (0.18 + more)]);
      loft([slab(-0.45, 0.34), slab(-0.02, 0.16), slab(0.05, 0)].map((ring) => moved(ring, [(x0 + x1) / 2, foot, (z0 + z1) / 2], [0, yaw, 0])), STATIC, earth);
    }
    for (let c = 0; c < courses; c++) {
      const n = Math.max(Math.round(long / 0.60), 1), shift = c % 2 ? 0.5 : 0;
      for (let k = 0; k < n + (c % 2 ? 0 : 1); k++) {
        if (c === courses - 1 && random() < gone) continue;
        const t = (k + shift) / n;
        bag([lerp(x0, x1, t) + between(-0.03, 0.03), foot + 0.10 + c * 0.185, lerp(z0, z1, t) + between(-0.03, 0.03)], [between(-5, 5), yaw + between(-7, 7), between(-4, 4)]);
      }
    }
  }
}
/** Steel pales on two rails from `a` to `b`, [x, z], their points cut. */
function pales(a, b, high, paint, { foot = 0, every = 0.24, gone = [] } = {}) {
  const long = Math.hypot(b[0] - a[0], b[1] - a[1]), n = Math.round(long / every), way = [(b[0] - a[0]) / long, 0, (b[1] - a[1]) / long], out = [-way[2], 0, way[0]];
  const at = (t, y, by = 0) => add([lerp(a[0], b[0], t), y, lerp(a[1], b[1], t)], scale(out, by));
  for (const y of [0.18, 0.78]) beam(at(0, foot + y * high), at(1, foot + y * high), 0.05, 0.07, paint);
  for (let i = 0; i < n; i++) {
    if (gone.includes(i)) continue;
    const t = (i + 0.5) / n, lean = 0.03 * (random() - 0.5), foot3 = at(t, foot + 0.06, 0.045), w = 0.045;
    const pale = [[-w, 0], [w, 0], [w + lean, high - 0.14], [lean, high], [lean - w, high - 0.10]].map(([x, y]) => add(foot3, add(scale(way, x), [0, y, 0])));
    const tone = paint({ at: foot3 });
    facet(pale, STATIC, tone); facet([...pale].reverse(), STATIC, scale(tone, 0.8));
  }
}
/** Wire mesh between two posts from `a` to `b`, [x, z]: strands on the slant, and a stretch of it torn loose. */
function mesh(a, b, high, paint, { foot = 0.05, every = 0.30, torn } = {}) {
  const long = Math.hypot(b[0] - a[0], b[1] - a[1]), w = 0.013;
  const at = ([x, y]) => [lerp(a[0], b[0], x / long), foot + y, lerp(a[1], b[1], x / long)];
  const lies = ([x, y]) => torn !== undefined && Math.hypot((x - torn[0]) / torn[2], (y - torn[1]) / torn[3]) < 1;
  for (const s of [-1, 1]) for (let c = every / 2 - (s > 0 ? high : 0); c < long + (s > 0 ? 0 : high); c += every) {
    // The strand x = c + s y, from where it comes in to where it leaves.
    const ys = [0, high, ...[0, long].map((x) => (x - c) * s)].filter((y) => y > -1e-6 && y < high + 1e-6 && c + s * y > -1e-6 && c + s * y < long + 1e-6).sort((p, q) => p - q);
    if (ys.length < 2) continue;
    const [y0, y1] = [ys[0], ys.at(-1)], cuts = torn === undefined ? [0, 1] : spread(0, 1, 9);
    let from;
    cuts.forEach((k, i) => {
      const p = [c + s * lerp(y0, y1, k), lerp(y0, y1, k)], open = !lies(p);
      if (open) from ??= p;
      if (from !== undefined && (!open || i === cuts.length - 1)) {
        if (p[1] - from[1] > 0.05) sheet([[from[0] - w, from[1]], [from[0] + w, from[1]], [p[0] + w, p[1]], [p[0] - w, p[1]]].map(at), STATIC, paint);
        from = undefined;
      }
    });
  }
}
/** A tyre lying at `at`. */
function tyre(at, r = 0.36, turn = [0, 0, 0]) {
  const ring = (y, wide) => Array.from({ length: 9 }, (_, k) => [Math.cos(k / 9 * 2 * Math.PI) * wide, y, Math.sin(k / 9 * 2 * Math.PI) * wide]);
  loft([ring(0.02, r * 0.55), ring(0, r * 0.86), ring(0.05, r), ring(0.15, r), ring(0.20, r * 0.86), ring(0.18, r * 0.55), ring(0.06, r * 0.5)].map((p) => moved(p, at, turn)), STATIC, black, { ends: [0, 0], inside: dark });
}

// --- Homes. ---

/** A small farmhouse of one and a half storeys, 8 by 6 m, a chimney up its right end and a porch before the door. */
function farmhouse({ lit }) {
  seed('farmhouse');
  const slateSlantNz = Object.assign((info) => slate(info), { made: 'slate_slant_nz' });
  const slateSlantPz = Object.assign((info) => slate(info), { made: 'slate_slant_pz' });
  const paper = stuff(0x8a7f66, { shift: 0.10 });
  const base = kind(stone, { run: [1, 3], course: [1, 1], chip: 0.06 }), wall = kind(plaster, { run: [3, 6], course: [1, 2] });
  const stack = kind(brick, { run: [1, 2], course: [1, 1], slide: 0.03, chip: 0.05 }), planks = kind(timber, { run: [1, 3] });
  const roofBlock = kind(slate, { run: [2, 3], course: [1, 1], slide: 0, chip: 0 });
  const roofSlantNz = kind(slateSlantNz, { run: [2, 3], course: [1, 1], slide: 0, chip: 0 });
  const roofSlantPz = kind(slateSlantPz, { run: [2, 3], course: [1, 1], slide: 0, chip: 0 });
  const boarded = kind(bleached, { run: [2, 5], upright: true });
  const b = blocks();
  b.fill(base, [-4, 4], [-1, 0.5], [-3, 3]);
  b.ring(base, [-4, 4], [0.5, 1], [-3, 3]);
  if (roofMode === null) {
    b.ring(wall, [-4, 4], [1, 4.5], [-3, 3]);
    b.fill(wall, [-3.5, 3.5], [3.5, 4.5], [-2.5, 2.5]); // The loft's floor, and the loft, which nobody sees.
  } else {
    b.ring(wall, [-4, 4], [1, 4.0], [-3, 3]);
    b.fill(wall, [-3.5, 3.5], [3.5, 4.0], [-2.5, 2.5]); // Hollow loft above y = 4.0 m.
    for (let d = 0; d < 6; d++) {
      const topY = (13 - d) * GRID;
      for (const [z, slantKind] of [[[d * GRID, (d + 1) * GRID], roofSlantNz], [[-(d + 1) * GRID, -d * GRID], roofSlantPz]]) {
        if (topY > 4.0) {
          b.fill(wall, [-4, -3.5], [4.0, topY], z);
          b.fill(wall, [3.5, 4], [4.0, topY], z);
        }
        b.fill(roofBlock, [-4, 4], [topY, topY + GRID], z);
        if (d < 5) b.fill(roofBlock, [-3.5, 3.5], [topY - GRID, topY], z);
        if (roofMode !== 'steps') b.fill(slantKind, [-4, 4], [topY + GRID, topY + 2 * GRID], z);
        if (roofMode === 'slates') {
          if (d === 5) b.fill(wall, [-4, 4], [topY, topY + GRID], z);
          else for (const x of [[-4, -3.5], [3.5, 4]]) b.fill(boarded, x, [4.5, topY + GRID], z);
        }
      }
    }
  }
  b.fill(stack, [4, 5], [-1, 3], [-2, 0]);
  b.fill(stack, [4, 5], [3, 8.5], [-1.5, -0.5]);
  b.fill(planks, [-0.5, 3.5], [-1, 0.5], [3, 4.5]);
  b.inside([-3.5, 3.5], [0.5, 3.5], [-2.5, 2.5], paper, timber);
  const entry = b.opening('+z', 3, 0.5, 0.5, 1, 2);
  const front = b.opening('+z', 3, -2.25, 1.5, 1.5, 1.5, { light: 0 }), porch = b.opening('+z', 3, 2.5, 1.5, 1, 1.5, { light: 0 });
  const left = b.opening('-x', -4, 0, 1.5, 1, 1.5, { light: 0 }), backs = [-2, 1.75].map((x, i) => b.opening('-z', -3, x, 1.5, i ? 1.5 : 1, 1.5, { light: 0 }));
  const loftWin = roofMode === null ? null : b.opening('-x', -4, 0, 5, 1, 1, { light: 0 });
  b.scar('+z', 3, -3.35, 1.55, 1.0, 1.3, brick); b.scar('+z', 3, -0.75, 3.75, 1.1, 0.6, brick);
  b.scar('-x', -4, 1.9, 1.7, 1.3, 1.5, brick); b.scar('-x', -4, -2.2, 3.8, 1.3, 0.9, brick); b.scar('-z', -3, -0.2, 1.5, 1.5, 1.0, brick); b.scar('+x', 4, 1.9, 2.6, 1.2, 1.4, brick);
  b.streak('+z', 3, -2.6, 1.45, 0.35, 0.8); b.streak('+z', 3, -1.8, 1.45, 0.22, 0.5); b.streak('+z', 3, -3.9, roofMode === null ? 4.5 : 4.0, 0.35, roofMode === null ? 2.2 : 1.7, damp); b.streak('-z', -3, 2.0, 1.45, 0.5, 0.8); b.streak('-x', -4, 0.25, 1.45, 0.4, 0.8);
  b.lay();

  // Indoors: a table with a chair knocked over by it, and a stove against the back wall.
  const wood = b.within(timber), iron2 = b.within(iron);
  box([-0.1, 1.28, -0.9], [0.65, 0.05, 0.42], wood, [0, 12, 0]);
  for (const [x, z] of [[-0.65, -1.1], [0.42, -0.72]]) box([x, 0.88, z], [0.05, 0.38, 0.05], wood);
  box([0.75, 0.72, 0.3], [0.22, 0.03, 0.22], wood, [70, 30, 0]); box([0.6, 0.62, 0.05], [0.22, 0.32, 0.03], wood, [80, 30, 0]);
  box([1.5, 1.0, -2.0], [0.42, 0.5, 0.36], iron2); drum([1.5, 1.4, -2.05], 0.10, 2.2, 6, iron2);

  // The roof: its deck, a solid under the slates that also closes the gables, and the ridge sagging between them.
  if (roofMode === null) {
    const top = 7.5, out = 4.55, sagged = (x) => 0.24 * Math.cos(Math.PI / 2 * Math.min(Math.abs(x) / out, 1));
    const slope = (s) => (u, v) => { const x = lerp(-out, out, u); return [x, lerp(3.92, top, v) - sagged(x) * (0.35 + 0.65 * v), s * lerp(3.6, 0, v)]; };
    loft([-3.96, -2, 0, 2, 3.96].map((x) => [[x, 4.40, 3.02], [x, top - 0.08 - sagged(x), 0], [x, 4.40, -3.02]]), STATIC, deck);
    roofing(slope(1), { rows: 5, cols: 7, paint: slate, gone: [[2, 1], [1, 1]], mended: [[3, 5], [2, 5]], other: tin });
    roofing(slope(-1), { rows: 5, cols: 7, paint: slate, gone: [[3, 4]], mended: [[1, 2]], other: tin });
    ridge([-out, top + 0.16, 0], [out, top + 0.16, 0], 6, 0.24, slate, 0.24);
    // A board nailed over the hole in the front.
    for (const v of [0.34, 0.50]) beam(add(slope(1)(0.10, v), [0, 0.13, 0.10]), add(slope(1)(0.31, v + 0.02), [0, 0.13, 0.10]), 0.05, 0.22, boarding, { up: [0, 1, -1] });
    for (const [yaw, x] of [[-90, -4], [90, 4]]) {
      fit({ by: [x, 0, 0], yaw }, () => {
        boards(-3.0, 3.0, 4.42, (z) => top - 0.12 - Math.abs(z) * 0.985, bleached, { peaks: [0] });
        box([0, 4.40, 0.06], [3.08, 0.10, 0.06], bleached);
        for (const s of [-1, 1]) beam([s * 3.68, 3.80, 0.48], [0, top - 0.02, 0.48], 0.09, 0.26, bleached, { up: [s, 1, 0] });
      });
    }
    window({ by: [-3.93, 5.1, 0], yaw: -90, wide: 0.9, high: 1.0 }, { set: 0.0, sill: bleached, lintel: bleached, nailed: 0 });
  } else {
    window(loftWin, { sill: bleached, lintel: bleached, nailed: 0 });
  }

  // Chimney: a cap knocked askew, and one pot of two.
  box([4.5, 8.52, -1.0], [0.62, 0.09, 0.62], concrete, [0, 2, 1.5]);
  drum([4.3, 8.58, -1.05], 0.16, 0.42, 6, brick); drum([4.75, 8.58, -0.85], 0.16, 0.13, 6, brick);
  hull([[4, 2.96, 0.02], [5.03, 2.96, 0.02], [4, 2.96, -2.02], [5.03, 2.96, -2.02], [4, 3.5, -0.5], [5.02, 3.5, -0.5], [4, 3.5, -1.5], [5.02, 3.5, -1.5]], STATIC, stone);

  window(front, { bars: [2, 1], lit }); window(porch, { bars: [1, 1] });
  window(left, { nailed: 3 }); window(backs[0], { broken: true }); window(backs[1], { bars: [2, 1], nailed: 4 });
  // Shutters by the front window, one hanging by its foot.
  fit(front, () => {
    for (const [x, turn, dy] of [[-1.06, 0, 0], [1.10, -11, -0.05]]) {
      box([x, 0.75 + dy, 0.045], [0.27, 0.78, 0.028], teal, [0, 0, turn]);
      for (const y of [-0.5, 0.5]) box(add([x, 0.75 + dy, 0.065], [y * Math.sin(-turn * Math.PI / 180), y, 0]), [0.22, 0.06, 0.03], teal, [0, 0, turn]);
    }
  });
  door(entry, { leaf: teal, angle: 118, step: false });

  // The porch: a tin lean-to on three posts, a railing with a gap in it, steps.
  const lean = (u, v) => [lerp(-0.85, 3.85, u), lerp(2.88, 3.62, v) - 0.07 * Math.sin(Math.PI * u) * (1 - v), lerp(5.0, 3.0, v)];
  roofing(lean, { rows: 1, cols: 5, waves: 2, thick: 0.04, paint: tin, mended: [[0, 3]], other: rust, ragged: 0.12 });
  beam([-0.8, 2.80, 4.35], [3.8, 2.80, 4.35], 0.13, 0.17, timber);
  for (const x of [-0.6, 1.3, 3.6]) beam([lerp(-0.6, 3.6, (x + 0.6) / 4.2), 2.86, 4.72], [x, 3.50, 3.05], 0.09, 0.13, timber);
  for (const [x, lean2] of [[-0.35, 0.05], [1.45, 0], [3.35, -0.06]]) beam([x, 0.45, 4.35], [x + lean2, 2.76, 4.35], 0.16, 0.16, bleached);
  for (const [x, s] of [[-0.31, 1], [1.45, 1], [3.30, -1]]) beam([x, 2.25, 4.35], [x + s * 0.45, 2.74, 4.35], 0.09, 0.09, bleached);
  beam([1.45, 1.42, 4.35], [3.35, 1.38, 4.35], 0.10, 0.09, bleached); beam([1.45, 0.75, 4.35], [3.35, 0.75, 4.35], 0.07, 0.07, bleached);
  for (const [x, turn] of [[1.80, 0], [2.10, 3], [2.72, -2], [3.05, 14]]) box([x, 1.08, 4.35], [0.035, 0.33, 0.03], bleached, [0, 0, turn]);
  steps(0.5, 4.5, 1.3, 0.5, 2, timber);
  // A bench under the porch window, and firewood stacked by the wall.
  box([2.5, 0.92, 3.42], [0.62, 0.04, 0.20], boarding, [0, 1, 0]); for (const x of [2.05, 2.95]) box([x, 0.70, 3.42], [0.05, 0.20, 0.17], boarding);
  // The gutter, come loose at its left end, and its downpipe: omitted when the overhanging roof model is gone.
  if (roofMode === null) {
    gutter([3.9, 3.86, 3.72], [-0.4, 3.84, 3.72]); gutter([-0.5, 3.86, 3.72], [-4.35, 3.55, 3.80]);
    pipe([[4.2, 3.85, 3.72], [4.16, 3.6, 3.60], [4.08, 3.35, 3.12], [4.08, 0.7, 3.12], [4.10, 0.5, 3.30]], 0.06, 5, iron);
  }
  return finish({ height: -0.01, reach: 1.2 });
}

/** A barn, 8 by 9 m, its roof broken in two slopes, the big doors in the gable standing open. */
function barn() {
  seed('barn');
  const oxide = stuff(0x785147, { shift: 0.13, dirt: 0x776c5c, soiled: low(2.2, 0.4, 0.55, 0.14) }), trim = stuff(0x9d9583, { shift: 0.10, dirt: 0x6e6454, soiled: () => 0.25 });
  const hay = stuff(0x9c8450, { shift: 0.16 });
  const base = kind(stone, { run: [1, 3], course: [1, 1], chip: 0.07 }), wall = kind(oxide, { upright: true, run: [3, 7], slide: 0.03, chip: 0.04 });
  const b = blocks();
  b.fill(base, [-4, 4], [-1, 0.5], [-4.5, 4.5]);
  b.ring(wall, [-4, 4], [0.5, 4], [-4.5, 4.5]);
  b.inside([-3.5, 3.5], [0.5, 7], [-4, 4], timber, earth);
  const gate = b.opening('+z', 4.5, 0, 0.5, 3, 3, { light: 1.5 });
  const sides = [[-2.5, 1], [2, 0]].flatMap(([z, nailed]) => ['-x', '+x'].map((side) => [b.opening(side, side === '-x' ? -4 : 4, z, 2, 1, 1, { light: 0.5 }), nailed]));
  b.lay();

  const wood = b.within(timber), straw = b.within(hay);
  for (const [x, y, z, yaw] of [[-2.2, 0.85, -0.6, 6], [-2.1, 0.85, -1.7, -4], [-2.25, 1.55, -1.1, 14], [-1.0, 0.85, -2.2, 80]]) box([x, y, z], [0.62, 0.35, 0.45], straw, [0, yaw, 0]);
  for (const z of [1, -2]) { box([2.4, 2.2, z], [0.12, 1.9, 0.12], wood); box([-2.9, 2.2, z], [0.12, 1.9, 0.12], wood); }
  box([0, 4.0, 1], [3.5, 0.13, 0.12], wood); box([0, 4.0, -2], [3.5, 0.13, 0.12], wood);

  // The roof by its section, [half width, height] from the eaves over the break to the ridge.
  const eaves = [4.5, 3.72], bend = [2.95, 6.0], top = [0, 7.45], sag = (z) => 0.20 * Math.cos(Math.PI / 2 * Math.min(Math.abs(z) / 5, 1));
  const slope = (s, a, b2) => (u, v) => { const z = lerp(5.0, -5.0, u); return [s * lerp(a[0], b2[0], v), lerp(a[1], b2[1], v) - sag(z) * (b2 === top ? 0.5 + 0.5 * v : 0.5 * v), z]; };
  const under = ([x, y], z) => [x * 0.955, y + (y < 4 ? 0.02 : -0.09) - 0.7 * sag(z), z];
  for (const s of [-1, 1]) {
    // The deck, open to the inside: only its outer skin, seen from both sides.
    for (const [a, b2] of [[eaves, bend], [bend, top]]) for (const [z0, z1] of [[-4.5, 0], [0, 4.5]]) {
      const [p, q, r, t] = [under(a, z0), under(b2, z0), under(b2, z1), under(a, z1)].map(([x, y, z]) => [s * x, y, z]), skin = facing([p, q, r, t])[1] > 0 ? [p, q, r, t] : [t, r, q, p];
      facet(skin, STATIC, deck({ at: p })); facet([...skin].reverse(), STATIC, scale(deck({ at: p }), 1.3));
    }
    roofing(slope(s, eaves, bend), { rows: 1, cols: 8, waves: 2, paint: tin, gone: s > 0 ? [[0, 5]] : [], mended: s > 0 ? [[0, 1], [0, 2]] : [[0, 4], [0, 6]], other: rust, ragged: 0.12 });
    roofing(slope(s, bend, top), { rows: 1, cols: 8, waves: 2, lap: 0, paint: tin, gone: s < 0 ? [[0, 2]] : [], mended: s > 0 ? [[0, 4]] : [[0, 5], [0, 7]], other: rust, ragged: 0.08 });
  }
  // The battens that show where a sheet is gone.
  for (const [s, a, b2, c] of [[1, eaves, bend, 5], [-1, bend, top, 2]]) for (const v of [0.12, 0.5, 0.88]) {
    const on = slope(s, a, b2), low2 = [0.05, 0.03, 0];
    beam(add(on((c - 0.1) / 8, v), scale(low2, s)), add(on((c + 1.1) / 8, v), scale(low2, s)), 0.05, 0.11, timber, { up: [s, 1, 0] });
  }
  ridge([0, 7.62, 5.0], [0, 7.62, -5.0], 6, 0.26, rust, 0.2);
  // The gables, and the hood over the hoist.
  const under2 = (x) => { const a = Math.abs(x); return (a > bend[0] ? lerp(bend[1], eaves[1], (a - bend[0]) / (eaves[0] - bend[0])) : lerp(top[1], bend[1], a / bend[0])) - 0.14; };
  for (const [yaw, z] of [[0, 4.5], [180, -4.5]]) {
    fit({ by: [0, 0, z], yaw }, () => {
      boards(-4, 4, 3.9, under2, oxide, { peaks: [-bend[0], 0, bend[0]], wide: [0.42, 0.62] });
      for (const s of [-1, 1]) {
        beam([s * 4.55, 3.62, 0.46], [s * 2.97, 6.0, 0.46], 0.08, 0.24, trim, { up: [s, 1, 0] });
        beam([s * 3.0, 5.98, 0.46], [0, 7.44, 0.46], 0.08, 0.24, trim, { up: [s, 1, 0] });
        box([s * 3.93, 2.2, 0.035], [0.13, 1.75, 0.045], trim);
      }
      box([0, 3.95, 0.07], [4.0, 0.11, 0.05], trim);
    });
  }
  hull([[-0.75, 7.02, 4.9], [0.75, 7.02, 4.9], [0, 7.62, 4.9], [0, 7.56, 6.0], [-0.75, 6.94, 4.9], [0.75, 6.94, 4.9], [0, 7.46, 6.0]], STATIC, rust);
  beam([0, 7.12, 4.4], [0, 7.16, 5.75], 0.14, 0.18, timber);
  drum([-0.05, 6.88, 5.55], 0.13, 0.10, 7, iron, [1, 0, 0]); beam([0, 6.9, 5.55], [0.03, 5.35, 5.52], 0.035, 0.035, bleached); box([0.03, 5.28, 5.52], [0.05, 0.09, 0.05], iron);
  // The loft's hatch, one of its leaves gone.
  fit({ by: [0, 4.55, 4.5], yaw: 0 }, () => {
    box([0, 0.7, 0.05], [0.62, 0.72, 0.03], dark);
    for (const s of [-1, 1]) box([s * 0.68, 0.7, 0.08], [0.075, 0.84, 0.06], trim);
    for (const y of [-0.07, 1.47]) box([0, y, 0.085], [0.75, 0.075, 0.06], trim);
    box([0.98, 0.70, 0.42], [0.31, 0.68, 0.03], oxide, [0, -72, 0]);
  });

  // Where the wall was kicked in, boards across it.
  fit({ by: [4, 1.4, -0.3], yaw: 90 }, () => { for (const [y, long, turn] of [[-0.45, 0.8, 3], [0, 0.95, -5], [0.42, 0.7, 2]]) box([0.05 * turn, y, 0.04], [long, 0.13, 0.03], boarding, [0, 0, turn]); });
  // The doors: framed and braced leaves, one wide open against the wall, the other hanging from its top hinge.
  const leaf = () => {
    const w = 0.74, h = 1.47;
    boards(-w, w, 0.03, () => h * 2, oxide, { wide: [0.34, 0.42], proud: 0.03, z: -0.0 });
    for (const y of [0.13, h, h * 2 - 0.12]) box([0, y, 0.05], [w, 0.10, 0.035], trim);
    for (const s of [-1, 1]) box([s * (w - 0.09), h, 0.052], [0.095, h - 0.02, 0.035], trim);
    beam([-w + 0.12, 0.2, 0.055], [w - 0.12, h - 0.06, 0.055], 0.05, 0.16, trim); beam([-w + 0.12, h * 2 - 0.2, 0.055], [w - 0.12, h + 0.06, 0.055], 0.05, 0.16, trim);
    facet([[w, 0.03, -0.031], [-w, 0.03, -0.031], [-w, h * 2, -0.031], [w, h * 2, -0.031]], STATIC, timber({ at: [0, 1, 0] }));
  };
  carry(leaf, STATIC, [-2.22, 0.44, 4.78], [0, -12, 0]);
  carry(leaf, STATIC, [2.05, 0.38, 5.05], [0, 52, 3.5]);
  fit(gate, () => {
    for (const s of [-1, 1]) box([s * 1.56, 1.5, 0.02], [0.12, 1.55, 0.07], trim);
    box([0, 3.10, 0.03], [1.72, 0.13, 0.08], trim);
    hull([[-1.6, 0.0, -0.1], [1.6, 0.0, -0.1], [-1.75, -0.62, 1.5], [1.75, -0.62, 1.5], [-1.75, -1.4, 1.5], [1.75, -1.4, 1.5], [-1.6, -1.4, -0.1], [1.6, -1.4, -0.1]], STATIC, earth);
  });
  for (const [o, nailed] of sides) window(o, { frame: trim, bars: [1, 0], sill: trim, lintel: trim, broken: !nailed, nailed: nailed ? 2 : 0 });
  return finish({ height: -0.01, reach: 1.3 });
}

// --- Utility. ---

/** A squat pump house, 5 by 5 m, with its mains coming out of the ground on one side and a fenced transformer on the
    other: 11 by 6 m in all. */
function pumpHouse() {
  seed('pump house');
  const green = stuff(0x55695b, { shift: 0.10, dirt: 0x6f523f, soiled: () => 0.25 }), grey = stuff(0x747b78, { shift: 0.09, dirt: 0x6b4a39, soiled: () => 0.16 }), porcelain = stuff(0x7a5546, { shift: 0.08 });
  const base = kind(concrete, { run: [3, 6], course: [1, 1] }), wall = kind(brick, { run: [2, 4], course: [1, 1], chip: 0.06 }), slab = kind(concrete, { run: [3, 5], course: [1, 1], chip: 0.13 });
  const b = blocks();
  b.fill(base, [-5, 0], [-1, 0.5], [-2.5, 2.5]);
  b.ring(base, [-5, 0], [0.5, 1], [-2.5, 2.5]);
  b.ring(wall, [-5, 0], [1, 3.5], [-2.5, 2.5]);
  for (const [x, z] of [[-5, -2.5], [-0.5, -2.5], [-5, 2], [-0.5, 2]]) b.fill(base, [x, x + 0.5], [0.5, 3.5], [z, z + 0.5]);
  b.fill(slab, [-5.5, 0.5], [3.5, 4], [-3, 3]);
  b.fill(base, [1.5, 4.5], [-1, 0.5], [-1.5, 1]);
  b.inside([-4.5, -0.5], [0.5, 3.5], [-2, 2], concrete, concrete);
  const entry = b.opening('+z', 2.5, -1.5, 0.5, 1, 2.5), louvre = b.opening('+z', 2.5, -3.75, 1.5, 1.5, 1.5, { light: 0.4 });
  const back = b.opening('-z', -2.5, -2.5, 2, 2, 1, { light: 0 }), right = b.opening('+x', 0, 0.25, 2, 1.5, 1, { light: 0.3 });
  b.streak('+z', 2.5, -4.2, 1.5, 0.3, 0.9, damp); b.streak('+z', 2.5, -2.55, 3.5, 0.45, 1.8, damp); b.streak('+z', 3, -4.6, 4, 0.5, 0.4, damp); b.streak('+z', 3, -0.6, 4, 0.7, 0.45, damp);
  b.streak('-x', -5, -1.2, 3.5, 0.5, 2.2, damp); b.scar('-x', -5, 1.2, 2.7, 1.0, 0.9, concrete); b.scar('+z', 2.5, -2.25, 1.6, 0.6, 0.9, concrete); b.scar('-z', -2.5, -0.9, 1.7, 0.9, 1.2, concrete); b.streak('-x', -5.5, 0.8, 4, 0.8, 0.45, damp);
  b.lay();

  // Indoors: a pump's round casing on its block, and the pipe up from it.
  const metal = b.within(green), pale = b.within(grey);
  box([-1.5, 0.75, -0.6], [0.7, 0.25, 0.5], b.within(concrete)); drum([-1.95, 1.35, -0.6], 0.42, 0.75, 8, metal, [1, 0, 0]);
  pipe([[-1.1, 1.35, -0.6], [-0.85, 1.4, -0.6], [-0.8, 1.7, -0.6], [-0.8, 3.5, -0.6]], 0.13, 6, pale, { flat: [0, 0, 1] });

  door(entry, { frame: iron, leaf: green, ledges: green, angle: 100, hand: 1, step: false });
  steps(-1.5, 2.5, 1.4, 0.5, 1, concrete);
  // Louvres, one slat hanging.
  const slats = (o, n, fallen) => fit(o, () => {
    const w = o.wide / 2, h = o.high;
    for (const s of [-1, 1]) box([s * (w - 0.03), h / 2, -0.02], [0.07, h / 2 + 0.05, 0.09], iron);
    for (const y of [0, h]) box([0, y, -0.02], [w + 0.05, 0.06, 0.1], iron);
    for (let i = 0; i < n; i++) box([0, h * (i + 0.6) / n, -0.06], [w - 0.08, 0.018, 0.12], grey, [38, 0, i === fallen ? 7 : 0]);
  });
  slats(louvre, 6, 3); slats(right, 4, 1);
  window(back, { frame: iron, bars: [3, 0], sill: concrete, lintel: false, nailed: 2 });

  // The roof: a turning cowl, a hatch, tar patches along its edge.
  drum([-3.6, 3.95, -0.6], 0.24, 0.45, 8, grey);
  pipe([[-3.6, 4.32, -0.6], [-3.6, 4.40, -0.6], [-3.6, 4.68, -0.6], [-3.6, 4.86, -0.6]], [0.30, 0.44, 0.40, 0.14], 8, grey, { flat: [1, 0, 0] });
  box([-1.4, 4.1, -1.2], [0.5, 0.13, 0.5], iron, [0, 4, 0]);

  // The mains: out of the wall, through a flanged valve, and down into the ground.
  for (const [z, paint, wheel] of [[-0.9, green, red], [0.7, rust, undefined]]) {
    pipe([[-4.9, 1.45, z], [-5.55, 1.45, z], [-5.92, 1.30, z], [-6.05, 0.95, z], [-6.05, -1.0, z]], 0.23, 8, paint, { flat: [0, 0, 1] });
    for (const x of [-5.02, -5.42]) drum([x - 0.05, 1.45, z], 0.33, 0.09, 8, iron, [1, 0, 0]);
    pipe([[-6.05, 0.30, z], [-6.05, 0.40, z]], 0.33, 8, iron);
    if (wheel === undefined) continue;
    drum([-5.27, 1.6, z], 0.09, 0.48, 6, iron);
    for (let k = 0; k < 8; k++) { const at = (n) => [-5.27 + 0.30 * Math.cos(n * Math.PI / 4), 2.06, z + 0.30 * Math.sin(n * Math.PI / 4)]; beam(at(k), at(k + 1), 0.06, 0.06, wheel, { ends: [false, false] }); }
    for (const [x, d] of [[0.29, 0], [0, 0.29]]) beam([-5.27 - x, 2.06, z - d], [-5.27 + x, 2.06, z + d], 0.05, 0.04, wheel, { ends: [false, false] });
  }

  // The transformer: tank, cooling fins, the oil drum over it and three bushings.
  box([3.0, 1.35, -0.25], [0.72, 0.75, 0.52], grey); box([3.0, 2.13, -0.25], [0.80, 0.06, 0.60], grey); box([3.0, 0.58, -0.25], [0.8, 0.09, 0.45], iron);
  for (const s of [-1, 1]) for (let i = 0; i < 5; i++) box([2.5 + i * 0.25, 1.38, -0.25 + s * 0.71], [0.035, 0.58, 0.20], grey);
  drum([3.95, 2.62, -0.65], 0.21, 0.02, 8, grey, [0, 0, 1]); drum([3.95, 2.62, -0.72], 0.24, 0.95, 8, grey, [0, 0, 1]); beam([3.65, 1.9, -0.25], [3.95, 2.45, -0.25], 0.09, 0.09, iron);
  const caps = [2.5, 2.95, 3.4].map((x, i) => {
    const lean = (i - 1) * 0.10, at = (t) => [x + lean * t, 2.18 + t * 0.95, -0.25];
    pipe([0, 0.1, 0.18, 0.32, 0.40, 0.54, 0.62, 0.78, 1].map(at), [0.10, 0.17, 0.09, 0.15, 0.08, 0.13, 0.07, 0.06, 0.03], 6, porcelain);
    return at(1);
  });
  box([3.0, 1.45, 0.52], [0.20, 0.20, 0.02], yellow, [0, 0, 45]);
  fit({ by: [3.0, 1.45, 0.545], yaw: 0 }, () => facet([[0.05, 0.17, 0], [-0.08, -0.02, 0], [0.0, -0.02, 0], [-0.04, -0.17, 0], [0.09, 0.04, 0], [0.015, 0.04, 0]], STATIC, black({ at: [0, 0, 0] })));

  // The pole behind it, and the lines down to the bushings and the house.
  beam([4.5, -1, -2.2], [4.42, 7.2, -2.2], 0.26, 0.26, timber, { thin: 0.75 });
  beam([3.2, 6.55, -2.05], [5.5, 6.62, -2.05], 0.13, 0.15, timber); beam([4.45, 5.75, -2.08], [3.65, 6.5, -2.05], 0.07, 0.07, iron); beam([4.45, 5.75, -2.08], [5.15, 6.5, -2.05], 0.07, 0.07, iron);
  [3.35, 4.0, 5.3].forEach((x, i) => {
    pipe([[x, 6.6, -2.05], [x, 6.72, -2.05], [x, 6.80, -2.05], [x, 6.92, -2.05]], [0.05, 0.11, 0.07, 0.09], 6, porcelain);
    const from = [x, 6.86, -2.05], to = caps[i], sag = add(blend(from, to, 0.55), [0, -0.35, 0]);
    beam(from, sag, 0.03, 0.03, black, { ends: [false, false] }); beam(sag, to, 0.03, 0.03, black, { ends: [false, false] });
  });
  // The fence round it, its gate ajar.
  const steel = stuff(0x5d6764, { shift: 0.12, dirt: 0x6b4a39, soiled: () => 0.22 });
  for (const [x, z] of [[0.75, 2.5], [5.5, 2.5], [5.5, -2.9], [0.75, -2.9], [3.6, 2.5], [2.3, 2.5]]) { beam([x, -1, z], [x + between(-0.03, 0.03), 2.35, z], 0.12, 0.12, steel); }
  pales([0.75, 2.5], [2.3, 2.5], 2.1, steel); pales([3.6, 2.5], [5.5, 2.5], 2.1, steel, { gone: [5] }); pales([5.5, 2.5], [5.5, -2.9], 2.1, steel, { gone: [8, 9] }); pales([5.5, -2.9], [0.75, -2.9], 2.1, steel); pales([3.55, 2.5], [3.95, 3.65], 1.95, steel);
  box([1.52, 1.45, 2.60], [0.34, 0.24, 0.018], yellow, [0, 0, -3]); box([1.52, 1.45, 2.612], [0.24, 0.05, 0.018], black, [0, 0, -3]);
  return finish({ height: -0.01, reach: 1.1 });
}

/** A roadside garage, 10 by 7 m: a stepped front, the roller door stuck half up; before it a ramp, tyres, an old fuel
    pump and the sign on its pole, out to z 5.4. */
function garage() {
  seed('garage');
  const ochre = stuff(0xa5814a, { shift: 0.10, dirt: 0x7a6a52, soiled: () => 0.25 }), wash = stuff(0x9b978a, { shift: 0.06, dirt: 0x726a5a, soiled: low(2.0, 0.4, 0.7, 0.10) }), blue = stuff(0x4d6274, { shift: 0.10, dirt: 0x6d6a5e, soiled: low(1.5, 0.2, 0.6, 0.15) });
  const shutter = stuff(0x838a89, { shift: 0.06, dirt: 0x74513e, soiled: () => 0.12 });
  const base = kind(concrete, { run: [3, 6], course: [1, 1] }), band = kind(blue, { run: [3, 6], course: [2, 2] }), wall = kind(wash, { run: [3, 5], course: [1, 2] });
  Object.assign(wash, { made: 'wash' });
  Object.assign(blue, { made: 'blue_paint' });
  const b = blocks();
  b.fill(base, [-5, 5], [-1, 0.5], [-3.5, 3.5]);
  b.ring(band, [-5, 5], [0.5, 1.5], [-3.5, 3.5]);
  b.ring(wall, [-5, 5], [1.5, 4], [-3.5, 3.5]);
  // The front goes up past the roof, in steps.
  b.fill(wall, [-5, 5], [4, 4.5], [3, 3.5]); b.fill(wall, [-4.5, 1], [4.5, 5], [3, 3.5]); b.fill(wall, [-3.5, 0], [5, 5.5], [3, 3.5]);
  b.inside([-4.5, 4.5], [0.5, 4.5], [-3, 3], wash, concrete);
  const bay = b.opening('+z', 3.5, -2.25, 0.5, 3.5, 3, { light: 1.2 }), entry = b.opening('+z', 3.5, 1.5, 0.5, 1, 2), office = b.opening('+z', 3.5, 3.25, 1.5, 1.5, 1.5, { light: 0 });
  const sides = [b.opening('-x', -5, 0, 2.5, 2, 1, { light: 0 }), b.opening('+x', 5, -0.25, 2, 1.5, 1, { light: 0.4 })], back = b.opening('-z', -3.5, -1, 2.5, 2, 1, { light: 0 });
  b.scar('+z', 3.5, 4.4, 3.5, 1.1, 0.8, brick); b.scar('+z', 3.5, -4.45, 1.9, 0.9, 1.0, brick); b.scar('-x', -5, 2.3, 1.6, 1.5, 1.4, brick); b.scar('+x', 5, 2.2, 3.1, 1.6, 1.2, brick); b.scar('-z', -3.5, 2.8, 1.7, 1.7, 1.5, brick);
  b.streak('+z', 3.5, -4.25, 4.5, 0.4, 1.7, damp); b.streak('+z', 3.5, 0.6, 4.5, 0.35, 1.3, damp); b.streak('+x', 5, -2.6, 4, 0.6, 2.2, damp); b.streak('-x', -5, -2.2, 4, 0.5, 1.8, damp);
  b.lay();

  // Indoors: a car's pit with a trolley jack beside, a bench along the back, a tyre rack.
  const metal = b.within(iron), wood = b.within(timber);
  box([-2.5, 1.35, -2.6], [1.7, 0.07, 0.36], wood); for (const x of [-4.0, -1.1]) box([x, 0.9, -2.6], [0.08, 0.42, 0.3], metal);
  box([-3.2, 1.62, -2.65], [0.35, 0.22, 0.24], b.within(red)); box([-1.8, 1.55, -2.6], [0.2, 0.14, 0.18], metal);
  box([-2.3, 0.505, 0.6], [0.68, 0.025, 1.85], b.within(yellow)); box([-2.3, 0.515, 0.6], [0.55, 0.03, 1.7], b.within(dark)); drum([-3.9, 0.5, 0.5], 0.30, 0.88, 8, b.within(rust));

  // The roof falls to the back behind the front.
  const fall = (u, v) => [lerp(5.3, -5.3, u), lerp(3.98, 4.62, v) - 0.10 * Math.sin(Math.PI * u) * Math.sin(Math.PI * v), lerp(-3.95, 3.02, v)];
  loft([-5, 5].map((x) => [[x, 3.98, 3.0], [x, 4.52, 3.0], [x, 3.98, -3.5]]), STATIC, wash);
  roofing(fall, { rows: 2, cols: 8, waves: 2, thick: 0.04, paint: tin, mended: [[0, 2], [1, 5], [1, 6]], other: rust, gone: [[0, 6]] });
  // The coping on the steps of the front.
  for (const [x0, x1, y] of [[-5.05, -4.45, 4.5], [-4.55, -3.45, 5], [-3.55, 0.05, 5.5], [-0.05, 1.05, 5], [0.95, 5.05, 4.5]]) box([(x0 + x1) / 2, y + 0.045, 3.25], [(x1 - x0) / 2, 0.06, 0.31], concrete, [0, 0, between(-0.5, 0.5)]);
  // The board on it, its words long gone.
  fit({ by: [-1.75, 4.62, 3.5], yaw: 0 }, () => {
    box([0, 0, 0.06], [1.62, 0.42, 0.05], ochre, [0, 0, -1.2]);
    const ring = Array.from({ length: 8 }, (_, k) => [Math.cos((k + 0.5) * Math.PI / 4), Math.sin((k + 0.5) * Math.PI / 4)]);
    ring.forEach(([x, y], k) => { const [x1, y1] = ring[(k + 1) % 8]; facet([[x, y], [x1, y1], [x1 * 0.62, y1 * 0.62], [x * 0.62, y * 0.62]].map(([p, q]) => [-1.05 + p * 0.31, q * 0.31 + 0.02, 0.125]), STATIC, white({ at: [0, 3, 0] })); });
    for (const [x0, x1, y] of [[-0.55, 1.35, 0.10], [-0.55, 0.85, -0.16]]) facet([[x0, y - 0.07, 0.125], [x1, y - 0.09, 0.125], [x1, y + 0.05, 0.125], [x0, y + 0.07, 0.125]], STATIC, white({ at: [0, 3, 0] }));
  });

  // The roller door: its box, its slats down to a crooked foot with a striped edge.
  fit(bay, () => {
    const w = 1.75, foot = (x) => 1.62 + 0.05 * x, z = -0.14, n = 8;
    for (let i = 0; i < n; i++) {
      const y = (x, k) => lerp(foot(x), 3.0, (i + k) / n);
      const tone = between(0.88, 1.1);
      for (const [k0, z0, k1, z1] of [[0, z + 0.035, 0.7, z], [0.7, z, 1, z + 0.035]]) facet([[-w, y(-w, k0), z0], [w, y(w, k0), z0], [w, y(w, k1), z1], [-w, y(-w, k1), z1]], STATIC, scale(shutter({ at: [0, 3, 0] }), tone));
    }
    striped([-w + 0.02, foot(-w), z], [w - 0.02, foot(w), z], 0.10, 0.20, [yellow, black], 13, 0.9);
    box([0, 3.02, 0.10], [w + 0.25, 0.24, 0.17], iron);
    for (const s of [-1, 1]) { box([s * (w + 0.03), 1.4, 0.0], [0.07, 1.42, 0.09], iron); }
  });
  // Posts either side of the bay, where cars came in too close.
  for (const [x, lean] of [[-4.35, 0.10], [-0.15, -0.02]]) striped([x, -0.6, 4.05], [x + lean, 1.15, 4.05 + lean], 0.20, 0.20, [yellow, black], 7, 0);
  hull([[-4, 0.46, 3.45], [-0.5, 0.46, 3.45], [-4.2, -0.12, 5.0], [-0.3, -0.12, 5.0], [-4.2, -1, 5.0], [-0.3, -1, 5.0], [-4, -1, 3.45], [-0.5, -1, 3.45]], STATIC, concrete);
  door(entry, { frame: bleached, leaf: ochre, ledges: ochre, angle: 95, window: true, step: false });
  steps(1.5, 3.5, 1.4, 0.5, 1, concrete);
  window(office, { bars: [1, 0], nailed: 2, sill: concrete, lintel: false }); window(sides[0], { bars: [3, 0], sill: concrete, lintel: false }); window(sides[1], { bars: [1, 0], broken: true, sill: concrete, lintel: false }); window(back, { bars: [3, 0], nailed: 3, sill: concrete, lintel: false });
  // A tin awning over door and window.
  roofing((u, v) => [lerp(0.7, 4.75, u), lerp(2.85, 3.3, v), lerp(4.55, 3.5, v)], { rows: 1, cols: 4, waves: 2, thick: 0.035, paint: rust, ragged: 0.12 });
  for (const x of [0.85, 2.7, 4.6]) beam([x, 2.78, 4.4], [x, 2.35, 3.52], 0.06, 0.06, iron);

  for (const [x, y, z, t] of [[4.35, 0.0, 4.15, 0], [4.38, 0.2, 4.12, 0], [4.32, 0.4, 4.17, 3]]) tyre([x, y, z], 0.38, [t, 0, 0]);
  tyre([3.55, 0.36, 3.72], 0.38, [78, 0, 0]);
  // The sign on its pole by the road, a cog and a board come loose under it; and the stove's pipe on the roof.
  beam([4.75, -1, 5.0], [4.62, 6.0, 5.0], 0.20, 0.20, iron, { thin: 0.8 }); box([4.75, -0.35, 5.0], [0.34, 0.5, 0.34], concrete, [0, 8, 0]);
  carry(() => {
    const disc = (r, z) => Array.from({ length: 8 }, (_, k) => [Math.cos((k + 0.5) * Math.PI / 4) * r, Math.sin((k + 0.5) * Math.PI / 4) * r, z]);
    loft([disc(0.60, -0.08), disc(0.60, 0.08)], STATIC, white);
    for (let k = 0; k < 8; k++) if (k !== 6) box([Math.cos(k * Math.PI / 4) * 0.66, Math.sin(k * Math.PI / 4) * 0.66, 0], [0.13, 0.135, 0.065], white, [0, 0, k * 45]);
    for (const s of [-1, 1]) { const hub = disc(0.25, s * 0.092); facet(s > 0 ? hub : hub.reverse(), STATIC, iron({ at: [0, 3, 0] })); }
    box([0, -1.0, 0], [0.80, 0.17, 0.045], ochre, [0, 0, 7]);
  }, STATIC, [4.62, 6.35, 5.0], [0, 12, 3]);
  pipe([[-3.9, 4.2, -2.4], [-3.85, 5.9, -2.4]], 0.14, 6, rust); pipe([[-3.85, 5.95, -2.4], [-3.85, 6.02, -2.4], [-3.85, 6.22, -2.4]], [0.27, 0.27, 0.05], 6, rust);
  beam([-3.86, 5.4, -2.4], [-2.7, 4.45, -1.9], 0.03, 0.03, iron, { ends: [false, false] });
  // The fuel pump, its glass dark, its hose on the ground.
  const faded = stuff(0x8d4e40, { shift: 0.10, dirt: 0x776758, soiled: () => 0.3 });
  box([2.9, -0.35, 5.0], [0.55, 0.5, 0.4], concrete); box([2.9, 0.80, 5.0], [0.29, 0.66, 0.21], faded, [0, 0, 1.5]); box([2.88, 1.62, 5.0], [0.32, 0.20, 0.23], white, [0, 0, 1.5]);
  box([2.88, 1.62, 5.21], [0.23, 0.12, 0.035], glass[0], [0, 0, 1.5]); box([2.9, 0.72, 5.2], [0.2, 0.3, 0.03], white, [0, 0, 1.5]);
  drum([2.87, 1.78, 4.95], 0.22, 0.12, 8, faded, [0, 0, 1]);
  pipe([[3.2, 1.2, 5.0], [3.42, 1.0, 5.05], [3.45, 0.55, 5.1], [3.38, 0.22, 5.2], [3.2, 0.17, 5.5]], 0.035, 4, black, { flat: [0, 0, 1] });
  return finish({ height: -0.01, reach: 1.3 });
}

/** A water tower on four legs, 11 m high, on concrete footings 5 by 5 m. */
function waterTower() {
  seed('water tower');
  const paint = stuff(0x7f8b86, { shift: 0.05, dirt: 0x74513e, soiled: () => 0.14 }), band = stuff(0x8a5c4c, { shift: 0.08, dirt: 0x74513e, soiled: () => 0.2 }), leg = stuff(0x59625f, { shift: 0.12, dirt: 0x6b4a39, soiled: low(3.0, 0, 0.8, 0.15) });
  const base = kind(concrete, { run: [2, 2], course: [2, 2], chip: 0.12 });
  const b = blocks();
  for (const [x, z] of [[-2.5, -2.5], [1.5, -2.5], [-2.5, 1.5], [1.5, 1.5]]) b.fill(base, [x, x + 1], [-1, 0.5], [z, z + 1]);
  b.fill(base, [-0.5, 0.5], [-1, 0.5], [-0.5, 0.5]);
  b.lay();
  const foot = 1.95, head = 1.45, top = 6.9;
  const at = (x, z, y) => { const w = lerp(foot, head, (y - 0.5) / (top - 0.5)); return [x * w, y, z * w]; };
  const corners = [[-1, -1], [1, -1], [1, 1], [-1, 1]];
  corners.forEach(([x, z], i) => {
    const [x1, z1] = corners[(i + 1) % 4];
    beam(at(x, z, 0.45), at(x, z, top), 0.24, 0.24, leg); box(add(at(x, z, 0.52), [0, 0, 0]), [0.26, 0.05, 0.26], iron);
    for (const y of [2.6, 4.75]) beam(at(x, z, y), at(x1, z1, y), 0.13, 0.15, leg);
    [[0.7, 2.6], [2.6, 4.75], [4.75, 6.8]].forEach(([y0, y1], k) => {
      if (!(i === 1 && k === 0)) beam(at(x, z, y0), at(x1, z1, y1), 0.055, 0.055, leg, { ends: [false, false] });
      if (!(i === 2 && k === 1)) beam(at(x1, z1, y0), at(x, z, y1), 0.055, 0.055, leg, { ends: [false, false] });
    });
  });
  // One brace has let go and hangs.
  beam(at(1, -1, 2.55), [1.95, 0.75, -0.6], 0.055, 0.055, rust);
  pipe([[0, 0.45, 0], [0, 6.9, 0]], 0.19, 7, rust);
  // The walk round the tank's foot, and its railing.
  const round = (n, r, y, turn = 0.5) => Array.from({ length: n }, (_, k) => [Math.cos((k + turn) / n * 2 * Math.PI) * r, y, Math.sin((k + turn) / n * 2 * Math.PI) * r]);
  loft([round(10, 2.42, 6.88), round(10, 2.42, 7.0)], STATIC, iron);
  const [posts, rail] = [round(10, 2.34, 7.0), round(10, 2.34, 7.85)];
  posts.forEach((p, k) => {
    beam(p, rail[k], 0.06, 0.06, leg, { ends: [false, 0] });
    if (k === 6) return;
    beam(rail[k], rail[(k + 1) % 10], 0.065, 0.065, leg, { ends: [false, false] });
    beam(blend(p, rail[k], 0.5), blend(posts[(k + 1) % 10], rail[(k + 1) % 10], 0.5), 0.04, 0.04, leg, { ends: [false, false] });
  });
  // The tank: three courses of plates, a faded band round the middle one, a cone with a hatch.
  const r = 1.85, own = (from) => { const tones = Array.from({ length: 10 }, () => between(0.88, 1.1)); return (info) => scale(from(info), tones[info.k ?? 0]); };
  loft([round(10, 0.35, 6.55), round(10, r, 7.05), round(10, r, 7.95), round(10, r + 0.05, 7.98), round(10, r + 0.05, 8.06), round(10, r, 8.09), round(10, r, 8.85), round(10, r + 0.05, 8.88), round(10, r + 0.05, 8.96), round(10, r, 8.99), round(10, r, 9.75), round(10, r + 0.16, 9.78), round(10, r + 0.16, 9.88), round(10, 0.22, 10.75), round(10, 0.22, 10.95), round(10, 0.05, 11.1)],
    STATIC, [rust, own(paint), iron, rust, iron, own(band), iron, rust, iron, own(paint), iron, iron, own(tin), iron, iron]);
  // Rust run down from its seams.
  for (const [k, y, long, w] of [[1, 7.95, 0.8, 0.30], [2, 9.75, 0.75, 0.36], [2, 8.86, 0.6, 0.2], [7, 9.75, 0.7, 0.4], [4, 7.95, 0.6, 0.3]]) {
    const angle = (k + 1) / 10 * 2 * Math.PI, n = [Math.cos(angle), 0, Math.sin(angle)], side = [-n[2], 0, n[0]], mid = add(scale(n, r * Math.cos(Math.PI / 10) + 0.012), [0, y, 0]);
    const run = [[-w, 0], [w, 0], [w * 0.3, -long], [-w * 0.5, -long * 0.8]].map(([a, h]) => add(mid, add(scale(side, a), [0, h, 0])));
    facet(dot(facing(run), n) > 0 ? run : run.reverse(), STATIC, rust({ at: mid }));
  }
  ladder([-0.75, 0.0, 2.52], [-0.55, 8.0, 2.42], 0.46, 20, leg);
  // The hoops round the ladder, one of them torn open.
  for (const [i, y] of [3.0, 4.0, 5.0, 6.0].entries()) {
    const on = (k) => { const a = k / 6 * Math.PI; return [lerp(-0.75, -0.55, y / 8) + Math.cos(a) * 0.36, y, lerp(2.52, 2.42, y / 8) + Math.sin(a) * 0.62]; };
    for (let k = 0; k < (i === 1 ? 3 : 6); k++) beam(on(k), on(k + 1), 0.05, 0.03, leg, { ends: [false, false] });
  }
  for (const [x, z] of [[-0.68, 3.09], [-0.42, 2.80]]) beam([x, 2.95, z], [x + 0.08, 6.05, z - 0.04], 0.03, 0.05, leg, { ends: [false, false] });
  // The valve at the foot of its pipe, and the cabinet that ran the pump.
  pipe([[0.1, 0.95, 0], [0.75, 0.95, 0], [1.05, 0.80, 0], [1.15, 0.45, 0], [1.15, -1, 0]], 0.13, 6, rust, { flat: [0, 0, 1] });
  drum([0.32, 0.95, 0], 0.22, 0.10, 8, iron, [1, 0, 0]); drum([0.55, 0.95, 0], 0.06, 0.38, 5, iron);
  for (let k = 0; k < 6; k++) { const on = (n) => [0.55 + 0.20 * Math.cos(n * Math.PI / 3), 1.32, 0.20 * Math.sin(n * Math.PI / 3)]; beam(on(k), on(k + 1), 0.045, 0.045, red, { ends: [false, false] }); }
  box([-1.0, 0.1, -0.9], [0.45, 0.35, 0.3], concrete); box([-1.0, 1.05, -0.9], [0.36, 0.62, 0.22], leg, [0, 3, 0]); box([-1.0, 1.70, -0.88], [0.42, 0.04, 0.30], tin, [6, 3, 0]);
  box([-0.45, 1.05, -0.52], [0.03, 0.55, 0.30], paint, [0, 25, 0]); box([-0.92, 1.2, -0.67], [0.14, 0.10, 0.012], yellow, [0, 3, 0]);
  return finish({ height: -0.01, reach: 1.0 });
}

// --- Military and government. ---

/** A checkpoint, 12 by 9 m: the guards' post, a watchtower behind the barrier, sandbags and concrete. */
function checkpoint({ lit }) {
  seed('checkpoint');
  const olive = stuff(0x6a6d52, { shift: 0.09, dirt: 0x5b503f, soiled: low(1.8, 0.3, 0.7, 0.10) }), drab = stuff(0x5b5f4a, { shift: 0.12, dirt: 0x6a4b3a, soiled: () => 0.15 });
  const base = kind(concrete, { run: [2, 4], course: [1, 1], chip: 0.10 }), wall = kind(olive, { run: [2, 4], course: [2, 2] }), slab = kind(concrete, { run: [2, 4], course: [1, 1], chip: 0.13 }), floor = kind(timber, { run: [2, 4], course: [1, 1] });
  const b = blocks();
  b.fill(base, [-5.5, -2], [-1, 0.5], [-3, 0.5]);
  b.ring(base, [-5.5, -2], [0.5, 1], [-3, 0.5]);
  b.ring(wall, [-5.5, -2], [1, 3.5], [-3, 0.5]);
  b.fill(slab, [-6, -1.5], [3.5, 4], [-3.5, 1]);
  b.inside([-5, -2.5], [0.5, 3.5], [-2.5, 0], olive, concrete);
  // The tower's footings and its floor.
  for (const x of [1.5, 4]) for (const z of [-4, -1.5]) b.fill(base, [x, x + 0.5], [-1, 0.5], [z, z + 0.5]);
  b.fill(floor, [1.5, 4.5], [5, 5.5], [-4, -1]);
  b.fill(base, [-1.5, -1], [-1, 0.5], [2.5, 3]); b.fill(base, [4.5, 5], [-1, 0.5], [2.5, 3]);
  const entry = b.opening('+z', 0.5, -4.5, 0.5, 1, 2), look = b.opening('+z', 0.5, -3, 1.5, 1, 1, { light: 0 }), over = b.opening('+x', -2, -1.25, 1.5, 1.5, 1, { light: 0 }), left = b.opening('-x', -5.5, -1.5, 2, 1, 1, { light: 0.3 });
  b.scar('+x', -2, -2.5, 2.8, 0.9, 1.0, concrete); b.streak('+z', 0.5, -3.75, 3.5, 0.4, 1.7, damp); b.streak('+x', -1.5, 0.3, 4, 0.8, 0.4, damp); b.streak('+z', 1, -5.2, 4, 0.6, 0.45, damp); b.scar('-x', -5.5, 0.0, 1.6, 0.8, 1.0, concrete);
  b.lay();
  const metal = b.within(iron);
  box([-3.4, 1.15, -1.9], [0.75, 0.05, 0.38], b.within(timber)); box([-3.95, 0.85, -1.9], [0.06, 0.32, 0.3], metal); box([-3.1, 1.42, -2.0], [0.28, 0.20, 0.18], b.within(drab)); box([-4.7, 1.45, -2.3], [0.26, 0.95, 0.18], metal);
  door(entry, { frame: iron, leaf: drab, ledges: drab, angle: 112, step: false }); steps(-4.5, 0.5, 1.3, 0.5, 1, concrete);
  window(look, { frame: iron, bars: [1, 0], sill: concrete, lintel: false }); window(over, { frame: iron, bars: [2, 0], sill: concrete, lintel: false, lit }); window(left, { frame: iron, broken: true, sill: concrete, lintel: false });
  // Bags on the post's roof, and its whip aerial.
  carry(() => sandbags([[-5.4, 0.55], [-2.1, 0.55]], 2, { bank: false, gone: 0.35 }), STATIC, [0, 4, 0]); carry(() => sandbags([[-1.95, 0.3], [-1.95, -1.5]], 2, { bank: false, gone: 0.4 }), STATIC, [0, 4, 0]);
  beam([-5.2, 3.9, -2.7], [-5.35, 7.3, -2.8], 0.06, 0.06, iron, { thin: 0.4 }); box([-5.2, 4.12, -2.7], [0.16, 0.14, 0.16], drab);

  // The watchtower: splayed legs, braced; a parapet of planks and plate, a low tin roof on four posts.
  const legs = [[-1, -1], [1, -1], [1, 1], [-1, 1]], cx = 3, cz = -2.5, foot = 1.42, head = 1.12;
  const at = ([x, z], y) => { const w = lerp(foot, head, (y - 0.5) / 4.5); return [cx + x * w, y, cz + z * w]; };
  legs.forEach((l, i) => {
    const next = legs[(i + 1) % 4];
    beam(at(l, 0.45), at(l, 5.02), 0.23, 0.23, timber); beam(at(l, 2.7), at(next, 2.7), 0.10, 0.17, timber);
    beam(at(l, 0.7), at(next, 2.6), 0.07, 0.14, timber, { up: [0, 0.4, 1] }); if (i !== 2) beam(at(next, 2.8), at(l, 4.9), 0.07, 0.14, timber, { up: [0, 0.4, 1] });
    const [x, z] = l, corner = [cx + x * 1.38, 5.45, cz + z * 1.38];
    beam(corner, add(corner, [0, 2.12, 0]), 0.14, 0.14, timber);
  });
  for (const [side, dx, dz] of [['+z', 0, 1.42], ['+x', 1.42, 0], ['-z', 0, -1.42], ['-x', -1.42, 0]]) {
    fit({ by: [cx + dx, 5.5, cz + dz], yaw: SIDES[side][2] }, () => {
      const open = side === '+z' ? 0.45 : 1.45;
      for (const [y, h] of [[0.20, 0.17], [0.56, 0.16], [0.90, 0.14]]) box([(open - 1.45) / 2, y, 0.02], [(open + 1.45) / 2, h, 0.04], boarding, [between(-3, 3), 0, between(-1.5, 1.5)]);
      if (side === '+x') box([0.2, 0.56, 0.09], [0.78, 0.48, 0.025], rust, [0, 0, 3]);
      if (side === '+z') box([-0.62, 0.55, 0.09], [0.55, 0.42, 0.025], drab, [0, 0, -4]);
    });
  }
  const peak = [cx, 8.45, cz], eave = 1.95;
  legs.forEach(([x, z], i) => {
    const [x1, z1] = legs[(i + 1) % 4], a = [cx + x * eave, 7.42, cz + z * eave], c = [cx + x1 * eave, 7.42, cz + z1 * eave];
    roofing((u, v) => blend(blend(a, c, u), peak, v * 0.97), { rows: 2, cols: 1, thick: 0.05, lap: 0.12, paint: tin, mended: i === 1 ? [[0, 0]] : [], other: rust, ragged: 0.05 });
    beam(a, c, 0.10, 0.12, timber);
  });
  box([cx, 8.42, cz], [0.16, 0.10, 0.16], iron, [0, 45, 0]);
  // Its lamp, looking down the road.
  beam([4.25, 6.4, -1.0], [4.25, 6.85, -0.95], 0.07, 0.07, iron);
  pipe([[4.28, 7.05, -1.12], [4.29, 7.0, -0.98], [4.33, 6.90, -0.62]], [0.12, 0.22, 0.27], 8, drab); facet(Array.from({ length: 8 }, (_, k) => { const a = k * Math.PI / 4; return add([4.333, 6.892, -0.60], [Math.cos(a) * 0.22, Math.sin(a) * 0.22 * 0.97, Math.sin(a) * 0.22 * 0.26]); }), STATIC, glass[1]({ at: [0, 0, 0] }));
  ladder([3.75, 0, -0.42], [3.85, 6.3, -0.93], 0.5, 15, timber);

  // The barrier across the road, a little bent, its counterweight behind the post.
  box([-1.25, 0.95, 2.75], [0.17, 0.47, 0.17], drab); box([-1.25, 1.40, 2.75], [0.21, 0.06, 0.21], iron);
  striped([-1.25, 1.18, 2.98], [2.2, 1.24, 2.98], 0.11, 0.17, [red, white], 6, 0.8); striped([2.2, 1.24, 2.98], [4.95, 1.10, 3.02], 0.10, 0.16, [red, white], 5, 0.8);
  box([-1.75, 1.17, 2.98], [0.52, 0.06, 0.05], iron); box([-2.05, 1.12, 2.98], [0.22, 0.24, 0.17], concrete);
  beam([4.75, 0.45, 2.98], [4.75, 1.12, 2.98], 0.10, 0.10, drab); for (const s of [-1, 1]) beam([4.75, 0.95, 2.98 + s * 0.02], [4.75, 1.32, 2.98 + s * 0.14], 0.07, 0.06, drab);
  // A sign on the barrier.
  carry(() => { const disc = (r, z) => Array.from({ length: 8 }, (_, k) => [Math.cos((k + 0.5) * Math.PI / 4) * r, Math.sin((k + 0.5) * Math.PI / 4) * r, z]); loft([disc(0.33, -0.02), disc(0.33, 0.02)], STATIC, red); facet(disc(0.235, 0.032), STATIC, white({ at: [0, 0, 0] })); box([0, 0, 0.03], [0.17, 0.045, 0.012], black); }, STATIC, [1.7, 0.98, 3.09], [0, 0, 5]);

  sandbags([[-4.9, 3.1], [-3.2, 3.6], [-2.7, 2.4]], 4, { gone: 0.3 }); sandbags([[3.1, 1.0], [5.2, 1.1], [5.5, -0.7]], 4, { gone: 0.35 });
  carry(() => jersey(yellow), STATIC, [0.1, 0, 0.9], [0, 78, 0]); carry(() => jersey(), STATIC, [1.3, 0, 4.2], [0, 6, 0]);
  carry(hedgehog, STATIC, [3.7, 0, 4.25], [0, 25, 0]);
  return finish({ height: -0.01, reach: 1.1 });
}
/** A concrete road barrier, 2 m long, standing 0.5 m into the ground. */
function jersey(stripes) {
  const section = (x, k = 1) => [[-0.31, -0.5], [-0.31, 0.10], [-0.17, 0.36], [-0.11 * k, 0.86 * k + 0.86 * (1 - k) * 0.6], [0.11 * k, 0.86], [0.17, 0.36], [0.31, 0.10], [0.31, -0.5]].map(([z, y]) => [x, y, z]);
  const xs = [-1, -0.93, -0.55, -0.18, 0.18, 0.55, 0.90, 1], old = stripes ?? concrete, own = concrete({ at: [0, 0.6, 0] }), foul = scale(own, 0.86);
  loft(xs.map((x, i) => section(x, i === 7 ? 0.8 : 1)), STATIC, xs.slice(1).map((_, i) => ({ k, ...info }) => scale(stripes && (k === 2 || k === 4) && i % 2 === 1 ? old({ k, ...info }) : k === 1 || k === 5 || k === 0 || k === 6 ? foul : own, between(0.96, 1.04))));
  for (const x of [-0.5, 0.5]) beam([x - 0.06, 0.84, 0], [x + 0.06, 0.93, 0], 0.04, 0.04, rust);
}
/** Three crossed lengths of steel that stop a car. */
function hedgehog() {
  for (const [a, c] of [[[-0.62, 0, -0.42], [0.62, 1.15, 0.42]], [[0.66, 0, -0.30], [-0.60, 1.12, 0.36]], [[0.02, 0, 0.72], [-0.02, 1.18, -0.66]]]) {
    const way = unit(sub(c, a)), side = unit(cross(way, [0, 1, 0]));
    beam(sub(a, scale(way, 0.15)), c, 0.17, 0.05, rust, { up: cross(side, way) }); beam(sub(a, scale(way, 0.15)), c, 0.05, 0.17, rust, { up: cross(side, way) });
  }
}

/** A command block, 12 by 9 m and two storeys high, its upper corner shot away. */
function command({ lit }) {
  seed('command');
  const drab = stuff(0x6b6f60, { shift: 0.07, dirt: 0x5a5344, soiled: low(2.0, 0.4, 0.7, 0.12) }), pale = stuff(0x918e82, { shift: 0.06, dirt: 0x6c6657, soiled: () => 0.12 }), rib = stuff(0x9b978a, { shift: 0.06, dirt: 0x6c6657, soiled: low(1.5, 0.3, 0.7, 0.12) });
  const room = stuff(0x7d8577, { shift: 0.10 }), steel = stuff(0x4f5a52, { shift: 0.10, dirt: 0x6a4b3a, soiled: () => 0.2 });
  const base = kind(concrete, { run: [3, 6], course: [1, 1] }), lower = kind(drab, { run: [4, 5], course: [2, 2] }), upper = kind(pale, { run: [4, 5], course: [2, 2], chip: 0.10 }), column = kind(rib, { run: [2, 3], course: [2, 4], chip: 0.07 });
  const b = blocks();
  b.fill(base, [-6, 6], [-1, 0.5], [-4.5, 2.5]);
  b.ring(lower, [-6, 6], [0.5, 4], [-4.5, 2.5]); b.fill(lower, [-5.5, 5.5], [3.5, 4], [-4, 2]);
  b.ring(upper, [-6, 6], [4, 7.5], [-4.5, 2.5]); b.fill(upper, [-5.5, 5.5], [7, 7.5], [-4, 2]);
  b.ring(upper, [-6, 6], [7.5, 8], [-4.5, 2.5]);
  // The ribs between the windows, and the stairs' tower over the entrance with a slab before it.
  for (const x of [-6, -3.5, -1, 5.5]) b.fill(column, [x, x + 0.5], [-1, 7.5], [2.5, 3]);
  for (const x of [-6, -3, 0, 2.5, 5.5]) b.fill(column, [x, x + 0.5], [-1, 7.5], [-5, -4.5]);
  b.fill(column, [1.5, 4.5], [-1, 9], [1.5, 3.5]); b.fill(column, [1.5, 4.5], [3, 3.5], [3.5, 4.5]);
  b.inside([-5.5, 5.5], [0.5, 3.5], [-4, 2], room, concrete); b.inside([2, 4], [0.5, 3], [1.5, 3], room, concrete); b.inside([-5.5, 5.5], [4, 7], [-4, 2], room, concrete);
  const entry = b.opening('+z', 3.5, 3, 0.5, 2, 2.5, { deep: 2 }), slot = b.opening('+z', 3.5, 3, 4.5, 1, 3.5, { light: 0 });
  const bands = [[-4.5, 2], [-2, 2], [0.5, 2], [5, 1]], fronts = [2, 5.5].map((y, i) => bands.map(([x, wide], k) => b.opening('+z', 2.5, x, y, wide, 1, { light: i === 1 && k === 0 ? 1 : 0 })));
  const rears = [2, 5.5].map((y) => [[-4.5, 2], [-1.5, 1], [1.5, 1], [4.5, 2]].map(([x, wide]) => b.opening('-z', -4.5, x, y, wide, 1, { light: 0 })));
  const ends = ['-x', '+x'].flatMap((side) => [[-2, 2], [-3, 5.5], [-0.5, 5.5]].map(([z, y]) => b.opening(side, side === '-x' ? -6 : 6, z, y, 2, 1, { light: 0 })));
  // The corner that a shell took: blocks gone from the roof down, more of them higher up.
  b.clear([-6, -5], [6.5, 8], [1.5, 3]); b.clear([-6, -4], [7, 8], [1, 3]); b.clear([-6, -5.5], [6, 8], [0.5, 3]); b.clear([-5, -3.5], [7.5, 8], [2, 2.5]); b.clear([-6, -5.5], [5.5, 6], [2, 3]);
  b.scar('+z', 2.5, -4.6, 4.9, 1.5, 0.7, stain); b.streak('+z', 2.5, -2.0, 5.45, 1.2, 1.2, stain); b.streak('+z', 2.5, 0.7, 5.45, 0.8, 1.0, stain); b.streak('+z', 3.5, 1.9, 9, 0.6, 2.8, damp); b.streak('+z', 3.5, 4.2, 9, 0.35, 1.8, damp); b.streak('+z', 4.5, 2.2, 3.5, 0.5, 0.45, damp);
  b.streak('+x', 6, -2.6, 5.45, 1.0, 1.3, stain); b.streak('+x', 6, 1.6, 8, 0.7, 3.4, damp); b.streak('-x', -6, -3.6, 8, 0.7, 2.6, damp); b.streak('-x', -6, -2.3, 5.45, 0.9, 1.1, stain); b.streak('-z', -4.5, 3.6, 5.45, 1.0, 1.4, stain); b.streak('-z', -4.5, -1.4, 8, 0.6, 2.2, damp); b.scar('+x', 6, -0.2, 2.8, 1.3, 1.1, concrete); b.scar('-z', -4.5, 1.6, 4.3, 1.4, 0.8, concrete);
  b.lay();
  const wood = b.within(timber), metal = b.within(steel);
  box([2.6, 1.0, 0.2], [0.8, 0.5, 0.3], wood, [0, 8, 0]); box([3.9, 1.5, -0.8], [0.35, 1.0, 0.28], metal); box([-4.7, 4.9, 0.0], [0.3, 0.9, 0.35], metal, [0, 0, 5]);
  // Its bent rods, a slab of the roof hanging by them.
  for (const [p, q] of [[[-5.1, 7.25, 1.9], [-5.7, 7.35, 2.2]], [[-4.1, 7.2, 1.8], [-4.45, 6.95, 2.35]], [[-4.1, 7.7, 2.2], [-4.7, 7.9, 2.3]], [[-5.7, 6.4, 1.3], [-5.75, 6.9, 1.75]], [[-5.7, 5.9, 2.2], [-5.8, 6.35, 2.55]]]) beam(p, q, 0.045, 0.045, rust, { thin: 0.8 });
  hull([[-4.9, 6.95, 1.6], [-4.0, 7.0, 1.6], [-4.8, 6.55, 2.3], [-4.1, 6.6, 2.25], [-4.85, 7.1, 1.7], [-4.05, 7.2, 1.7], [-4.75, 6.75, 2.42], [-4.2, 6.78, 2.4]], STATIC, concrete);
  // Boards and a sheet of tin over what they could reach.
  box([-5.35, 5.35, 2.62], [0.65, 0.12, 0.03], boarding, [0, 0, 6]);

  const strip = { frame: steel, sill: concrete, lintel: false, set: -0.2 };
  fronts[0].forEach((o, i) => window(o, { ...strip, bars: [o.wide > 1 ? 2 : 0, 0], nailed: i === 1 ? 3 : i === 3 ? 2 : 0 }));
  fronts[1].slice(1).forEach((o, i) => window(o, { ...strip, bars: [o.wide > 1 ? 2 : 0, 0], lit: lit && i === 1 })); // The first went with the corner.
  rears.forEach((row, j) => row.forEach((o, i) => window(o, { ...strip, bars: [o.wide > 1 ? 2 : 0, 0], nailed: (i + j) % 3 === 1 ? 2 : 0 })));
  ends.forEach((o, i) => window(o, { ...strip, bars: [o.wide > 1 ? 2 : 0, 0], nailed: i === 3 || i === 1 ? 3 : 0 }));
  window(slot, { ...strip, bars: [0, 4], sill: false });
  // The entrance: steel leaves, one off its hinge; steps; posts under the slab.
  fit(entry, () => {
    for (const s of [-1, 1]) box([s * 1.0, 1.25, -0.1], [0.07, 1.27, 0.12], steel);
    box([0, 2.48, -0.1], [1.0, 0.07, 0.12], steel);
    carry(() => { box([0.47, 1.2, 0], [0.47, 1.19, 0.035], steel); box([0.47, 1.75, 0], [0.24, 0.28, 0.045], glass[0]); box([0.85, 1.05, 0], [0.03, 0.14, 0.09], iron); }, STATIC, [-0.96, 0.01, 0.02], [0, -108, 0]);
    carry(() => { box([-0.47, 1.2, 0], [0.47, 1.19, 0.035], steel); box([-0.47, 1.75, 0], [0.24, 0.28, 0.045], glass[0]); }, STATIC, [0.98, 0.0, -0.1], [2, 38, 2.5]);
  });
  for (const x of [1.72, 4.28]) box([x, 1.0, 4.28], [0.13, 2.01, 0.13], concrete);
  steps(3, 3.5, 3.0, 0.5, 2, concrete, { tread: 0.5 });
  sandbags([[-0.2, 4.3], [1.2, 4.3]], 4); sandbags([[4.9, 4.3], [5.9, 3.8]], 3);

  // The roof: the mast on its three legs, a dish, the ducts.
  const mast = [-3.6, -2.6], tip = 13.0;
  const tri = (y, w) => [0, 1, 2].map((k) => [mast[0] + Math.cos(k * 2.0944) * w, y, mast[1] + Math.sin(k * 2.0944) * w]);
  const wide = (y) => lerp(0.55, 0.14, (y - 7.5) / (tip - 7.5)), levels = [7.5, 8.9, 10.2, 11.4, tip];
  for (let k = 0; k < 3; k++) {
    beam(tri(7.45, wide(7.5))[k], tri(tip, wide(tip))[k], 0.075, 0.075, steel, { ends: [false, 0] });
    for (let i = 0; i + 1 < levels.length; i++) { const [a, c] = [tri(levels[i], wide(levels[i])), tri(levels[i + 1], wide(levels[i + 1]))]; beam(a[k], c[(k + 1) % 3], 0.045, 0.045, steel, { ends: [false, false] }); beam(c[k], c[(k + 1) % 3], 0.045, 0.045, steel, { ends: [false, false] }); }
  }
  beam([mast[0], tip - 0.1, mast[1]], [mast[0] + 0.05, tip + 1.5, mast[1]], 0.07, 0.07, steel, { thin: 0.5 });
  for (const [y, w] of [[tip - 0.1, 0.95], [tip - 0.75, 0.7]]) { beam([mast[0] - w, y, mast[1]], [mast[0] + w, y, mast[1]], 0.06, 0.06, steel); for (const s of [-1, 1]) beam([mast[0] + s * w, y - 0.4, mast[1]], [mast[0] + s * w, y + 0.4, mast[1]], 0.05, 0.05, steel); }
  for (const [x, z] of [[-5.8, -4.3], [-1.2, -4.3], [-3.6, 1.8]]) beam([mast[0], 11.4, mast[1]], [x, 7.95, z], 0.028, 0.028, iron, { ends: [false, false] });
  carry(() => {
    const ring = (r, z) => Array.from({ length: 9 }, (_, k) => [Math.cos(k / 9 * 2 * Math.PI) * r, Math.sin(k / 9 * 2 * Math.PI) * r, z]);
    loft([ring(0.16, -0.22), ring(0.55, -0.12), ring(0.82, 0.12), ring(0.78, 0.14), ring(0.5, -0.05), ring(0.1, -0.12)], STATIC, white);
    for (const a of [0.5, 2.6, 4.7]) beam([Math.cos(a) * 0.7, Math.sin(a) * 0.7, 0.08], [0, 0, 0.62], 0.035, 0.035, iron, { ends: [false, false] });
    box([0, 0, 0.62], [0.07, 0.07, 0.09], iron);
  }, STATIC, [0.1, 8.95, -1.4], [-32, 28, 0]);
  beam([0.1, 7.45, -1.55], [0.1, 8.85, -1.5], 0.13, 0.13, iron); box([4.2, 7.95, -2.2], [0.9, 0.5, 0.65], tin); drum([4.2, 8.4, -2.2], 0.4, 0.18, 8, iron); box([2.4, 7.75, -3.2], [0.45, 0.3, 0.45], iron);

  // The flagpole, leaning, what is left of a plain flag on it.
  box([-4.75, -0.35, 4.3], [0.42, 0.55, 0.42], concrete, [0, 10, 0]);
  const pole = (t) => add([-4.75, 0.15, 4.3], scale([-0.030, 1, 0.012], t * 8.2)), cloth = stuff(0x7a4a40, { shift: 0.12, dirt: 0x6b5a4c, soiled: () => 0.25 });
  beam(pole(0), pole(1), 0.13, 0.13, white, { thin: 0.6 }); box(pole(1.01), [0.09, 0.09, 0.09], yellow, [0, 45, 0]);
  const [f0, f1] = [pole(0.965), pole(0.80)], wave = [[0.55, 0.14, -0.05], [1.05, -0.08, -0.13], [1.62, 0.12, -0.28]];
  let last = [f0, f1];
  wave.forEach(([x, z, drop], i) => { const next = [add(f0, [x, drop, z]), add(f1, [x * (i === 2 ? 0.78 : 1), drop * 1.4 + (i === 2 ? 0.22 : 0), z])]; sheet([last[0], last[1], next[1], next[0]], STATIC, cloth); last = next; });
  return finish({ height: -0.01, reach: 1.3 });
}

// --- To dress a yard with. ---

/** 3 m of wire fence between two posts, a hole cut in it. */
function wireFence() {
  seed('wire fence');
  const steel = stuff(0x676c69, { shift: 0.12, dirt: 0x6b4a39, soiled: () => 0.3 }), wire = stuff(0x80857f, { shift: 0.10, dirt: 0x74513e, soiled: () => 0.2 });
  for (const [x, lean] of [[-1.5, 0.03], [0, -0.04], [1.5, 0]]) { beam([x, -1, 0], [x + lean, 2.2, 0], 0.09, 0.09, steel); beam([x + lean, 2.18, 0], [x + lean, 2.48, 0.24], 0.06, 0.06, steel); }
  beam([-1.5, 2.08, 0], [0, 2.05, 0], 0.05, 0.05, steel, { ends: [false, false] }); beam([0, 2.05, 0], [1.5, 2.08, 0], 0.05, 0.05, steel, { ends: [false, false] });
  mesh([-1.5, 0], [0, 0], 2.0, wire, { torn: [0.95, 0.2, 0.5, 0.95] }); mesh([0, 0], [1.5, 0], 2.0, wire);
  for (const k of [0.45, 0.95]) beam([-1.5, 2.18 + 0.3 * k, 0.24 * k], [1.5, 2.16 + 0.3 * k, 0.24 * k], 0.025, 0.025, rust, { ends: [false, false] });
  return finish({ height: -0.01, reach: 0.4 });
}
/** 3 m of plank fence, a plank down and two short. */
function plankFence() {
  seed('plank fence');
  for (const [x, lean] of [[-1.5, 0.05], [0, 0], [1.5, -0.06]]) beam([x, -1, -0.09], [x + lean, 1.55, -0.09], 0.14, 0.14, timber);
  for (const [y, tilt] of [[0.45, 0.02], [1.25, -0.04]]) beam([-1.6, y, -0.01], [1.6, y + tilt, -0.01], 0.05, 0.13, timber);
  let x = -1.62;
  for (let i = 0; i < 12; i++) {
    const wide = between(0.21, 0.27), high = i === 4 ? 0.7 : i === 9 ? 1.2 : between(1.6, 1.85), slant = between(-0.07, 0.07);
    if (i !== 7) hull([[0, -0.1], [wide - 0.03, -0.1], [0, high - slant], [wide - 0.03, high + slant]].flatMap(([a, y]) => [[a, y, 0.02], [a, y, 0.055]]).map((p) => moved([p], [x, 0, between(0, 0.0)], [0, 0, i === 10 ? 4 : 0])[0]), STATIC, bleached);
    x += wide + 0.02;
  }
  box([0.55, 0.10, 0.55], [0.12, 0.018, 0.85], bleached, [3, 24, 0]);
  return finish({ height: -0.01, reach: 0.5 });
}
function sandbagWall() {
  seed('sandbag wall');
  sandbags([[-1.4, 0.15], [0.6, 0], [1.35, -0.75]], 5, { gone: 0.35 });
  return finish({ height: -0.01, reach: 0.5 });
}
function roadBarrier() {
  seed('road barrier');
  jersey(yellow);
  return finish({ height: -0.01, reach: 0.5 });
}
/** A pole 7.5 m high, one of its lines cut and hanging. */
function powerPole() {
  seed('power pole');
  const porcelain = stuff(0x7a5546, { shift: 0.08 });
  beam([0, -1.2, 0], [0.12, 7.5, 0], 0.30, 0.30, timber, { thin: 0.7 });
  for (const [y, w, tilt] of [[6.95, 1.25, 0.05], [6.2, 0.95, -0.03]]) {
    beam([-w, y - tilt, 0.17], [w + 0.1, y + tilt, 0.17], 0.13, 0.15, timber);
    for (const x of [-w + 0.12, -w * 0.45, w * 0.62, w - 0.02]) pipe([[x, y + 0.06, 0.17], [x, y + 0.17, 0.17], [x, y + 0.24, 0.17], [x, y + 0.34, 0.17]], [0.05, 0.10, 0.06, 0.08], 6, porcelain);
    for (const s of [-1, 1]) beam([0.1, y - 0.6, 0.14], [s * w * 0.6, y - 0.05, 0.17], 0.05, 0.05, iron);
  }
  drum([0.42, 4.75, 0.12], 0.30, 0.85, 8, stuff(0x6f7673, { shift: 0.10, dirt: 0x6b4a39, soiled: () => 0.25 })); box([0.24, 5.1, 0.05], [0.14, 0.05, 0.12], iron); pipe([[0.42, 5.58, 0.12], [0.42, 5.7, 0.12], [0.42, 5.82, 0.12]], [0.05, 0.09, 0.05], 6, porcelain);
  pipe([[1.23, 7.15, 0.17], [1.32, 6.2, 0.25], [1.2, 4.6, 0.3], [1.42, 3.1, 0.35]], 0.018, 3, black);
  for (const [y, s] of [[1.6, 1], [2.1, -1], [2.6, 1]]) beam([0.03, y, 0], [0.03 + s * 0.30, y + 0.02, 0], 0.045, 0.045, iron);
  box([0.05, 1.75, 0.165], [0.15, 0.2, 0.015], yellow, [0, 0, 4]);
  return finish({ height: -0.01, reach: 0.6 });
}

const HOUSES = { farmhouse, barn, 'pump house': pumpHouse, garage, 'water tower': waterTower, checkpoint, command };
const PIECES = { 'wire fence': wireFence, 'plank fence': plankFence, 'sandbag wall': sandbagWall, 'road barrier': roadBarrier, 'power pole': powerPole };

/** The buildings, 16 m apart in a row, and after them the yard pieces, 5 m apart. `lit` lights three windows from inside, for
    the night: the farmhouse's, the checkpoint's and one of the command block's. `only` names the ones to make. */
function buildings({ lit = false, only, walled, roof = null } = {}) {
  stance(pose('Idle_Loop', 0));
  const models = {}, show = [];
  let x = 0;
  for (const [set, apart] of [[HOUSES, 16], [PIECES, 5]]) for (const [name, make] of Object.entries(set)) {
    if (only !== undefined && !only.includes(name)) continue;
    bare = name === walled;
    roofMode = name === walled ? roof : null;
    models[name] = make({ lit });
    bare = false;
    roofMode = null;
    show.push([models[name], 0, x, 0, 0, 0]);
    x += apart;
  }
  return { models, show };
}

/** The cells the building `name` fills, as [at, the name of what fills it]: at is [i, j, k] in half metres from the
    building's own origin. A soiled foot is its own block: the lowest two metres of plaster, and of stone the course at
    the ground and what lies under it. */
function cellsOf(name, { roof = null } = {}) {
  // The model made on the way is dropped again.
  const before = [vertices.length, poses.length];
  stance(pose('Idle_Loop', 0));
  roofMode = roof;
  HOUSES[name]({ lit: false });
  roofMode = null;
  [vertices.length, poses.length] = before;
  const walls = laid.map(([at, paint]) => {
    const made = NAMES.get(paint) ?? paint.made;
    return [at, at[1] < (FOOT[made] ?? -Infinity) ? `soiled_${made}` : made];
  });
  return [...walls, ...(CEILINGS[name]?.() ?? [])];
}
const FOOT = { plaster: 4, stone: 1 };
/* The study paints a room dark, so its roof need only be seen. The world lights a room by what is open to the sky, so
   under a roof that is only a model there has to be a ceiling of blocks: here inside the walls, right under it. */
const CEILINGS = {
  garage: () => Array.from({ length: 18 * 12 }, (_, i) => [[i % 18 - 9, 7, Math.floor(i / 18) - 6], 'wash']),
};
const NAMES = new Map([[plaster, 'plaster'], [stone, 'stone'], [brick, 'brick'], [timber, 'timber'], [concrete, 'concrete'], [bleached, 'boards'], [slate, 'slate']]);

export {
  buildings, cellsOf, lerp, between, pick, spread, parted, box, beam, pipe, drum, roofing, boards, fit, steps, leafOf, glass, glow,
  timber, bleached, boarding, dark, deck, iron, rust, tin, concrete, brick, plaster, stone, stain, damp, slate, teal,
};
