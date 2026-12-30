// The 16 procedural plant shapes in 2 forms (FULL = 0, FAR = 1), matching `PlantShape` 0..15 in
// `core/src/world/plants/mod.rs` and the owner-approved look of `task/woods-and-rocks`.
// Every mesh carries a downhill slope skirt deep enough to stay sealed on a 45°–50° facet.

import {
  VERTEX_FLOATS, add, blend, carve, cross, dot, elem, facet, finish, hull, len, linear, loft, moved,
  random, scale, seed, stuff, sub, toward, unit, vertices,
} from './modelling.mjs';

/** @typedef {import('./modelling.mjs').Vec3} Vec3 */
/** @typedef {import('./modelling.mjs').Rgb} Rgb */
/** @typedef {import('./modelling.mjs').Plane} Plane */
/** @typedef {import('./modelling.mjs').MeshRef} MeshRef */
/** @typedef {{ planes: Plane[], by?: Vec3, turn?: Vec3, chips?: number }} RockBlock */
/** @typedef {{ shape: number, form: number, first: number, count: number, radius: number, minY: number, maxY: number, baseReach: number, solids: Vec3[][] }} PlantMesh */

export const SHAPE_COUNT = 16;
export const FORM_COUNT = 2;
export const FULL = 0;
export const FAR = 1;

export const SHAPE_NAMES = [
  'pine_low', 'pine_mid', 'pine_tall', 'leaf', 'dead', 'rock_low', 'rock_mid', 'rock_high',
  'boulder', 'crooked_pine', 'thin_pine', 'snag', 'stone_low', 'stone_high', 'block', 'tor',
];

/** Nominal body radius (metres) used for shape width validation. */
export const BODY = [0.5, 0.5, 1.5, 0.5, 0.5, 0.5, 0.5, 1.5, 1.5, 0.5, 0.5, 0.5, 0.5, 0.5, 1.5, 1.5];

/** @param {number} shape @returns {boolean} */
export function isTree(shape) {
  return shape < 5 || (shape >= 9 && shape < 12);
}

/** @param {MeshRef} mesh @returns {number[]} */
function vertexOffsets(mesh) {
  /** @type {number[]} */
  const offsets = [];
  for (let i = 0; i < mesh.count; i++) offsets.push((mesh.first + i) * VERTEX_FLOATS);
  return offsets;
}

/** @param {MeshRef} mesh @returns {{ low: Vec3, high: Vec3 }} */
function bounds(mesh) {
  /** @type {Vec3} */
  const low = [Infinity, Infinity, Infinity];
  /** @type {Vec3} */
  const high = [-Infinity, -Infinity, -Infinity];
  for (const at of vertexOffsets(mesh)) {
    const x = elem(vertices, at);
    const y = elem(vertices, at + 1);
    const z = elem(vertices, at + 2);
    if (x < low[0]) low[0] = x;
    if (y < low[1]) low[1] = y;
    if (z < low[2]) low[2] = z;
    if (x > high[0]) high[0] = x;
    if (y > high[1]) high[1] = y;
    if (z > high[2]) high[2] = z;
  }
  return { low, high };
}

/**
 * Sets a rock on the middle of its footprint and shrinks it to lie within `radius`.
 * @param {MeshRef} mesh
 * @param {number} radius
 * @returns {MeshRef}
 */
function fit(mesh, radius) {
  const { low, high } = bounds(mesh);
  const mx = (low[0] + high[0]) / 2;
  const mz = (low[2] + high[2]) / 2;
  let reach = 0;
  for (const at of vertexOffsets(mesh)) {
    reach = Math.max(reach, Math.hypot(elem(vertices, at) - mx, elem(vertices, at + 2) - mz));
  }
  const k = Math.min(1, radius / reach);
  const ky = Math.min(1, k * 1.6);
  let minY = Infinity;
  for (const at of vertexOffsets(mesh)) {
    vertices[at] = (elem(vertices, at) - mx) * k;
    const ny = elem(vertices, at + 1) * ky;
    vertices[at + 1] = ny;
    vertices[at + 2] = (elem(vertices, at + 2) - mz) * k;
    if (ny < minY) minY = ny;
  }
  const under = -minY;
  const downScale = Math.max(1, (radius * 0.7) / under);
  for (const at of vertexOffsets(mesh)) {
    const y = elem(vertices, at + 1);
    if (y < 0) vertices[at + 1] = y * downScale;
  }
  mesh.solids = mesh.solids.map((solid) => solid.map(([x, y, z]) => {
    const ny = y * ky;
    return [(x - mx) * k, ny < 0 ? ny * downScale : ny, (z - mz) * k];
  }));
  return mesh;
}

/**
 * Scales a rock to exact `radius` and `height`.
 * @param {MeshRef} mesh
 * @param {number} radius
 * @param {number} height
 * @returns {MeshRef}
 */
function stretch(mesh, radius, height) {
  const { low, high } = bounds(mesh);
  const mx = (low[0] + high[0]) / 2;
  const mz = (low[2] + high[2]) / 2;
  let reach = 0;
  for (const at of vertexOffsets(mesh)) {
    reach = Math.max(reach, Math.hypot(elem(vertices, at) - mx, elem(vertices, at + 2) - mz));
  }
  const k = radius / reach;
  const up = height / high[1];
  const down = (radius * 0.7) / -low[1];
  for (const at of vertexOffsets(mesh)) {
    vertices[at] = (elem(vertices, at) - mx) * k;
    const y = elem(vertices, at + 1);
    vertices[at + 1] = y * (y < 0 ? down : up);
    vertices[at + 2] = (elem(vertices, at + 2) - mz) * k;
  }
  mesh.solids = mesh.solids.map((solid) => solid.map(([x, y, z]) => [(x - mx) * k, y * (y < 0 ? down : up), (z - mz) * k]));
  return mesh;
}

/**
 * Lightens a mesh's linear colours by `by`.
 * @param {MeshRef} mesh
 * @param {number} by
 * @returns {MeshRef}
 */
