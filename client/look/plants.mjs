// The trees and rocks of the trial of task/woods-and-rocks (never merged), written for the client to draw on the map:
//
//   node client/look/figures.mjs <UAL1_Standard.glb> client/look/scenes/plants.bin --stage plants
//
// Each is placed as [mesh, 0, kind, form, 0, 0]: the client reads the kind from the file's x and the form from its z.
// The kinds are the core's (`PlantKind`), the forms full, far and, for the pines, the study's own trunks in both.
import { STATIC, add, block, carve, cross, facet, finish, hull, linear, loft, random, scale, seed, stuff, unit, sub, vertices } from './modelling.mjs';

const KINDS = [
  'pine low', 'pine mid', 'pine tall', 'leaf', 'dead', 'rock low', 'rock mid', 'rock high', 'boulder',
  'crooked pine', 'thin pine', 'snag', 'stone low', 'stone high', 'block', 'tor',
];
/** The radius of each kind's body, metres: what its trunk, or all of a rock, stays within. */
const BODY = [0.5, 0.5, 1.5, 0.5, 0.5, 0.5, 0.5, 1.5, 1.5, 0.5, 0.5, 0.5, 0.5, 0.5, 1.5, 1.5];
const isTree = (kind) => kind < 5 || (kind >= 9 && kind < 12);
const FULL = 0, FAR = 1, STUDY = 2, STUDY_FAR = 3;

/** The floats of `mesh`'s vertices, 14 each. */
const verticesOf = (mesh) => Array.from({ length: mesh.count }, (_, i) => (mesh.first + i) * 14);
function bounds(mesh) {
  const low = [Infinity, Infinity, Infinity], high = [-Infinity, -Infinity, -Infinity];
  for (const at of verticesOf(mesh)) for (let k = 0; k < 3; k++) {
    low[k] = Math.min(low[k], vertices[at + k]);
    high[k] = Math.max(high[k], vertices[at + k]);
  }
  return { low, high };
}
/** Sets a rock on the middle of its footprint and shrinks it, if it has to, to lie within `radius` of it. */
function fit(mesh, radius) {
  const { low, high } = bounds(mesh), middle = [(low[0] + high[0]) / 2, (low[2] + high[2]) / 2];
  const reach = Math.max(...verticesOf(mesh).map((at) => Math.hypot(vertices[at] - middle[0], vertices[at + 2] - middle[1])));
  const k = Math.min(1, radius / reach);
  for (const at of verticesOf(mesh)) {
    vertices[at] = (vertices[at] - middle[0]) * k;
    // It loses less height than width: the study's rocks are clusters, and shrunk whole they are lost in the grass.
    vertices[at + 1] *= Math.min(1, k * 1.6);
    vertices[at + 2] = (vertices[at + 2] - middle[1]) * k;
  }
  // Its underside reaches deep, out of sight on level ground, so that on a slope its downhill side does not float.
  const under = -Math.min(...verticesOf(mesh).map((at) => vertices[at + 1]));
  for (const at of verticesOf(mesh)) if (vertices[at + 1] < 0) vertices[at + 1] *= Math.max(1, radius * 0.7 / under);
  return mesh;
}
/** Makes a rock stand `height` over the ground, and lie within `radius` of its middle, both ways stretched. */
function stretch(mesh, radius, height) {
  const { low, high } = bounds(mesh), middle = [(low[0] + high[0]) / 2, (low[2] + high[2]) / 2];
  const reach = Math.max(...verticesOf(mesh).map((at) => Math.hypot(vertices[at] - middle[0], vertices[at + 2] - middle[1])));
  const k = radius / reach, up = height / high[1], down = radius * 0.7 / -low[1];
  for (const at of verticesOf(mesh)) {
    vertices[at] = (vertices[at] - middle[0]) * k;
    vertices[at + 1] *= vertices[at + 1] < 0 ? down : up;
    vertices[at + 2] = (vertices[at + 2] - middle[1]) * k;
  }
  return mesh;
}
/** Lightens `mesh`, so that a stone is told from the ground it lies on. */
function pale(mesh, by) {
  for (const at of verticesOf(mesh)) for (let k = 6; k < 9; k++) vertices[at + k] *= by;
  return mesh;
}
/** The farthest `mesh` reaches from its axis between the heights `from` and `to`. */
function reachIn(mesh, from, to) {
  let most = 0;
  const points = verticesOf(mesh).map((at) => [vertices[at], vertices[at + 1], vertices[at + 2]]);
  for (let t = 0; t < points.length; t += 3) {
    const [a, b, c] = points.slice(t, t + 3);
    for (let i = 0; i <= 12; i++) for (let j = 0; i + j <= 12; j++) {
      const u = i / 12, v = j / 12, p = [0, 1, 2].map((k) => a[k] * (1 - u - v) + b[k] * u + c[k] * v);
      if (p[1] >= from && p[1] <= to) most = Math.max(most, Math.hypot(p[0], p[2]));
    }
  }
  return most;
}
/** The mean colour of `mesh`'s faces whose colour `of` takes, by their area. */
function colourOf(mesh, of) {
  const sum = [0, 0, 0];
  let whole = 0;
  for (let t = 0; t < mesh.count; t += 3) {
    const p = [0, 1, 2].map((i) => (mesh.first + t + i) * 14);
    const at = (i) => [0, 1, 2].map((k) => vertices[p[i] + k]);
    const area = Math.hypot(...cross(sub(at(1), at(0)), sub(at(2), at(0))));
    const colour = [0, 1, 2].map((k) => vertices[p[0] + 6 + k]);
    if (!of(colour, at(0))) continue;
    whole += area;
    for (let k = 0; k < 3; k++) sum[k] += area * colour[k];
  }
  return scale(sum, 1 / whole);
}
const greenish = ([r, g]) => g > r;
const barkish = ([r, g]) => r >= g;
/** Where `colourOf` takes all of it. */
const any = () => true;

