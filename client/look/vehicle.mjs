// The look study's car (task/look-study, never merged): an upright estate of the 1980s on tall tyres, in three
// states: `kept` by a survivor, `plain` as it was used every day, and the `wreck` of one. Its front is toward +z, its
// own left at +x, and its origin is on the ground at the middle between the axles.
//
// Each part is laid down by its own function where it sits on the closed car, and turned about the place it hinges at:
// the wheels about AXLES, the doors about HINGES, the bonnet about its back edge.
import {
  STATIC, linear, add, sub, scale, dot, random, mean, blend, facing, seed, stuff, toward, facet, hull, loft, moved, block,
  finish, pose, stance, carry,
} from './modelling.mjs';

const RADIUS = 0.385;
/** The middles of the wheels, of the left side (the right has x turned round): turning is about the axis x. */
export const AXLES = { front: [0.775, RADIUS, 1.275], rear: [0.775, RADIUS, -1.275] };
/** Where the left doors hinge, about the axis y; the bonnet, about x. */
export const HINGES = { front: [0.885, 0, 0.700], rear: [0.885, 0, -0.268], bonnet: [0, 1.120, 0.850] };

// --- Flat panels: outlines in two coordinates, cut and stained there, then laid on the car's planes. ---

/** The part of the convex outline where a u + b v <= c. */
function clip(outline, a, b, c) {
  const kept = outline.flatMap((p, i) => {
    const q = outline[(i + 1) % outline.length], from = a * p[0] + b * p[1] - c, to = a * q[0] + b * q[1] - c;
    return [...(from <= 1e-9 ? [p] : []), ...(from * to < 0 && Math.abs(from) > 1e-9 && Math.abs(to) > 1e-9 ? [blend(p, q, from / (from - to))] : [])];
  });
  return kept.length > 2 ? kept : [];
}
const area = (outline) => outline.reduce((sum, p, i) => { const q = outline[(i + 1) % outline.length]; return sum + p[0] * q[1] - q[0] * p[1]; }, 0) / 2;
/** What of a convex outline lies within a convex `cutter`, and the convex pieces that are left of it. */
function split(outline, cutter) {
  const round = area(cutter) < 0 ? [...cutter].reverse() : cutter, rest = [];
  let left = outline;
  for (const [i, p] of round.entries()) {
    const q = round[(i + 1) % round.length], a = q[1] - p[1], b = p[0] - q[0], c = a * p[0] + b * p[1];
    const off = clip(left, -a, -b, -c);
    if (off.length && Math.abs(area(off)) > 1e-6) rest.push(off);
    left = clip(left, a, b, c);
    if (!left.length || Math.abs(area(left)) < 1e-6) return { within: [], rest: [outline] };
  }
  return { within: left, rest };
}
const without = (outline, cutter) => split(outline, cutter).rest;
const box = (u0, u1, v0, v1) => [[u0, v0], [u1, v0], [u1, v1], [u0, v1]];
/** Below the line through `points`, [u, v] from low u to high, all is `paint`: a stain for each step of it. */
const below = (points, paint, foot = 0.2) => points.slice(1).map(([u, v], i) => [[[points[i][0], foot], [u, foot], [u, v], points[i]], paint]);

/** A field is the least of its planes [a, b, c], a + b u + c v: a body whose sides all bulge. */
const height = (field, [u, v]) => Math.min(...field.map(([a, b, c]) => a + b * u + c * v));
const raised = (field, by) => field.map(([a, b, c]) => [a + by, b, c]);
/** The plane through three points [u, v, height]. */
function through([u0, v0, h0], [u1, v1, h1], [u2, v2, h2]) {
  const det = (u1 - u0) * (v2 - v0) - (u2 - u0) * (v1 - v0);
  const b = ((h1 - h0) * (v2 - v0) - (h2 - h0) * (v1 - v0)) / det, c = ((u1 - u0) * (h2 - h0) - (u2 - u0) * (h1 - h0)) / det;
  return [h0 - b * u0 - c * v0, b, c];
}

/** A flat face seen from the side `out` points to. */
function face(points, out, paint, layer = 0) {
  const n = facing(points), round = dot(n, out) < 0 ? [...points].reverse() : points;
  const way = scale(n, (dot(n, out) < 0 ? -1 : 1) / (Math.hypot(...n) || 1));
  facet(round, STATIC, paint({ at: mean(points), n: way }), layer);
}
/** Lays outlines on `field`: `put` makes a point of (u, v, height). `stains`, [convex outline, paint], cover
    what they reach. One plane keeps one tone of its paint, and of each stain. `inward` shows its back instead. */
function skin(outlines, { field, put, paint, stains = [], inward = false }) {
  let parts = outlines.map((outline) => ({ outline, paint, key: 'own' }));
  for (const [k, [cutter, over]] of stains.entries()) {
    parts = parts.flatMap((part) => {
      const { within, rest } = split(part.outline, cutter);
      return [...(within.length ? [{ outline: within, paint: over, key: k }] : []), ...rest.map((outline) => ({ ...part, outline }))];
    });
  }
  const tones = new Map();
  for (const part of parts) {
    field.forEach(([a, b, c], i) => {
      let own = part.outline;
      field.forEach(([d, e, f], j) => { if (j !== i && own.length) own = clip(own, b - e, c - f, d - a + (j < i ? -1e-9 : 1e-9)); });
      if (!own.length || Math.abs(area(own)) < 1e-5) return;
      const points = own.map(([u, v]) => put(u, v, a + b * u + c * v)), key = `${part.key} ${i}`;
      const [u, v] = own[0], out = scale(sub(put(u, v, 1), put(u, v, 0)), inward ? -1 : 1);
      face(points, out, (info) => { if (!tones.has(key)) tones.set(key, part.paint(info)); return tones.get(key); });
    });
  }
}
/** The points of the line from p to q where `field` folds, with both ends. */
function folds(field, p, q) {
  const at = field.flatMap(([a, b, c], i) => field.slice(i + 1).flatMap(([d, e, f]) => {
    const from = a - d + (b - e) * p[0] + (c - f) * p[1], to = a - d + (b - e) * q[0] + (c - f) * q[1], k = from / (from - to), m = blend(p, q, k);
    return from * to < 0 && a + b * m[0] + c * m[1] < height(field, m) + 1e-6 ? [k] : [];
  }));
  return [0, ...at.sort((a, b) => a - b), 1].map((k) => blend(p, q, k));
}
/** The edge of a panel, `deep` inward from `field` along the line through `points`, seen from the side of `from`. */
function edge(points, { field, put, deep, paint, from }) {
  const along = points.slice(1).flatMap((q, i) => folds(field, points[i], q).slice(i ? 1 : 0));
  along.slice(1).forEach((q, i) => {
    const p = along[i], a = height(field, p), b = height(field, q), quad = [put(...p, a), put(...q, b), put(...q, b - deep), put(...p, a - deep)];
    face(quad, sub(put(...from, height(field, from)), mean(quad)), paint);
  });
}
/** A convex outline as thick as from `above` its field to `under` it. */
const slab = (outline, { field, put }, above, under, paint) =>
  hull(outline.flatMap((p) => [put(...p, height(field, p) + above), put(...p, height(field, p) - under)]), STATIC, paint);
/** A straight bar from a to b, `wide` and `high` its half sizes. */
function bar(a, b, wide, high, paint, up = [0, 1, 0]) {
  const way = sub(b, a), side = [way[1] * up[2] - way[2] * up[1], way[2] * up[0] - way[0] * up[2], way[0] * up[1] - way[1] * up[0]];
  const across = scale(side, wide / Math.hypot(...side));
  const over = [side[1] * way[2] - side[2] * way[1], side[2] * way[0] - side[0] * way[2], side[0] * way[1] - side[1] * way[0]];
  const top = scale(over, high / Math.hypot(...over));
  hull([a, b].flatMap((p) => [[1, 1], [1, -1], [-1, 1], [-1, -1]].map(([i, j]) => add(p, add(scale(across, i), scale(top, j))))), STATIC, paint);
}

// --- The planes of the car. ---

