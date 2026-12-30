// How a struck plant looks: the shapes of trees that blows have broken open, and the cracks of struck rocks,
// for every stage of damage and every side the blows can come from. Made here, once, so that a blow costs the
// client nothing: it only picks one.

import {
  add, carve, cross, dot, elem, facing, len, linear, mean, scale, sub, unit,
} from './modelling.mjs';

/** @typedef {import('./modelling.mjs').Vec3} Vec3 */
/** @typedef {import('./modelling.mjs').Rgb} Rgb */
/** @typedef {{ n: Vec3, d: number }} Half `dot(n, p) <= d` */
/** @typedef {{ halves: Half[], faces: { n: Vec3, points: Vec3[] }[] }} Convex */
/** A flat piece of a mesh: `group` tells the new faces that share one shadow, 0 for the plant's own; `lies` is said
 * of what is on the ground, which follows its slope.
 * @typedef {{ points: Vec3[], colour: Rgb, group: number, lies: boolean }} Piece */
/** @typedef {{ at: Vec3, n: Vec3, inner: boolean }} Cut */
/** A corner as it is drawn. @typedef {{ at: Vec3, n: Vec3, colour: Rgb, lies: boolean }} Corner */

/** The stages of damage that show, and the sides of a plant's own frame: side 0 faces its x axis, a quarter of
 * them its z axis (`MORK_CRACK_STAGES`, `MORK_PLANT_SIDES`). */
export const STAGES = 3;
export const SIDES = 8;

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

/** Rays over a half ball, and how far they look for what closes a face in, and how dark it then is. */
const SHADE_RAYS = 40;
const SHADE_REACH = 0.4;
const SHADE_DARK = 0.6;

/**
 * Darkens each group of new faces by how closed in it lies.
 * @param {Piece[]} pieces
 */
function shade(pieces) {
  const near = pieces.filter((p) => p.group > 0);
  /** Each triangle as its first corner, its two edges and a ball about it. */
  const walls = pieces.filter((p) => !p.lies).flatMap(({ points }) => points.slice(2).map((c, k) => {
    const a = elem(points, 0);
    const b = elem(points, k + 1);
    const middle = mean([a, b, c]);
    const size = Math.max(...[a, b, c].map((p) => len(sub(p, middle))));
    return { middle, size, numbers: [...a, ...sub(b, a), ...sub(c, a)] };
  }));
  /** @type {Map<number, { open: number, area: number }>} */
  const shares = new Map();
  for (const piece of near) {
    const area = len(facing(piece.points));
    const n = unit(facing(piece.points));
    const side = unit(Math.abs(n[1]) < 0.9 ? cross(n, UP) : cross(n, [1, 0, 0]));
    const above = cross(n, side);
    const from = add(mean(piece.points), scale(n, 0.002));
    const close = new Float64Array(walls
      .filter(({ middle, size }) => len(sub(middle, from)) < size + SHADE_REACH).flatMap((wall) => wall.numbers));
    let open = 0;
    for (let i = 0; i < SHADE_RAYS; i++) {
      const c = Math.sqrt(1 - (i + 0.5) / SHADE_RAYS);
      const s = Math.sqrt(1 - c * c);
      const way = add(add(scale(side, Math.cos(i * 2.39996) * s), scale(above, Math.sin(i * 2.39996) * s)), scale(n, c));
      open += freeWay(close, from, way) / SHADE_REACH / SHADE_RAYS;
    }
    const share = shares.get(piece.group) ?? { open: 0, area: 0 };
    shares.set(piece.group, { open: share.open + open * area, area: share.area + area });
  }
  for (const piece of near) {
    const { open, area } = shares.get(piece.group) ?? { open: 1, area: 1 };
    piece.colour = scale(piece.colour, 1 - SHADE_DARK * (1 - open / area));
  }
}

/**
 * How far a ray goes before it meets one of `walls`, up to `SHADE_REACH`.
 * @param {Float64Array} walls
 * @param {Vec3} from
 * @param {Vec3} way
 * @returns {number}
 */