function pale(mesh, by) {
  for (const at of vertexOffsets(mesh)) {
    vertices[at + 6] = elem(vertices, at + 6) * by;
    vertices[at + 7] = elem(vertices, at + 7) * by;
    vertices[at + 8] = elem(vertices, at + 8) * by;
  }
  return mesh;
}

/**
 * Farthest horizontal reach of `mesh` between heights `from` and `to`.
 * @param {MeshRef} mesh
 * @param {number} from
 * @param {number} to
 * @returns {number}
 */
function reachIn(mesh, from, to) {
  let most = 0;
  /** @type {Vec3[]} */
  const points = vertexOffsets(mesh).map((at) => [
    elem(vertices, at),
    elem(vertices, at + 1),
    elem(vertices, at + 2),
  ]);
  for (let t = 0; t < points.length; t += 3) {
    const a = elem(points, t);
    const b = elem(points, t + 1);
    const c = elem(points, t + 2);
    for (let i = 0; i <= 12; i++) {
      for (let j = 0; i + j <= 12; j++) {
        const u = i / 12;
        const v = j / 12;
        const w = 1 - u - v;
        const px = a[0] * w + b[0] * u + c[0] * v;
        const py = a[1] * w + b[1] * u + c[1] * v;
        const pz = a[2] * w + b[2] * u + c[2] * v;
        if (py >= from && py <= to) most = Math.max(most, Math.hypot(px, pz));
      }
    }
  }
  return most;
}

/**
 * Area-weighted mean linear RGB of faces matching `pred`.
 * @param {MeshRef} mesh
 * @param {(colour: Rgb, at: Vec3) => boolean} pred
 * @returns {Rgb}
 */
function colourOf(mesh, pred) {
  /** @type {Rgb} */
  const sum = [0, 0, 0];
  let whole = 0;
  for (let t = 0; t < mesh.count; t += 3) {
    const o0 = (mesh.first + t) * VERTEX_FLOATS;
    const o1 = (mesh.first + t + 1) * VERTEX_FLOATS;
    const o2 = (mesh.first + t + 2) * VERTEX_FLOATS;
    /** @type {Vec3} */
    const p0 = [elem(vertices, o0), elem(vertices, o0 + 1), elem(vertices, o0 + 2)];
    /** @type {Vec3} */
    const p1 = [elem(vertices, o1), elem(vertices, o1 + 1), elem(vertices, o1 + 2)];
    /** @type {Vec3} */
    const p2 = [elem(vertices, o2), elem(vertices, o2 + 1), elem(vertices, o2 + 2)];
    const area = len(cross(sub(p1, p0), sub(p2, p0)));
    /** @type {Rgb} */
    const colour = [elem(vertices, o0 + 6), elem(vertices, o0 + 7), elem(vertices, o0 + 8)];
    if (!pred(colour, p0)) continue;
    whole += area;
    sum[0] += area * colour[0];
    sum[1] += area * colour[1];
    sum[2] += area * colour[2];
  }
  return scale(sum, 1 / whole);
}

/** @param {Rgb} c @returns {boolean} */
const greenish = ([r, g]) => g > r;
/** @param {Rgb} c @returns {boolean} */
const barkish = ([r, g]) => r >= g;
/** @returns {boolean} */
const any = () => true;

/**
 * Horizontal polygon ring at height `y`.
 * @param {number} y
 * @param {number} wide
 * @param {number} sides
 * @param {number} [turn]
 * @param {[number, number]} [at]
 * @returns {Vec3[]}
 */
function ring(y, wide, sides, turn = 0, at = [0, 0]) {
  return Array.from({ length: sides }, (_, k) => {
    const angle = (k / sides) * 2 * Math.PI + turn;
    return [at[0] + Math.cos(angle) * wide, y, at[1] + Math.sin(angle) * wide];
  });
}

/**
 * Pine with bare lower trunk (`stubs: 'none'`) and heavy faceted bough tiers.
 * @param {string} name
 * @param {number} tall
 * @param {{ tiers: number, gone: [number, number][], bare?: number, broad?: number }} opts
 * @returns {MeshRef}
 */
