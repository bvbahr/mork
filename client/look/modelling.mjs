// What the look study's models are made with (task/look-study, never merged): the bones and clips of Quaternius'
// Universal Animation Library (CC0), read from the path given first on the command line, and the flat faces a model
// is built of, in vertex colours, each on one bone. Metres, y up, a figure facing +z, its left hand at +x.
import { readFileSync } from 'node:fs';

// --- The library's skeleton and clips. ---

const file = readFileSync(process.argv[2]);
const jsonBytes = file.readUInt32LE(12);
const gltf = JSON.parse(file.subarray(20, 20 + jsonBytes).toString());
const bin = file.subarray(28 + jsonBytes);

function floats(index) {
  const accessor = gltf.accessors[index];
  const view = gltf.bufferViews[accessor.bufferView];
  const width = { SCALAR: 1, VEC3: 3, VEC4: 4, MAT4: 16 }[accessor.type];
  const at = (view.byteOffset ?? 0) + (accessor.byteOffset ?? 0);
  const stride = view.byteStride ?? width * 4;
  return Array.from({ length: accessor.count }, (_, i) =>
    Array.from({ length: width }, (_, k) => bin.readFloatLE(at + i * stride + k * 4)));
}

const joints = gltf.skins[0].joints;
const inverseBind = floats(gltf.skins[0].inverseBindMatrices);
const bone = Object.fromEntries(joints.map((node, i) => [gltf.nodes[node].name, i]));
const STATIC = joints.length;
const BONES = joints.length + 1;
const parent = new Map();
gltf.nodes.forEach((node, i) => (node.children ?? []).forEach((child) => parent.set(child, i)));

const rest = inverseBind.map((m) => [0, 1, 2].map((r) => -(m[r * 4] * m[12] + m[r * 4 + 1] * m[13] + m[r * 4 + 2] * m[14])));
const P = (name) => rest[bone[name]];

function matrix(t = [0, 0, 0], [x, y, z, w] = [0, 0, 0, 1], s = [1, 1, 1]) {
  return [
    (1 - 2 * (y * y + z * z)) * s[0], 2 * (x * y + z * w) * s[0], 2 * (x * z - y * w) * s[0], 0,
    2 * (x * y - z * w) * s[1], (1 - 2 * (x * x + z * z)) * s[1], 2 * (y * z + x * w) * s[1], 0,
    2 * (x * z + y * w) * s[2], 2 * (y * z - x * w) * s[2], (1 - 2 * (x * x + y * y)) * s[2], 0,
    t[0], t[1], t[2], 1,
  ];
}
function times(a, b) {
  const out = [];
  for (let c = 0; c < 4; c++) {
    for (let r = 0; r < 4; r++) {
      out.push(a[r] * b[c * 4] + a[r + 4] * b[c * 4 + 1] + a[r + 8] * b[c * 4 + 2] + a[r + 12] * b[c * 4 + 3]);
    }
  }
  return out;
}

/** Turns about the axes x, y and z, in that order, by degrees. */
function turned([x, y, z]) {
  const about = (axis, by) => {
    const half = by * Math.PI / 360;
    return matrix(undefined, [0, 1, 2].map((i) => (i === axis ? Math.sin(half) : 0)).concat(Math.cos(half)));
  };
  return times(about(2, z), times(about(1, y), about(0, x)));
}

/** The bones' rows, rest to posed, of `clip` at `seconds`; `bends` turns a bone and all it carries about its
    joint, by degrees about the figure's own axes. */