function freeWay(walls, [ox, oy, oz], [dx, dy, dz]) {
  let nearest = SHADE_REACH;
  for (let w = 0; w < walls.length; w += 9) {
    const ex = walls[w + 3] ?? 0;
    const ey = walls[w + 4] ?? 0;
    const ez = walls[w + 5] ?? 0;
    const gx = walls[w + 6] ?? 0;
    const gy = walls[w + 7] ?? 0;
    const gz = walls[w + 8] ?? 0;
    const hx = dy * gz - dz * gy;
    const hy = dz * gx - dx * gz;
    const hz = dx * gy - dy * gx;
    const det = ex * hx + ey * hy + ez * hz;
    if (Math.abs(det) < 1e-10) continue;
    const ax = ox - (walls[w] ?? 0);
    const ay = oy - (walls[w + 1] ?? 0);
    const az = oz - (walls[w + 2] ?? 0);
    const u = (ax * hx + ay * hy + az * hz) / det;
    if (u < 0 || u > 1) continue;
    const qx = ay * ez - az * ey;
    const qy = az * ex - ax * ez;
    const qz = ax * ey - ay * ex;
    const v = (dx * qx + dy * qy + dz * qz) / det;
    const t = (gx * qx + gy * qy + gz * qz) / det;
    if (v >= 0 && u + v <= 1 && t > 1e-5 && t < nearest) nearest = t;
  }
  return nearest;
}

const RAW = { pine: 0xb89566, dead: 0xbfa070, leaf: 0xbd9f72 };
const BARK_INNER = { pine: 0x6b4c36, dead: 0x5b4c3e, leaf: 0x70543c };
/** @typedef {'pine' | 'dead' | 'leaf'} Wood */

/**
 * The trunk at height `y`: its middle and its corners there.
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

/** A bite's teeth from the middle out: where round the trunk from the blows, across it, and up it; from which
 * stage on; how deep in shares of the trunk's radius, and how far up and down in metres, by stage. */
const TEETH = [
  { a: 0.10, out: 0.05, rise: 0.02, from: 1, deep: [0, 0.36, 0.62, 0.90], high: [0, 0.17, 0.32, 0.50], low: [0, 0.20, 0.30, 0.46] },
  { a: -0.45, out: -0.12, rise: -0.09, from: 1, deep: [0, 0.26, 0.50, 0.80], high: [0, 0.13, 0.25, 0.42], low: [0, 0.15, 0.31, 0.52] },
  { a: 0.62, out: 0.08, rise: 0.09, from: 2, deep: [0, 0, 0.44, 0.70], high: [0, 0, 0.31, 0.54], low: [0, 0, 0.22, 0.40] },
  { a: -1.35, out: 0.05, rise: 0.05, from: 3, deep: [0, 0, 0, 0.48], high: [0, 0, 0, 0.46], low: [0, 0, 0, 0.36] },
  { a: 1.50, out: 0.0, rise: -0.04, from: 3, deep: [0, 0, 0, 0.38], high: [0, 0, 0, 0.36], low: [0, 0, 0, 0.48] },
  { a: 0.0, out: -0.30, rise: 0.12, from: 2, deep: [0, 0, 0.32, 0.66], high: [0, 0, 0.34, 0.58], low: [0, 0, 0.18, 0.30] },
];
const SPLINTERS = [0, 2, 5, 8];
const CHIPS = [0, 3, 7, 12];
/** No tooth reaches nearer the trunk's middle than this share of its radius: the back half always stands, or a
 * bite would look like a gap to see and shoot through. */
const HEART = 0.08;
/** Farther above or below the blows than this, in metres, no tooth reaches. */
const NEAR_BLOW_M = 1;

/**
 * Breaks a tree open on its `side`.
 * @param {Broken} broken
 * @param {{ wood: Wood, blow: number, salt: number }} how `blow` is the height of the blows
 * @param {number} stage
 * @param {number} side
 */
