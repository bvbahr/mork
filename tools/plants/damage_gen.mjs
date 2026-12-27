// The damage marks' trial, never merged: plants broken by blows, cut out of the whole plants' meshes.
//
//   node tools/plants/damage_gen.mjs <out.bin> [<shape,shape,...>]
//
// Format (little-endian): u32 magic, u32 sides, u32 mesh count, u32 vertex count; per mesh u32 shape, choice,
// stage, side, first, count; then the vertices as gen.mjs writes them. A vertex with alpha 0 is of a piece that
// lies on the ground and follows its slope.

import { writeFileSync } from 'node:fs';
import {
  VERTEX_FLOATS, add, carve, cross, dot, elem, facing, len, linear, mean, scale, sub, unit,
} from './modelling.mjs';
import { FULL, SHAPE_NAMES, buildPlantMeshes, isTree } from './shapes.mjs';

/** @typedef {import('./modelling.mjs').Vec3} Vec3 */
/** @typedef {import('./modelling.mjs').Rgb} Rgb */
/** @typedef {{ n: Vec3, d: number }} Half `dot(n, p) <= d` */
/** @typedef {{ halves: Half[], faces: { n: Vec3, points: Vec3[] }[] }} Convex */
/** @typedef {{ points: Vec3[], colour: Rgb, group: number, lies: boolean }} Piece */
/** @typedef {{ at: Vec3, n: Vec3, inner: boolean }} Cut */

const MAGIC = 0x4c525450;
const SIDES = 8;
const BREAKS = 1;
const CHIPS = 3;
const EPS = 1e-6;
/** @type {Vec3} */
const UP = [0, 1, 0];

/** @param {number} from @returns {() => number} */
function thrower(from) {
  let s = from | 0;
  return () => {
    s = (s + 0x6d2b79f5) | 0;
    let t = Math.imul(s ^ (s >>> 15), 1 | s);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32;
  };
}

/**
 * The convex solid of half-spaces.
 * @param {Half[]} given
 * @returns {Convex}
 */
function convex(given) {
  const halves = given.map(({ n, d }) => ({ n: unit(n), d: d / len(n) }));
  const corners = carve(halves.map(({ n, d }) => /** @type {[Vec3, number]} */ ([n, d])));
  /** @type {Convex['faces']} */
  const faces = [];
  for (const { n, d } of halves) {
    const on = corners.filter((p) => Math.abs(dot(n, p) - d) < 1e-4);
    if (on.length < 3) continue;
    const middle = mean(on);
    const right = unit(sub(elem(on, 0), middle));
    const above = cross(n, right);
    /** @param {Vec3} p */
    const turn = (p) => Math.atan2(dot(sub(p, middle), above), dot(sub(p, middle), right));
    on.sort((a, b) => turn(a) - turn(b));
    faces.push({ n, points: on });
  }
  return { halves, faces };
}

/** The half-spaces of the convex hull of `points`. @param {Vec3[]} points @returns {Half[]} */
function hullOf(points) {
  /** @type {Half[]} */
  const halves = [];
  for (let i = 0; i < points.length; i++) {
    for (let j = i + 1; j < points.length; j++) {
      for (let k = j + 1; k < points.length; k++) {
        const pi = elem(points, i);
        let n = cross(sub(elem(points, j), pi), sub(elem(points, k), pi));
        if (len(n) < 1e-8) continue;
        n = unit(n);
        let d = dot(n, pi);
        const over = points.some((p) => dot(n, p) - d > 1e-5);
        if (over && points.some((p) => dot(n, p) - d < -1e-5)) continue;
        if (over) {
          n = scale(n, -1);
          d = -d;
        }
        if (!halves.some((f) => dot(f.n, n) > 0.99999 && Math.abs(f.d - d) < 1e-4)) halves.push({ n, d });
      }
    }
  }
  return halves;
}

/**
 * The parts of a convex polygon within and beyond a half-space.
 * @param {Vec3[]} points
 * @param {Half} half
 * @returns {[Vec3[], Vec3[]]}
 */