const ring = (y, wide, sides, turn = 0, at = [0, 0]) => Array.from({ length: sides }, (_, k) => {
  const angle = k / sides * 2 * Math.PI + turn;
  return [at[0] + Math.cos(angle) * wide, y, at[1] + Math.sin(angle) * wide];
});
/** A far tree's trunk: three sides, from below the ground to `top`. */
const trunk = (colour, top, wide) => loft([ring(-0.3, wide * 1.5, 3), ring(top, wide * 0.8, 3)], STATIC, () => colour, { ends: [false, 0] });
/** A far tree's tier: a cone of five sides on a flat underside. */
function cone(colour, low, high, wide, turn) {
  const under = ring(low, wide, 5, turn), top = [0, high, 0];
  under.forEach((p, k) => facet([under[(k + 1) % 5], p, top].reverse(), STATIC, colour));
  facet(under, STATIC, scale(colour, 0.55));
}
/** The far form of a tree: two tiers on a trunk, its height, width, colours and trunk the full one's. */
function farTree(mesh, crown) {
  const { low, high } = bounds(mesh);
  const wide = Math.max(high[0] - low[0], high[2] - low[2]) / 2, tall = high[1];
  const green = colourOf(mesh, greenish), bark = colourOf(mesh, barkish);
  const foot = Math.max(0.12, reachIn(mesh, 0.7, 1.2) * 0.8);
  trunk(bark, crown + 0.3, foot);
  const middle = (crown + tall) / 2;
  cone(green, crown, middle + (tall - middle) * 0.35, wide * 0.92, 0.3);
  cone(green, middle - (tall - crown) * 0.08, tall, wide * 0.62, 1.1);
  return finish({ height: -tall, reach: wide, floor: false });
}
/** A far leaf tree's tier: a round heap of ten faces, so that far off it is not taken for a pine. */
function ball(colour, low, high, wide, turn) {
  // Two rings, so that from the ground its head is blunt: with one it reads as a pine's point.
  const under = ring(low + (high - low) * 0.22, wide * 0.82, 5, turn), over = ring(low + (high - low) * 0.76, wide * 0.8, 5, turn);
  const top = [0, high, 0], bottom = [0, low, 0];
  under.forEach((p, k) => {
    const n = (k + 1) % 5;
    facet([under[k], under[n], over[n], over[k]].reverse(), STATIC, colour);
    facet([over[k], over[n], top].reverse(), STATIC, colour);
    facet([under[n], under[k], bottom].reverse(), STATIC, scale(colour, 0.6));
  });
}
/** The far form of the leaf tree: two heaps on its bole, its height, width, colours and trunk the full one's. */
function farLeaf(mesh, crown) {
  const { low, high } = bounds(mesh);
  const wide = Math.max(high[0] - low[0], high[2] - low[2]) / 2, tall = high[1];
  const green = colourOf(mesh, greenish), bark = colourOf(mesh, barkish);
  trunk(bark, crown + 0.6, Math.max(0.12, reachIn(mesh, 0.7, 1.2) * 0.8));
  ball(green, crown, tall * 0.84, wide * 1.27, 0.3);
  ball(green, tall * 0.62, tall, wide * 0.9, 1.0);
  return finish({ height: -tall, reach: wide, floor: false });
}
/** The far form of a rock: a block whose sides lean in, 12 triangles, of the full one's height and width. */
function farRock(mesh, radius) {
  const { low, high } = bounds(mesh), colour = colourOf(mesh, any);
  const wide = (high[0] - low[0]) / 2, deep = (high[2] - low[2]) / 2, k = Math.min(1, radius / Math.hypot(wide, deep));
  const top = high[1], x = wide * k, z = deep * k, under = low[1];
  const points = [-1, 1].flatMap((i) => [-1, 1].flatMap((k) => [[i * x, under, k * z], [i * x * 0.62, top, k * z * 0.62]]));
  hull(points, STATIC, () => colour);
  return finish({ height: -0.01, reach: Math.max(x, z), dark: 0.7 });
}