// Its side, x by (z, y): drawn in at the sill, a shallow crease at the handles, the shoulder leaning in above it; and
// all of it drawn in toward its nose and its tail.
const TAPER = [[0, 0], [0.1885, -0.13], [0.105, 0.07]];
const fielded = (rows) => rows.flatMap(([a, c]) => TAPER.map(([d, b]) => [a + d, b, c]));
const SIDE = fielded([[0.763, 0.20], [0.8554, 0.06], [1.205, -0.29]]);
// Its windows, x by (z, y), leaning in toward the roof.
const LIGHTS = fielded([[1.0680, -0.185]]);
const flank = (s) => (z, y, x) => [s * x, y, z];
const BELT = 1.14, SILL = 0.505, EAVES = 1.702;
// The windscreen, z by (x, y), swept back at its ends; the rear window, its -z by (x, y).
const SCREEN = [[1.720, 0, -0.80], [1.820, -0.20, -0.80], [1.820, 0.20, -0.80]];
const HATCH = [[2.698, 0, -0.31]];
const ahead = (x, y, z) => [x, y, z], astern = (x, y, z) => [x, y, -z], upward = (x, z, y) => [x, y, z];
/** The opening of a wheel arch about `z`, wider by `grow`: cut as half an octagon. */
const arch = (z, grow = 0) => [[0.455, 0.42], [0.430, 0.645], [0.245, 0.845], [-0.245, 0.845], [-0.430, 0.645], [-0.455, 0.42]]
  .map(([a, y]) => [z + a + Math.sign(a) * grow, y + (y > 0.8 ? grow : y > 0.6 ? 0.35 * grow : 0)]);

// --- Its parts. `d` is how this one is dressed: its paints and stains. ---

function wings(s, d, open) {
  const lay = { field: SIDE, put: flank(s), paint: d.wing?.[s] ?? d.body, stains: d.side(s) };
  const lip = 0.040;
  // The front wing up to the bonnet's edge, and the quarter behind the back door.
  skin(without(box(0.715, 1.945, 0.50, 1.040), arch(1.275, lip)), lay);
  skin([box(0.715, 0.842, 1.040, BELT)], lay);
  skin(without(box(-2.300, -1.000, 0.50, BELT), arch(-1.275, lip)), { ...lay, paint: d.body });
  if (!open) skin([box(0.84, 1.94, 1.00, 1.09)], { ...lay, field: raised(SIDE, -0.025), paint: d.dark, stains: [] });
  // The sill, black, between the wheels.
  skin([box(-0.80, 0.80, 0.425, SILL)], { ...lay, field: raised(SIDE, -0.012), paint: d.black, stains: d.clean ? [] : d.side(s) });
  for (const z of [1.275, -1.275]) {
    const [outer, inner] = [arch(z, lip), arch(z)].map((cut) => cut.map(([a, y]) => [a, Math.max(y, 0.50)])), at = ([a, y], by) => [s * (height(SIDE, [a, y]) + by), y, a];
    const heart = [s * 0.7, 0.4, z];
    for (let i = 0; i + 1 < outer.length; i++) {
      const [a, b, c, e] = [at(outer[i], 0), at(outer[i + 1], 0), at(inner[i + 1], 0.020), at(inner[i], 0.020)];
      face([a, b, c, e], [s, 0.4, 0], i === 0 || i === 4 ? d.foul : d.lip ?? (z > 0 ? lay.paint : d.body));
      const deep = [c, e].map(([, y, zz]) => [s * 0.46, y, zz]);
      face([e, c, ...deep], sub(heart, mean([c, e])), d.dark);
    }
    face(inner.map(([a, y]) => [s * 0.46, y, a]), [s, 0, 0], d.dark);
  }
  // The posts the doors shut on, and the ledge under the windows.
  for (const [a, b] of [[0.640, 0.800], [-0.345, -0.175], [-1.100, -0.880]]) {
    if (open) slab(box(a, b, 0.47, BELT), { field: SIDE, put: flank(s) }, -0.045, 0.11, d.black);
    else skin([box(a, b, a < -1 ? 0.86 : 0.50, BELT)], { field: raised(SIDE, -0.025), put: flank(s), paint: d.dark });
  }
  const ledge = (z) => [s * height(SIDE, [z, BELT]), BELT, z], within = (z) => [s * (height(LIGHTS, [z, BELT]) - 0.03), BELT, z];
  for (const [a, b] of [[-1.0, -1.5], [-1.5, -2.300]]) face([ledge(a), ledge(b), within(b), within(a)], [0, 1, 0], d.body);
  skin([box(-2.28, -1.0, 0.60, BELT)], { field: raised(LIGHTS, -0.03), put: flank(s), paint: d.lining, inward: true });
}

/** A door in its frame, with its glass: `front` or `rear`, of the side `s`. Its edges are there when it is `open`. */
function door(s, which, d, glass, open) {
  const front = which === 'front', put = flank(s), [back, fore] = front ? [-0.250, 0.700] : [-0.985, -0.268];
  const cut = arch(-1.275, 0.055), whole = box(back, fore, SILL + 0.012, BELT);
  const outlines = front ? [whole] : without(whole, cut);
  const paint = d.door?.[`${which}${s}`] ?? d.body;
  // The handle is sunk: a dark hollow under a bright bar.
  const [ha, hb] = front ? [-0.205, -0.075] : [-0.935, -0.805];
  skin(outlines, { field: SIDE, put, paint, stains: d.side(s) });
  skin([box(ha, hb, 1.012, 1.070)], { field: raised(SIDE, 0.004).slice(6), put, paint: d.dark });
  skin([box(ha + 0.016, hb - 0.016, 1.026, 1.050)], { field: raised(SIDE, 0.008).slice(6), put, paint: d.steel });
  if (open) {
    const line = [[back, BELT], [back, 1.0], [back, SILL + 0.012], [fore, SILL + 0.012], [fore, 1.0], [fore, BELT]], middle = [(back + fore) / 2, 0.9];
    line.slice(1).forEach((q, i) => {
      const m = blend(line[i], q, 0.5);
      edge([line[i], q], { field: SIDE, put, deep: 0.06, paint: d.shut, from: add(m, scale(sub(m, middle), 4)) });
    });
  }
  skin(outlines, { field: [[0.810, 0, 0]], put, paint: d.lining, inward: true, stains: open ? [[box(back + 0.08, fore - 0.10, 0.62, 0.80), d.trim]] : [] });
  const inner = (z) => put(z, BELT, 0.810), outer = (z) => put(z, BELT, height(SIDE, [z, BELT]));
  face([inner(back), inner(fore), outer(fore), outer(back)], [0, 1, 0], paint);
  // Its window frame, slim and black; the front one leans with the windscreen and has a quarter light.
  const on = { field: LIGHTS, put }, top = EAVES, lean = (y) => 0.700 - (y - BELT) * 0.672;
  const w = 0.034, foreAt = (y) => (front ? lean(y) : fore);
  slab([[foreAt(BELT) - w * 1.3, BELT - 0.01], [foreAt(BELT), BELT - 0.01], [foreAt(top), top], [foreAt(top) - w * 1.3, top]], on, 0.010, 0.028, d.black);
  slab(box(back, back + w, BELT - 0.01, top), on, 0.010, 0.028, d.black);
  slab([[back, top - 0.032], [foreAt(top - 0.032), top - 0.032], [foreAt(top), top], [back, top]], on, 0.011, 0.028, d.black);
  if (front) slab(box(0.355, 0.378, BELT - 0.01, BELT + (0.700 - 0.366) / 0.672), on, 0.006, 0.020, d.black);
  pane([[back + w, BELT], [foreAt(BELT) - w * 1.3, BELT], [foreAt(top - 0.03) - w * 1.3, top - 0.03], [back + w, top - 0.03]], on, d, glass);
  if (front && d.mirrors.includes(s)) mirror(s, d);
}

/** One window: `whole` is dark with a light streak across it, `half` is wound down so far, `shards` is what is left of
    it in the frame, and `none` is nothing. */