function split(points, { n, d }) {
  const away = points.map((p) => dot(n, p) - d);
  if (away.every((a) => a <= EPS)) return [points, []];
  if (away.every((a) => a >= -EPS)) return [[], points];
  /** @type {Vec3[]} */
  const within = [];
  /** @type {Vec3[]} */
  const beyond = [];
  for (let i = 0; i < points.length; i++) {
    const j = (i + 1) % points.length;
    const p = elem(points, i);
    const a = elem(away, i);
    const b = elem(away, j);
    if (a <= EPS) within.push(p);
    if (a >= -EPS) beyond.push(p);
    if ((a > EPS && b < -EPS) || (a < -EPS && b > EPS)) {
      const cut = add(p, scale(sub(elem(points, j), p), a / (a - b)));
      within.push(cut);
      beyond.push(cut);
    }
  }
  return [within, beyond];
}

/** @param {Vec3[]} points @returns {boolean} */
const isFace = (points) => points.length >= 3 && len(facing(points)) > 2e-6;

/** What of a polygon lies within a solid. @param {Vec3[]} points @param {Half[]} halves @returns {Vec3[]} */
function within(points, halves) {
  let left = points;
  for (const half of halves) {
    [left] = split(left, half);
    if (!isFace(left)) return [];
  }
  return left;
}

/** What of a polygon lies out of a solid, whole when none is within. @param {Vec3[]} points @param {Half[]} halves @returns {Vec3[][]} */
function without(points, halves) {
  if (!isFace(within(points, halves))) return [points];
  /** @type {Vec3[][]} */
  const out = [];
  let left = points;
  for (const half of halves) {
    const [inner, outer] = split(left, half);
    if (isFace(outer)) out.push(outer);
    left = inner;
    if (!isFace(left)) break;
  }
  return out;
}

/** @param {Vec3[]} points @param {Half[][]} solids @returns {Vec3[][]} */
function withoutAll(points, solids) {
  let parts = [points];
  for (const halves of solids) parts = parts.flatMap((part) => without(part, halves));
  return parts;
}

/** A plant being broken. */
class Broken {
  /**
   * @param {Piece[]} whole
   * @param {Half[][]} solids
   */
  constructor(whole, solids) {
    this.whole = whole;
    this.solids = solids;
    /** @type {Convex[]} */
    this.tools = [];
    /** @type {Piece[]} */
    this.extra = [];
    this.groups = 1;
  }

  /** @param {Half[]} halves */
  cut(halves) {
    const tool = convex(halves);
    if (tool.faces.length >= 4) this.tools.push(tool);
  }

  /**
   * A small solid beside the plant's own.
   * @param {Vec3[]} corners
   * @param {(cut: Cut) => Rgb} paint
   * @param {boolean} lies
   */
  put(corners, paint, lies) {
    for (const { n, points } of convex(hullOf(corners)).faces) {
      this.extra.push({ points, colour: paint({ at: mean(points), n, inner: false }), group: lies ? 0 : this.groups++, lies });
    }
  }

  /**
   * The pieces left, the new faces painted: one colour and one share of shadow to a face of a tool, and to each
   * side of `shell`, the solids drawn in by the bark's thickness.
   * @param {(cut: Cut) => Rgb} paint
   * @param {Half[][]} shell
   * @returns {Piece[]}
   */
  made(paint, shell) {
    const cuts = this.tools.map((tool) => tool.halves);
    /** @type {Piece[]} */
    const out = this.whole.flatMap((piece) => withoutAll(piece.points, cuts).map((points) => ({ ...piece, points })));
    this.tools.forEach((tool, t) => {
      // Where two tools' faces lie in one plane, the first keeps it.
      const others = cuts.flatMap((halves, k) => (k === t ? []
        : [k < t ? halves : halves.map(({ n, d }) => ({ n, d: d - 1e-4 }))]));
      for (const face of tool.faces) {
        const n = scale(face.n, -1);
        /** @type {{ inner: boolean, group: number, colour: Rgb }[]} */
        const kinds = [true, false].map((inner) => ({
          inner, group: this.groups++, colour: paint({ at: mean(face.points), n, inner }),
        }));
        this.solids.forEach((solid, s) => {
          const inside = within(face.points, solid);
          if (!isFace(inside)) return;
          for (const part of withoutAll(inside, [...others, ...this.solids.slice(0, s)])) {
            const deep = shell.length === 0 ? part : within(part, elem(shell, s));
            const parts = shell.length === 0 ? [] : without(part, elem(shell, s));
            for (const [kind, polygons] of /** @type {const} */ ([[0, isFace(deep) ? [deep] : []], [1, parts]])) {
              const { group, colour } = elem(kinds, kind);
              for (const points of polygons) {
                if (isFace(points)) out.push({ points: [...points].reverse(), colour, group, lies: false });
              }
            }
          }
        });
      }
    });
    return [...out, ...this.extra];
  }
}