/** A round-crowned leaf tree: a short clear bole, and a crown of a few faceted heaps of leaves. */
function leaf(tall) {
  seed('leaf');
  const bark = stuff(0x55483a, { shift: 0.2 });
  const wide = 0.022 * tall;
  loft([ring(-0.3, wide * 1.9, 6), ring(0.35, wide * 1.2, 6), ring(tall * 0.34, wide, 6), ring(tall * 0.62, wide * 0.55, 6)], STATIC, bark);
  const green = stuff(0x5d6b3b, { shift: 0.14, dirt: 0x6b6638, soiled: () => 0.2 });
  const under = stuff(0x3a4428, { shift: 0.1 });
  const heap = ([x, y, z], r, squash) => {
    const points = Array.from({ length: 18 }, (_, k) => {
      const up = 1 - 2 * (k + 0.5) / 18, turn = k * 2.39996, out = Math.sqrt(1 - up * up), by = 0.82 + 0.3 * random();
      return [x + Math.cos(turn) * out * r * by, y + up * r * squash * by, z + Math.sin(turn) * out * r * by];
    });
    hull(points, STATIC, ({ n, at }) => (n[1] < -0.3 ? under : green)({ at }));
  };
  heap([0, tall * 0.66, 0], tall * 0.22, 0.95);
  heap([tall * 0.15, tall * 0.55, tall * 0.05], tall * 0.15, 0.85);
  heap([-tall * 0.13, tall * 0.57, tall * 0.09], tall * 0.14, 0.85);
  heap([-tall * 0.02, tall * 0.55, -tall * 0.14], tall * 0.15, 0.85);
  heap([tall * 0.03, tall * 0.82, -tall * 0.02], tall * 0.14, 0.9);
  return finish({ height: -tall, reach: tall * 0.15, dark: 0.55, floor: false });
}