function pane(outline, { field, put }, d, glass, at0 = 0.42) {
  if (glass === 'none') return;
  const us = outline.map(([u]) => u), vs = outline.map(([, v]) => v);
  const [u0, u1, v0, v1] = [Math.min(...us), Math.max(...us), Math.min(...vs), Math.max(...vs)], wide = u1 - u0, high = v1 - v0;
  const at = (a, b) => [u0 + wide * a, v0 + high * b], on = raised(field, -0.012);
  if (glass === 'shards') {
    const bits = [[[0, 0], [0.30, 0], [0.13, 0.30], [0, 0.62]], [[0.30, 0], [0.52, 0], [0.44, 0.17]], [[0.66, 0], [1, 0], [1, 0.42], [0.86, 0.16]], [[0, 1], [0, 0.80], [0.16, 1]], [[0.72, 1], [1, 1], [1, 0.70]]];
    for (const bit of bits) {
      let piece = area(bit) < 0 ? [...bit].reverse().map((p) => at(...p)) : bit.map((p) => at(...p));
      piece = split(piece, outline).within;
      if (piece.length) skin([piece], { field: on, put, paint: random() < 0.5 ? d.streak : d.glass });
    }
    return;
  }
  const shut = glass === 'half' ? clip(outline, 0, 1, v0 + high * 0.40) : outline;
  // The sky lies across it in one broad streak and a thin one.
  const lean = 0.42 * high / wide, broad = Math.min(0.16, 0.13 / wide), streak = (a, w) => [[at(a, 0), at(a + w, 0), at(a + w + lean, 1), at(a + lean, 1)], d.streak];
  const stains = [streak(at0, broad), streak(at0 + broad * 1.4, broad * 0.3)];
  skin([shut], { field: on, put, paint: d.glass, stains });
}

function mirror(s, d) {
  bar([s * 0.850, 1.185, 0.575], [s * 0.945, 1.205, 0.560], 0.014, 0.012, d.black);
  hull([[0.905, 1.165, 0.545], [1.035, 1.170, 0.525], [1.035, 1.290, 0.525], [0.905, 1.295, 0.545], [0.925, 1.180, 0.590], [1.010, 1.185, 0.575], [1.010, 1.275, 0.575], [0.925, 1.280, 0.590]].map(([x, y, z]) => [s * x, y, z]), STATIC, d.black);
  face([[s * 0.915, 1.178, 0.541], [s * 1.025, 1.182, 0.5235], [s * 1.025, 1.278, 0.5235], [s * 0.915, 1.283, 0.541]], [0, 0, -1], d.streak);
}

/** The roof: thin and flat, a little wider than what carries it, on slim dark pillars. */
function roof(d, glass) {
  const chamfer = (a, k) => [[0, 0], [0.105, 0.07]].flatMap(([e, c]) => [[a + k * e, -k, k * c], [a + k * e, k, k * c]]);
  const low = EAVES + 0.020, field = [[1.798, -0.022, 0], [1.798, 0.022, 0], ...chamfer(low + 1.0 * 0.790, 1.0), [low + 0.36 * 0.420, 0, -0.36], [low + 0.55 * 2.215, 0, 0.55]];
  const round = [[0.735, -2.205], [0.788, -1.45], [0.780, 0.345], [0.42, 0.412], [-0.42, 0.412], [-0.780, 0.345], [-0.788, -1.45], [-0.735, -2.205]];
  skin([round], { field, put: upward, paint: d.top, stains: d.above });
  // The drip rail round it, and the lining under it.
  const rail = round.flatMap((p, i) => folds(field, p, round[(i + 1) % round.length]).slice(1));
  rail.forEach((p, i) => {
    const q = rail[(i + 1) % rail.length], m = blend(p, q, 0.5), foot = EAVES - 0.004;
    face([[p[0], height(field, p), p[1]], [q[0], height(field, q), q[1]], [q[0], foot, q[1]], [p[0], foot, p[1]]], [m[0], 0, m[1] + 0.9], d.rail);
  });
  face(round.map(([x, z]) => [x, EAVES - 0.004, z]), [0, -1, 0], d.lining);
  // The pillars: beside the windscreen, behind the doors and at the tail.
  const screen = (x, y) => height(SCREEN, [x, y]);
  for (const s of [-1, 1]) {
    const on = { field: LIGHTS, put: flank(s) };
    hull([[0.790, 1.130, screen(0.79, 1.13) + 0.012], [0.852, 1.130, 0.708], [0.790, 1.130, 0.68], [0.688, 1.712, screen(0.688, 1.712) + 0.012], [0.754, 1.712, 0.330], [0.688, 1.712, 0.29]].map(([x, y, z]) => [s * x, y, z]), STATIC, d.pillar);
    slab(box(-0.300, -0.215, BELT - 0.01, 1.71), on, -0.030, 0.06, d.pillar);
    slab(box(-1.085, -0.965, BELT - 0.01, 1.71), on, 0.004, 0.05, d.pillar);
    // The tail pillar leans with the rear window.
    const tail = (y) => -height(HATCH, [0, y]);
    hull([[BELT - 0.01, 0.125], [1.712, 0.120]].flatMap(([y, w]) => {
      const x = height(LIGHTS, [tail(y), y]);
      return [[x + 0.004, y, tail(y) + w], [x + 0.004, y, tail(y) + 0.035], [x - 0.045, y, tail(y)], [x - 0.11, y, tail(y)], [x - 0.06, y, tail(y) + w]];
    }).map(([x, y, z]) => [s * x, y, z]), STATIC, d.pillar);
    const quarter = [[tail(BELT) + 0.125, BELT], [-1.085, BELT], [-1.085, EAVES], [tail(EAVES) + 0.120, EAVES]];
    pane(quarter, on, d, glass[`quarter${s}`], 0.36);
    if (d.mesh.includes(s)) mesh(quarter, on, d);
  }
  // The windscreen, its header and the scuttle before it.
  const wide = (y) => 0.800 - (y - 1.13) * 0.175;
  slab([[-wide(1.660), 1.660], [wide(1.660), 1.660], [wide(1.712), 1.712], [-wide(1.712), 1.712]], { field: [SCREEN[0]], put: ahead }, 0.004, 0.03, d.pillar);
  pane([[-wide(1.13), 1.135], [wide(1.13), 1.135], [wide(1.665), 1.665], [-wide(1.665), 1.665]], { field: SCREEN, put: ahead }, d, glass.screen, 0.20);
  if (glass.screen === 'whole') for (const x of [-0.42, 0.22]) bar([x, 1.150, screen(x, 1.15) + 0.012], [x + 0.40, 1.205, screen(x + 0.40, 1.205) + 0.012], 0.007, 0.008, d.black, [0, 0, 1]);
  face([[-0.845, 1.138, 0.700], [0.845, 1.138, 0.700], [0.845, 1.128, 0.850], [-0.845, 1.128, 0.850]], [0, 1, 0], d.black);
}

/** Welded bars over a window. */
function mesh(outline, { field, put }, d) {
  const us = outline.map(([u]) => u), vs = outline.map(([, v]) => v), over = raised(field, 0.030);
  const [u0, u1, v0, v1] = [Math.min(...us), Math.max(...us), Math.min(...vs), Math.max(...vs)];
  const strip = (cutter) => { const { within } = split(outline, cutter); if (within.length) skin([within], { field: over, put, paint: d.weld }); };
  for (let i = 0; i < 8; i++) { const u = u0 + (u1 - u0) * i / 7, w = i % 7 ? 0.010 : 0.024; strip(box(u - w, u + w, v0, v1)); }
  for (let i = 0; i < 5; i++) { const v = v0 + (v1 - v0) * i / 4, w = i % 4 ? 0.010 : 0.024; strip(box(u0, u1, v - w, v + w)); }
  // One more along the leaning edge.
  const [foot, , , head] = outline;
  strip([foot, add(foot, [0.030, 0]), add(head, [0.030, 0]), head]);
}