/**
 * Darkens each group of new faces by how closed in it lies.
 * @param {Piece[]} pieces
 */
function shade(pieces) {
  const RAYS = 40;
  const REACH = 0.4;
  const DARK = 0.6;
  const near = pieces.filter((p) => p.group > 0);
  if (near.length === 0) return;
  const middle = mean(near.flatMap((p) => p.points));
  const walls = pieces.filter((p) => !p.lies && p.points.some((q) => len(sub(q, middle)) < 3));
  /** @type {Map<number, { open: number, area: number }>} */
  const shares = new Map();
  for (const piece of near) {
    const area = len(facing(piece.points));
    const n = unit(facing(piece.points));
    const side = unit(Math.abs(n[1]) < 0.9 ? cross(n, UP) : cross(n, [1, 0, 0]));
    const above = cross(n, side);
    const from = add(mean(piece.points), scale(n, 0.002));
    let open = 0;
    for (let i = 0; i < RAYS; i++) {
      const c = Math.sqrt(1 - (i + 0.5) / RAYS);
      const s = Math.sqrt(1 - c * c);
      const d = add(add(scale(side, Math.cos(i * 2.39996) * s), scale(above, Math.sin(i * 2.39996) * s)), scale(n, c));
      let hit = REACH;
      for (const wall of walls) {
        const p0 = elem(wall.points, 0);
        for (let k = 2; k < wall.points.length; k++) {
          const e = sub(elem(wall.points, k - 1), p0);
          const g = sub(elem(wall.points, k), p0);
          const h = cross(d, g);
          const det = dot(e, h);
          if (Math.abs(det) < 1e-10) continue;
          const o = sub(from, p0);
          const u = dot(o, h) / det;
          const q = cross(o, e);
          const v = dot(d, q) / det;
          const t = dot(g, q) / det;
          if (u >= 0 && v >= 0 && u + v <= 1 && t > 1e-5 && t < hit) hit = t;
        }
      }
      open += hit / REACH / RAYS;
    }
    const share = shares.get(piece.group) ?? { open: 0, area: 0 };
    shares.set(piece.group, { open: share.open + open * area, area: share.area + area });
  }
  for (const piece of near) {
    const { open, area } = shares.get(piece.group) ?? { open: 1, area: 1 };
    piece.colour = scale(piece.colour, 1 - DARK * (1 - open / area));
  }
}

/**
 * The trunk about height `y`: its middle and, along `u`, how far it reaches.
 * @param {Half[][]} solids
 * @param {number} y
 * @returns {{ middle: Vec3, corners: Vec3[] }}
 */
function trunkAt(solids, y) {
  const B = 3;
  /** @type {Vec3[]} */
  const slab = [[-B, y, -B], [-B, y, B], [B, y, B], [B, y, -B]];
  const cuts = solids.map((solid) => within(slab, solid)).filter(isFace);
  cuts.sort((a, b) => len(facing(b)) - len(facing(a)));
  const corners = elem(cuts, 0);
  return { middle: mean(corners), corners };
}

const RAW = { pine: 0xb89566, dead: 0xbfa070, leaf: 0xbd9f72 };
const BARK_INNER = { pine: 0x6b4c36, dead: 0x5b4c3e, leaf: 0x70543c };

/** @param {number} shape */
const woodOf = (shape) => (shape === 3 ? 'leaf' : shape === 4 || shape === 11 ? 'dead' : 'pine');

/**
 * @param {Broken} broken
 * @param {number} shape
 * @param {number} choice
 * @param {number} stage
 * @param {number} side
 * @returns {Piece[]}
 */