/** A trunk of rings `[height, aside along x, wide]`, which may bend. */
const bent = (colour, path, sides = 5) => loft(path.map(([y, x, wide]) => ring(y, wide, sides, 0.3, [x, 0])), STATIC, colour);
/** A tier of a mountain pine: an uneven skirt about the trunk at `x`, its tips `droop` under `low`. */
function skirt(x, low, high, wide, droop, turn) {
  const green = stuff(0x4a5138, { shift: 0.18, dirt: 0x5e5740, soiled: () => 0.25 }), under = stuff(0x2b3024, { shift: 0.1 });
  const rim = Array.from({ length: 7 }, (_, k) => {
    const angle = turn + k / 7 * 2 * Math.PI, out = wide * (k % 2 ? 0.45 : 0.75 + 0.45 * random());
    return [x + Math.cos(angle) * out, low - droop * random(), Math.sin(angle) * out];
  });
  const top = [x, high, 0], heart = [x, low + 0.1, 0];
  rim.forEach((p, k) => {
    const next = rim[(k + 1) % rim.length];
    facet([next, p, top].reverse(), STATIC, green({ at: p }));
    facet([p, next, heart].reverse(), STATIC, under({ at: p }));
  });
}
/** A low pine bent by the wind, with a few ragged tiers high on its trunk. */
function crooked() {
  seed('crooked');
  bent(stuff(0x857c6e, { shift: 0.2 }), [[-0.3, 0, 0.2], [0.3, 0, 0.13], [1.4, 0.2, 0.11], [2.5, -0.06, 0.09], [3.5, 0.32, 0.06], [4.5, 0.12, 0.02]]);
  skirt(0.0, 2.75, 3.5, 1.25, 0.2, 0.4);
  skirt(0.28, 3.45, 4.1, 0.95, 0.15, 2.1);
  skirt(0.18, 4.05, 4.8, 0.6, 0.1, 4.0);
  return finish({ height: -4.8, reach: 1.2, floor: false });
}
/** A thin pine starved of needles: a pale pole with a few small tiers, bare between them. */
function thin() {
  seed('thin');
  bent(stuff(0x7b7365, { shift: 0.2 }), [[-0.3, 0, 0.18], [0.3, 0, 0.11], [3.0, 0.03, 0.08], [6.8, 0, 0.015]]);
  [[2.6, 0.55], [3.9, 0.6], [5.0, 0.42], [5.8, 0.26]].forEach(([y, wide], i) => skirt(0, y, y + 0.55, wide, 0.12, i * 2.4));
  return finish({ height: -6.8, reach: 0.8, floor: false });
}
/** The limbs of the low dead tree, each from and to and how thick. */
const SNAG_LIMBS = [[[0.12, 2.5, 0], [1.0, 3.3, 0.2], 0.09], [[-0.02, 2.9, 0], [-0.8, 3.9, 0.3], 0.08], [[0.2, 3.4, 0], [0.6, 4.1, -0.6], 0.06]];
const limb = (colour, from, to, wide) => {
  const way = unit(sub(to, from)), u = unit(cross(way, [0.1, 1, 0.3])), v = cross(way, u);
  const at = (p, w) => [0, 1, 2].map((k) => add(p, add(scale(u, w * Math.cos(k * 2.1)), scale(v, w * Math.sin(k * 2.1)))));
  loft([at(from, wide), at(to, wide * 0.3)], STATIC, () => colour, { ends: [false, 0] });
};
/** A low dead tree, broken off and leaning. */
function snag() {
  seed('snag');
  const bark = stuff(0xa39a8b, { shift: 0.2, dirt: 0x5a5044, soiled: () => 0.2 });
  bent(bark, [[-0.3, 0, 0.3], [0.3, 0, 0.18], [1.5, 0.22, 0.15], [2.7, 0.05, 0.12], [3.9, 0.28, 0.08], [4.4, 0.24, 0.05]]);
  for (const [from, to, wide] of SNAG_LIMBS) limb(bark({ at: from }), from, to, wide);
  return finish({ height: -4.4, reach: 0.5, floor: false });
}
/** The far form of the second round's stones: six leaning sides and a top, so that it keeps the full one's width,
    which the block of `farRock` cannot within a round body. */