function pose(clip, seconds, bends = {}) {
  const animation = gltf.animations.find((a) => a.name === clip);
  if (animation === undefined) throw new Error(`the library has no clip ${clip}`);
  const local = gltf.nodes.map((n) => ({ t: n.translation, r: n.rotation, s: n.scale }));
  for (const channel of animation.channels) {
    const sampler = animation.samplers[channel.sampler];
    const keys = floats(sampler.input).map(([k]) => k);
    const values = floats(sampler.output);
    let next = keys.findIndex((k) => k > seconds);
    if (next < 0) next = keys.length - 1;
    const last = Math.max(next - 1, 0);
    const share = next === last ? 0 : Math.min(Math.max((seconds - keys[last]) / (keys[next] - keys[last]), 0), 1);
    const from = values[last], to = values[next];
    const sign = channel.target.path === 'rotation' && from.reduce((sum, v, i) => sum + v * to[i], 0) < 0 ? -1 : 1;
    let value = from.map((v, i) => v * (1 - share) + sign * to[i] * share);
    if (channel.target.path === 'rotation') {
      const length = Math.hypot(...value);
      value = value.map((v) => v / length);
    }
    local[channel.target.node][{ translation: 't', rotation: 'r', scale: 's' }[channel.target.path]] = value;
  }
  const world = new Map();
  const of = (node) => {
    if (!world.has(node)) {
      const own = matrix(local[node].t, local[node].r, local[node].s);
      let at = parent.has(node) ? times(of(parent.get(node)), own) : own;
      const bend = bends[gltf.nodes[node].name];
      if (bend !== undefined) {
        const joint = at.slice(12, 15);
        at = times(matrix(joint), times(turned(bend), times(matrix(joint.map((v) => -v)), at)));
      }
      world.set(node, at);
    }
    return world.get(node);
  };
  const rows = joints.flatMap((node, i) => {
    const m = times(of(node), inverseBind[i]);
    return [m[0], m[4], m[8], m[12], m[1], m[5], m[9], m[13], m[2], m[6], m[10], m[14]];
  });
  return [...rows, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0];
}

/** The stances of what is placed, as the file holds them; the first is a figure's own rest for what has no bones. */
const poses = [];
/** Adds a pose (`pose`) and gives its number, which a placed model names. */
const stance = (rows) => poses.push(rows) - 1;

// --- Meshes. ---

const linear = (hex) => [16, 8, 0].map((shift) => ((hex >> shift & 255) / 255) ** 2.2);
const vertices = [];
const sub = (a, b) => a.map((v, i) => v - b[i]);
const add = (a, b) => a.map((v, i) => v + b[i]);
const scale = (a, k) => a.map((v) => v * k);
const dot = (a, b) => a.reduce((sum, v, i) => sum + v * b[i], 0);
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = (a) => scale(a, 1 / (Math.hypot(...a) || 1));

/** Random in 0 to 1, the same every run. */
let state = 7;
const random = () => {
  state = Math.imul(state ^ state >>> 15, 0x2c1b3c6d) + 0x9e3779b9 | 0;
  return ((state ^ state >>> 12) >>> 0) / 2 ** 32;
};

// What is being modelled: flat faces { points, n, colour, bone, layer }, points counter-clockwise from outside.
let facets = [];
const mean = (points) => scale(points.reduce(add), 1 / points.length);
const blend = (a, b, k) => a.map((v, i) => v + (b[i] - v) * k);
/** The face's normal, its length twice its area. */
const facing = (points) => points.reduce((sum, p, i) => add(sum, cross(sub(p, points[0]), sub(points[(i + 1) % points.length], points[0]))), [0, 0, 0]);
const seed = (name) => { state = [...name].reduce((sum, c) => Math.imul(sum, 31) + c.charCodeAt(0) | 0, 7); for (let i = 0; i < 4; i++) random(); };

/** A material: each face takes `hex` a little lighter or darker, or `dirt` where `soiled` of its middle, 0 to 1,
    is more than chance. */
function stuff(hex, { shift = 0.13, dirt = 0x4a4034, soiled = () => 0 } = {}) {
  return ({ at }) => {
    const share = soiled(at) > random() ? 0.55 + 0.35 * random() : 0;
    return scale(blend(linear(hex), linear(dirt), share), 1 + shift * (2 * random() - 1));
  };
}
/** 0 above `clean` and 1 below `foul`, of the coordinate `axis`. */
const toward = (axis, clean, foul) => (at) => (Math.abs(at[axis]) - clean) / (foul - clean);

/** A ghost still shades what stands by it, but is not drawn: a wall that the world's blocks stand in for. */
let ghosting = false;
function ghost(build) {
  const before = ghosting;
  ghosting = true;
  build();
  ghosting = before;
}
function facet(points, bone, colour, layer = 0, thin = true) {
  const n = facing(points);
  if (Math.hypot(...n) > 1e-7) facets.push({ points, n: unit(n), colour, bone, layer, thin, ghost: ghosting });
}
/** A sheet seen from both sides. */
function sheet(points, bone, paint) {
  const colour = paint({ at: mean(points) });
  facet(points, bone, colour);
  facet([...points].reverse(), bone, scale(colour, 0.6));
}