function pineFacet(name, tall, { tiers, gone, bare = 0.20, broad = 1 }) {
  seed(name);
  /** @type {Vec3} */
  const lean = [(random() - 0.5) * tall * 0.05, 0, (random() - 0.5) * tall * 0.05];
  /** @param {number} share @param {number} [x] @param {number} [z] @returns {Vec3} */
  const at = (share, x = 0, z = 0) => add([x, tall * share, z], scale(lean, share * share));
  const bark = stuff(0x51453a, { shift: 0.2 });
  /** @param {number} share @param {number} wide @param {number} [sides] @returns {Vec3[]} */
  const trunkRing = (share, wide, sides = 5) => Array.from({ length: sides }, (_, k) => {
    const angle = (k / sides) * 2 * Math.PI + 0.3;
    return at(share, Math.cos(angle) * wide, Math.sin(angle) * wide);
  });
  const foot = 0.022 * tall;
  loft([
    trunkRing(-0.03, foot * 1.9),
    trunkRing(0.035, foot * 1.15),
    trunkRing(0.5, foot * 0.75),
    trunkRing(0.93, foot * 0.2),
  ], bark);

  for (let t = 0; t < tiers; t++) {
    const share = t / (tiers - 0.2);
    const step = (0.95 - bare) / tiers;
    const low = bare + step * t * (1.06 - 0.06 * share);
    const high = Math.min(low + step * (t === tiers - 1 ? 1.5 : 1.62), 1);
    const wide = broad * tall * 0.245 * (1 - share * 0.80) * (0.9 + 0.2 * random());
    const sides = 7;
    const turn = random() * 6.28;
    const green = stuff(t % 2 ? 0x46523c : 0x4d5940, {
      shift: 0.16,
      dirt: 0x56513f,
      soiled: () => (t === 0 ? 0.35 : 0.10),
    });
    const under = stuff(0x2b3126, { shift: 0.1 });
    /** @type {[number, number]} */
    const tilt = [(random() - 0.5) * 0.20, (random() - 0.5) * 0.20];
    const boughs = Array.from({ length: sides }, (_, k) => {
      const lost = gone.some(([a, b]) => a === t && b === k);
      const angle = turn + ((k + 0.3 * (random() - 0.5)) / sides) * 2 * Math.PI;
      const out = wide * (lost ? 0.26 : 0.80 + 0.36 * random());
      return { angle, out, y: -(lost ? -0.01 : 0.020 + 0.030 * random()) * tall };
    });
    const top = at(high, 0, 0);
    /** @param {number} angle @param {number} out @param {number} y @returns {Vec3} */
    const point = (angle, out, y) => {
      const x = Math.cos(angle) * out;
      const z = Math.sin(angle) * out;
      return add(at(low, x, z), [0, y + tilt[0] * x + tilt[1] * z, 0]);
    };
    const heart = at(low + 0.03);
    for (let k = 0; k < boughs.length; k++) {
      const bough = elem(boughs, k);
      const next = elem(boughs, (k + 1) % sides);
      const nextAngle = next.angle + (k + 1 === sides ? 2 * Math.PI : 0);
      const between = (bough.angle + nextAngle) / 2;
      const notch = point(between, Math.min(bough.out, next.out) * 0.66, 0.014 * tall);
      const tip = point(bough.angle, bough.out, bough.y);
      const other = point(next.angle, next.out, next.y);
      const tone = green({ at: tip });
      facet([tip, top, notch], tone);
      facet([notch, top, other], scale(tone, 0.86));
      /** @param {Vec3} p @returns {Vec3} */
      const lip = (p) => add(blend(p, heart, 0.22), [0, -0.012 * tall, 0]);
      /** @type {[Vec3, Vec3][]} */
      const pairs = [[tip, notch], [notch, other]];
      for (const [a, b] of pairs) {
        facet([a, b, lip(b), lip(a)], scale(tone, 0.55));
        facet([lip(a), lip(b), heart], under({ at: heart }));
      }
    }
  }
  return finish({ height: -tall, reach: tall * 0.10, dark: 0.6, floor: false });
}

/**
 * Tall dead tree without low head-height branch (`low: false`).
 * @param {number} tall
 * @returns {MeshRef}
 */
function deadFacet(tall) {
  seed('dead');
  const bark = stuff(0x6a6055, {
    shift: 0.2,
    dirt: 0x453c32,
    soiled: (at) => 0.35 + 0.5 * toward(1, tall * 0.3, 0)(at),
  });
  const wood = stuff(0x9a8a6c);
  /**
   * @param {[Vec3, number][]} path
   * @param {number} sides
   * @param {boolean} snapped
   */
  const limb = (path, sides, snapped) => {
    const rings = path.map(([p, r], i) => {
      const nextPt = elem(path, Math.min(i + 1, path.length - 1))[0];
      const prevPt = elem(path, Math.max(i - 1, 0))[0];
      const way = unit(sub(nextPt, prevPt));
      const u = unit(cross(way, Math.abs(way[1]) > 0.9 ? [1, 0, 0] : [0, 1, 0]));
      const v = cross(way, u);
      return Array.from({ length: sides }, (_, k) => {
        const angle = (k / sides) * 2 * Math.PI + 0.4;
        const jag = snapped && i === path.length - 1 ? (k % 2 ? 1 : -0.6) * r * 1.3 : 0;
        return add(add(p, scale(way, jag)), add(scale(u, Math.cos(angle) * r), scale(v, Math.sin(angle) * r)));
      });
    });
    loft(rings, bark, { ends: [0, snapped ? 0.02 : 0], inside: snapped ? wood : bark });
  };
  const t = tall;
  limb([
    [[0, -0.03 * t, 0], 0.050 * t],
    [[0.004 * t, 0.045 * t, 0], 0.031 * t],
    [[0.022 * t, 0.26 * t, 0.006 * t], 0.025 * t],
    [[-0.006 * t, 0.46 * t, 0.018 * t], 0.021 * t],
    [[0.018 * t, 0.64 * t, 0], 0.015 * t],
    [[0.010 * t, 0.80 * t, -0.012 * t], 0.011 * t],
  ], 6, true);
  /** @type {[number, number][]} */
  const roots = [[0.4, 0.07], [2.2, 0.085], [3.9, 0.065], [5.2, 0.08]];
  for (const [angle, long] of roots) {
    limb([
      [[0, 0.035 * t, 0], 0.020 * t],
      [[Math.cos(angle) * long * t, -0.02 * t, Math.sin(angle) * long * t], 0.008 * t],
    ], 4, false);
  }
  /**
   * @param {Vec3} from
   * @param {number} r
   * @param {[number, number, number, number][]} steps
   * @returns {[Vec3, number][]}
   */
  const branch = (from, r, steps) => {
    let at = scale(from, t);
    /** @type {[Vec3, number][]} */
    const path = [[at, r * t]];
    for (const [dx, dy, dz, wide] of steps) {
      at = add(at, scale([dx, dy, dz], t));
      path.push([at, wide * t]);
    }
    return path;
  };
  limb(branch([0.016, 0.335, 0.010], 0.020, [[0.085, 0.045, 0.030, 0.016], [0.055, 0.095, -0.010, 0.012], [0.080, 0.050, 0.035, 0.0025]]), 5, false);
  limb(branch([0.145, 0.445, 0.032], 0.011, [[0.060, 0.000, -0.045, 0.007], [0.055, 0.050, -0.030, 0.0015]]), 4, false);
  limb(branch([0.098, 0.380, 0.040], 0.010, [[0.030, -0.020, 0.050, 0.0065]]), 4, true);
  limb(branch([-0.004, 0.450, 0.016], 0.018, [[-0.085, 0.050, 0.010, 0.015], [-0.045, 0.100, 0.040, 0.010], [-0.080, 0.040, 0.010, 0.002]]), 5, false);
  limb(branch([-0.132, 0.585, 0.060], 0.010, [[-0.005, 0.085, 0.020, 0.006], [0.035, 0.060, 0.010, 0.0015]]), 4, false);
  limb(branch([-0.086, 0.498, 0.026], 0.009, [[-0.060, -0.015, -0.020, 0.0065], [-0.030, 0.030, -0.030, 0.0015]]), 4, false);
  limb(branch([0.004, 0.540, 0.010], 0.015, [[0.020, 0.050, -0.085, 0.011], [-0.030, 0.080, -0.050, 0.007], [0.030, 0.060, -0.040, 0.0015]]), 4, false);
  limb(branch([0.016, 0.660, -0.002], 0.012, [[0.060, 0.050, 0.020, 0.008], [0.015, 0.085, 0.030, 0.0015]]), 4, false);
  limb(branch([0.010, 0.390, 0.012], 0.013, [[0.010, 0.015, 0.065, 0.009]]), 4, true);
  return finish({ height: -tall, reach: 0.5, floor: false });
}