function farStone(mesh) {
  const { low, high } = bounds(mesh), colour = colourOf(mesh, any);
  const wide = (high[0] - low[0] + high[2] - low[2]) / 4;
  loft([ring(low[1], wide, 6), ring(high[1] * 0.92, wide * 0.68, 6)], STATIC, () => colour, { ends: [false, 0] });
  return finish({ height: -0.01, reach: wide, dark: 0.7 });
}

export function plants(_, figures) {
  const { kit: { pineFacet, deadFacet, rockFacet }, models } = figures();
  const stone = (name) => models[name];
  const meshes = [];
  const put = (kind, form, mesh) => meshes.push({ kind, form, mesh });
  // The bare trunks of section 3: nothing from 0.6 to 2.2 m over the ground but the trunk, so no stubs, the lowest
  // boughs higher, and the low one narrow.
  const pines = [
    ['pine low', 5.6, { tiers: 4, gone: [[0, 2], [1, 5]], bare: 0.53, broad: 0.62, stubs: 'none' }],
    ['pine mid', 8.4, { tiers: 5, gone: [[0, 1], [0, 2], [2, 4]], bare: 0.39, broad: 0.92, stubs: 'none' }],
    ['pine tall', 11.2, { tiers: 6, gone: [[0, 3], [0, 4], [1, 0], [3, 2], [3, 3]], bare: 0.34, stubs: 'none' }],
  ];
  pines.forEach(([name, tall, how], kind) => {
    const full = pineFacet(name, tall, how);
    put(kind, FULL, full);
    put(kind, FAR, farTree(full, how.bare * tall - 0.02 * tall));
    const study = models[name];
    put(kind, STUDY, study);
    put(kind, STUDY_FAR, farTree(study, [0.16, 0.20, 0.24][kind] * tall));
  });
  const leaves = leaf(7.6);
  put(3, FULL, leaves);
  put(3, FAR, farLeaf(leaves, 7.6 * 0.42));
  const dead = deadFacet(7.4, { low: false });
  put(4, FULL, dead);
  // The far dead one: the trunk and two limbs, as bare as the full one.
  {
    const bark = colourOf(dead, any), { high } = bounds(dead);
    const limb = (from, to, wide) => {
      const way = unit(sub(to, from)), u = unit(cross(way, [0.1, 1, 0.3])), v = cross(way, u);
      const at = (p, w) => [0, 1, 2].map((k) => add(p, add(scale(u, w * Math.cos(k * 2.1)), scale(v, w * Math.sin(k * 2.1)))));
      loft([at(from, wide), at(to, wide * 0.3)], STATIC, () => bark, { ends: [false, 0] });
    };
    trunk(bark, high[1], 0.2);
    limb([0.1, 2.6, 0], [1.1, 4.3, 0.3], 0.14);
    limb([0, 3.3, 0.1], [-1.1, 5.0, 0.5], 0.14);
    put(4, FAR, finish({ height: -high[1], reach: 0.5, floor: false }));
  }
  // The study's three rocks and a boulder of 2.5 m with a flat top.
  const boulder = rockFacet('boulder', 2.5, [{
    planes: [[[0, 1, 0], 0.72], [[1, 0.15, 0.1], 0.48], [[-1, 0.20, 0], 0.47], [[0.1, 0.12, 1], 0.46], [[0, 0.22, -1], 0.48], [[0.75, 0.40, 0.75], 0.58], [[-0.8, 0.30, 0.65], 0.58], [[-0.65, 0.55, -0.75], 0.62], [[0.8, 0.45, -0.6], 0.60]],
    turn: [0, 8, 0], chips: 4,
  }]);
  [['rock low', stone('rock low')], ['rock mid', stone('rock mid')], ['rock high', stone('rock high')], ['boulder', boulder]].forEach(([, mesh], i) => {
    const kind = 5 + i;
    put(kind, FULL, fit(mesh, BODY[kind]));
    put(kind, FAR, farRock(mesh, BODY[kind]));
  });
  // The second round's trees of the mountains.
  [crooked(), thin()].forEach((mesh, i) => {
    put(9 + i, FULL, mesh);
    put(9 + i, FAR, farTree(mesh, 2.55));
  });
  const low = snag();
  put(11, FULL, low);
  {
    const bark = colourOf(low, any);
    trunk(bark, 4.4, 0.18);
    for (const [from, to, wide] of SNAG_LIMBS.slice(0, 2)) limb(bark, from, to, wide * 1.4);
    put(11, FAR, finish({ height: -4.4, reach: 0.5, floor: false }));
  }
  // Its stones: small ones that stand over the grass tufts, great blocks and a tor.
  // A slanted top over eight uneven sides, so that in plan it is nearly round and as wide as its body.
  const sides = (top, out) => [[[0.25, 1, 0.1], top], ...out.map((far, i) => [[Math.cos(i * Math.PI / 4), 0.1 + 0.08 * (i % 3), Math.sin(i * Math.PI / 4)], far])];
  const one = (top, out) => [{ planes: sides(top, out), chips: 4 }];
  // A great one with two smaller leaning on it, so that it is a heap of rock and not a slab.
  const heap = (top, out, high) => [
    { planes: sides(top, out), chips: 5 },
    { planes: sides(high, [0.28, 0.3, 0.26, 0.3, 0.27, 0.3, 0.28, 0.3]), by: [0.5, 0, 0.22], turn: [6, 30, -8], chips: 2 },
    { planes: sides(high * 0.7, [0.24, 0.22, 0.26, 0.24, 0.22, 0.26, 0.24, 0.22]), by: [-0.42, 0, -0.4], turn: [-5, 70, 6], chips: 2 },
  ];
  [
    [12, 0.55, 0.7, one(0.62, [0.52, 0.5, 0.48, 0.55, 0.5, 0.46, 0.52, 0.5])],
    [13, 0.55, 1.0, one(0.9, [0.44, 0.4, 0.46, 0.42, 0.45, 0.4, 0.42, 0.44])],
    [14, 1.5, 2.5, heap(0.75, [0.55, 0.5, 0.48, 0.56, 0.52, 0.47, 0.54, 0.5], 0.45)],
    [15, 1.5, 4.0, heap(1.25, [0.46, 0.42, 0.5, 0.46, 0.44, 0.48, 0.42, 0.47], 0.6)],
  ].forEach(([kind, radius, height, blocks]) => {
    const mesh = pale(stretch(rockFacet(KINDS[kind], 1, blocks), radius, height), 1.35);
    put(kind, FULL, mesh);
    put(kind, FAR, farStone(mesh));
  });
  // What the design asks of a model, held here.
  for (const { kind, form, mesh } of meshes) {
    const { low, high } = bounds(mesh);
    const tree = isTree(kind);
    const within = BODY[kind] === 1.5 && !tree ? 1.5 : 0.5;
    const reach = tree ? reachIn(mesh, 0.6, 2.4) : reachIn(mesh, low[1], high[1]);
    const bare = form === FULL || form === FAR;
    console.log(`${KINDS[kind]} form ${form}: ${mesh.count / 3} triangles, ${high[1].toFixed(2)} m high, `
      + `${Math.max(high[0] - low[0], high[2] - low[2]).toFixed(2)} m wide, from ${low[1].toFixed(2)}, `
      + `reaching ${reach.toFixed(2)} m ${tree ? 'from 0.6 to 2.4 m' : 'at most'}`);
    if (bare && reach > within + 0.1) throw new Error(`${KINDS[kind]} form ${form} reaches ${reach.toFixed(2)} m, body ${within}`);
  }
  // Only these are written: the file holds none of the study's other models.
  const kept = [];
  for (const { mesh } of meshes) {
    const first = kept.length / 14;
    for (const v of vertices.slice(mesh.first * 14, (mesh.first + mesh.count) * 14)) kept.push(v);
    mesh.first = first;
  }
  vertices.length = 0;
  for (const v of kept) vertices.push(v);
  return { models: {}, show: meshes.map(({ kind, form, mesh }) => [mesh, 0, kind, form, 0, 0]) };
}