/** The bonnet: a flat middle, its sides folded down over the wings and its front corners raised. */
function bonnet(d, open) {
  const tail = 0.850, nose = 1.985, x = (z, y) => height(SIDE, [z, y]) + 0.006;
  const rib = { y: [1.166, 1.182], in: [0.700, 0.640] };
  const flat = (z) => 1.156 - (z - tail) * 0.030, k = (z) => (z - tail) / (nose - tail), at = ([a, b], z) => a + (b - a) * k(z);
  for (const s of [-1, 1]) {
    const middle = through([0, tail, flat(tail) + 0.012], [0, nose, flat(nose) + 0.012], [s * 0.65, nose, flat(nose)]);
    const foot = (z) => at(rib.in, z) - 0.022 - 0.020 * k(z);
    skin([[[0, tail], [s * foot(tail), tail], [s * foot(nose), nose], [0, nose]]], { field: [middle], put: upward, paint: d.top, stains: d.over });
    const low = (z) => middle[0] + middle[1] * s * foot(z) + middle[2] * z, high = (z) => at(rib.y, z);
    const row = (z) => [[foot(z), low(z), z], [at(rib.in, z), high(z), z], [x(z, 1.13) - 0.050, high(z), z], [x(z, 1.13), 1.130, z], [x(z, 1.045), 1.045, z]].map(([a, y, zz]) => [s * a, y, zz]);
    const [a, m, b] = [tail, 1.45, nose].map(row);
    [[-s, 0.4, 0], [0, 1, 0], [s, 1, 0]].forEach((out, i) => {
      const tone = d.top({ at: a[i], n: out });
      for (const [p, q] of [[a, m], [m, b]]) face([p[i], p[i + 1], q[i + 1], q[i]], out, () => tone);
    });
    skin([box(tail, nose, 1.045, 1.130)], { field: raised(SIDE, 0.006), put: flank(s), paint: d.body, stains: d.side(s) });
    // The raised corner's blunt front, and the lip down to the grille between them.
    const lip = (p, back = 0) => [p[0] * 0.992, 1.052, nose + 0.024 - back];
    face([b[1], b[2], lip(b[2], 0.012), lip(b[1])], [0, 0.2, 1], d.top);
    face([b[2], b[3], b[4], lip(b[2], 0.012)], [s, 0.2, 1], d.top);
    face([b[0], b[1], lip(b[1])], [0, 0, 1], d.top);
    face([[0, flat(nose) + 0.012, nose], b[0], lip(b[1]), [0, 1.052, nose + 0.024]], [0, 0.2, 1], d.top);
    face([a[0], a[1], a[2], a[3], a[4], [0, 1.045, tail], [0, flat(tail) + 0.012, tail]], [0, 0, -1], d.black);
    // Its underside, a pressed frame round a hollow.
    if (open) face([a[4], b[4], lip(b[2]), [0, 1.052, nose + 0.024], [0, 1.045, tail]], [0, -1, 0], d.under);
    if (open) for (const [z0, z1] of [[0.95, 1.36], [1.44, 1.88]]) face([[s * 0.05, 1.042, z0], [s * 0.62, 1.042, z0], [s * 0.62, 1.044, z1], [s * 0.05, 1.044, z1]], [0, -1, 0], d.dark);
  }
}

/** Under the bonnet, for one that stands open. */
function engine(d) {
  for (const s of [-1, 1]) {
    face([[s * 0.66, 0.55, 0.85], [s * 0.66, 0.55, 1.93], [s * 0.66, 1.03, 1.93], [s * 0.66, 1.03, 0.85]], [-s, 0, 0], d.dark);
    face([[s * 0.66, 1.03, 0.85], [s * 0.66, 1.03, 1.93], [s * height(SIDE, [1.93, 1.03]), 1.038, 1.93], [s * height(SIDE, [1.45, 1.03]), 1.038, 1.45], [s * height(SIDE, [0.85, 1.03]), 1.038, 0.85]], [0, 1, 0], d.under);
  }
  face([[-0.66, 0.50, 0.848], [0.66, 0.50, 0.848], [0.66, 1.13, 0.848], [-0.66, 1.13, 0.848]], [0, 0, 1], d.under);
  face([[-0.66, 0.56, 0.848], [0.66, 0.56, 0.848], [0.66, 0.56, 1.93], [-0.66, 0.56, 1.93]], [0, 1, 0], d.dark);
  hull([[0.20, 0.60, 1.00], [0.30, 0.90, 1.00], [0.16, 0.96, 1.00], [0.20, 0.60, 1.62], [0.30, 0.90, 1.62], [0.16, 0.96, 1.62]].flatMap(([x, y, z]) => [[x, y, z], [-x, y, z]]), STATIC, d.iron);
  const ring = (y, r) => Array.from({ length: 8 }, (_, k) => [0.02 + r * Math.cos(k * Math.PI / 4), y, 1.28 + r * Math.sin(k * Math.PI / 4)]);
  loft([ring(0.95, 0.16), ring(1.03, 0.16), ring(1.05, 0.12)], STATIC, d.rusty);
  hull(block([0, 0.86, 1.84], [0.40, 0.17, 0.035]), STATIC, d.black);
  hull(block([-0.50, 0.90, 1.05], [0.10, 0.10, 0.09]), STATIC, d.trim);
  bar([0.12, 0.98, 1.60], [0.24, 1.00, 1.83], 0.030, 0.030, d.black);
  // The rod that props the bonnet up.
  bar([-0.63, 1.03, 1.50], [-0.61, 1.565, 1.30], 0.009, 0.009, d.steel);
}

/** The nose: the black grille between round headlamps, the wings' edges with the lamps stacked on them. */
function nose(d, { lamps, blind = [] }) {
  const paint = d.wing ?? {};
  // Black from one wing's edge to the other, a little sunk.
  face([[-0.700, 0.690, 1.950], [0.700, 0.690, 1.950], [0.700, 1.052, 1.950], [-0.700, 1.052, 1.950]], [0, 0, 1], d.dark);
  for (const [i, y] of [0.775, 0.827, 0.879, 0.931, 0.983, 1.035].entries()) {
    if (d.lost?.includes(i)) continue;
    const [w, z] = [0.425, 1.984];
    face([[-w, y - 0.015, z], [w, y - 0.015, z], [w, y + 0.012, z], [-w, y + 0.012, z]], [0, 0, 1], d.slat);
    face([[-w, y + 0.012, z], [w, y + 0.012, z], [w, y + 0.017, 1.950], [-w, y + 0.017, 1.950]], [0, 1, 0], d.slat);
  }
  for (const s of [-1, 1]) {
    face([[s * 0.425, 0.745, 1.986], [s * 0.447, 0.745, 1.986], [s * 0.447, 1.052, 1.986], [s * 0.425, 1.052, 1.986]], [0, 0, 1], d.black);
    // A round lamp in its ring.
    const ring = (r, z) => Array.from({ length: 10 }, (_, k) => [s * 0.568 + r * Math.cos((k + 0.5) * Math.PI / 5), 0.897 + r * Math.sin((k + 0.5) * Math.PI / 5), z]);
    const rim = [ring(0.126, 1.950), ring(0.126, 1.992), ring(0.100, 1.984)];
    rim.slice(1).forEach((b, i) => b.forEach((p, k) => {
      const j = (k + 1) % 10, quad = [rim[i][k], rim[i][j], b[j], p];
      face(quad, i === 1 ? [0, 0, 1] : sub(mean(quad), [s * 0.568, 0.897, 1.97]), blind.includes(s) ? d.rusty : d.steel);
    }));
    const eye = [s * 0.568, 0.897, blind.includes(s) ? 1.900 : 2.004];
    rim[2].forEach((p, k) => {
      const lens = [p, rim[2][(k + 1) % 10], eye];
      if (lamps) face(lens, [0, 0, 1], () => (k % 3 ? [1, 0.90, 0.66] : [1, 0.80, 0.50]), -1);
      else face(lens, [0, 0, 1], blind.includes(s) ? d.dark : d.lens);
    });
    // The wing's front, its corner cut, and on it the indicator over the side lamp.
    const own = paint[s] ?? d.body, out = (y, z = 1.945) => s * height(SIDE, [z, y]);
    face([[s * 0.700, 0.50, 1.972], [s * 0.805, 0.50, 1.972], [s * 0.805, 1.052, 1.972], [s * 0.700, 1.052, 1.972]], [0, 0, 1], own);
    face([[s * 0.805, 0.50, 1.972], [out(0.50), 0.50, 1.945], [out(0.66), 0.66, 1.945], [out(1.0), 1.0, 1.945], [out(1.052), 1.052, 1.945], [s * 0.805, 1.052, 1.972]], [s, 0, 1], own);
    face([[s * 0.700, 0.742, 1.972], [s * 0.700, 1.052, 1.972], [s * 0.700, 1.052, 1.950], [s * 0.700, 0.742, 1.950]], [-s, 0, 0], d.black);
    if (d.lost === undefined || s < 0) {
      hull(block([s * 0.757, 0.895, 1.976], [0.042, 0.118, 0.014]), STATIC, d.black);
      const lens = (y0, y1, colour, glow) => {
        const quad = [[s * 0.723, y0, 1.996], [s * 0.791, y0, 1.996], [s * 0.791, y1, 1.996], [s * 0.723, y1, 1.996]];
        face(quad, [0, 0, 1], lamps && glow ? () => glow : colour, lamps && glow ? -1 : 0);
        face([quad[1], quad[2], [s * 0.803, y1, 1.976], [s * 0.803, y0, 1.976]], [s, 0, 0.2], lamps && glow ? () => glow : colour, lamps && glow ? -1 : 0);
        face([quad[2], quad[3], [s * 0.723, y1, 1.976], [s * 0.803, y1, 1.976]], [0, 1, 0], colour);
      };
      lens(0.905, 1.005, d.amber);
      lens(0.785, 0.893, d.clear, [1, 0.74, 0.42]);
    }
  }
  // Under the grille the body's own apron, and dark below that.
  face([[-0.700, 0.560, 1.972], [0.700, 0.560, 1.972], [0.700, 0.742, 1.972], [-0.700, 0.742, 1.972]], [0, 0, 1], d.body);
  hull([[-0.70, 0.62, 1.96], [0.70, 0.62, 1.96], [-0.62, 0.43, 1.90], [0.62, 0.43, 1.90], [-0.62, 0.43, 1.74], [0.62, 0.43, 1.74], [-0.70, 0.62, 1.74], [0.70, 0.62, 1.74]], STATIC, d.black);
}