function breakTree(broken, shape, choice, stage, side) {
  const roll = thrower(shape * 97 + 11);
  const tint = thrower(shape * 31 + side * 7 + 5);
  const Y = shape === 11 || shape === 9 ? 1.05 : 1.15;
  const angle = (side / SIDES) * 2 * Math.PI;
  const { middle, corners } = trunkAt(broken.solids, Y);
  /** @param {number} a @returns {{ u: Vec3, t: Vec3, reach: number }} */
  const frame = (a) => {
    /** @type {Vec3} */
    const u = [Math.cos(a), 0, Math.sin(a)];
    return { u, t: [-Math.sin(a), 0, Math.cos(a)], reach: Math.max(...corners.map((p) => dot(sub(p, middle), u))) };
  };
  const { u, reach: R } = frame(angle);
  const { reach: back } = frame(angle + Math.PI);
  const wood = woodOf(shape);
  const raw = linear(RAW[wood]);
  const inner = linear(BARK_INNER[wood]);
  const bark = wood === 'dead' ? 0.014 : 0.024;
  const shell = broken.solids.map((solid) => solid.map(({ n, d }) => ({ n, d: d - (Math.abs(n[1]) > 0.7 ? 0 : bark) })));
  /** @param {Cut} cut @returns {Rgb} */
  const paint = ({ inner: deep }) => scale(deep ? raw : inner, 0.88 + 0.24 * tint());
  /** @param {Cut} cut @returns {Rgb} */
  const pale = () => scale(raw, 0.95 + 0.25 * tint());

  /**
   * A pointed lens cut into the trunk from its side `a`: `out` across, `rise` from the blows' height.
   * @param {{ a: number, out: number, rise: number, deep: number, wide: number, high: number, low: number }} lens
   */
  const lens = ({ a, out, rise, deep, wide, high, low }) => {
    const { u: v, t, reach } = frame(angle + a);
    const o = add(middle, [0, rise, 0]);
    /** @param {Vec3} n @param {number} d */
    const half = (n, d) => ({ n, d: d + dot(n, o) });
    broken.cut([
      half(add(scale(v, -1), [0, deep / high, 0]), deep - reach),
      half(add(scale(v, -1), [0, -deep / low, 0]), deep - reach),
      half(add(t, [0, wide / (1.12 * high), 0]), wide + out),
      half(add(t, [0, -wide / (1.12 * low), 0]), wide + out),
      half(add(scale(t, -1), [0, wide / (1.12 * high), 0]), wide - out),
      half(add(scale(t, -1), [0, -wide / (1.12 * low), 0]), wide - out),
      half(v, reach + 0.5),
      // The trunk's back always stands, whole: nobody can see, walk or shoot through a bite.
      { n: scale(u, -1), d: 0.42 * back - dot(u, middle) },
    ]);
  };

  let hinge = Infinity;
  if (choice === BREAKS) {
    // From the middle out: where round the trunk, across it, up it, and from which stage on.
    const teeth = [
      { a: 0.10, out: 0.05, rise: 0.02, from: 1, deep: [0, 0.50, 0.95, 1.45], high: [0, 0.17, 0.32, 0.50], low: [0, 0.20, 0.30, 0.46] },
      { a: -0.45, out: -0.12, rise: -0.09, from: 1, deep: [0, 0.34, 0.75, 1.30], high: [0, 0.13, 0.25, 0.42], low: [0, 0.15, 0.31, 0.52] },
      { a: 0.62, out: 0.08, rise: 0.09, from: 2, deep: [0, 0, 0.68, 1.12], high: [0, 0, 0.31, 0.54], low: [0, 0, 0.22, 0.40] },
      { a: -1.35, out: 0.05, rise: 0.05, from: 3, deep: [0, 0, 0, 0.80], high: [0, 0, 0, 0.46], low: [0, 0, 0, 0.36] },
      { a: 1.50, out: 0.0, rise: -0.04, from: 3, deep: [0, 0, 0, 0.58], high: [0, 0, 0, 0.36], low: [0, 0, 0, 0.48] },
      { a: 0.0, out: -0.30, rise: 0.12, from: 2, deep: [0, 0, 0.45, 1.05], high: [0, 0, 0.34, 0.58], low: [0, 0, 0.18, 0.30] },
    ];
    for (const tooth of teeth) {
      const s = 0.9 + 0.2 * roll();
      if (stage < tooth.from) continue;
      lens({
        a: tooth.a, out: tooth.out * R, rise: tooth.rise, deep: elem(tooth.deep, stage) * R * s,
        wide: (0.42 + 0.13 * stage) * R, high: elem(tooth.high, stage) * s, low: elem(tooth.low, stage) * s,
      });
    }
    // Splinters: from the bite's lower lip up and out, and a few hanging from the upper.
    const count = elem([0, 2, 5, 8], stage);
    for (let i = 0; i < 8; i++) {
      const a = (roll() - 0.5) * (0.9 + 0.35 * stage);
      const long = (0.10 + 0.14 * roll()) * (0.7 + 0.25 * stage);
      const thick = 0.016 + 0.014 * roll();
      const lean = 0.10 + 0.25 * roll();
      const hangs = i % 3 === 2;
      if (i >= count) continue;
      const { u: v, t, reach } = frame(angle + a);
      const way = hangs ? -1 : 1;
      const lip = way * -elem([0, 0.15, 0.26, 0.42], stage);
      const foot = add(add(middle, scale(v, reach * 0.80)), [0, lip - way * 0.05, 0]);
      const tip = add(foot, add(scale(v, lean * long), [0, way * (long + 0.05), 0]));
      broken.put([
        add(foot, scale(t, thick)), add(foot, scale(t, -thick)), add(foot, scale(v, -1.6 * thick)),
        add(foot, scale(v, 0.6 * thick)), tip,
      ], pale, false);
    }
    if (stage === 3) hinge = Y;
  } else {
    // Strips of bark torn off, each two long lenses of the bark's depth that overlap.
    const strips = [
      { a: 0.05, rise: 0.05, from: 1, long: [0, 0.26, 0.42, 0.60], wide: [0, 0.34, 0.42, 0.48] },
      { a: -0.72, rise: -0.16, from: 2, long: [0, 0, 0.30, 0.52], wide: [0, 0, 0.26, 0.38] },
      { a: 0.78, rise: 0.20, from: 2, long: [0, 0, 0.24, 0.50], wide: [0, 0, 0.24, 0.36] },
      { a: -1.35, rise: 0.22, from: 3, long: [0, 0, 0, 0.42], wide: [0, 0, 0, 0.28] },
      { a: 1.45, rise: -0.12, from: 3, long: [0, 0, 0, 0.36], wide: [0, 0, 0, 0.30] },
    ];
    for (const strip of strips) {
      const skew = roll() - 0.5;
      const s = 0.85 + 0.3 * roll();
      if (stage < strip.from) continue;
      const long = elem(strip.long, stage) * s;
      const wide = elem(strip.wide, stage) * R;
      for (const [out, rise, k] of /** @type {const} */ ([[0, 0, 1], [0.7 * wide, 0.35 * long * (skew > 0 ? 1 : -1), 0.72]])) {
        const { u: v, t, reach } = frame(angle + strip.a);
        const o = add(middle, [0, strip.rise + rise, 0]);
        const w = wide * k * 0.8;
        const h = long * k;
        /** @param {Vec3} n @param {number} d */
        const half = (n, d) => ({ n, d: d + dot(n, o) });
        const deep = bark + 0.012;
        broken.cut([
          half(scale(v, -1), deep - reach * 0.955),
          half(add(t, [0, w / h, 0]), 1.5 * w + out), half(add(t, [0, -w / h, 0]), 1.5 * w + out),
          half(add(scale(t, -1), [0, w / h, 0]), 1.5 * w - out), half(add(scale(t, -1), [0, -w / h, 0]), 1.5 * w - out),
          half(t, w + out), half(scale(t, -1), w - out),
          half([0, 1, 0], 1.15 * h), half([0, -1, 0], 1.15 * h),
          half(v, reach + 0.5),
        ]);
      }
      // The strip's bark, still held at its lower end and bent out from the trunk.
      if (strip.a !== 0.05) {
        const { u: v, t, reach } = frame(angle + strip.a);
        const w = 0.62 * wide;
        const out = 0.07 + 0.03 * roll();
        const up = Math.min(0.24, 0.5 * long);
        const foot = add(add(middle, scale(v, reach * 0.90)), [0, strip.rise - 0.98 * long, 0]);
        const knee = add(foot, add(scale(v, 0.45 * out), [0, 0.6 * up, 0]));
        const tip = add(foot, add(scale(v, 1.25 * out), [0, up, 0]));
        const thick = scale(v, 0.016);
        /** @param {Vec3} low @param {number} a @param {Vec3} high @param {number} b @param {number} skewed */
        const plate = (low, a, high, b, skewed) => {
          const flat = [
            add(low, scale(t, a)), add(low, scale(t, -a)), add(high, scale(t, b + skewed)), add(high, scale(t, -b + skewed)),
          ];
          broken.put([...flat, ...flat.map((p) => add(p, thick))],
            ({ n }) => (dot(n, v) < -0.2 ? scale(raw, 0.85 + 0.15 * tint()) : scale(inner, 0.9 + 0.2 * tint())), false);
        };
        plate(foot, 0.7 * w, knee, w, 0);
        plate(knee, w, tip, 0.35 * w, 0.5 * w * skew);
      }
    }
  }

  // Chips on the ground before the blows.
  const chips = choice === BREAKS ? elem([0, 3, 7, 12], stage) : elem([0, 0, 2, 4], stage);
  const barky = thrower(shape + 3);
  for (let i = 0; i < 12; i++) {
    const a = angle + (roll() - 0.5) * 2.4;
    const far = R + 0.12 + 0.65 * roll();
    const long = 0.05 + 0.07 * roll();
    const thin = 0.022 + 0.02 * roll();
    const turn = roll() * Math.PI;
    const isBark = barky() < (choice === BREAKS ? 0.35 : 1);
    if (i >= chips) continue;
    /** @type {Vec3} */
    const along = [Math.cos(turn), 0.12, Math.sin(turn)];
    /** @type {Vec3} */
    const across = [-Math.sin(turn), 0, Math.cos(turn)];
    /** @type {Vec3} */
    const o = [Math.cos(a) * far, 0.012, Math.sin(a) * far];
    broken.put([
      add(o, scale(along, long)), add(add(o, scale(along, -0.8 * long)), scale(across, thin)),
      add(add(o, scale(along, -long)), scale(across, -thin)), add(add(o, scale(across, 0.8 * thin)), [0, 0.03, 0]),
      add(add(o, scale(across, -0.9 * thin)), [0, 0.022, 0]),
    ], () => scale(isBark ? inner : raw, 0.85 + 0.3 * tint()), true);
  }

  const pieces = broken.made(paint, shell);
  shade(pieces);
  if (hinge === Infinity) return pieces;
  // The top gives toward the bite: a shear, so that the pieces' edges still meet.
  const LEAN = 0.075;
  return pieces.flatMap((piece) => (piece.lies ? [piece] : split(piece.points, { n: UP, d: hinge })
    .filter(isFace)
    .map((points) => ({ ...piece, points: points.map((p) => add(p, scale(u, LEAN * Math.max(0, p[1] - hinge)))) }))));
}