/**
 * Faceted rock cluster carved from half-space planes with chipped edges.
 * @param {string} name
 * @param {number} size
 * @param {readonly RockBlock[]} blocks
 * @returns {MeshRef}
 */
function rockFacet(name, size, blocks) {
  seed(name);
  /** @type {import('./modelling.mjs').Painter} */
  const stone = ({ at, n }) => {
    const ny = n !== undefined ? n[1] : 0;
    const c = linear(ny > 0.55 ? 0xb3a68f : ny < 0.1 ? 0x857b6a : 0x9b907b);
    return scale(at[1] < size * 0.16 && random() < 0.5 ? blend(c, linear(0x6a604e), 0.6) : c, 0.88 + 0.24 * random());
  };
  for (const {
    planes,
    by = /** @type {Vec3} */ ([0, 0, 0]),
    turn = /** @type {Vec3} */ ([0, 0, 0]),
    chips = 4,
  } of blocks) {
    /** @type {Plane[]} */
    const cuts = planes.some(([n]) => n[1] < -0.8) ? [...planes] : [...planes, [[0, -1, 0], 0.25]];
    for (let i = 0; i < chips; i++) {
      const angle = random() * 6.28;
      const n = unit([Math.cos(angle), 0.15 + 0.9 * random(), Math.sin(angle)]);
      let maxDot = -Infinity;
      for (const p of carve(cuts)) maxDot = Math.max(maxDot, dot(p, n));
      cuts.push([n, maxDot - 0.03 - 0.07 * random()]);
    }
    hull(moved(carve(cuts).map((p) => scale(p, size)), scale(by, size), turn), stone);
  }
  return finish({ height: -0.01, reach: size * 0.5, dark: 0.7 });
}

/**
 * Far tree trunk: three sides from below ground to `top`.
 * @param {Rgb} colour
 * @param {number} top
 * @param {number} wide
 */
function farTrunk(colour, top, wide) {
  loft([ring(-0.3, wide * 1.5, 3), ring(top, wide * 0.8, 3)], () => colour, { ends: [false, 0] });
}

/**
 * Far pine tier: five-sided cone on a flat underside.
 * @param {Rgb} colour
 * @param {number} low
 * @param {number} high
 * @param {number} wide
 * @param {number} turn
 */
function cone(colour, low, high, wide, turn) {
  const under = ring(low, wide, 5, turn);
  /** @type {Vec3} */
  const top = [0, high, 0];
  for (let k = 0; k < under.length; k++) {
    facet([top, elem(under, k), elem(under, (k + 1) % 5)], colour);
  }
  facet(under, scale(colour, 0.55));
}

/**
 * Far form of a conifer: two tiers on a trunk matching the full form's bounds and colours.
 * @param {MeshRef} mesh
 * @param {number} crown
 * @returns {MeshRef}
 */
function farTree(mesh, crown) {
  const { low, high } = bounds(mesh);
  const wide = Math.max(high[0] - low[0], high[2] - low[2]) / 2;
  const tall = high[1];
  const green = colourOf(mesh, greenish);
  const bark = colourOf(mesh, barkish);
  const foot = Math.max(0.12, reachIn(mesh, 0.7, 1.2) * 0.8);
  farTrunk(bark, crown + 0.3, foot);
  const middle = (crown + tall) / 2;
  cone(green, crown, middle + (tall - middle) * 0.35, wide * 0.92, 0.3);
  cone(green, middle - (tall - crown) * 0.08, tall, wide * 0.62, 1.1);
  return finish({ height: -tall, reach: wide, floor: false });
}

/**
 * Far leaf tree crown tier: blunt two-ring heap so it reads as deciduous, not pine.
 * @param {Rgb} colour
 * @param {number} low
 * @param {number} high
 * @param {number} wide
 * @param {number} turn
 */
function ball(colour, low, high, wide, turn) {
  const under = ring(low + (high - low) * 0.22, wide * 0.82, 5, turn);
  const over = ring(low + (high - low) * 0.76, wide * 0.8, 5, turn);
  /** @type {Vec3} */
  const top = [0, high, 0];
  /** @type {Vec3} */
  const bottom = [0, low, 0];
  for (let k = 0; k < 5; k++) {
    const n = (k + 1) % 5;
    facet([elem(over, k), elem(over, n), elem(under, n), elem(under, k)], colour);
    facet([top, elem(over, n), elem(over, k)], colour);
    facet([bottom, elem(under, k), elem(under, n)], scale(colour, 0.6));
  }
}

/**
 * Far form of the leaf tree.
 * @param {MeshRef} mesh
 * @param {number} crown
 * @returns {MeshRef}
 */