/** The solid between `rings` of as many points each. `paint` is one material or one for each step between
    rings. `ends` says how each end closes: false leaves it open, a number draws its middle that far inward,
    in `inside`. A quad that is not flat is folded so that it bulges. */
function loft(rings, bone, paint, { ends = [0, 0], inside = paint, layer = 0 } = {}) {
  const faces = [];
  const of = (r, from = paint) => (Array.isArray(from) ? from.at(Math.min(Math.max(r, 0), from.length - 1)) : from);
  const sides = rings[0].length;
  for (let r = 0; r + 1 < rings.length; r++) {
    const axis = mean([...rings[r], ...rings[r + 1]]);
    for (let k = 0; k < sides; k++) {
      const next = (k + 1) % sides;
      const [a, b, c, d] = [rings[r][k], rings[r][next], rings[r + 1][next], rings[r + 1][k]];
      const colour = of(r)({ at: mean([a, b, c, d]), r, k });
      const n = unit(cross(sub(c, a), sub(d, b)));
      if (Math.abs(dot(n, sub(b, a))) + Math.abs(dot(n, sub(d, a))) < 0.0015) {
        faces.push([[a, b, c, d], colour]);
        continue;
      }
      const out = unit(sub(mean([a, b, c, d]), axis));
      const along = dot(sub(add(a, c), add(b, d)), out) > 0;
      const other = scale(colour, 0.93 + 0.14 * random());
      if (along) faces.push([[a, b, c], colour], [[a, c, d], other]);
      else faces.push([[a, b, d], colour], [[b, c, d], other]);
    }
  }
  const close = (ring, inward, r) => {
    if (inward === false) return;
    if (inward === 0) {
      faces.push([ring, of(r, inside)({ at: mean(ring), r })]);
      return;
    }
    const middle = blend(mean(ring), mean(r < 0 ? rings[1] : rings.at(-2)), inward / Math.hypot(...sub(mean(r < 0 ? rings[1] : rings.at(-2)), mean(ring))));
    ring.forEach((p, k) => faces.push([[p, ring[(k + 1) % sides], middle], of(r, inside)({ at: middle, r })]));
  };
  close([...rings[0]].reverse(), ends[0], -1);
  close(rings.at(-1), ends[1], rings.length - 2);
  const volume = faces.reduce((sum, [points]) => sum + dot(sub(points[0], rings[0][0]), facing(points)), 0);
  for (const [points, colour] of faces) facet(volume < 0 ? [...points].reverse() : points, bone, colour, layer, false);
}

/** The convex solid round `points`. */
function hull(points, bone, paint, { layer = 0 } = {}) {
  const seen = [];
  for (let i = 0; i < points.length; i++) {
    for (let j = i + 1; j < points.length; j++) {
      for (let k = j + 1; k < points.length; k++) {
        let n = cross(sub(points[j], points[i]), sub(points[k], points[i]));
        if (Math.hypot(...n) < 1e-8) continue;
        n = unit(n);
        let d = dot(n, points[i]);
        const over = points.some((p) => dot(n, p) - d > 1e-5), under = points.some((p) => dot(n, p) - d < -1e-5);
        if (over && under) continue;
        if (over) [n, d] = [scale(n, -1), -d];
        if (seen.some((f) => dot(f.n, n) > 0.99999 && Math.abs(f.d - d) < 1e-4)) continue;
        seen.push({ n, d });
        const on = points.filter((p) => Math.abs(dot(n, p) - d) < 2e-5);
        const middle = mean(on), right = unit(sub(on[0], middle)), up = cross(n, right);
        const turn = (p) => Math.atan2(dot(sub(p, middle), up), dot(sub(p, middle), right));
        on.sort((a, b) => turn(a) - turn(b));
        facet(on, bone, paint({ at: middle, n }), layer, false);
      }
    }
  }
}
/** The solid inside all of `planes`, [outward normal, how far out]: what splitting a block leaves. */
function carve(planes) {
  const cuts = planes.map(([n, d]) => [unit(n), d]);
  const points = [];
  for (let i = 0; i < cuts.length; i++) {
    for (let j = i + 1; j < cuts.length; j++) {
      for (let k = j + 1; k < cuts.length; k++) {
        const [[a, da], [b, db], [c, dc]] = [cuts[i], cuts[j], cuts[k]];
        const det = dot(a, cross(b, c));
        if (Math.abs(det) < 1e-4) continue;
        const p = scale(add(add(scale(cross(b, c), da), scale(cross(c, a), db)), scale(cross(a, b), dc)), 1 / det);
        if (cuts.every(([n, d]) => dot(n, p) < d + 1e-6) && !points.some((q) => Math.hypot(...sub(p, q)) < 1e-4)) points.push(p);
      }
    }
  }
  return points;
}