/**
 * @param {Broken} broken
 * @param {number} shape
 * @param {number} choice
 * @param {number} stage
 * @param {number} side
 * @param {Rgb} stone the plant's own mean colour
 * @returns {Piece[]}
 */
function breakRock(broken, shape, choice, stage, side, stone) {
  const roll = thrower(shape * 61 + 3);
  const tint = thrower(shape * 13 + side * 5 + 1);
  const angle = (side / SIDES) * 2 * Math.PI;
  /** @type {Vec3} */
  const u = [Math.cos(angle), 0, Math.sin(angle)];
  /** @type {Vec3} */
  const t = [-Math.sin(angle), 0, Math.cos(angle)];
  const corners = broken.whole.flatMap((p) => p.points).filter((p) => p[1] > -0.05);
  /** @param {Vec3} n */
  const reach = (n) => Math.max(...corners.map((p) => dot(p, n)));
  const wide = Math.min(reach(u) + reach(scale(u, -1)), reach(t) + reach(scale(t, -1)));
  const tall = reach(UP);
  const size = Math.min(wide, tall * 1.2);
  const fresh = /** @type {Rgb} */ ([stone[0] * 1.98, stone[1] * 1.90, stone[2] * 1.75]);
  /** @returns {Rgb} */
  const paint = () => scale(fresh, 0.86 + 0.28 * tint());
  /** @param {number} a @param {number} b @param {number} c @returns {Vec3} */
  const way = (a, b, c) => unit(add(add(scale(u, a), scale(UP, b)), scale(t, c)));
  const box = [u, scale(u, -1), t, scale(t, -1), UP, scale(UP, -1)].map((n) => ({ n: /** @type {Vec3} */ (n), d: 9 }));
  /** Takes what lies beyond every one of `planes`. @param {{ n: Vec3, d: number }[]} planes */
  const off = (planes) => broken.cut([...box, ...planes.map(({ n, d }) => ({ n: scale(n, -1), d: -d }))]);
  /** Takes a corner off along `n`, in two faces with an edge between them. @param {Vec3} n @param {number} deep @param {number} bend */
  const corner = (n, deep, bend) => {
    const d = reach(n) - deep;
    off([{ n, d }]);
    const m = unit(add(n, add(scale(t, bend), scale(UP, -0.5 * bend))));
    off([{ n: m, d: reach(m) - deep * 0.86 }]);
  };

  if (choice === BREAKS) {
    corner(way(0.85, 0.75, 0.55), size * elem([0, 0.17, 0.24, 0.26], stage), 0.35);
    if (stage >= 2) corner(way(0.8, 0.35, -0.9), size * elem([0, 0, 0.20, 0.24], stage), -0.30);
    if (stage >= 3) {
      // A third gone: down the middle's near side and out over a broken ledge.
      const front = way(1, 0.22, 0.10);
      const ledge = way(-0.30, 1, 0.18);
      const back = reach(u) - 0.40 * (reach(u) + reach(scale(u, -1)));
      const low = 0.42 * tall;
      off([{ n: front, d: dot(front, add(scale(u, back), scale(UP, low))) }, { n: ledge, d: dot(ledge, add(scale(u, back), scale(UP, low))) }]);
      const side2 = way(1, 0.10, -0.55);
      const foot = add(add(scale(u, back + 0.06 * size), scale(UP, low)), scale(t, 0.1 * size));
      off([{ n: side2, d: dot(side2, foot) }, { n: way(-0.15, 1, -0.25), d: dot(way(-0.15, 1, -0.25), foot) }]);
      // And a split on into what still stands.
      const across = way(0, 0.10, 1);
      const tip = add(scale(UP, 0.20 * tall), scale(t, 0.10 * size));
      const open = 0.06;
      const one = unit(add(across, scale(UP, open)));
      const two = unit(add(scale(across, -1), scale(UP, open)));
      off([{ n: one, d: dot(one, tip) }, { n: two, d: dot(two, tip) }].map(({ n, d }) => ({ n, d })));
    }
  } else {
    // Single corners chipped, nearest the blows first.
    const chips = [way(0.9, 0.7, 0.35), way(1, 0.25, -0.75), way(0.75, 0.15, 1), way(0.5, 1, -0.6), way(1, -0.1, 0.1)];
    const count = elem([0, 1, 3, 5], stage);
    chips.slice(0, count).forEach((n, i) => {
      off([{ n, d: reach(n) - size * elem([0, 0.115, 0.13, 0.155], stage) * elem([1, 0.8, 0.8, 0.7, 0.5], i) }]);
    });
  }

  const count = choice === BREAKS ? elem([0, 2, 5, 9], stage) : elem([0, 0, 1, 3], stage);
  for (let i = 0; i < 9; i++) {
    const a = angle + (roll() - 0.5) * 2.0;
    const r = Math.min(0.30, size * (0.055 + 0.10 * roll())) * (choice === BREAKS ? 1 : 0.6);
    const far = roll();
    /** @type {Vec3[]} */
    const ways = [];
    for (let k = 0; k < 9; k++) ways.push(unit([roll() - 0.5, (roll() - 0.5) * 1.2, roll() - 0.5]));
    const sizes = ways.map(() => r * (0.65 + 0.35 * roll()));
    if (i >= count) continue;
    /** @type {Vec3} */
    const out = [Math.cos(a), 0, Math.sin(a)];
    const at = add(scale(out, reach(out) * 0.98 + r + far * 0.35 * size), [0, 0.35 * r, 0]);
    const lump = carve([
      ...ways.map((n, k) => /** @type {[Vec3, number]} */ ([n, elem(sizes, k)])),
      ...[[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]].map((n) => /** @type {[Vec3, number]} */ ([n, r])),
      [UP, 0.7 * r], [[0, -1, 0], 0.5 * r],
    ]);
    if (lump.length < 4) continue;
    broken.put(lump.map((p) => add(p, at)), () => scale(tint() < 0.5 ? fresh : stone, 0.85 + 0.3 * tint()), true);
  }
  const pieces = broken.made(paint, []);
  shade(pieces);
  return pieces;
}

