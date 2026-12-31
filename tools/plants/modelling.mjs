// Procedural low-poly geometry builder for static plant meshes (trees and rocks).
// Metres, y up, vertex colours in linear RGB, flat face normals, counter-clockwise from outside.

import { painted } from './palettes.mjs';

/** @typedef {[number, number, number]} Vec3 */
/** @typedef {[number, number, number]} Rgb */
/** @typedef {[Vec3, number]} Plane */
/** @typedef {{ at: Vec3, n?: Vec3, r?: number, k?: number }} PaintInfo */
/** @typedef {(info: PaintInfo) => Rgb} Painter */
/** @typedef {{ points: Vec3[], n: Vec3, colour: Rgb, thin: boolean }} Facet */
/** @typedef {{ first: number, count: number, height: number, solids: Vec3[][] }} MeshRef */

/** Floats stored per output vertex: position(3), normal(3), linear rgba(4). */
export const VERTEX_FLOATS = 10;

/** @type {number[]} */
export const vertices = [];

/**
 * Checked indexed read so strict noUncheckedIndexedAccess stays sound without unsafe casts.
 * @template T
 * @param {readonly T[]} list
 * @param {number} index
 * @returns {T}
 */
export function elem(list, index) {
  const value = list[index];
  if (value === undefined) throw new Error(`index ${index} out of bounds (${list.length})`);
  return value;
}

/** @param {number} study the study's colour, drawn as the palette paints it @returns {Rgb} */
export function linear(study) {
  const hex = painted(study);
  return [
    (((hex >> 16) & 255) / 255) ** 2.2,
    (((hex >> 8) & 255) / 255) ** 2.2,
    ((hex & 255) / 255) ** 2.2,
  ];
}