function farLeaf(mesh, crown) {
  const { low, high } = bounds(mesh);
  const wide = Math.max(high[0] - low[0], high[2] - low[2]) / 2;
  const tall = high[1];
  const green = colourOf(mesh, greenish);
  const bark = colourOf(mesh, barkish);
  farTrunk(bark, crown + 0.6, Math.max(0.12, reachIn(mesh, 0.7, 1.2) * 0.8));
  ball(green, crown, tall * 0.84, wide * 1.27, 0.3);
  ball(green, tall * 0.62, tall, wide * 0.9, 1.0);
  return finish({ height: -tall, reach: wide, floor: false });
}

/**
 * Far form of a rock: 12-triangle tapered block matching the full rock's dimensions.
 * @param {MeshRef} mesh
 * @param {number} radius
 * @returns {MeshRef}
 */
function farRock(mesh, radius) {
  const { low, high } = bounds(mesh);
  const colour = colourOf(mesh, any);
  const wide = (high[0] - low[0]) / 2;
  const deep = (high[2] - low[2]) / 2;
  const k = Math.min(1, radius / Math.hypot(wide, deep));
  const top = high[1];
  const x = wide * k;
  const z = deep * k;
  const under = low[1];
  /** @type {Vec3[]} */
  const points = [];
  for (const i of [-1, 1]) {
    for (const j of [-1, 1]) {
      points.push([i * x, under, j * z], [i * x * 0.62, top, j * z * 0.62]);
    }
  }
  hull(points, () => colour);
  return finish({ height: -0.01, reach: Math.max(x, z), dark: 0.7 });
}

/**
 * Round-crowned leaf tree.
 * @param {number} tall
 * @returns {MeshRef}
 */
function leaf(tall) {
  seed('leaf');
  const bark = stuff(0x55483a, { shift: 0.2 });
  const wide = 0.022 * tall;
  loft([
    ring(-0.3, wide * 1.9, 6),
    ring(0.35, wide * 1.2, 6),
    ring(tall * 0.34, wide, 6),
    ring(tall * 0.62, wide * 0.55, 6),
  ], bark);
  const green = stuff(0x5d6b3b, { shift: 0.14, dirt: 0x6b6638, soiled: () => 0.2 });
  const under = stuff(0x3a4428, { shift: 0.1 });
  /**
   * @param {Vec3} center
   * @param {number} r
   * @param {number} squash
   */
  const heap = ([x, y, z], r, squash) => {
    /** @type {Vec3[]} */
    const points = Array.from({ length: 18 }, (_, k) => {
      const up = 1 - (2 * (k + 0.5)) / 18;
      const turn = k * 2.39996;
      const out = Math.sqrt(1 - up * up);
      const by = 0.82 + 0.3 * random();
      return [x + Math.cos(turn) * out * r * by, y + up * r * squash * by, z + Math.sin(turn) * out * r * by];
    });
    hull(points, ({ n, at }) => (n !== undefined && n[1] < -0.3 ? under : green)({ at }));
  };
  heap([0, tall * 0.66, 0], tall * 0.22, 0.95);
  heap([tall * 0.15, tall * 0.55, tall * 0.05], tall * 0.15, 0.85);
  heap([-tall * 0.13, tall * 0.57, tall * 0.09], tall * 0.14, 0.85);
  heap([-tall * 0.02, tall * 0.55, -tall * 0.14], tall * 0.15, 0.85);
  heap([tall * 0.03, tall * 0.82, -tall * 0.02], tall * 0.14, 0.9);
  return finish({ height: -tall, reach: tall * 0.15, dark: 0.55, floor: false });
}

/**
 * Bent trunk of rings `[height, offsetX, radius]`.
 * @param {import('./modelling.mjs').Painter} colour
 * @param {readonly [number, number, number][]} path
 * @param {number} [sides]
 */
function bent(colour, path, sides = 5) {
  loft(path.map(([y, x, wide]) => ring(y, wide, sides, 0.3, [x, 0])), colour);
}

/**
 * Uneven mountain-pine bough tier.
 * @param {number} x
 * @param {number} low
 * @param {number} high
 * @param {number} wide
 * @param {number} droop
 * @param {number} turn
 */
function skirt(x, low, high, wide, droop, turn) {
  const green = stuff(0x4a5138, { shift: 0.18, dirt: 0x5e5740, soiled: () => 0.25 });
  const under = stuff(0x2b3024, { shift: 0.1 });
  /** @type {Vec3[]} */
  const rim = Array.from({ length: 7 }, (_, k) => {
    const angle = turn + (k / 7) * 2 * Math.PI;
    const out = wide * (k % 2 ? 0.45 : 0.75 + 0.45 * random());
    return [x + Math.cos(angle) * out, low - droop * random(), Math.sin(angle) * out];
  });
  /** @type {Vec3} */
  const top = [x, high, 0];
  /** @type {Vec3} */
  const heart = [x, low + 0.1, 0];
  for (let k = 0; k < rim.length; k++) {
    const p = elem(rim, k);
    const next = elem(rim, (k + 1) % rim.length);
    facet([top, p, next], green({ at: p }));
    facet([heart, next, p], under({ at: p }));
  }
}

/** @returns {MeshRef} */
function crooked() {
  seed('crooked');
  bent(stuff(0x857c6e, { shift: 0.2 }), [
    [-0.3, 0, 0.2], [0.3, 0, 0.13], [1.4, 0.2, 0.11], [2.5, -0.06, 0.09], [3.5, 0.32, 0.06], [4.5, 0.12, 0.02],
  ]);
  skirt(0.0, 2.75, 3.5, 1.25, 0.2, 0.4);
  skirt(0.28, 3.45, 4.1, 0.95, 0.15, 2.1);
  skirt(0.18, 4.05, 4.8, 0.6, 0.1, 4.0);
  return finish({ height: -4.8, reach: 1.2, floor: false });
}