function breakTree(broken, { wood, blow, salt }, stage, side) {
  const roll = thrower(salt * 97 + 11);
  const tint = thrower(salt * 31 + side * 7 + 5);
  const angle = (side / SIDES) * 2 * Math.PI;
  const { middle, corners } = trunkAt(broken.solids, blow);
  /** @param {number} a @returns {{ u: Vec3, t: Vec3, reach: number }} */
  const frame = (a) => {
    /** @type {Vec3} */
    const u = [Math.cos(a), 0, Math.sin(a)];
    return { u, t: [-Math.sin(a), 0, Math.cos(a)], reach: Math.max(...corners.map((p) => dot(sub(p, middle), u))) };
  };
  const { u, reach: R } = frame(angle);
  const raw = linear(RAW[wood]);
  const inner = linear(BARK_INNER[wood]);
  const bark = wood === 'dead' ? 0.014 : 0.024;
  const shell = broken.solids.map((solid) => solid.map(({ n, d }) => ({ n, d: d - (Math.abs(n[1]) > 0.7 ? 0 : bark) })));
  /** @param {Cut} cut @returns {Rgb} */
  const paint = ({ inner: deep }) => scale(deep ? raw : inner, 0.88 + 0.24 * tint());
  /** @returns {Rgb} */
  const pale = () => scale(raw, 0.95 + 0.25 * tint());

  for (const tooth of TEETH) {
    const s = 0.9 + 0.2 * roll();
    if (stage < tooth.from) continue;
    const { u: v, t, reach } = frame(angle + tooth.a);
    const o = add(middle, [0, tooth.rise, 0]);
    const deep = elem(tooth.deep, stage) * R * s;
    const wide = (0.42 + 0.13 * stage) * R;
    const high = elem(tooth.high, stage) * s;
    const low = elem(tooth.low, stage) * s;
    const out = tooth.out * R;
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
      { n: scale(u, -1), d: -HEART * R - dot(u, middle) },
    ]);
  }
  // Splinters: from the bite's lower lip up and out, and a few hanging from the upper.
  for (let i = 0; i < Math.max(...SPLINTERS); i++) {
    const a = (roll() - 0.5) * (0.9 + 0.35 * stage);
    const long = (0.10 + 0.14 * roll()) * (0.7 + 0.25 * stage);
    const thick = 0.016 + 0.014 * roll();
    const lean = 0.10 + 0.25 * roll();
    if (i >= elem(SPLINTERS, stage)) continue;
    const { u: v, t, reach } = frame(angle + a);
    const way = i % 3 === 2 ? -1 : 1;
    const lip = way * -elem([0, 0.15, 0.26, 0.42], stage);
    const foot = add(add(middle, scale(v, reach * 0.80)), [0, lip - way * 0.05, 0]);
    const tip = add(foot, add(scale(v, lean * long), [0, way * (long + 0.05), 0]));
    broken.put([
      add(foot, scale(t, thick)), add(foot, scale(t, -thick)), add(foot, scale(v, -1.6 * thick)),
      add(foot, scale(v, 0.6 * thick)), tip,
    ], pale, false);
  }
  // Chips on the ground before the blows, near the foot, where the ground is still the facet the tree stands on.
  const barky = thrower(salt + 3);
  for (let i = 0; i < Math.max(...CHIPS); i++) {
    const a = angle + (roll() - 0.5) * 2.4;
    const far = R + 0.10 + 0.50 * roll();
    const long = 0.05 + 0.07 * roll();
    const thin = 0.022 + 0.02 * roll();
    const turn = roll() * Math.PI;
    const isBark = barky() < 0.35;
    if (i >= elem(CHIPS, stage)) continue;
    /** @type {Vec3} */
    const along = [Math.cos(turn), 0.12, Math.sin(turn)];
    /** @type {Vec3} */
    const across = [-Math.sin(turn), 0, Math.cos(turn)];
    const o = add([middle[0], 0.012, middle[2]], [Math.cos(a) * far, 0, Math.sin(a) * far]);
    broken.put([
      add(o, scale(along, long)), add(add(o, scale(along, -0.8 * long)), scale(across, thin)),
      add(add(o, scale(along, -long)), scale(across, -thin)), add(add(o, scale(across, 0.8 * thin)), [0, 0.03, 0]),
      add(add(o, scale(across, -0.9 * thin)), [0, 0.022, 0]),
    ], () => scale(isBark ? inner : raw, 0.85 + 0.3 * tint()), true);
  }
  const pieces = broken.made(paint, shell);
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

/** Below this height, in metres, the ground hides a rock's cracks on all but the steepest slopes. */
const BURIED = -0.4;

/** A crack along one face of a rock: its middle line, from corner to corner. `half` is half its width there as a
 * share of what the look gives its stage, `across` the way it is wide in.
 * @typedef {{ n: Vec3, line: { at: Vec3, across: Vec3, half: number }[] }} Crack */

/** Ends of cracks nearer each other than this are one: told apart, two of them close a ring that is seen. */
const SAME_M = 0.03;