/** `points` turned by degrees about the axes and moved. */
const moved = (points, by, turn = [0, 0, 0]) => {
  const m = turned(turn);
  return points.map((p) => [0, 1, 2].map((r) => m[r] * p[0] + m[r + 4] * p[1] + m[r + 8] * p[2] + by[r]));
};
const both = (...points) => points.flatMap(([x, y, z]) => (x === 0 ? [[x, y, z]] : [[x, y, z], [-x, y, z]]));
const on1 = (name) => (name === undefined ? STATIC : bone[name]);
const block = ([x, y, z], [a, b, c]) => [-1, 1].flatMap((i) => [-1, 1].flatMap((j) => [-1, 1].map((k) => [x + i * a, y + j * b, z + k * c])));

/** A trunk's level ring of 8 points: a broad plane before and behind, a narrow one at each side and the four
    corners cut. `y` is one height or one for each point, from the front's left round by the left side. */
function girth(y, wide, front, back, [x, z] = [0, 0], cut = 0.45) {
  const half = [[wide * cut, front], [wide, front * 0.42], [wide, back * 0.55], [wide * 0.55, back]];
  return [...half, ...half.map(([a, b]) => [-a, b]).reverse()].map(([a, b], k) => [a + x, Array.isArray(y) ? y[k] : y, b + z]);
}
/** A limb's ring of `sides` points round `at`, across the axis x (an arm) or y (a leg), a plane on its front. */
function band(axis, at, high, deep, sides = 6, shift = []) {
  return Array.from({ length: sides }, (_, k) => {
    const angle = (k + 0.5) / sides * 2 * Math.PI;
    const a = Math.cos(angle) * high, b = Math.sin(angle) * deep;
    const off = shift[k] ?? 0;
    return axis === 'x' ? [at[0] + off, at[1] + a, at[2] + b] : [at[0] + b, at[1] + off, at[2] + a];
  });
}

/** What `build` lays down round the origin, on the bone `to`: turned by degrees and moved to `by`. So a thing made
    once is put in a hand, on a back or on a wall. */
function carry(build, to, by = [0, 0, 0], turn = [0, 0, 0]) {
  const held = facets;
  facets = [];
  build();
  const own = facets;
  facets = held;
  for (const f of own) facets.push({ ...f, points: moved(f.points, by, turn), n: moved([f.n], [0, 0, 0], turn)[0], bone: to });
}

const RAYS = 32;
const rays = Array.from({ length: RAYS }, (_, i) => {
  const up = Math.sqrt(1 - (i + 0.5) / RAYS), angle = i * 2.39996, out = Math.sqrt(1 - up * up);
  return [Math.cos(angle) * out, Math.sin(angle) * out, up];
});
const PROBES = [[0.31, 0.92, 0.24], [-0.83, 0.11, 0.55], [0.72, -0.35, 0.60], [0.13, -0.47, -0.87], [-0.42, 0.63, -0.65]].map(unit);
/** The nearest wall of `flat` within `most`, or how many solids `from` lies in, by the walls it leaves by. */
const cast = (flat, [ox, oy, oz], [dx, dy, dz], most, count) => {
  let near = most, inside = 0;
  for (let w = 0; w < flat.length; w += 12) {
    const det = -(dx * flat[w + 9] + dy * flat[w + 10] + dz * flat[w + 11]);
    if (det < 1e-10 && det > -1e-10) continue;
    const ax = ox - flat[w], ay = oy - flat[w + 1], az = oz - flat[w + 2];
    const t = (ax * flat[w + 9] + ay * flat[w + 10] + az * flat[w + 11]) / det;
    if (t < 1e-5 || t >= near) continue;
    const cx = ay * dz - az * dy, cy = az * dx - ax * dz, cz = ax * dy - ay * dx;
    const u = (flat[w + 6] * cx + flat[w + 7] * cy + flat[w + 8] * cz) / det;
    const v = -(flat[w + 3] * cx + flat[w + 4] * cy + flat[w + 5] * cz) / det;
    if (u < 0 || v < 0 || u + v > 1) continue;
    if (count) inside += det < 0 ? 1 : -1;
    else near = t;
  }
  return count ? inside : near;
};