/** The tail: a lower gate that lets down, a window over it that lifts, and the lamps at the corners. */
function tail(d, { lamps, glass, plate }) {
  const back = [[2.345, 0, 0]], lay = { field: back, put: astern, paint: d.body, stains: d.behind };
  face([[-0.72, 0.62, -2.325], [0.72, 0.62, -2.325], [0.72, 1.135, -2.325], [-0.72, 1.135, -2.325]], [0, 0, -1], d.dark);
  skin([box(-0.668, 0.668, 0.735, 1.118)], { ...lay, stains: [...d.behind, [box(-0.13, 0.13, 1.045, 1.085), d.dark]] });
  face([[-0.668, 1.118, -2.345], [0.668, 1.118, -2.345], [0.668, 1.118, -2.325], [-0.668, 1.118, -2.325]], [0, 1, 0], d.body);
  // The crease goes round the car: a pressed line across the gate.
  for (const [y0, z0, y1, z1, up] of [[0.975, -2.345, 0.985, -2.353, -1], [0.985, -2.353, 0.997, -2.345, 1]]) face([[-0.64, y0, z0], [0.64, y0, z0], [0.64, y1, z1], [-0.64, y1, z1]], [0, up, -1], d.body);
  skin([box(-0.76, 0.76, 0.56, 0.722)], lay);
  for (const s of [-1, 1]) {
    const out = (y) => s * height(SIDE, [-2.300, y]);
    skin([box(...[s * 0.682, s * 0.800].sort((a, b) => a - b), 0.56, BELT)], lay);
    face([[s * 0.800, 0.56, -2.345], [out(0.56), 0.56, -2.300], [out(0.66), 0.66, -2.300], [out(1.0), 1.0, -2.300], [out(BELT), BELT, -2.300], [s * 0.800, BELT, -2.345]], [s, 0, -1], d.body);
    face([[s * 0.682, BELT, -2.345], [s * 0.800, BELT, -2.345], [out(BELT), BELT, -2.300], [out(BELT), BELT, -2.28], [s * 0.682, BELT, -2.28]], [0, 1, 0], d.body);
    // Red over amber over white, upright.
    hull(block([s * 0.744, 0.900, -2.348], [0.048, 0.165, 0.014]), STATIC, d.black);
    for (const [y0, y1, colour, glow] of [[0.955, 1.055, d.red, [0.75, 0.05, 0.02]], [0.848, 0.945, d.amber], [0.745, 0.838, d.clear]]) {
      const quad = [[s * 0.703, y0, -2.366], [s * 0.785, y0, -2.366], [s * 0.785, y1, -2.366], [s * 0.703, y1, -2.366]];
      face(quad, [0, 0, -1], lamps && glow ? () => glow : colour, lamps && glow ? -1 : 0);
    }
  }
  // The upper gate: a black frame about the glass.
  const on = { field: HATCH, put: astern }, wide = (y) => 0.735 - (y - BELT) * 0.170;
  const w = 0.045, top = EAVES;
  for (const s of [-1, 1]) slab([[s * wide(1.13), 1.130], [s * (wide(1.13) - w), 1.130], [s * (wide(top) - w), top], [s * wide(top), top]], on, 0.012, 0.03, d.pillar);
  slab([[-wide(1.13), 1.130], [wide(1.13), 1.130], [wide(1.185), 1.180], [-wide(1.185), 1.180]], on, 0.012, 0.03, d.pillar);
  slab([[-wide(1.66), 1.660], [wide(1.66), 1.660], [wide(top), top], [-wide(top), top]], on, 0.012, 0.03, d.pillar);
  pane([[-wide(1.18) + w, 1.180], [wide(1.18) - w, 1.180], [wide(1.66) - w, 1.660], [-wide(1.66) + w, 1.660]], on, d, glass, 0.55);
  if (plate) hull(block([0, 0.850, -2.350], [0.235, 0.055, 0.008]), STATIC, d.plate);
  bar([-0.52, 0.44, -2.10], [-0.54, 0.43, -2.42], 0.030, 0.030, d.rusty);
}

/** A bumper of pressed steel, black at its ends and those turned round the corner. `z` is its face, `way` its side. */
function bumper(z, way, d, { ends = [-1, 1], to = 0.70 } = {}) {
  const ring = (x, back = 0, more = 0) => [[0.10, 0.555 - more], [0.030, 0.555 - more], [0, 0.590], [0, 0.655], [0.030, 0.690 + more], [0.10, 0.690 + more]]
    .map(([deep, y]) => [x, y, z - way * (deep + back)]);
  loft([ring(-0.70), ring(to)], STATIC, d.bright);
  for (const s of ends) {
    const corner = [0.565, 0.680].flatMap((y) => [[s * 0.925, y, z - way * 0.13], [s * 0.925, y, z - way * 0.26], [s * 0.86, y, z - way * 0.27]]);
    hull([...ring(s * 0.70, -0.006, 0.008), ...ring(s * 0.84, 0.022), ...corner], STATIC, d.black);
  }
}

/** What the car stands on: floor, frame and axles, seen from low down and where a wheel is gone. */
function under(d) {
  hull(block([0, 0.50, 0], [0.80, 0.035, 0.80]), STATIC, d.dark);
  hull(block([0, 0.52, 0], [0.46, 0.05, 1.86]), STATIC, d.dark);
  hull(block([0, 0.55, -2.05], [0.78, 0.06, 0.24]), STATIC, d.dark);
  for (const z of [1.275, -1.275]) {
    bar([-0.68, RADIUS, z], [0.68, RADIUS, z], 0.045, 0.045, d.iron);
    hull(block([0.12, RADIUS, z], [0.12, 0.11, 0.12]), STATIC, d.iron);
  }
}