/**
 * The walls between the cells about points thrown one to a cube of `cell` metres, where they meet the faces of a
 * rock, with a number for each place where two of them meet.
 * @param {Vec3[][]} faces
 * @param {number} cell
 * @param {number} salt
 * @returns {{ from: Vec3, to: Vec3, ends: [number, number], n: Vec3, number: number }[]}
 */
function wallsOn(faces, cell, salt) {
  /** @type {Map<string, { at: Vec3, id: number }>} */
  const known = new Map();
  /** @param {number} x @param {number} y @param {number} z */
  const seedOf = (x, y, z) => {
    const key = `${x},${y},${z}`;
    let seed = known.get(key);
    if (seed === undefined) {
      const id = Math.imul(x + 64, 73856093) ^ Math.imul(y + 64, 19349663) ^ Math.imul(z + 64, 83492791) ^ salt;
      const roll = thrower(id);
      const within = () => 0.1 + 0.8 * roll();
      seed = { at: [(x + within()) * cell, (y + within()) * cell, (z + within()) * cell], id };
      known.set(key, seed);
    }
    return seed;
  };
  /** @type {Vec3[]} */
  const corners = [];
  /** @param {Vec3} p */
  const cornerAt = (p) => {
    const same = corners.findIndex((q) => len(sub(p, q)) < SAME_M);
    return same < 0 ? corners.push(p) - 1 : same;
  };
  /** @type {ReturnType<typeof wallsOn>} */
  const walls = [];
  for (const points of faces) {
    const n = unit(facing(points));
    const [low, high] = [Math.min, Math.max].map((most, end) => [0, 1, 2].map((axis) => (
      Math.floor(most(...points.map((p) => elem(p, axis))) / cell) + (end === 0 ? -1 : 1))));
    if (low === undefined || high === undefined) continue;
    /** @type {{ at: Vec3, id: number }[]} */
    const seeds = [];
    for (let x = elem(low, 0) - 1; x <= elem(high, 0) + 1; x++) {
      for (let y = elem(low, 1) - 1; y <= elem(high, 1) + 1; y++) {
        for (let z = elem(low, 2) - 1; z <= elem(high, 2) + 1; z++) seeds.push(seedOf(x, y, z));
      }
    }
    seeds.forEach((own, i) => {
      const halves = seeds.map((other) => {
        const apart = sub(other.at, own.at);
        return { n: apart, d: dot(apart, mean([own.at, other.at])) };
      });
      const others = halves.filter((_, k) => k !== i);
      const held = within(points, others);
      if (held.length === 0) return;
      for (let k = i + 1; k < seeds.length; k++) {
        const wall = elem(halves, k);
        const other = elem(seeds, k);
        const on = held.filter((p) => Math.abs(dot(wall.n, p) - wall.d) < 1e-6);
        const [from, to] = on;
        if (from === undefined || to === undefined) continue;
        /** @type {[number, number]} */
        const ends = [cornerAt(from), cornerAt(to)];
        if (ends[0] === ends[1]) continue;
        walls.push({ from, to, ends, n, number: thrower(own.id ^ Math.imul(other.id, 31))() });
      }
    });
  }
  return walls;
}

/**
 * For each end of `walls` a number that all ends of one stone share: cracks lead from any of them to any other.
 * @param {{ ends: [number, number] }[]} walls
 * @returns {number[]}
 */
function stonesOf(walls) {
  const stones = Array.from({ length: Math.max(-1, ...walls.flatMap(({ ends }) => ends)) + 1 }, (_, end) => end);
  /** @param {number} end */
  const first = (end) => {
    let at = end;
    while (elem(stones, at) !== at) at = elem(stones, at);
    return at;
  };
  for (const { ends } of walls) stones[first(ends[0])] = first(ends[1]);
  return stones.map((_, end) => first(end));
}

/**
 * What a rock's faces do to what leaves `at` along `way`: how many it goes in by, and how many it comes out by. It
 * comes out by more than it goes in by where it starts inside a stone.
 * @param {Vec3[][]} faces
 * @param {Vec3} at
 * @param {Vec3} way
 */