/** Ends a model: leaves out the faces that lie inside its other parts in all of `stances`, darkens each by
    what stands close over it (in the stance where that is least), and writes it. */
function finish({ height, reach = 0.4, dark = 0.55, stances = [undefined], floor = true }) {
  const first = vertices.length / 14;
  const open = facets.map(() => 0), seen = facets.map(() => false);
  for (const rows of stances) {
    const move = (p, b, w) => (rows === undefined ? p : [0, 4, 8].map((r) => rows[b * 12 + r] * p[0] + rows[b * 12 + r + 1] * p[1] + rows[b * 12 + r + 2] * p[2] + w * rows[b * 12 + r + 3]));
    const stood = facets.map((f) => ({ points: f.points.map((p) => move(p, f.bone, 1)), n: move(f.n, f.bone, 0) }));
    // Each wall a triangle: its first corner, two edges and their cross, then its middle and how far it reaches.
    const walls = stood.flatMap(({ points }, i) => (facets[i].layer < 0 ? [] : points.slice(2).map((p, k) => {
      const e = sub(points[k + 1], points[0]), g = sub(p, points[0]), middle = mean([points[0], points[k + 1], p]);
      return { data: [...points[0], ...e, ...g, ...cross(e, g)], middle, size: Math.max(...[points[0], points[k + 1], p].map((q) => Math.hypot(...sub(q, middle)))), thin: facets[i].thin };
    })));
    const solid = new Float64Array(walls.filter((w) => !w.thin).flatMap((w) => w.data));
    stood.forEach(({ points, n }, i) => {
      if (facets[i].layer < 0) { seen[i] = true; return; }
      const middle = mean(points);
      const start = (p) => add(p, scale(n, 0.0015));
      const edges = points.flatMap((p, k) => [p, blend(p, points[(k + 1) % points.length], 0.5)]).map((p) => start(blend(p, middle, 0.04)));
      if ([start(middle), ...edges].every((p) => PROBES.every((d) => cast(solid, p, d, Infinity, true) > 0))) return;
      seen[i] = true;
      const side = unit(Math.abs(n[1]) < 0.9 ? cross(n, [0, 1, 0]) : cross(n, [1, 0, 0])), up = cross(n, side);
      const size = Math.max(...points.map((p) => Math.hypot(...sub(p, middle))));
      const close = new Float64Array(walls.filter((w) => Math.hypot(...sub(w.middle, middle)) < w.size + size + reach).flatMap((w) => w.data));
      const from = [middle, ...(size > 0.3 * reach ? points.map((p) => blend(p, middle, 0.4)) : [])].map(start);
      let free = 0;
      for (const p of from) {
        for (const [a, b, c] of rays) {
          const d = add(add(scale(side, a), scale(up, b)), scale(n, c));
          free += cast(close, p, d, floor && d[1] < 0 && p[1] > 0 ? Math.min(reach, Math.max(-p[1] / d[1], 1e-4)) : reach) / reach;
        }
      }
      open[i] = Math.max(open[i], free / from.length / RAYS);
    });
  }
  facets.forEach(({ points, n, colour, bone: b, layer, ghost }, i) => {
    if (!seen[i] || ghost) return;
    const c = layer < 0 ? colour : scale(colour, 1 - dark * (1 - open[i]));
    for (let k = 1; k + 1 < points.length; k++) {
      if (Math.hypot(...facing([points[0], points[k], points[k + 1]])) < 1e-8) continue;
      for (const p of [points[0], points[k], points[k + 1]]) vertices.push(...p, ...n, ...c, layer, b, b, 1, 0);
    }
  });
  facets = [];
  return { first, count: vertices.length / 14 - first, height };
}