/** @returns {MeshRef} */
function thin() {
  seed('thin');
  bent(stuff(0x7b7365, { shift: 0.2 }), [
    [-0.3, 0, 0.18], [0.3, 0, 0.11], [3.0, 0.03, 0.08], [6.8, 0, 0.015],
  ]);
  /** @type {[number, number][]} */
  const tiers = [[2.6, 0.55], [3.9, 0.6], [5.0, 0.42], [5.8, 0.26]];
  tiers.forEach(([y, wide], i) => skirt(0, y, y + 0.55, wide, 0.12, i * 2.4));
  return finish({ height: -6.8, reach: 0.8, floor: false });
}

/** @type {[Vec3, Vec3, number][]} */
const SNAG_LIMBS = [
  [[0.12, 2.5, 0], [1.0, 3.3, 0.2], 0.09],
  [[-0.02, 2.9, 0], [-0.8, 3.9, 0.3], 0.08],
  [[0.2, 3.4, 0], [0.6, 4.1, -0.6], 0.06],
];

/**
 * Tapered 3-sided dead limb.
 * @param {Rgb} colour
 * @param {Vec3} from
 * @param {Vec3} to
 * @param {number} wide
 */
function deadLimb(colour, from, to, wide) {
  const way = unit(sub(to, from));
  const u = unit(cross(way, [0.1, 1, 0.3]));
  const v = cross(way, u);
  /** @param {Vec3} p @param {number} w @returns {Vec3[]} */
  const at = (p, w) => [0, 1, 2].map((k) => add(p, add(scale(u, w * Math.cos(k * 2.1)), scale(v, w * Math.sin(k * 2.1)))));
  loft([at(from, wide), at(to, wide * 0.3)], () => colour, { ends: [false, 0] });
}

/** @returns {MeshRef} */
function snag() {
  seed('snag');
  const bark = stuff(0xa39a8b, { shift: 0.2, dirt: 0x5a5044, soiled: () => 0.2 });
  bent(bark, [
    [-0.3, 0, 0.3], [0.3, 0, 0.18], [1.5, 0.22, 0.15], [2.7, 0.05, 0.12], [3.9, 0.28, 0.08], [4.4, 0.24, 0.05],
  ]);
  for (const [from, to, wide] of SNAG_LIMBS) deadLimb(bark({ at: from }), from, to, wide);
  return finish({ height: -4.4, reach: 0.5, floor: false });
}

/**
 * Far form of the mountain stones: six leaning sides keeping the full stone's width.
 * @param {MeshRef} mesh
 * @returns {MeshRef}
 */
function farStone(mesh) {
  const { low, high } = bounds(mesh);
  const colour = colourOf(mesh, any);
  const wide = (high[0] - low[0] + high[2] - low[2]) / 4;
  loft([ring(low[1], wide, 6), ring(high[1] * 0.92, wide * 0.68, 6)], () => colour, { ends: [false, 0] });
  return finish({ height: -0.01, reach: wide, dark: 0.7 });
}

/**
 * Extends every underside (`y < 0`) vertex downward so the mesh stays sealed on 45°–50° slopes
 * without shifting any above-ground vertex (`y >= 0`), and recomputes flat normals for stretched
 * triangles.
 * @param {MeshRef} mesh
 * @param {boolean} tree
 * @returns {number} base horizontal reach in metres
 */
function extendSkirt(mesh, tree) {
  let baseReach = 0;
  let maxNegY = -Infinity;
  for (const at of vertexOffsets(mesh)) {
    const x = elem(vertices, at);
    const y = elem(vertices, at + 1);
    const z = elem(vertices, at + 2);
    if (!tree || y <= 0.5) {
      baseReach = Math.max(baseReach, Math.hypot(x, z));
    }
    if (y < 0 && y > maxNegY) {
      maxNegY = y;
    }
  }
  if (!Number.isFinite(maxNegY)) {
    throw new Error('plant mesh has no underside vertices to form a slope skirt');
  }
  // Covers tan(50°) = 1.192 across the entire base footprint plus 0.30 m facet curvature margin.
  const targetBottom = -(baseReach * 1.25 + 0.30);
  const drop = maxNegY > targetBottom ? maxNegY - targetBottom : 0;
  if (drop > 0) {
    for (let t = 0; t < mesh.count; t += 3) {
      const o0 = (mesh.first + t) * VERTEX_FLOATS;
      const o1 = (mesh.first + t + 1) * VERTEX_FLOATS;
      const o2 = (mesh.first + t + 2) * VERTEX_FLOATS;
      let movedAny = false;
      for (const o of [o0, o1, o2]) {
        const y = elem(vertices, o + 1);
        if (y < 0) {
          vertices[o + 1] = y - drop;
          movedAny = true;
        }
      }
      if (movedAny) {
        /** @type {Vec3} */
        const p0 = [elem(vertices, o0), elem(vertices, o0 + 1), elem(vertices, o0 + 2)];
        /** @type {Vec3} */
        const p1 = [elem(vertices, o1), elem(vertices, o1 + 1), elem(vertices, o1 + 2)];
        /** @type {Vec3} */
        const p2 = [elem(vertices, o2), elem(vertices, o2 + 1), elem(vertices, o2 + 2)];
        const raw = cross(sub(p1, p0), sub(p2, p0));
        if (len(raw) > 1e-8) {
          const n = unit(raw);
          for (const o of [o0, o1, o2]) {
            vertices[o + 3] = n[0];
            vertices[o + 4] = n[1];
            vertices[o + 5] = n[2];
          }
        }
      }
    }
  }
  return baseReach;
}

/**
 * Generates all 16 shapes × 2 forms (`FULL`, `FAR`) in order `shape * 2 + form` and validates body
 * reach and 45° slope-skirt sealing on every mesh.
 * @returns {{ entries: PlantMesh[], vertices: number[] }}
 */