/** The cabin: two seats, a bench, the dash and its wheel. */
function cabin(d) {
  face([[-0.80, 0.545, -1.0], [0.80, 0.545, -1.0], [0.80, 0.545, 0.80], [-0.80, 0.545, 0.80]], [0, 1, 0], d.dark);
  face([[-0.80, 0.545, 0.80], [0.80, 0.545, 0.80], [0.80, 1.13, 0.80], [-0.80, 1.13, 0.80]], [0, 0, -1], d.dark);
  face([[-0.76, 0.80, -1.25], [0.76, 0.80, -1.25], [0.76, 0.80, -2.30], [-0.76, 0.80, -2.30]], [0, 1, 0], d.lining);
  for (const x of [-0.36, 0.36]) {
    hull([[0.25, 0.60, -0.24], [0.25, 0.60, 0.26], [0.26, 0.80, 0.28], [0.26, 0.76, -0.24], [0.20, 0.835, 0.22], [0.20, 0.80, -0.20]].flatMap(([a, y, z]) => [[x + a, y, z], [x - a, y, z]]), STATIC, d.seat);
    const back = (y, z, w, t) => [[x - w, y, z], [x - w * 0.72, y, z + t], [x + w * 0.72, y, z + t], [x + w, y, z], [x + w * 0.9, y, z - t * 0.6], [x - w * 0.9, y, z - t * 0.6]];
    loft([back(0.76, -0.20, 0.25, 0.07), back(1.08, -0.29, 0.26, 0.08), back(1.32, -0.36, 0.19, 0.06)], STATIC, d.seat);
    hull(block([x, 1.425, -0.375], [0.120, 0.068, 0.040]), STATIC, d.seat);
  }
  hull([[0.64, 0.60, -0.66], [0.64, 0.82, -0.64], [0.64, 0.60, -1.12], [0.64, 0.78, -1.12]].flatMap(([a, y, z]) => [[a, y, z], [-a, y, z]]), STATIC, d.seat);
  hull([[0.64, 0.74, -1.04], [0.64, 0.74, -1.20], [0.62, 1.24, -1.16], [0.62, 1.24, -1.27]].flatMap(([a, y, z]) => [[a, y, z], [-a, y, z]]), STATIC, d.seat);
  // The dash is a shelf from door to door, a hump before the driver.
  hull([[0.79, 1.115, 0.79], [0.79, 1.105, 0.52], [0.79, 0.98, 0.46], [0.79, 0.86, 0.56], [0.79, 0.86, 0.79]].flatMap(([a, y, z]) => [[a, y, z], [-a, y, z]]), STATIC, d.trim);
  hull([[0.17, 1.10, 0.62], [0.57, 1.10, 0.62], [0.19, 1.165, 0.54], [0.55, 1.165, 0.54], [0.19, 1.03, 0.45], [0.55, 1.03, 0.45], [0.19, 1.145, 0.47], [0.55, 1.145, 0.47]], STATIC, d.black);
  carry(() => {
    const ring = (r, z) => Array.from({ length: 8 }, (_, k) => [r * Math.cos((k + 0.5) * Math.PI / 4), r * Math.sin((k + 0.5) * Math.PI / 4), z]);
    const rows = [ring(0.200, 0), ring(0.172, 0)];
    for (const out of [-1, 1]) for (let k = 0; k < 8; k++) face([rows[0][k], rows[0][(k + 1) % 8], rows[1][(k + 1) % 8], rows[1][k]], [0, 0, out], d.black);
    for (const s of [-1, 1]) bar([0, 0, 0], [s * 0.185, 0.02, 0], 0.010, 0.022, d.black);
    bar([0, 0, 0], [0, 0, 0.22], 0.026, 0.026, d.black);
  }, STATIC, [0.36, 1.085, 0.335], [28, 0, 0]);
}

/** A solid turned about the axis x: its `profile` of [x, radius] from the back to the front, a paint for each step. */
function lathe(profile, sides, paints, bend = (p) => p) {
  const ring = ([x, r]) => Array.from({ length: sides }, (_, k) => { const a = (k + 0.5) / sides * 2 * Math.PI; return bend([x, r * Math.cos(a), r * Math.sin(a)]); });
  const rings = profile.map(ring);
  for (let i = 0; i + 1 < rings.length; i++) {
    const [dx, dr] = sub(profile[i + 1], profile[i]);
    for (let k = 0; k < sides; k++) {
      const a = (k + 1) / sides * 2 * Math.PI, j = (k + 1) % sides;
      face([rings[i][k], rings[i][j], rings[i + 1][j], rings[i + 1][k]], [-dr, dx * Math.cos(a), dx * Math.sin(a)], (info) => paints[i]({ ...info, k }));
    }
  }
  face(rings.at(-1), [1, 0, 0], paints.at(-1));
  return rings;
}

/** A wheel about its own middle, its outer face toward +x: a tyre of 12 sides, two rows of heavy blocks set a half
    step apart, and a pressed steel rim. `flat` is how far it has gone down. */
function wheel(d, { flat = 0 } = {}) {
  const low = flat - RADIUS;
  // Rubber that would be under the ground lies on it instead, and bulges.
  const lie = ([x, y, z]) => (flat && y < low + 0.10 ? [x * (1 + 0.35 * Math.min((low + 0.10 - y) / 0.12, 1)), Math.max(y, low), y < low ? z * 1.10 : z] : [x, y, z]);
  const hole = (info) => (info.k % 2 ? d.dark : d.rim)(info);
  const [back] = lathe([[-0.090, 0.225], [-0.120, 0.342], [0.120, 0.342], [0.106, 0.236], [0.112, 0.206], [0.050, 0.105], [0.092, 0.058]], 12, [d.tyre, d.tyre, d.tyre, d.rim, hole, d.rim, d.steel], lie);
  face(back, [-1, 0, 0], d.dark);
  for (let k = 0; k < 24; k++) {
    const s = k % 2 ? 1 : -1, angle = k / 24 * 2 * Math.PI, a = 0.130;
    const [low0, top, foot] = [[-0.030, 0.328], [0.096, RADIUS + 0.006], [0.116, 0.318]].map(([x, r]) => [-a, a].map((by) => lie([s * x, r * Math.cos(angle + by), r * Math.sin(angle + by)])));
    const out = [0, Math.cos(angle), Math.sin(angle)], along = [0, -Math.sin(angle), Math.cos(angle)];
    face([low0[0], low0[1], top[1], top[0]], out, d.tread);
    face([top[0], top[1], foot[1], foot[0]], add(out, [s, 0, 0]), d.tread);
    for (const i of [0, 1]) face([low0[i], top[i], foot[i]], scale(along, i ? 1 : -1), d.tyre);
  }
}

/** What is left where a wheel is gone: the drum and its hub. */
const drum = (d) => lathe([[-0.10, 0.165], [0, 0.165], [0.020, 0.140], [0.022, 0.065], [0.075, 0.050]], 8, [d.rusty, d.rusty, d.iron, d.rusty, d.rusty]);