/** The faces `build` lays down, apart from the model in hand. */
function gathered(build) {
  const held = facets;
  facets = [];
  build();
  const own = facets;
  facets = held;
  return own;
}

/** Ends the dress of a building of blocks (dress.mjs): `pieces`, each with the `facets` of one thing, the `group` of
    that thing and what is left of it, and `whole` unless it is such a rest. Each face is darkened by what stands close
    over it, as `finish` does: by the faces of the blocks, `walls`, and by every whole piece but that of its own group's
    where it is a rest. Left out are the faces inside the piece's own solids or `within` the blocks it goes by, which are
    there whenever it is. `ground` is the level the ground lies at. Returns the vertices and gives each piece its `first`
    and `count`. */
function bake(pieces, { walls, within, ground, reach = 1.2, dark = 0.55 }) {
  const triangles = (list, group) => list.flatMap(({ points, layer }) => (layer < 0 ? [] : points.slice(2).map((p, k) => {
    const e = sub(points[k + 1], points[0]), g = sub(p, points[0]), middle = mean([points[0], points[k + 1], p]);
    return { data: [...points[0], ...e, ...g, ...cross(e, g)], middle, size: Math.max(...[points[0], points[k + 1], p].map((q) => Math.hypot(...sub(q, middle)))), group };
  })));
  const all = [...triangles(walls, -1), ...pieces.flatMap((piece) => (piece.whole ? triangles(piece.facets, piece.group) : []))];
  const out = [];
  for (const piece of pieces) {
    piece.first = out.length / 14;
    const own = triangles(piece.facets, piece.group), solid = new Float64Array(triangles(piece.facets.filter((f) => !f.thin)).flatMap((w) => w.data));
    const round = [...(piece.whole ? all : [...all.filter((w) => w.group !== piece.group), ...own])];
    for (const { points, n, colour, layer } of piece.facets) {
      const middle = mean(points), start = (p) => add(p, scale(n, 0.0015));
      const edges = points.flatMap((p, k) => [p, blend(p, points[(k + 1) % points.length], 0.5)]).map((p) => start(blend(p, middle, 0.04)));
      if ([start(middle), ...edges].every((p) => within(piece.needs, p) || PROBES.every((d) => cast(solid, p, d, Infinity, true) > 0))) continue;
      const side = unit(Math.abs(n[1]) < 0.9 ? cross(n, [0, 1, 0]) : cross(n, [1, 0, 0])), up = cross(n, side);
      const size = Math.max(...points.map((p) => Math.hypot(...sub(p, middle))));
      const close = new Float64Array(round.filter((w) => Math.hypot(w.middle[0] - middle[0], w.middle[1] - middle[1], w.middle[2] - middle[2]) < w.size + size + reach).flatMap((w) => w.data));
      const from = [middle, ...(size > 0.3 * reach ? points.map((p) => blend(p, middle, 0.4)) : [])].map(start);
      let free = 0;
      for (const p of from) for (const [a, b, c] of rays) {
        const d = add(add(scale(side, a), scale(up, b)), scale(n, c)), high = p[1] - ground;
        free += cast(close, p, d, d[1] < 0 && high > 0 ? Math.min(reach, Math.max(-high / d[1], 1e-4)) : reach) / reach;
      }
      const c = layer < 0 ? colour : scale(colour, 1 - dark * (1 - free / from.length / RAYS));
      for (let k = 1; k + 1 < points.length; k++) {
        if (Math.hypot(...facing([points[0], points[k], points[k + 1]])) < 1e-8) continue;
        for (const p of [points[0], points[k], points[k + 1]]) out.push(...p, ...n, ...c, layer, STATIC, STATIC, 1, 0);
      }
    }
    piece.count = out.length / 14 - piece.first;
  }
  return out;
}

export {
  bone, STATIC, BONES, rest, P, turned, pose, poses, linear, vertices, sub, add, scale, dot, cross, unit,
  random, mean, blend, facing, seed, stuff, toward, facet, sheet, loft, hull, carve, moved, both, on1, block,
  girth, band, finish, bake, gathered, stance, carry, ghost,
};