function crossed(faces, at, way) {
  const through = { into: 0, outOf: 0 };
  for (const points of faces) {
    const n = unit(facing(points));
    const along = dot(n, way);
    if (Math.abs(along) < 1e-6) continue;
    const far = dot(n, sub(elem(points, 0), at)) / along;
    const met = add(at, scale(way, far));
    const outside = points.some((p, i) => dot(cross(sub(elem(points, (i + 1) % points.length), p), sub(met, p)), n) < 0);
    if (far > 1e-3 && !outside) through[along > 0 ? 'outOf' : 'into']++;
  }
  return through;
}

/** How much crack a rock has by stage, along its lines, in its radius. */
const LENGTHS = [0, 1.5, 4, 9];
/** How far from the blows a crack has thinned to `THIN_END` of its width, in the rock's radius. */
const THINS_OVER = 2.2;
const THIN_END = 0.35;
/** A crack longer than this bends on its way. */
const BEND_M = 0.16;

/**
 * The cracks of a rock struck on its `side`, for each stage: they branch from where the blows fall and never meet
 * again, as a ring of them would look like a mosaic's stone. A later stage keeps an earlier one's. Of a rock of several
 * stones the one that shows the most to the blows cracks first, and one more with each stage as long
 * as another faces them.
 * @param {ReturnType<typeof wallsOn>} walls
 * @param {{ size: number, tall: number, stands: Vec3[][] }} rock `stands` has the faces of its stones
 * @param {number} side
 * @returns {Crack[][]}
 */
function crackRock(walls, { size, tall, stands }, side) {
  const angle = (side / SIDES) * 2 * Math.PI;
  /** @type {Vec3} */
  const from = [Math.cos(angle), 0, Math.sin(angle)];
  /** @type {Vec3} */
  const blow = [from[0] * 0.62 * size, Math.min(0.62 * tall, 1.25), from[2] * 0.62 * size];
  /** How far from the blows, what is behind them counting farther. @param {Vec3} p */
  const away = (p) => {
    const d = sub(p, blow);
    return len(d) + 0.6 * Math.max(-dot(d, from), 0);
  };
  /** @param {Vec3} p */
  const width = (p) => 1 - (1 - THIN_END) * Math.min(away(p) / (THINS_OVER * size), 1);
  const wide = size > 1 ? 0.8 : 0.5;
  const left = walls.filter((wall) => Math.max(wall.from[1], wall.to[1]) > BURIED).map((wall) => {
    const middle = mean([wall.from, wall.to]);
    const { into, outOf } = crossed(stands, middle, from);
    const faces = dot(wall.n, from) > 0.3 && into + outOf === 0;
    /* What another stone hides from the blows cracks after what they can meet. */
    return { ...wall, faces, cost: (away(middle) + (faces ? 0 : size)) * (0.6 + 0.8 * wall.number) };
  }).sort((a, b) => a.cost - b.cost);
  const stones = stonesOf(left);
  /** @type {Map<number, number>} */
  const shown = new Map();
  for (const { ends, faces, from: a, to: b } of left) {
    const stone = elem(stones, ends[0]);
    shown.set(stone, (shown.get(stone) ?? 0) + (faces ? len(sub(b, a)) : 0));
  }
  /** @param {{ ends: [number, number] }} wall */
  const shows = ({ ends }) => shown.get(elem(stones, ends[0])) ?? 0;
  /** @type {Set<number>} */
  const cracked = new Set();
  /** Where a stone without cracks gets its first: on the one that shows the most, nearest the blows. */
  const start = () => left.reduce((best, wall, i) => {
    if (!wall.faces || cracked.has(elem(stones, wall.ends[0]))) return best;
    return best < 0 || shows(wall) > shows(elem(left, best)) + 1e-6 ? i : best;
  }, -1);
  /** @type {Set<number>} */
  const reached = new Set();
  /** @param {{ ends: [number, number] }} wall */
  const reachedEnds = ({ ends }) => ends.filter((end) => reached.has(end)).length;
  /** @type {Crack[]} */
  const cracks = [];
  let length = 0;
  return Array.from({ length: STAGES }, (_, before) => {
    let next = start();
    while (length < elem(LENGTHS, before + 1) * size) {
      if (next < 0) next = left.findIndex((wall) => reachedEnds(wall) === 1);
      if (next < 0) next = start();
      if (next < 0) break;
      const wall = elem(left, next);
      left.splice(next, 1);
      next = -1;
      cracked.add(elem(stones, wall.ends[0]));
      for (const end of wall.ends) reached.add(end);
      const along = sub(wall.to, wall.from);
      length += len(along);
      const across = unit(cross(wall.n, along));
      const parts = Math.max(1, Math.round(len(along) / BEND_M));
      const roll = thrower(Math.floor(wall.number * 2 ** 30));
      const at = Array.from({ length: parts + 1 }, (__, i) => {
        const off = i === 0 || i === parts ? 0 : (roll() - 0.5) * 0.3 * BEND_M;
        return add(add(wall.from, scale(along, i / parts)), scale(across, off));
      });
      cracks.push({
        n: wall.n,
        line: at.map((p, i) => ({
          at: p,
          across: unit(cross(wall.n, sub(elem(at, Math.min(i + 1, parts)), elem(at, Math.max(i - 1, 0))))),
          half: wide * width(p),
        })),
      });
    }
    return [...cracks];
  });
}