/**
 * Faces that meet, meeting corner to corner: each face's edges take up the other faces' corners that lie on them,
 * so that no pinhole opens between them.
 * @param {Piece[]} pieces
 * @returns {Vec3[][][]} the triangles of each piece
 */
function weld(pieces) {
  const NEAR = 2e-5;
  /** @type {Vec3[]} */
  const corners = [];
  const faces = pieces.map(({ points }) => {
    const own = points.map((p) => {
      const known = corners.find((c) => Math.abs(c[0] - p[0]) < NEAR && Math.abs(c[1] - p[1]) < NEAR && Math.abs(c[2] - p[2]) < NEAR);
      if (known === undefined) corners.push(p);
      return known ?? p;
    });
    return own.filter((p, i) => p !== own[(i + 1) % own.length]);
  });
  return faces.map((points) => {
    if (points.length < 3) return [];
    const ring = points.flatMap((p, i) => {
      const along = sub(elem(points, (i + 1) % points.length), p);
      const long = len(along);
      const on = corners.map((c) => ({ c, at: dot(sub(c, p), along) / long }))
        .filter(({ c, at }) => at > NEAR && at < long - NEAR && len(sub(sub(c, p), scale(along, at / long))) < NEAR);
      on.sort((a, b) => a.at - b.at);
      return [p, ...on.map(({ c }) => c)];
    });
    if (ring.length === points.length) return points.slice(2).map((p, i) => [elem(points, 0), elem(points, i + 1), p]);
    const middle = mean(points);
    return ring.map((p, i) => [middle, p, elem(ring, (i + 1) % ring.length)]);
  });
}