/** The rack over the roof with what a survivor carries: a spare wheel, cans and a rolled tarpaulin. */
function rack(d) {
  const [w, z0, z1, floor, rail] = [0.640, 0.200, -1.980, 1.868, 1.985], r = 0.015;
  for (const s of [-1, 1]) {
    for (const y of [floor, rail]) bar([s * w, y, z0], [s * w, y, z1], r, r, d.weld);
    for (const z of [0.12, -0.90, -1.90]) { bar([s * (w + 0.110), 1.725, z], [s * w, floor, z], r, r * 1.3, d.weld, [0, 0, 1]); bar([s * w, floor, z], [s * w, rail, z], r, r, d.weld, [0, 0, 1]); }
  }
  for (const z of [z0, z1]) bar([-w, floor, z], [w, floor, z], r, r, d.weld);
  for (const z of [z0, z1]) bar([-w, rail, z], [w, rail, z], r, r, d.weld);
  // The spare lies flat before, leaning on the roll.
  carry(() => wheel(d), STATIC, [-0.17, 2.005, -0.270], [15, 0, 86]);
  const roll = (x, r2, dip) => Array.from({ length: 6 }, (_, k) => [x, 2.012 + dip + r2 * Math.cos(k / 3 * Math.PI + 0.35), -0.860 + r2 * 1.08 * Math.sin(k / 3 * Math.PI + 0.35)]);
  loft([roll(-0.66, 0.105, -0.01), roll(-0.38, 0.140, 0.004), roll(0.36, 0.136, 0), roll(0.68, 0.112, -0.012)], STATIC, d.tarp, { ends: [0.03, 0.03], inside: d.fold });
  for (const x of [-0.37, 0.35]) loft([roll(x - 0.022, 0.150, 0.003), roll(x + 0.022, 0.150, 0.003)], STATIC, d.strap);
  for (const [x, z, paint, turn] of [[0.505, -1.235, d.can, 2], [0.500, -1.590, d.canRed, -3], [0.20, -1.42, d.can, 88]]) carry(() => jerrycan(d, paint), STATIC, [x, floor + 0.012, z], [0, turn, 0]);
  // A crate of what was found.
  hull(block([-0.30, floor + 0.155, -1.52], [0.27, 0.145, 0.36]), STATIC, d.wood);
  // More of it in the boot, behind the mesh.
  hull([[-0.55, 0.80, -1.45], [0.15, 0.80, -1.38], [-0.62, 0.80, -1.95], [0.08, 0.80, -1.98], [-0.55, 1.20, -1.45], [0.15, 1.20, -1.38], [-0.62, 1.20, -1.95], [0.08, 1.20, -1.98]], STATIC, d.wood);
  hull([[0.24, 0.80, -1.45], [0.70, 0.80, -1.45], [0.24, 0.80, -2.05], [0.70, 0.80, -2.05], [0.34, 1.24, -1.60], [0.60, 1.18, -1.60], [0.36, 1.10, -1.95], [0.60, 1.08, -1.95]], STATIC, d.tarp);
}

/** A can of twenty litres, its broad sides toward x. */
function jerrycan(d, paint) {
  const [w, h, t] = [0.165, 0.425, 0.080];
  hull([[t, 0, w], [t, 0, -w], [t, h - 0.10, w], [t, h - 0.03, -w], [t - 0.020, h, w - 0.115], [t - 0.020, h, -w + 0.030]].flatMap(([x, y, z]) => [[x, y, z], [-x, y, z]]), STATIC, paint);
  // The cross pressed in the side that looks out of the rack.
  for (const way of [-1, 1]) face([[t + 0.004, 0.060, way * 0.125], [t + 0.004, 0.060, way * 0.090], [t + 0.004, 0.310, way * -0.125], [t + 0.004, 0.310, way * -0.090]], [1, 0, 0], d.pressed);
  hull([[0.045, h - 0.01, -0.125], [0.045, h - 0.01, 0.045], [0.040, h + 0.038, -0.105], [0.040, h + 0.038, 0.020]].flatMap(([x, y, z]) => [[x, y, z], [-x, y, z]]), STATIC, paint);
  hull(moved(block([0, 0, 0], [0.026, 0.030, 0.026]), [0, h - 0.030, 0.110], [40, 0, 0]), STATIC, d.steel);
}

// --- The three cars. ---

/** The paint of the body, `tone`, paler where the sun lies on it. */
const painted = (tone, pale) => ({ n = [0, 0, 0] }) => scale(blend(linear(tone), linear(pale), n[1] > 0.6 ? 0.75 : n[1] > 0.12 ? 0.35 : 0.08), 1 + 0.05 * (2 * random() - 1));

/** What all three share; a state adds to it. */
function dress(own) {
  const body = own.body;
  const d = {
    top: body, shut: stuff(0x2b2722, { shift: 0.05 }), foul: body, rail: stuff(0x34322d, { shift: 0.05 }), pillar: stuff(0x23231f, { shift: 0.08 }),
    black: stuff(0x2b2a27, { shift: 0.10 }), dark: stuff(0x171512, { shift: 0.08 }), slat: stuff(0x3a3935, { shift: 0.08 }), under: stuff(0x4b3f34, { shift: 0.10 }),
    glass: stuff(0x27343a, { shift: 0.06 }), streak: stuff(0x64777b, { shift: 0.06 }),
    steel: stuff(0x9a9990, { shift: 0.08 }), bright: stuff(0x8f8e86, { shift: 0.05 }), rim: stuff(0x8a877c, { shift: 0.08, dirt: 0x5a4d3c, soiled: () => 0.25 }), iron: stuff(0x55504a, { shift: 0.15 }),
    rusty: stuff(0x684836, { shift: 0.18 }), pressed: stuff(0x2f3027, { shift: 0.1 }), lens: stuff(0xb9c0b8, { shift: 0.16 }), amber: stuff(0xa8682f, { shift: 0.08 }), clear: stuff(0xb9b7a8, { shift: 0.08 }), red: stuff(0x7c1f18, { shift: 0.08 }),
    plate: stuff(0xb7b095, { shift: 0.04 }), tyre: stuff(0x2a2826, { shift: 0.10 }), tread: stuff(0x3a3733, { shift: 0.14, dirt: 0x5d4f3c, soiled: () => 0.2 }),
    lining: stuff(0x5f5545, { shift: 0.08 }), trim: stuff(0x3d352b, { shift: 0.10 }), seat: stuff(0x75624b, { shift: 0.12 }),
    mirrors: [-1, 1], mesh: [], side: () => [], above: [], over: [], behind: [],
  };
  return { ...d, ...own };
}