/** The height a trunk is struck at. @param {string} name */
const blowOf = (name) => (name === 'snag' || name === 'crooked_pine' ? 1.05 : 1.15);
/** @param {string} name @returns {Wood} */
const woodOf = (name) => (name === 'leaf' ? 'leaf' : name === 'dead' || name === 'snag' ? 'dead' : 'pine');

/** @param {Piece[]} pieces @returns {Corner[]} */
function corners(pieces) {
  return weld(pieces).flatMap((triangles, i) => {
    const { points, colour, lies } = elem(pieces, i);
    const n = unit(facing(points));
    return triangles.filter((three) => len(facing(three)) > 1e-9).flat().map((at) => ({ at, n, colour, lies }));
  });
}

/**
 * How a tree looks struck: `rest` is what no blow of any stage or side touches, and
 * `wounds[(stage - 1) * SIDES + side]` all else.
 * @param {{ name: string, salt: number, whole: { points: Vec3[], colour: Rgb }[], solids: Vec3[][] }} tree
 * @returns {{ rest: Corner[], wounds: Corner[][] }}
 */
export function brokenTree({ name, salt, whole, solids }) {
  const blow = blowOf(name);
  /** @type {Piece[]} */
  const own = [];
  /** @type {Piece[]} */
  const untouched = [];
  for (const { points, colour } of whole) {
    const isNear = points.some((p) => p[1] > blow - NEAR_BLOW_M) && points.some((p) => p[1] < blow + NEAR_BLOW_M);
    (isNear ? own : untouched).push({ points, colour, group: 0, lies: false });
  }
  const halves = solids.map(hullOf);
  const how = { wood: woodOf(name), blow, salt };
  // Which pieces any cut of any stage or side takes something of.
  const touched = new Set();
  const all = Array.from({ length: STAGES * SIDES }, (_, i) => {
    const broken = new Broken(own, halves);
    const pieces = breakTree(broken, how, Math.floor(i / SIDES) + 1, i % SIDES);
    for (const tool of broken.tools) {
      for (const piece of own) if (isFace(within(piece.points, tool.halves))) touched.add(piece);
    }
    return pieces;
  });
  untouched.push(...own.filter((piece) => !touched.has(piece)));
  const kept = new Set(untouched.map((piece) => piece.points));
  return {
    rest: corners(untouched),
    wounds: all.map((pieces) => corners(pieces.filter((piece) => !kept.has(piece.points)))),
  };
}

/**
 * The cracks of a struck rock, by stage and side as a tree's wounds.
 * @param {{ salt: number, faces: Vec3[][], radius: number, tall: number }} rock
 * @returns {Crack[][]}
 */
export function crackedRock({ salt, faces, radius, tall }) {
  /** Whether a wall is on the outside, and not where one stone stands in another. @param {{ from: Vec3, to: Vec3, n: Vec3 }} wall */
  const seen = ({ from, to, n }) => {
    const { into, outOf } = crossed(faces, mean([from, to]), n);
    return outOf <= into;
  };
  const walls = wallsOn(faces, Math.max(0.42 * radius, 0.30), salt * 61 + 3).filter(seen);
  const rock = { size: radius, tall, stands: faces };
  const sides = Array.from({ length: SIDES }, (_, side) => crackRock(walls, rock, side));
  return Array.from({ length: STAGES }, (_, stage) => sides.map((stages) => elem(stages, stage))).flat();
}