const outPath = process.argv[2];
if (outPath === undefined) {
  console.error('usage: node tools/plants/damage_gen.mjs <out.bin> [<shape,shape,...>]');
  process.exit(2);
}
const wanted = process.argv[3]?.split(',').map(Number) ?? SHAPE_NAMES.map((_, i) => i);
const { entries, vertices } = buildPlantMeshes();
/** @type {number[]} */
const table = [];
/** @type {number[]} */
const out = [];
let meshes = 0;
for (const shape of wanted) {
  const entry = entries.find((e) => e.shape === shape && e.form === FULL);
  if (entry === undefined) throw new Error(`no shape ${shape}`);
  /** @type {Piece[]} */
  const whole = [];
  /** @type {Rgb} */
  let stone = [0, 0, 0];
  let area = 0;
  for (let i = 0; i < entry.count; i += 3) {
    /** @param {number} k @returns {Vec3} */
    const three = (k) => {
      const o = (entry.first + i) * VERTEX_FLOATS + k;
      return [elem(vertices, o), elem(vertices, o + 1), elem(vertices, o + 2)];
    };
    const points = [three(0), three(VERTEX_FLOATS), three(2 * VERTEX_FLOATS)];
    const colour = /** @type {Rgb} */ (three(6));
    whole.push({ points, colour, group: 0, lies: false });
    if (Math.abs(three(3)[1]) < 0.6) {
      const a = len(facing(points));
      stone = add(stone, scale(colour, a));
      area += a;
    }
  }
  stone = scale(stone, 1 / area);
  const solids = entry.solids.map(hullOf);
  for (const choice of [BREAKS, CHIPS]) {
    for (let stage = 1; stage <= 3; stage++) {
      /** @type {number[]} */
      const counts = [];
      for (let side = 0; side < SIDES; side++) {
        const broken = new Broken(whole.map((p) => ({ ...p })), solids);
        const pieces = isTree(shape)
          ? breakTree(broken, shape, choice, stage, side)
          : breakRock(broken, shape, choice, stage, side, stone);
        const first = out.length / VERTEX_FLOATS;
        for (const [i, triangles] of weld(pieces).entries()) {
          const { points, colour, lies } = elem(pieces, i);
          const n = unit(facing(points));
          for (const three of triangles) {
            if (len(facing(three)) < 1e-9) continue;
            for (const p of three) out.push(...p, ...n, ...colour, lies ? 0 : 1);
          }
        }
        const count = out.length / VERTEX_FLOATS - first;
        counts.push(count / 3);
        table.push(shape, choice, stage, side, first, count);
        meshes++;
      }
      console.log(`${SHAPE_NAMES[shape]} ${choice === BREAKS ? 'A' : 'C'}${stage}: ${entry.count / 3} whole, ${Math.min(...counts)} to ${Math.max(...counts)} triangles`);
    }
  }
}
const head = Uint32Array.from([MAGIC, SIDES, meshes, out.length / VERTEX_FLOATS, ...table]);
writeFileSync(outPath, Buffer.concat([Buffer.from(head.buffer), Buffer.from(Float32Array.from(out).buffer)]));