const STATES = {
  kept() {
    const body = painted(0x94783c, 0xa8915f), mud = stuff(0x5d4c37, { shift: 0.10 }), rust = stuff(0x6f4a36, { shift: 0.12 });
    const other = painted(0x5f6a5c, 0x7f8776);
    return {
      d: dress({
        body, foul: mud, wing: { 1: other }, door: { 'rear-1': other }, mesh: [-1, 1],
        // Thrown up round the wheels, low between them.
        side: (s) => [
          ...below(s > 0 ? [[-2.4, 0.86], [-1.95, 1.03], [-1.30, 0.97], [-0.88, 0.99], [-0.66, 0.70], [0.16, 0.61], [0.56, 0.72], [0.82, 1.02], [1.60, 0.95], [2.1, 0.74]]
            : [[-2.4, 0.95], [-2.10, 0.90], [-1.74, 1.06], [-0.96, 0.96], [-0.52, 0.66], [0.30, 0.64], [0.74, 0.93], [1.22, 1.00], [1.80, 0.90], [2.1, 0.92]], mud),
        ],
        behind: below([[-0.9, 1.00], [-0.40, 0.84], [0.12, 0.93], [0.52, 0.82], [0.9, 0.96]], mud),
        above: [[[[0.62, 0.45], [0.20, 0.45], [0.40, 0.16], [0.80, 0.10]], rust]],
        weld: stuff(0x4b4640, { shift: 0.12, dirt: 0x6e452e, soiled: () => 0.35 }), tarp: stuff(0x65694f, { shift: 0.12 }), fold: stuff(0x44472f), strap: stuff(0x33291f), can: stuff(0x4f5a41, { shift: 0.10 }), canRed: stuff(0x7a4132, { shift: 0.10 }), wood: stuff(0x7d6b50, { shift: 0.14 }),
        tread: stuff(0x4a4238, { shift: 0.14, dirt: 0x64533c, soiled: () => 0.5 }), rim: stuff(0x7f7768, { shift: 0.08, dirt: 0x5d4c37, soiled: () => 0.45 }),
      }),
      glass: { screen: 'whole', hatch: 'whole', front1: 'half', 'front-1': 'half', rear1: 'whole', 'rear-1': 'whole', quarter1: 'none', 'quarter-1': 'none' },
      steer: 14, rack: true, mended: true,
    };
  },
  plain() {
    const body = painted(0x9d9374, 0xb3aa8c), dust = stuff(0x857759, { shift: 0.05 }), rust = stuff(0x6f4a36, { shift: 0.12 }), deep = stuff(0x54392a, { shift: 0.12 });
    return {
      d: dress({
        body, clean: true,
        side: (s) => [
          ...(s > 0 ? [
            [[[0.95, 0.84], [1.62, 0.84], [2.0, 0.92], [2.0, 1.04], [1.62, 1.005], [1.20, 0.940]], rust],
            [[[1.60, 0.40], [2.0, 0.40], [2.0, 0.95], [1.60, 0.90]], deep],
            [[[0.70, 0.46], [0.90, 0.46], [0.86, 0.72], [0.70, 0.80]], rust],
          ] : []),
          ...below([[-2.4, 0.66], [-2.0, 0.72], [-1.6, 0.64], [-0.75, 0.60], [-0.2, 0.57], [0.3, 0.60], [0.72, 0.68], [1.0, 0.62], [2.1, 0.66]], dust),
        ],
        behind: below([[-0.9, 0.74], [-0.3, 0.80], [0.3, 0.75], [0.9, 0.80]], dust),
      }),
      glass: { screen: 'whole', hatch: 'whole', front1: 'whole', 'front-1': 'whole', rear1: 'whole', 'rear-1': 'whole', quarter1: 'whole', 'quarter-1': 'whole' },
      plate: true,
    };
  },
  wreck() {
    const body = painted(0x5a6a74, 0x86918f), rust = stuff(0x6d4935, { shift: 0.14 }), deep = stuff(0x4a3125, { shift: 0.16 });
    return {
      d: dress({
        body, foul: rust, lip: rust, mirrors: [-1], lost: [2, 3],
        // From the sills up and about the arches, and in runs from under the windows.
        side: (s) => [
          ...below(s > 0 ? [[-2.4, 0.74], [-1.98, 0.96], [-1.62, 0.90], [-1.00, 0.97], [-0.78, 0.62], [-0.10, 0.58], [0.14, 0.76], [0.50, 0.60], [0.80, 0.98], [1.50, 0.93], [1.80, 0.72], [2.1, 0.70]]
            : [[-2.4, 0.98], [-2.14, 0.72], [-1.70, 0.93], [-0.90, 0.95], [-0.60, 0.78], [-0.24, 0.60], [0.44, 0.58], [0.70, 0.86], [1.10, 0.94], [1.72, 0.92], [2.1, 0.62]], rust),
          ...below([[-2.4, 0.60], [-1.78, 0.72], [-1.72, 0.90], [-0.84, 0.90], [-0.76, 0.57], [0.66, 0.555], [0.74, 0.88], [1.80, 0.88], [1.86, 0.58], [2.1, 0.58]], deep),
          [s > 0 ? [[-2.34, 1.2], [-2.34, 0.80], [-2.06, 0.94], [-1.62, 1.2]] : [[-2.34, 1.2], [-2.34, 0.92], [-2.02, 1.00], [-1.84, 1.2]], rust],
        ],
        above: [
          [[[0.8, 0.5], [-0.05, 0.5], [0.24, 0.06], [0.8, -0.16]], rust], [[[0.8, 0.0], [0.50, 0.0], [0.60, -0.62], [0.8, -0.86]], rust], [[[0.8, 0.5], [0.36, 0.5], [0.58, 0.14], [0.8, 0.02]], deep],
          [[[-0.8, -2.3], [0.56, -2.3], [0.22, -1.78], [-0.36, -1.52], [-0.8, -1.46]], rust], [[[-0.8, -1.5], [-0.46, -1.5], [-0.60, -0.92], [-0.8, -0.74]], rust], [[[-0.8, -2.3], [0.02, -2.3], [-0.40, -1.90], [-0.8, -1.72]], deep],
        ],
        over: [[[[-0.66, 2.0], [0.16, 2.0], [-0.16, 1.62], [-0.66, 1.42]], rust], [[[0.66, 0.85], [0.30, 0.85], [0.44, 1.12], [0.66, 1.24]], rust]],
        behind: below([[-0.9, 0.94], [-0.45, 0.78], [-0.1, 0.92], [0.4, 0.74], [0.9, 0.98]], rust),
        glass: stuff(0x39443f, { shift: 0.08 }), streak: stuff(0x75806f, { shift: 0.08 }), bright: stuff(0x77706a, { shift: 0.10, dirt: 0x6e452e, soiled: () => 0.4 }), rim: stuff(0x6e5a48, { shift: 0.14, dirt: 0x5a3826, soiled: () => 0.5 }),
        lens: stuff(0x9a9c8c, { shift: 0.16 }), seat: stuff(0x6f5a42, { shift: 0.16, dirt: 0xa39468, soiled: () => 0.12 }),
      }),
      glass: { screen: 'shards', hatch: 'none', front1: 'none', 'front-1': 'shards', rear1: 'shards', 'rear-1': 'none', quarter1: 'whole', 'quarter-1': 'shards' },
      wreck: true,
    };
  },
};

/** Puts what `build` lays down on a hinge of the closed car, turned by degrees. */
const hinged = (at, turn, build) => carry(() => carry(build, STATIC, scale(at, -1)), STATIC, at, turn);

/** The car in one of its states; with `lamps` its lamps shine (layer -1). `wheels` gives each wheel a bone of its own,
    by [front left, front right, rear left, rear right], and lets them stand straight. */
export function car(state, { lamps = false, wheels } = {}) {
  seed(state);
  const { d, glass, rack: loaded = false, steer = 0, plate = false, mended = false, wreck = false } = STATES[state]();
  const shell = () => {
    under(d);
    if (Object.values(glass).some((pane) => pane !== 'whole')) cabin(d);
    roof(d, glass);
    nose(d, { lamps, blind: wreck ? [1] : [] });
    tail(d, { lamps, glass: glass.hatch, plate });
    for (const s of [-1, 1]) {
      wings(s, d, wreck && s > 0);
      for (const which of ['front', 'rear']) {
        const [x, y, z] = HINGES[which], open = wreck && which === 'front' && s > 0 ? -64 : 0;
        hinged([s * x, y, z], [0, open * s, 0], () => door(s, which, d, glass[`${which}${s}`], open !== 0));
      }
    }
    if (wreck) engine(d);
    hinged(HINGES.bonnet, [wreck ? -52 : 0, 0, 0], () => bonnet(d, wreck));
    hinged([-0.7, 0.62, 2.0], [0, 0, wreck ? -6 : 0], () => bumper(2.090, 1, d, mended ? { ends: [-1], to: 0.42 } : {}));
    if (mended) {
      // A timber strapped on where the bumper's end was lost.
      hull([[0.24, 0.535, 2.115], [0.24, 0.710, 2.115], [0.24, 0.535, 2.01], [0.24, 0.710, 2.01], [0.95, 0.525, 2.090], [0.93, 0.700, 2.090], [0.95, 0.525, 1.975], [0.93, 0.700, 1.975]], STATIC, d.wood);
      for (const [x, z] of [[0.315, 2.113], [0.72, 2.098]]) hull(block([x, 0.620, z - 0.05], [0.026, 0.102, 0.062]), STATIC, d.weld);
    }
    bumper(-2.420, -1, d);
    if (loaded) rack(d);
  };
  // A wreck has gone down on its left front corner.
  const [by, turn] = wreck ? [[0, -0.130, 0], [2.2, 0, -3.2]] : [[0, 0, 0], [0, 0, 0]];
  carry(shell, STATIC, by, turn);
  for (const s of [-1, 1]) {
    for (const which of ['front', 'rear']) {
      const [x, y, z] = AXLES[which], [at] = moved([[s * x, y, z]], by, turn), front = which === 'front';
      if (wreck && front && s > 0) { carry(() => drum(d), STATIC, [at[0] - 0.05, 0.160, at[2]], [0, 0, -4]); continue; }
      const flat = wreck ? 0.115 : 0;
      const turned = wheels === undefined && front ? (wreck ? -16 : steer) : 0, to = wheels?.[(front ? 0 : 2) + (s < 0 ? 1 : 0)] ?? STATIC;
      carry(() => wheel(d, { flat }), to, [at[0], 0.385 - flat, at[2]], [0, (s < 0 ? 180 : 0) + turned, 0]);
    }
  }
  return finish({ height: -0.01, reach: 0.45, dark: 0.55 });
}

export function vehicle() {
  stance(pose('Idle_Loop', 0));
  const models = { kept: car('kept'), plain: car('plain'), wreck: car('wreck') };
  // Turned so that the front and the left side show: the kept car's odd wing, and the wreck's open door.
  const show = Object.values(models).map((mesh, i) => [mesh, 0, i * 4, 0, -35, 0]);
  return { models, show };
}