export function buildPlantMeshes() {
  vertices.length = 0;
  /** @type {{ shape: number, form: number, mesh: MeshRef }[]} */
  const built = [];
  /** @param {number} shape @param {number} form @param {MeshRef} mesh */
  const put = (shape, form, mesh) => built.push({ shape, form, mesh });

  /** @type {[string, number, { tiers: number, gone: [number, number][], bare: number, broad?: number }][]} */
  const pines = [
    ['pine low', 5.6, { tiers: 4, gone: [[0, 2], [1, 5]], bare: 0.53, broad: 0.62 }],
    ['pine mid', 8.4, { tiers: 5, gone: [[0, 1], [0, 2], [2, 4]], bare: 0.39, broad: 0.92 }],
    ['pine tall', 11.2, { tiers: 6, gone: [[0, 3], [0, 4], [1, 0], [3, 2], [3, 3]], bare: 0.34 }],
  ];
  pines.forEach(([name, tall, how], shape) => {
    const full = pineFacet(name, tall, how);
    put(shape, FULL, full);
    put(shape, FAR, farTree(full, how.bare * tall - 0.02 * tall));
  });

  const leaves = leaf(7.6);
  put(3, FULL, leaves);
  put(3, FAR, farLeaf(leaves, 7.6 * 0.42));

  const dead = deadFacet(7.4);
  put(4, FULL, dead);
  {
    const bark = colourOf(dead, any);
    const { high } = bounds(dead);
    farTrunk(bark, high[1], 0.2);
    deadLimb(bark, [0.1, 2.6, 0], [1.1, 4.3, 0.3], 0.14);
    deadLimb(bark, [0, 3.3, 0.1], [-1.1, 5.0, 0.5], 0.14);
    put(4, FAR, finish({ height: -high[1], reach: 0.5, floor: false }));
  }

  /** @type {[string, number, RockBlock[]][]} */
  const baseRocks = [
    ['rock low', 0.62, [
      {
        planes: [
          [[0.42, 1, 0.20], 0.56], [[1, 0.02, 0.35], 0.56], [[-1, 0.12, 0.25], 0.62],
          [[0.25, 0.10, 1], 0.46], [[-0.15, 0.06, -1], 0.50], [[-0.8, 0.45, 0.9], 0.68],
          [[0.9, 0.30, -0.8], 0.66], [[-0.7, 0.8, -0.6], 0.66],
        ],
        turn: [4, 0, 7],
        chips: 5,
      },
      {
        planes: [
          [[-0.4, 1, 0.2], 0.24], [[1, 0.2, 0.3], 0.24], [[-1, 0.3, 0.2], 0.24],
          [[0, 0.3, 1], 0.20], [[0, 0.2, -1], 0.22],
        ],
        by: [0.62, 0, 0.48],
        turn: [0, 30, 0],
        chips: 1,
      },
    ]],
    ['rock mid', 1.05, [
      {
        planes: [
          [[-0.30, 1, 0.1], 0.74], [[1, 0.10, 0], 0.16], [[-1, 0.4, 0.2], 0.72],
          [[0.1, 0.25, 1], 0.55], [[0, 0.2, -1], 0.60], [[-0.7, 0.6, 0.9], 0.78], [[-0.5, 0.7, -0.9], 0.80],
        ],
        turn: [0, 0, 4],
      },
      {
        planes: [
          [[0.45, 1, 0.1], 0.50], [[-1, -0.10, 0], -0.24], [[1, 0.35, 0.1], 0.82],
          [[0.15, 0.2, 1], 0.50], [[0, 0.3, -1], 0.50], [[0.8, 0.5, 0.8], 0.84],
        ],
        turn: [0, -5, -9],
        by: [0.05, -0.02, 0.05],
      },
      {
        planes: [
          [[0.3, 1, 0.2], 0.17], [[1, 0.2, 0.3], 0.20], [[-1, 0.3, 0.2], 0.22],
          [[0, 0.3, 1], 0.17], [[0, 0.2, -1], 0.18],
        ],
        by: [0.10, 0, 0.78],
        turn: [0, 50, 0],
        chips: 1,
      },
    ]],
    ['rock high', 1.55, [
      {
        planes: [
          [[-0.10, 1, 0.12], 0.46], [[1, 0.10, 0.12], 0.36], [[-1, 0.22, 0], 0.50],
          [[0, 0.16, 1], 0.46], [[0.1, 0.22, -1], 0.52], [[-0.8, 0.5, 0.9], 0.68],
        ],
        chips: 2,
      },
      {
        planes: [
          [[0.34, 1, 0.05], 0.98], [[0.10, -1, -0.12], -0.47], [[1, 0.10, 0.12], 0.36],
          [[-1, 0.26, 0], 0.50], [[0, 0.16, 1], 0.46], [[0.1, 0.22, -1], 0.52],
          [[-0.8, 0.5, 0.9], 0.70], [[-0.4, 0.9, -0.8], 0.96],
        ],
        by: [-0.035, 0, 0.045],
        turn: [0, 5, 0],
        chips: 5,
      },
      {
        planes: [
          [[0.6, 1, 0.15], 0.72], [[-1, -0.10, -0.12], -0.42], [[1, 0.30, -0.1], 0.90],
          [[0.2, 0.18, 1], 0.50], [[0, 0.3, -1], 0.42], [[0.9, 0.4, 0.9], 0.94],
        ],
        turn: [0, -5, -8],
        by: [0.04, -0.03, 0.03],
      },
      {
        planes: [
          [[-0.3, 1, 0.5], 0.32], [[1, 0.2, 0.3], 0.30], [[-1, 0.3, 0.2], 0.32],
          [[0, 0.3, 1], 0.32], [[0, 0.2, -1], 0.30],
        ],
        by: [-0.26, 0, 0.64],
        turn: [0, 24, 0],
        chips: 2,
      },
    ]],
    ['boulder', 2.5, [
      {
        planes: [
          [[0, 1, 0], 0.72], [[1, 0.15, 0.1], 0.48], [[-1, 0.20, 0], 0.47],
          [[0.1, 0.12, 1], 0.46], [[0, 0.22, -1], 0.48], [[0.75, 0.40, 0.75], 0.58],
          [[-0.8, 0.30, 0.65], 0.58], [[-0.65, 0.55, -0.75], 0.62], [[0.8, 0.45, -0.6], 0.60],
        ],
        turn: [0, 8, 0],
        chips: 4,
      },
    ]],
  ];
  baseRocks.forEach(([name, size, blocks], i) => {
    const shape = 5 + i;
    const mesh = fit(rockFacet(name, size, blocks), elem(BODY, shape));
    put(shape, FULL, mesh);
    put(shape, FAR, farRock(mesh, elem(BODY, shape)));
  });

  [crooked(), thin()].forEach((mesh, i) => {
    put(9 + i, FULL, mesh);
    put(9 + i, FAR, farTree(mesh, 2.55));
  });

  const lowSnag = snag();
  put(11, FULL, lowSnag);
  {
    const bark = colourOf(lowSnag, any);
    farTrunk(bark, 4.4, 0.18);
    for (const [from, to, wide] of SNAG_LIMBS.slice(0, 2)) deadLimb(bark, from, to, wide * 1.4);
    put(11, FAR, finish({ height: -4.4, reach: 0.5, floor: false }));
  }

  /** @param {number} top @param {readonly number[]} out @returns {Plane[]} */
  const sides = (top, out) => [
    [[0.25, 1, 0.1], top],
    ...out.map((far, i) => /** @type {Plane} */ ([[Math.cos((i * Math.PI) / 4), 0.1 + 0.08 * (i % 3), Math.sin((i * Math.PI) / 4)], far])),
  ];
  /** @param {number} top @param {readonly number[]} out @returns {RockBlock[]} */
  const one = (top, out) => [{ planes: sides(top, out), chips: 4 }];
  /** @param {number} top @param {readonly number[]} out @param {number} high @returns {RockBlock[]} */
  const heap = (top, out, high) => [
    { planes: sides(top, out), chips: 5 },
    { planes: sides(high, [0.28, 0.3, 0.26, 0.3, 0.27, 0.3, 0.28, 0.3]), by: [0.5, 0, 0.22], turn: [6, 30, -8], chips: 2 },
    { planes: sides(high * 0.7, [0.24, 0.22, 0.26, 0.24, 0.22, 0.26, 0.24, 0.22]), by: [-0.42, 0, -0.4], turn: [-5, 70, 6], chips: 2 },
  ];
  /** @type {[number, string, number, number, RockBlock[]][]} */
  const stones = [
    [12, 'stone low', 0.55, 0.7, one(0.62, [0.52, 0.5, 0.48, 0.55, 0.5, 0.46, 0.52, 0.5])],
    [13, 'stone high', 0.55, 1.0, one(0.9, [0.44, 0.4, 0.46, 0.42, 0.45, 0.4, 0.42, 0.44])],
    [14, 'block', 1.5, 2.5, heap(0.75, [0.55, 0.5, 0.48, 0.56, 0.52, 0.47, 0.54, 0.5], 0.45)],
    [15, 'tor', 1.5, 4.0, heap(1.25, [0.46, 0.42, 0.5, 0.46, 0.44, 0.48, 0.42, 0.47], 0.6)],
  ];
  for (const [shape, seedName, radius, height, blocks] of stones) {
    const mesh = pale(stretch(rockFacet(seedName, 1, blocks), radius, height), 1.35);
    put(shape, FULL, mesh);
    put(shape, FAR, farStone(mesh));
  }

  built.sort((a, b) => a.shape * FORM_COUNT + a.form - (b.shape * FORM_COUNT + b.form));
  if (built.length !== SHAPE_COUNT * FORM_COUNT) {
    throw new Error(`expected ${SHAPE_COUNT * FORM_COUNT} plant meshes, got ${built.length}`);
  }

  /** @type {PlantMesh[]} */
  const entries = [];
  for (const { shape, form, mesh } of built) {
    const tree = isTree(shape);
    const baseReach = extendSkirt(mesh, tree);
    const { low, high } = bounds(mesh);
    let maxRadius = 0;
    let deepWidth = 0;
    for (const at of vertexOffsets(mesh)) {
      const x = elem(vertices, at);
      const y = elem(vertices, at + 1);
      const z = elem(vertices, at + 2);
      const r = Math.hypot(x, z);
      if (r > maxRadius) maxRadius = r;
      if (y < 0 && y > -(r * 1.0 + 0.10)) {
        throw new Error(
          `${elem(SHAPE_NAMES, shape)} form ${form} underside vertex at r=${r.toFixed(2)}, y=${y.toFixed(2)} floats on a 45° slope`,
        );
      }
      if (y <= -baseReach && r > deepWidth) deepWidth = r;
    }
    const within = elem(BODY, shape) === 1.5 && !tree ? 1.5 : 0.5;
    const reach = tree ? reachIn(mesh, 0.6, 2.4) : reachIn(mesh, low[1], high[1]);
    if (reach > within + 0.1) {
      throw new Error(`${elem(SHAPE_NAMES, shape)} form ${form} reaches ${reach.toFixed(2)} m, body ${within}`);
    }
    const needDepth = -(baseReach * 1.15 + 0.15);
    if (low[1] > needDepth) {
      throw new Error(
        `${elem(SHAPE_NAMES, shape)} form ${form} skirt min_y=${low[1].toFixed(2)} fails 45° slope floor ${needDepth.toFixed(2)}`,
      );
    }
    if (deepWidth < baseReach * 0.5) {
      throw new Error(
        `${elem(SHAPE_NAMES, shape)} form ${form} skirt width at y<=-${baseReach.toFixed(2)} is ${deepWidth.toFixed(2)} < ${(baseReach * 0.5).toFixed(2)}`,
      );
    }
    entries.push({
      shape,
      form,
      first: mesh.first,
      count: mesh.count,
      radius: maxRadius,
      minY: low[1],
      maxY: high[1],
      baseReach,
      solids: mesh.solids,
    });
  }

  return { entries, vertices };
}