/** @param {Vec3} a @param {Vec3} b @returns {Vec3} */
export function sub(a, b) {
  return [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
}

/** @param {Vec3} a @param {Vec3} b @returns {Vec3} */
export function add(a, b) {
  return [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
}

/** @param {Vec3} a @param {number} k @returns {Vec3} */
export function scale(a, k) {
  return [a[0] * k, a[1] * k, a[2] * k];
}

/** @param {Vec3} a @param {Vec3} b @returns {number} */
export function dot(a, b) {
  return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

/** @param {Vec3} a @param {Vec3} b @returns {Vec3} */
export function cross(a, b) {
  return [
    a[1] * b[2] - a[2] * b[1],
    a[2] * b[0] - a[0] * b[2],
    a[0] * b[1] - a[1] * b[0],
  ];
}

/** @param {Vec3} a @returns {number} */
export function len(a) {
  return Math.hypot(a[0], a[1], a[2]);
}

/** @param {Vec3} a @returns {Vec3} */
export function unit(a) {
  return scale(a, 1 / (len(a) || 1));
}

/** @param {Vec3} a @param {Vec3} b @param {number} k @returns {Vec3} */
export function blend(a, b, k) {
  return [
    a[0] + (b[0] - a[0]) * k,
    a[1] + (b[1] - a[1]) * k,
    a[2] + (b[2] - a[2]) * k,
  ];
}

/** @param {readonly Vec3[]} points @returns {Vec3} */
export function mean(points) {
  let sx = 0;
  let sy = 0;
  let sz = 0;
  for (const p of points) {
    sx += p[0];
    sy += p[1];
    sz += p[2];
  }
  const inv = 1 / points.length;
  return [sx * inv, sy * inv, sz * inv];
}

/**
 * The face's normal, its length twice its area.
 * @param {readonly Vec3[]} points
 * @returns {Vec3}
 */
export function facing(points) {
  const p0 = elem(points, 0);
  /** @type {Vec3} */
  let sum = [0, 0, 0];
  for (let i = 0; i < points.length; i++) {
    const p = elem(points, i);
    const next = elem(points, (i + 1) % points.length);
    sum = add(sum, cross(sub(p, p0), sub(next, p0)));
  }
  return sum;
}

/** Deterministic PRNG in [0, 1), matching the look-study generator. */
let state = 7;

/** @returns {number} */
export function random() {
  state = (Math.imul(state ^ (state >>> 15), 0x2c1b3c6d) + 0x9e3779b9) | 0;
  return ((state ^ (state >>> 12)) >>> 0) / 2 ** 32;
}

/** @param {string} name */
export function seed(name) {
  let s = 7;
  for (const c of name) {
    s = (Math.imul(s, 31) + c.charCodeAt(0)) | 0;
  }
  state = s;
  for (let i = 0; i < 4; i++) random();
}

/**
 * Material with subtle per-face value variation and optional dirt mottling.
 * @param {number} hex
 * @param {{ shift?: number, dirt?: number, soiled?: (at: Vec3) => number }} [opts]
 * @returns {Painter}
 */
export function stuff(hex, { shift = 0.13, dirt = 0x4a4034, soiled = () => 0 } = {}) {
  return ({ at }) => {
    const share = soiled(at) > random() ? 0.55 + 0.35 * random() : 0;
    return scale(blend(linear(hex), linear(dirt), share), 1 + shift * (2 * random() - 1));
  };
}

/**
 * 0 above `clean` and 1 below `foul` along coordinate `axis`.
 * @param {0 | 1 | 2} axis
 * @param {number} clean
 * @param {number} foul
 * @returns {(at: Vec3) => number}
 */
export function toward(axis, clean, foul) {
  return (at) => (Math.abs(at[axis]) - clean) / (foul - clean);
}

/**
 * Column-major 4x4 rotation matrix from Euler degrees (x, y, z order).
 * @param {Vec3} euler
 * @returns {number[]}
 */
function turned([rx, ry, rz]) {
  /**
   * @param {number[]} a
   * @param {number[]} b
   * @returns {number[]}
   */
  const times = (a, b) => {
    /** @type {number[]} */
    const out = [];
    for (let c = 0; c < 4; c++) {
      for (let r = 0; r < 4; r++) {
        out.push(
          elem(a, r) * elem(b, c * 4)
            + elem(a, r + 4) * elem(b, c * 4 + 1)
            + elem(a, r + 8) * elem(b, c * 4 + 2)
            + elem(a, r + 12) * elem(b, c * 4 + 3),
        );
      }
    }
    return out;
  };
  /**
   * @param {0 | 1 | 2} axis
   * @param {number} by
   * @returns {number[]}
   */
  const about = (axis, by) => {
    const half = (by * Math.PI) / 360;
    const x = axis === 0 ? Math.sin(half) : 0;
    const y = axis === 1 ? Math.sin(half) : 0;
    const z = axis === 2 ? Math.sin(half) : 0;
    const w = Math.cos(half);
    return [
      1 - 2 * (y * y + z * z), 2 * (x * y + z * w), 2 * (x * z - y * w), 0,
      2 * (x * y - z * w), 1 - 2 * (x * x + z * z), 2 * (y * z + x * w), 0,
      2 * (x * z + y * w), 2 * (y * z - x * w), 1 - 2 * (x * x + y * y), 0,
      0, 0, 0, 1,
    ];
  };
  return times(about(2, rz), times(about(1, ry), about(0, rx)));
}

/**
 * Rotates `points` by degrees about x, y, z and translates by `by`.
 * @param {readonly Vec3[]} points
 * @param {Vec3} by
 * @param {Vec3} [turn]
 * @returns {Vec3[]}
 */
export function moved(points, by, turn = [0, 0, 0]) {
  const m = turned(turn);
  return points.map((p) => [
    elem(m, 0) * p[0] + elem(m, 4) * p[1] + elem(m, 8) * p[2] + by[0],
    elem(m, 1) * p[0] + elem(m, 5) * p[1] + elem(m, 9) * p[2] + by[1],
    elem(m, 2) * p[0] + elem(m, 6) * p[1] + elem(m, 10) * p[2] + by[2],
  ]);
}

/** @type {Facet[]} */
let facets = [];

/**
 * The convex solids the mesh under construction is made of, each as its corners: what a cut into it
 * takes its new faces from (`damage.mjs`).
 * @type {Vec3[][]}
 */
let solids = [];

/**
 * Adds a flat polygon facet to the mesh currently under construction.
 * @param {Vec3[]} points
 * @param {Rgb} colour
 * @param {boolean} [thin]
 */
export function facet(points, colour, thin = true) {
  const n = facing(points);
  if (len(n) > 1e-7) facets.push({ points, n: unit(n), colour, thin });
}

/**
 * Builds the closed or capped solid lofted between equal-length point `rings`.
 * @param {Vec3[][]} rings
 * @param {Painter | Painter[]} paint
 * @param {{ ends?: [false | number, false | number], inside?: Painter | Painter[] }} [opts]
 */
export function loft(rings, paint, { ends = [0, 0], inside = paint } = {}) {
  /** @type {[Vec3[], Rgb][]} */
  const faces = [];
  /**
   * @param {number} r
   * @param {Painter | Painter[]} from
   * @returns {Painter}
   */
  const of = (r, from = paint) => (
    Array.isArray(from) ? elem(from, Math.min(Math.max(r, 0), from.length - 1)) : from
  );
  const firstRing = elem(rings, 0);
  const sides = firstRing.length;
  for (let r = 0; r + 1 < rings.length; r++) {
    const ringA = elem(rings, r);
    const ringB = elem(rings, r + 1);
    solids.push([...ringA, ...ringB]);
    const axis = mean([...ringA, ...ringB]);
    for (let k = 0; k < sides; k++) {
      const next = (k + 1) % sides;
      const a = elem(ringA, k);
      const b = elem(ringA, next);
      const c = elem(ringB, next);
      const d = elem(ringB, k);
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
  /**
   * @param {Vec3[]} ringPts
   * @param {false | number} inward
   * @param {number} r
   */
  const close = (ringPts, inward, r) => {
    if (inward === false) return;
    if (inward === 0) {
      faces.push([ringPts, of(r, inside)({ at: mean(ringPts), r })]);
      return;
    }
    const neighbour = r < 0 ? elem(rings, 1) : elem(rings, rings.length - 2);
    const ringMid = mean(ringPts);
    const nbMid = mean(neighbour);
    const middle = blend(ringMid, nbMid, inward / len(sub(nbMid, ringMid)));
    for (let k = 0; k < ringPts.length; k++) {
      faces.push([[elem(ringPts, k), elem(ringPts, (k + 1) % sides), middle], of(r, inside)({ at: middle, r })]);
    }
  };
  close([...firstRing].reverse(), ends[0], -1);
  close(elem(rings, rings.length - 1), ends[1], rings.length - 2);
  const origin = elem(firstRing, 0);
  let volume = 0;
  for (const [points] of faces) {
    volume += dot(sub(elem(points, 0), origin), facing(points));
  }
  for (const [points, colour] of faces) {
    facet(volume < 0 ? [...points].reverse() : points, colour, false);
  }
}

/**
 * Adds the convex hull of `points` as outward-facing flat facets.
 * @param {readonly Vec3[]} points
 * @param {Painter} paint
 */
export function hull(points, paint) {
  solids.push([...points]);
  /** @type {{ n: Vec3, d: number }[]} */
  const seen = [];
  for (let i = 0; i < points.length; i++) {
    const pi = elem(points, i);
    for (let j = i + 1; j < points.length; j++) {
      const pj = elem(points, j);
      for (let k = j + 1; k < points.length; k++) {
        const pk = elem(points, k);
        let n = cross(sub(pj, pi), sub(pk, pi));
        if (len(n) < 1e-8) continue;
        n = unit(n);
        let d = dot(n, pi);
        const over = points.some((p) => dot(n, p) - d > 1e-5);
        const under = points.some((p) => dot(n, p) - d < -1e-5);
        if (over && under) continue;
        if (over) {
          n = scale(n, -1);
          d = -d;
        }
        if (seen.some((f) => dot(f.n, n) > 0.99999 && Math.abs(f.d - d) < 1e-4)) continue;
        seen.push({ n, d });
        const on = points.filter((p) => Math.abs(dot(n, p) - d) < 2e-5);
        const middle = mean(on);
        const right = unit(sub(elem(on, 0), middle));
        const up = cross(n, right);
        /** @param {Vec3} p */
        const turn = (p) => Math.atan2(dot(sub(p, middle), up), dot(sub(p, middle), right));
        on.sort((a, b) => turn(a) - turn(b));
        facet(on, paint({ at: middle, n }), false);
      }
    }
  }
}

/**
 * Vertices of the convex intersection of half-spaces `dot(unit(n), p) <= d`.
 * @param {readonly Plane[]} planes
 * @returns {Vec3[]}
 */
export function carve(planes) {
  /** @type {Plane[]} */
  const cuts = planes.map(([n, d]) => [unit(n), d]);
  /** @type {Vec3[]} */
  const points = [];
  for (let i = 0; i < cuts.length; i++) {
    const [a, da] = elem(cuts, i);
    for (let j = i + 1; j < cuts.length; j++) {
      const [b, db] = elem(cuts, j);
      for (let k = j + 1; k < cuts.length; k++) {
        const [c, dc] = elem(cuts, k);
        const det = dot(a, cross(b, c));
        if (Math.abs(det) < 1e-4) continue;
        const p = scale(add(add(scale(cross(b, c), da), scale(cross(c, a), db)), scale(cross(a, b), dc)), 1 / det);
        if (cuts.every(([n, d]) => dot(n, p) < d + 1e-6) && !points.some((q) => len(sub(p, q)) < 1e-4)) {
          points.push(p);
        }
      }
    }
  }
  return points;
}

/**
 * Finishes the current static mesh: culls interior facets, bakes ray-cast self-occlusion into
 * linear vertex colours, triangulates into `vertices`, and clears the facet list.
 * @param {{ height: number, reach?: number, dark?: number, floor?: boolean }} opts
 * @returns {MeshRef}
 */
export function finish({ height, reach = 0.4, dark = 0.55, floor = true }) {
  const first = vertices.length / VERTEX_FLOATS;
  const RAYS = 32;
  /** @type {Vec3[]} */
  const rays = Array.from({ length: RAYS }, (_, i) => {
    const up = Math.sqrt(1 - (i + 0.5) / RAYS);
    const angle = i * 2.39996;
    const out = Math.sqrt(1 - up * up);
    return [Math.cos(angle) * out, Math.sin(angle) * out, up];
  });
  /** @type {Vec3[]} */
  const PROBES = [
    unit([0.31, 0.92, 0.24]),
    unit([-0.83, 0.11, 0.55]),
    unit([0.72, -0.35, 0.60]),
    unit([0.13, -0.47, -0.87]),
    unit([-0.42, 0.63, -0.65]),
  ];
  /** @type {number[]} */
  const open = facets.map(() => 0);
  /** @type {boolean[]} */
  const seen = facets.map(() => false);

  /** @type {{ data: number[], middle: Vec3, size: number, thin: boolean }[]} */
  const walls = [];
  for (const f of facets) {
    const p0 = elem(f.points, 0);
    for (let k = 2; k < f.points.length; k++) {
      const p1 = elem(f.points, k - 1);
      const p2 = elem(f.points, k);
      const e = sub(p1, p0);
      const g = sub(p2, p0);
      const middle = mean([p0, p1, p2]);
      const size = Math.max(len(sub(p0, middle)), len(sub(p1, middle)), len(sub(p2, middle)));
      walls.push({ data: [...p0, ...e, ...g, ...cross(e, g)], middle, size, thin: f.thin });
    }
  }
  const solid = new Float64Array(walls.filter((w) => !w.thin).flatMap((w) => w.data));

  /**
   * Nearest hit along ray or inside-solid winding count.
   * @param {Float64Array} flat
   * @param {Vec3} origin
   * @param {Vec3} dir
   * @param {number} most
   * @param {boolean} count
   * @returns {number}
   */
  const cast = (flat, [ox, oy, oz], [dx, dy, dz], most, count) => {
    let near = most;
    let inside = 0;
    for (let w = 0; w < flat.length; w += 12) {
      const w0 = flat[w] ?? 0;
      const w1 = flat[w + 1] ?? 0;
      const w2 = flat[w + 2] ?? 0;
      const w3 = flat[w + 3] ?? 0;
      const w4 = flat[w + 4] ?? 0;
      const w5 = flat[w + 5] ?? 0;
      const w6 = flat[w + 6] ?? 0;
      const w7 = flat[w + 7] ?? 0;
      const w8 = flat[w + 8] ?? 0;
      const w9 = flat[w + 9] ?? 0;
      const w10 = flat[w + 10] ?? 0;
      const w11 = flat[w + 11] ?? 0;
      const det = -(dx * w9 + dy * w10 + dz * w11);
      if (det < 1e-10 && det > -1e-10) continue;
      const ax = ox - w0;
      const ay = oy - w1;
      const az = oz - w2;
      const t = (ax * w9 + ay * w10 + az * w11) / det;
      if (t < 1e-5 || t >= near) continue;
      const cx = ay * dz - az * dy;
      const cy = az * dx - ax * dz;
      const cz = ax * dy - ay * dx;
      const u = (w6 * cx + w7 * cy + w8 * cz) / det;
      const v = -(w3 * cx + w4 * cy + w5 * cz) / det;
      if (u < 0 || v < 0 || u + v > 1) continue;
      if (count) inside += det < 0 ? 1 : -1;
      else near = t;
    }
    return count ? inside : near;
  };

  for (let i = 0; i < facets.length; i++) {
    const f = elem(facets, i);
    const { points, n } = f;
    const middle = mean(points);
    /** @param {Vec3} p @returns {Vec3} */
    const start = (p) => add(p, scale(n, 0.0015));
    /** @type {Vec3[]} */
    const edges = [];
    for (let k = 0; k < points.length; k++) {
      const p = elem(points, k);
      const q = elem(points, (k + 1) % points.length);
      edges.push(start(blend(p, middle, 0.04)), start(blend(blend(p, q, 0.5), middle, 0.04)));
    }
    if ([start(middle), ...edges].every((p) => PROBES.every((d) => cast(solid, p, d, Infinity, true) > 0))) {
      continue;
    }
    seen[i] = true;
    const side = unit(Math.abs(n[1]) < 0.9 ? cross(n, [0, 1, 0]) : cross(n, [1, 0, 0]));
    const up = cross(n, side);
    let size = 0;
    for (const p of points) size = Math.max(size, len(sub(p, middle)));
    const close = new Float64Array(
      walls.filter((w) => len(sub(w.middle, middle)) < w.size + size + reach).flatMap((w) => w.data),
    );
    /** @type {Vec3[]} */
    const from = [start(middle)];
    if (size > 0.3 * reach) {
      for (const p of points) from.push(start(blend(p, middle, 0.4)));
    }
    let free = 0;
    for (const p of from) {
      for (const [a, b, c] of rays) {
        const d = add(add(scale(side, a), scale(up, b)), scale(n, c));
        const limit = floor && d[1] < 0 && p[1] > 0 ? Math.min(reach, Math.max(-p[1] / d[1], 1e-4)) : reach;
        free += cast(close, p, d, limit, false) / reach;
      }
    }
    open[i] = free / from.length / RAYS;
  }

  for (let i = 0; i < facets.length; i++) {
    if (!elem(seen, i)) continue;
    const f = elem(facets, i);
    const { points, n, colour } = f;
    const c = scale(colour, 1 - dark * (1 - elem(open, i)));
    const p0 = elem(points, 0);
    for (let k = 1; k + 1 < points.length; k++) {
      const p1 = elem(points, k);
      const p2 = elem(points, k + 1);
      if (len(facing([p0, p1, p2])) < 1e-8) continue;
      for (const p of [p0, p1, p2]) {
        vertices.push(p[0], p[1], p[2], n[0], n[1], n[2], c[0], c[1], c[2], 1.0);
      }
    }
  }
  facets = [];
  const made = solids;
  solids = [];
  return { first, count: vertices.length / VERTEX_FLOATS - first, height, solids: made };
}
