// The look study's worn gear (task/look-study, never merged): one body, and what is put on it piece by piece. A
// piece is a function of who wears it: it takes its size from that body and from what the body already has on
// (`outer`), so any piece goes on anyone. A pack is made round its own origin and stands on the ground as well.
import {
  bone, STATIC, pose, poses, sub, add, scale, dot, cross, unit, random, mean, blend, facing, seed, isolated, dryRun, stuff,
  toward, facet, loft, hull, moved, both, on1, block, girth, band, finish, stance, carry, P,
} from './modelling.mjs';
import { boot } from './people.mjs';

const SIDES = [['l', 1], ['r', -1]];
const DARK = stuff(0x26221e, { shift: 0.06 });

/** The value at `x` of a table of rows, each a place and what holds there, straight between them. */
function along(table, x) {
  const next = table.findIndex(([at]) => at >= x);
  if (next <= 0) return (next === 0 ? table[0] : table.at(-1)).slice(1);
  const [a, ...from] = table[next - 1], [b, ...to] = table[next];
  return blend(from, to, (x - a) / (b - a));
}

// --- The body. ---

// How far the trunk reaches to the side, before and behind at each height; an arm's half height and depth by its
// distance from the middle, and a leg's half width and depth by its height, each in the two parts its joint bends in.
const TRUNK = [[0.78, 0.146, 0.100, 0.126], [0.88, 0.164, 0.112, 0.146], [0.97, 0.158, 0.112, 0.134], [1.07, 0.146, 0.108, 0.116], [1.18, 0.160, 0.124, 0.132], [1.32, 0.184, 0.146, 0.150], [1.43, 0.190, 0.108, 0.142], [1.51, 0.086, 0.060, 0.092]];
const UPPER = [[0.105, 0.040, 0.046], [0.185, 0.084, 0.084], [0.280, 0.070, 0.073], [0.400, 0.060, 0.064], [0.466, 0.054, 0.058], [0.505, 0.034, 0.036]];
const FORE = [[0.424, 0.034, 0.036], [0.466, 0.053, 0.057], [0.555, 0.058, 0.063], [0.660, 0.046, 0.051], [0.725, 0.036, 0.044], [0.760, 0.032, 0.042]];
// It ends round about the wrist's joint, at 0.735: a hand bent on a square end would show its edge as a step.
const FORE_REFINED = [[0.424, 0.034, 0.036], [0.466, 0.053, 0.057], [0.555, 0.058, 0.063], [0.660, 0.044, 0.049], [0.725, 0.0245, 0.0335], [0.742, 0.0208, 0.0295], [0.755, 0.0105, 0.0160]];
const THIGH = [[0.475, 0.044, 0.050], [0.532, 0.064, 0.076], [0.660, 0.080, 0.092], [0.840, 0.100, 0.114], [0.965, 0.082, 0.096]];
const CALF = [[0.090, 0.040, 0.048], [0.230, 0.046, 0.054], [0.420, 0.066, 0.078], [0.532, 0.063, 0.075], [0.590, 0.044, 0.050]];

const legX = (who) => 0.093 + 0.006 * who.hips;
/** Someone to dress: their skin and hair, and how much wider than the plain body they are at each place. */
function person({ skin, hair, hips = 1, waist = 1, chest = 1, limbs = 1, belly = 0, bust = 0, jaw = 1, stubble, soft = false }) {
  const build = [[0.78, hips], [0.93, hips], [1.07, waist], [1.30, chest], [1.44, chest], [1.52, 1]];
  const front = [[0.86, 0], [1.02, belly], [1.12, belly], [1.22, belly * 0.5 + bust * 0.3], [1.31, bust], [1.40, bust * 0.3], [1.46, 0]];
  const own = TRUNK.map(([y, w, f, b]) => {
    const [k] = along(build, y);
    return [y, w * k, f * (1 + (k - 1) * 0.6) + along(front, y)[0], b * (1 + (k - 1) * 0.6)];
  });
  const trunk = (y) => along(own, y);
  return { skin, hair, stubble: stubble ?? skin, jaw, soft, hips, limbs, trunk, outer: trunk };
}
const trunkBone = (y) => on1(y > 1.15 ? 'spine_03' : y > 1.0 ? 'spine_01' : 'pelvis');
/** The ring round the trunk at `y` (one height, or one for each of its 8 points), `ease` outside of `of`. */
function wrap(of, y, ease) {
  const [w, f, b] = of(Array.isArray(y) ? y.reduce((a, v) => a + v) / y.length : y);
  return girth(y, w + ease, f + ease, -b - ease);
}
/** The point on what the wearer has on at `x` and `y`, before (`way` 1) or behind (-1), and its normal. */
function surface(who, x, y, way = 1) {
  const depth = (a, h) => {
    const [w, f, b] = who.outer(h), s = Math.min(Math.abs(a) / w, 1);
    const [flat, deep, edge] = way > 0 ? [0.45, f, f * 0.42] : [0.55, b, b * 0.55];
    return way * (s < flat ? deep : deep + (edge - deep) * (s - flat) / (1 - flat));
  };
  const e = 0.012, side = x < 0 ? -1 : 1;
  const over = [side * 2 * e, 0, depth(x + side * e, y) - depth(x - side * e, y)], up = [0, 2 * e, depth(x, y + e) - depth(x, y - e)];
  const n = unit(cross(over, up));
  return { at: [x, y, depth(x, y)], n: n[2] * way < 0 ? scale(n, -1) : n };
}
const armRing = (who, part, x, s, ease) => { const [h, d] = along(part, x); return band('x', [x * s, 1.441, -0.066], h * who.limbs + ease, d * who.limbs + ease); };
const legRing = (who, part, y, s, ease, shift) => { const [w, d] = along(part, y); return band('y', [legX(who) * s, y, y < 0.4 ? -0.018 : -0.006], d * who.limbs + ease, w * who.limbs + ease, 6, shift); };

/** Lays a face so that it looks `way`; `thin` when it is no solid's, and hides nothing. */
const lay = (points, way, to, colour, thin = false) => facet(dot(facing(points), way) < 0 ? [...points].reverse() : points, to, colour, 0, thin);
/** Four corners as one flat face, or folded so that they bulge `way`. */
function quad([a, b, c, d], way, to, colour, thin) {
  const fold = unit(cross(sub(c, a), sub(d, b)));
  if (Math.abs(dot(fold, sub(b, a))) < 0.002) { lay([a, b, c, d], way, to, colour, thin); return; }
  const other = scale(colour, 0.93 + 0.14 * random());
  const halves = dot(sub(add(a, c), add(b, d)), way) > 0 ? [[a, b, c], [a, c, d]] : [[a, b, d], [b, c, d]];
  lay(halves[0], way, to, colour, thin);
  lay(halves[1], way, to, other, thin);
}
/** A piece of cloth of some thickness, by rows of points; `closed` when a row goes round. */
function cloth(rows, to, paint, { thick = 0.016, lining = paint, closed = false, middle = mean(rows.flat()) } = {}) {
  const wide = rows[0].length;
  const p = (r, k) => rows[Math.min(Math.max(r, 0), rows.length - 1)][closed ? (k + wide) % wide : Math.min(Math.max(k, 0), wide - 1)];
  const normals = rows.map((row, r) => row.map((_, k) => unit(cross(sub(p(r, k + 1), p(r, k - 1)), sub(p(r + 1, k), p(r - 1, k))))));
  const sign = Math.sign(rows.reduce((sum, row, r) => sum + row.reduce((all, q, k) => all + dot(normals[r][k], sub(q, middle)), 0), 0));
  const inner = rows.map((row, r) => row.map((q, k) => add(q, scale(normals[r][k], -sign * thick))));
  for (let r = 0; r + 1 < rows.length; r++) {
    for (let k = 0; k < (closed ? wide : wide - 1); k++) {
      const next = (k + 1) % wide, way = scale(add(normals[r][k], normals[r + 1][next]), sign);
      const outside = [rows[r][k], rows[r][next], rows[r + 1][next], rows[r + 1][k]], within = [inner[r][k], inner[r][next], inner[r + 1][next], inner[r + 1][k]];
      quad(outside, way, to, paint({ at: mean(outside), r, k }));
      quad(within, scale(way, -1), to, lining({ at: mean(within), r, k }));
    }
  }
  const rim = (a, b, away) => {
    const points = [rows[a[0]][a[1]], rows[b[0]][b[1]], inner[b[0]][b[1]], inner[a[0]][a[1]]];
    lay(points, sub(mean(points), away), to, paint({ at: mean(points), r: a[0], k: a[1] }));
  };
  for (const [r, beside] of [[0, 1], [rows.length - 1, rows.length - 2]]) {
    for (let k = 0; k < (closed ? wide : wide - 1); k++) rim([r, k], [r, (k + 1) % wide], mean([rows[beside][k], rows[beside][(k + 1) % wide]]));
  }
  if (!closed) {
    for (const [k, beside] of [[0, 1], [wide - 1, wide - 2]]) {
      for (let r = 0; r + 1 < rows.length; r++) rim([r, k], [r + 1, k], mean([rows[r][beside], rows[r + 1][beside]]));
    }
  }
}
/** A flat band through `path`, points { at, n }, `wide` across and `thick` along the normals. */
function ribbon(path, to, paint, wide = 0.052, thick = 0.014) {
  const rings = path.map(({ at, n }, i) => {
    const way = sub(path[Math.min(i + 1, path.length - 1)].at, path[Math.max(i - 1, 0)].at), side = scale(unit(cross(way, n)), wide / 2);
    const high = add(at, scale(n, thick)), low = add(at, scale(n, -0.006));
    return { corners: [sub(high, side), add(high, side), add(low, side), sub(low, side)], ways: [n, unit(side), scale(n, -1), unit(scale(side, -1))] };
  });
  for (let i = 0; i + 1 < rings.length; i++) {
    const { corners: a, ways } = rings[i], { corners: b, ways: after } = rings[i + 1], colour = paint({ at: mean([...a, ...b]), r: i });
    for (let k = 0; k < 4; k++) if (k !== 2 || Math.hypot(...sub(path[i].at, path[i + 1].at)) > 0.1) quad([a[k], a[(k + 1) % 4], b[(k + 1) % 4], b[k]], add(ways[k], after[k]), to, scale(colour, k === 0 ? 1 : 0.85), true);
  }
  lay(rings[0].corners, sub(path[0].at, path[1].at), to, paint({ at: path[0].at, r: 0 }), true);
  lay(rings.at(-1).corners, sub(path.at(-1).at, path.at(-2).at), to, paint({ at: path.at(-1).at, r: 0 }), true);
}
/** A bag's pocket: `w` and `h` half its size, `d` how far it stands out along z, its edges drawn in. */
const pouch = (w, h, d, draw = 0.012) => [[w, h, -0.01], [w, h, d * 0.6], [w - draw, h - draw, d]].flatMap(([a, b, z]) => [[a, b, z], [-a, b, z], [a, -b, z], [-a, -b, z]]);
/** A pocket on the trunk's front (or back), a flap over it if `flap` is its paint. */
function pocket(who, [x, y], [w, h], paint, { d = 0.018, way = 1, flap } = {}) {
  const { at, n } = surface(who, x, y, way), to = trunkBone(y);
  const turn = [-Math.asin(n[1]) * 180 / Math.PI, Math.atan2(n[0], n[2]) * 180 / Math.PI, 0];
  hull(moved(pouch(w, h, d, 0.006), at, turn), to, paint);
  if (flap) hull(moved(pouch(w + 0.004, h * 0.36, d + 0.008, 0.005).map(([a, b, c]) => [a, b + h * 0.72, c]), at, turn), to, flap);
}

/** The body: trunk, neck, arms, hands, legs, and the head. What is worn over it hides it; `bare` has elbows and
    knees too, which would come through a sleeve or a trouser leg that bends. */
function body(who, { bare = false, handStyle = 'default' } = {}) {
  const { skin, trunk } = who, [pelvis, waist, chest, neck] = ['pelvis', 'spine_01', 'spine_03', 'neck_01'].map(on1);
  loft([wrap(trunk, 1.13, -0.012), wrap(trunk, 1.18, 0), wrap(trunk, 1.32, 0), wrap(trunk, 1.43, 0), wrap(trunk, 1.51, 0)], chest, skin);
  loft([wrap(trunk, 0.95, -0.006), wrap(trunk, 1.07, 0), wrap(trunk, 1.20, -0.010)], waist, skin);
  loft([wrap(trunk, 1.00, -0.004), wrap(trunk, 0.88, 0), wrap(trunk, 0.80, -0.010)], pelvis, skin);
  const thin = who.soft ? 0.86 : 1.06;
  loft([band('y', [0, 1.43, -0.024], 0.068 * thin, 0.070 * thin), band('y', [0, 1.54, -0.004], 0.058 * thin, 0.060 * thin), band('y', [0, 1.63, 0.006], 0.050 * thin, 0.052 * thin)], neck, skin);
  hands(who, skin, 0, { handStyle });
  for (const [side, s] of SIDES) {
    loft([0.105, 0.185, 0.280, 0.400, 0.466, 0.505].map((x) => armRing(who, UPPER, x, s, x > 0.45 ? -0.003 : 0)), on1(`upperarm_${side}`), skin);
    if (handStyle === 'refined') {
      dryRun(() => loft([0.424, 0.466, 0.555, 0.660, 0.725, 0.760].map((x) => armRing(who, FORE, x, s, x < 0.47 ? 0.004 : 0)), on1(`lowerarm_${side}`), skin));
      isolated(`fore-refined:${side}:${who.limbs}:${who.soft ? 1 : 0}`, () => loft(FORE_REFINED.map(([x]) => armRing(who, FORE_REFINED, x, s, x < 0.47 ? 0.004 : 0)), on1(`lowerarm_${side}`), skin));
    } else {
      loft([0.424, 0.466, 0.555, 0.660, 0.725, 0.760].map((x) => armRing(who, FORE, x, s, x < 0.47 ? 0.004 : 0)), on1(`lowerarm_${side}`), skin);
    }
    loft([0.965, 0.840, 0.660, 0.532, 0.475].map((y) => legRing(who, THIGH, y, s, 0)), on1(`thigh_${side}`), skin);
    loft([0.590, 0.532, 0.420, 0.230, 0.090].map((y) => legRing(who, CALF, y, s, 0)), on1(`calf_${side}`), skin);
    if (!bare) continue;
    const l = who.limbs;
    hull([[0.436, 0.034, -0.036], [0.500, 0.036, -0.036], [0.452, 0.024, -0.067], [0.486, 0.024, -0.068]].flatMap(([x, y, z]) => [1, -1].map((a) => [x * s, 1.441 + a * y * l, -0.066 + z * l])), on1(`lowerarm_${side}`), skin);
    hull(moved(both([0.030, 0.070, 0.036], [0.046, 0.030, 0.050], [0.044, -0.030, 0.052], [0.026, -0.075, 0.046], [0.030, 0.030, 0.070], [0.028, -0.034, 0.068]).map(([a, y, z]) => [a * l, y, z * l]), [legX(who) * s, 0.532, -0.004]), on1(`calf_${side}`), skin);
  }
  slopes(who, skin, 0);
  head(who);
}
/** The slope of the shoulders `x` from the middle: how high its top is, then its fore and back edge there, and
    its foot before and behind as [y, z]. */
function slope(who, x, ease) {
  const a = Math.abs(x), low = who.soft ? 0.010 : 0, front = 0.104 - 0.333 * a, back = -0.122 - 0.074 * a;
  return { top: 1.559 - 0.309 * a + ease - low, fore: front * 0.3 + back * 0.1 + ease * 0.5, aft: back * 0.6 - ease * 0.5, foot: 1.470 - 0.259 * a - low, front: front + ease, back: back - ease };
}
/** The shoulders of the body, and of whatever covers them, `from` beside the neck out `to` the arm. */
function slopes(who, paint, ease, from = 0, to = 0.192) {
  const at = (x) => { const { top, fore, aft, foot, front, back } = slope(who, x, ease); return [[x, top, fore], [x, foot, front], [x, foot, back], [x, top, aft]]; };
  for (const s of [-1, 1]) loft([at(from * s), at(to * s)], on1('spine_03'), paint);
  who.over = ease;
}
/** Where a strap crosses the shoulder at `x`: the fore edge of its top, and the back one. */
function crest(who, x) {
  const { top, fore, aft } = slope(who, x, who.over), side = 0.3 * Math.sign(x);
  return [{ at: [x, top, fore], n: unit([side, 1, 0.5]) }, { at: [x, top, aft], n: unit([side, 1, -0.5]) }];
}
/** Where the refined hand parts between its index finger and the three beside it, which stay one slab. */
const CLEFT = -0.0475;
/** How much larger a glove is than the refined hand in it: a hand's own size, so little that the glove still closes on a grip. */
const REFINED_GLOVE = 0.0035;
/** Hands: a block, a folded slab for the fingers and the thumb; a glove is the same, `ease` larger.
    `handStyle: 'refined'` is a smaller hand than the skeleton's joints span, its index finger apart on `index_01`/`02` and its
    thumb bending on `thumb_01`/`02`. The joints stay where the clips turn them, so each solid reaches past its joint into the
    next, and only the ends are drawn in. */
function hands(who, paint, ease, { fingers = paint, handStyle = 'default', defaultEase = ease } = {}) {
  const g = who.limbs * (who.soft ? 0.92 : 1);
  if (handStyle === 'refined') {
    dryRun(() => hands(who, paint, defaultEase, { fingers, handStyle: 'default' }));
    isolated(`hands-refined:${ease}:${who.limbs}:${who.soft ? 1 : 0}`, () => {
      const e = ease;
      const tA = [0.758, 1.430, -0.034], tB = [0.8537, 1.3761, 0.0130];
      const tAxis = unit(sub(tB, tA));
      const tUp = unit(cross([0, 0, 1], tAxis));
      const tSide = cross(tAxis, tUp);
      // Abreast of the joint: the thumb's middle runs beside its bones along the hinge, where a bend does not part its pieces.
      const tJoint = add(tA, scale(tAxis, dot(sub(P('thumb_02_l'), tA), tAxis)));
      for (const [side, s] of SIDES) {
        // Its knuckles run back toward the little finger, by `slant`, and slope off to `back` of its thickness: a square end
        // would stand edge-on over fingers that close, as a hairline.
        const palm = (x, y, z, dx = 0, slant = 0, back = 1) => [1, -1].flatMap((a) => [1, -1].map((b) => [
          (x + dx - (b < 0 ? slant : 0)) * s,
          1.441 + a * (y * g * (b < 0 ? 0.85 : 1) + e) * (a > 0 ? back : 1),
          -0.065 + b * (z * g + e),
        ]));
        const knuckles = palm(0.853, 0.0198, 0.0452, e * 0.8, 0.006).slice(0, 2);
        hull([
          ...palm(0.738, 0.0160, 0.0240, -e * 2.5), ...palm(0.762, 0.0200, 0.0390), ...palm(0.794, 0.0208, 0.0455), ...knuckles, ...palm(0.861, 0.0192, 0.0448, e * 0.8, 0.006, 0.3),
        ], on1(`hand_${side}`), paint);

        const idx = (x, y, z, dx = 0) => [1, -1].flatMap((a) => [1, -1].map((b) => [
          (x + dx) * s,
          1.439 + a * (y * g + e),
          -0.0345 + b * (z * g + e * (b > 0 ? 0.65 : 0.3)),
        ]));
        hull([...idx(0.850, 0.0114, 0.0101, -e * 0.8), ...idx(0.904, 0.0110, 0.0099, e * 0.8)], on1(`index_01_${side}`), fingers);
        hull([...idx(0.896, 0.0105, 0.0097, -e * 0.8), ...idx(0.919, 0.0094, 0.0091), ...idx(0.935, 0.0070, 0.0075, e * 0.9)], on1(`index_02_${side}`), fingers);

        // A glove is larger on the cleft's side too, or its wall would flicker with that of the hand in it.
        const tri = (x, y, wide, dx = 0, drawn = 0) => [1, -1].flatMap((a) => [1, -1].map((b) => [
          (x + dx) * s,
          1.441 + a * (y * g * (b < 0 ? 0.88 : 1) + e),
          CLEFT - (b > 0 ? drawn - e * 0.2 : wide * g + e),
        ]));
        hull([...tri(0.850, 0.0143, 0.0600, -e * 0.8), ...tri(0.906, 0.0136, 0.0600, e * 0.8)], on1(`middle_01_${side}`), fingers);
        hull([...tri(0.896, 0.0127, 0.0595, -e * 0.8), ...tri(0.922, 0.0112, 0.0565, 0, 0.001), ...tri(0.941, 0.0080, 0.0500, e * 0.9, 0.005)], on1(`middle_02_${side}`), fingers);

        const thumbRing = (p, u, v) => [1, -1].flatMap((a) => [1, -1].map((b) => {
          const q = add(p, add(scale(tUp, a * (u * g + e)), scale(tSide, b * (v * g + e))));
          return [q[0] * s, q[1], q[2]];
        }));
        const on = (from, k) => add(from, scale(tAxis, k));
        hull([
          ...thumbRing(on(tA, -e * 0.8), 0.0114, 0.0118), ...thumbRing(tJoint, 0.0109, 0.0113), ...thumbRing(on(tJoint, 0.006 + e * 0.8), 0.0097, 0.0098),
        ], on1(`thumb_01_${side}`), fingers);
        hull([
          ...thumbRing(on(tJoint, -0.005 - e * 0.8), 0.0100, 0.0103), ...thumbRing(on(tJoint, 0.026), 0.0103, 0.0108), ...thumbRing(on(tB, e * 0.9), 0.0076, 0.0084),
        ], on1(`thumb_02_${side}`), fingers);
      }
    });
    return;
  }
  for (const [side, s] of SIDES) {
    const palm = (x, y, z) => [1, -1].flatMap((a) => [1, -1].map((b) => [(x + (x - 0.86) * ease * 5) * s, 1.441 + a * (y * g + ease) * (b < 0 ? 0.8 : 1), -0.062 + b * (z * g + ease)]));
    hull([...palm(0.733, 0.030, 0.042), ...palm(0.790, 0.038, 0.064), ...palm(0.866, 0.033, 0.062)], on1(`hand_${side}`), paint);
    hull([...palm(0.850, 0.031, 0.060), ...palm(0.910, 0.028, 0.057)], on1(`middle_01_${side}`), fingers);
    hull([...palm(0.896, 0.028, 0.057), ...palm(0.958, 0.023, 0.048), ...palm(0.982, 0.012, 0.037)], on1(`middle_02_${side}`), fingers);
    const thumb = [[0.752, 1.436, -0.034], [0.752, 1.400, -0.034], [0.790, 1.436, -0.002], [0.785, 1.382, -0.024], [0.850, 1.396, 0.032], [0.862, 1.364, 0.024], [0.840, 1.366, -0.002], [0.868, 1.382, 0.006]], middle = mean(thumb);
    hull(thumb.map((p) => blend(middle, p, g + ease * 28)).map(([x, y, z]) => [x * s, y, z]), on1(`thumb_01_${side}`), fingers);
  }
}
/** The head as the survivor's: a slab of a brow, wide cheekbones, a jaw as heavy as the person's. */
function head(who) {
  const to = on1('Head'), { skin, stubble, jaw: j, soft } = who;
  const eye = stuff(0x1b1613), brow = stuff(who.brow ?? 0x3f3026), lip = stuff(soft ? 0x6e4238 : 0x2a1c18);
  hull(both([0.086, 1.80, 0.070], [0.056, 1.838, 0.030], [0.056, 1.838, -0.070], [0.086, 1.80, -0.090], [0.098, 1.69, -0.010], [0.090, 1.66, -0.090], [0.060, 1.600, -0.080], [0.060 * j, 1.60, 0.03]), to, skin);
  hull(both([0.070, 1.775, 0.100], [0.102, 1.735, 0.045], [0.097, 1.690, 0.074], [0.100, 1.665, 0.000], [0.052, 1.626, 0.110], [0.080 * j, 1.620, 0.040], [0.064, 1.740, 0.101]), to, skin);
  const in_ = soft ? 0.014 : 0;
  hull(both([0.060 * j, 1.650, 0.106 - in_ * 0.4], [0.024, 1.652, 0.119 - in_ * 0.6], [0.094 * j, 1.652, 0.030], [0.090 * j, 1.660, -0.015], [0.040 * j, 1.560 + in_ * 0.6, 0.118 - in_], [0.026, 1.556 + in_ * 0.6, 0.108 - in_], [0.080 * j, 1.590, 0.050], [0.074 * j, 1.604, -0.015], [0.044 * j, 1.596, 0.127 - in_]), to, stubble);
  hull(both([0.090, 1.768, 0.092], [0.030, 1.764, 0.118], [0.094, 1.736, 0.090], [0.026, 1.727, soft ? 0.121 : 0.127], [0.080, 1.728, 0.098]), to, skin);
  hull(both([0, 1.738, 0.120], [0.015, 1.735, 0.105], [soft ? 0.022 : 0.028, 1.662, 0.106], [0.020, 1.654, 0.118], [0.013, 1.668, soft ? 0.146 : 0.156], [0.010, 1.655, soft ? 0.140 : 0.148]), to, skin);
  hull(block([0.002, 1.616, 0.118 - in_ * 0.75], [soft ? 0.022 : 0.027, soft ? 0.0075 : 0.0045, 0.008]), to, lip);
  for (const s of [-1, 1]) {
    hull(moved(block([0, 0, 0], [soft ? 0.022 : 0.021, soft ? 0.0135 : 0.0105, 0.006]), [0.044 * s, 1.711, 0.103], [0, 0, (soft ? -2 : 5) * s]), to, eye);
    hull(moved(block([0, 0, 0], [soft ? 0.026 : 0.030, soft ? 0.0045 : 0.0085, 0.010]), [0.054 * s, soft ? 1.743 : 1.739, 0.112], [0, 16 * s, (soft ? -3 : 6) * s]), to, brow);
    hull([[0.094, 1.740, -0.004], [0.094, 1.682, 0.002], [0.116, 1.750, -0.026], [0.106, 1.690, -0.028], [0.094, 1.740, -0.040]].map(([x, y, z]) => [x * s, y, z]), to, skin);
  }
}
function cropped(who, crown = true) {
  const to = on1('Head');
  if (crown) hull(both([0.084, 1.800, 0.092], [0.040, 1.806, 0.112], [0.062, 1.862, 0.082], [0.066, 1.884, 0.010], [0.060, 1.872, -0.080], [0.102, 1.800, 0.020], [0.102, 1.790, -0.080], [0.074, 1.780, -0.124]), to, who.hair);
  hull(both([0.101, 1.800, 0.062], [0.104, 1.768, 0.052], [0.104, 1.730, 0.006], [0.101, 1.700, -0.050], [0.090, 1.655, -0.098], [0.060, 1.640, -0.108], [0.080, 1.790, -0.120], [0.070, 1.700, -0.124]), to, who.hair);
}
/** Long hair drawn back into a plait that falls before the right shoulder. */
function plaited(who) {
  const to = on1('Head'), chest = on1('spine_03');
  hull(both([0.088, 1.800, 0.086], [0.050, 1.850, 0.084], [0.060, 1.880, -0.020], [0.102, 1.800, 0.000], [0.104, 1.720, -0.020], [0.092, 1.630, -0.070], [0.060, 1.610, -0.116], [0.066, 1.800, -0.128]), to, who.hair);
  for (const s of [-1, 1]) hull([[0.076, 1.79, 0.104], [0.108, 1.79, 0.004], [0.112, 1.73, 0.004], [0.112, 1.68, 0.050], [0.094, 1.67, 0.100], [0.096, 1.590, 0.070], [0.090, 1.75, 0.020], [0.104, 1.61, 0.040]].map(([x, y, z]) => [x * s, y, z]), to, who.hair);
  const knot = (x, y, z, r) => band('y', [-x, y, z], r * 0.8, r, 5);
  const [z1, z2, z3] = [1.44, 1.34, 1.24].map((y) => surface(who, 0.10, y).at[2]);
  loft([knot(0.070, 1.615, -0.075, 0.030), knot(0.100, 1.575, -0.040, 0.042), knot(0.112, 1.535, 0.030, 0.034)], to, who.hair);
  loft([knot(0.110, 1.555, 0.020, 0.030), knot(0.114, 1.490, z1 + 0.012, 0.042), knot(0.112, 1.435, z1 + 0.032, 0.030), knot(0.108, 1.385, z2 + 0.020, 0.040), knot(0.106, 1.330, z2 + 0.026, 0.027), knot(0.104, 1.285, z3 + 0.030, 0.036), knot(0.103, 1.240, z3 + 0.026, 0.020), knot(0.102, 1.180, z3 + 0.018, 0.024), knot(0.102, 1.150, z3 + 0.016, 0.006)], chest, [who.hair, who.hair, who.hair, who.hair, who.hair, who.hair, stuff(0x8d4a3a), who.hair]);
}
function bearded(who, long = 1) {
  const y = (v) => 1.65 - (1.65 - v) * long;
  hull(both([0.099, 1.700, 0.020], [0.070, 1.652, 0.112], [0.030, 1.648, 0.124], [0.098, 1.640, 0.000], [0.078, y(1.570), 0.090], [0.040, y(1.525), 0.128], [0.060, y(1.550), 0.030], [0.034, y(1.560), 0.142]), on1('Head'), who.hair);
  for (const s of [-1, 1]) hull([[0, 1.652, 0.128], [0, 1.632, 0.137], [0.052, 1.628, 0.112], [0.058, 1.612, 0.108], [0.044, 1.648, 0.112], [0.030, 1.622, 0.132]].map(([x, h, z]) => [x * s, h, z]), on1('Head'), who.hair);
}

// --- Cut on the body: what every garment is made from. ---

/** A garment round the trunk, `ease` over what is under it, down to `hem`. `paint` is one material, or one for
    each of its parts: `chest` (or a list for its four steps up), `waist` and `hips`. */
function shell(who, paint, ease, { hem = 0.80, flare = 0.020, blouse = 0, uneven = 0.012, inside = DARK, shoulders = true } = {}) {
  const of = who.trunk, part = (name) => paint[name] ?? paint;
  loft([wrap(of, 1.12, ease - 0.016), wrap(of, 1.18, ease + blouse), wrap(of, 1.32, ease), wrap(of, 1.43, ease), wrap(of, 1.505 + ease * 0.45, ease * 0.5)], on1('spine_03'), part('chest'));
  if (shoulders) slopes(who, part('chest'), ease * 0.9);
  const edge = (y) => Array.from({ length: 8 }, (_, k) => y + (k % 2 ? 1 : -1) * uneven * (0.4 + 0.6 * random()));
  if (hem > 0.955) {
    loft([wrap(of, 1.20, ease - 0.012), wrap(of, 1.07, ease + 0.002), wrap(of, edge(hem), ease + flare * 0.5)], on1('spine_01'), part('waist'), { ends: [0, 0.06], inside });
  } else {
    loft([wrap(of, 1.20, ease - 0.012), wrap(of, 1.07, ease), wrap(of, 0.95, ease - 0.004)], on1('spine_01'), part('waist'));
    loft([wrap(of, 1.03, ease - 0.006), wrap(of, (hem + 1.0) / 2, ease + flare * 0.5), wrap(of, edge(hem), ease + flare)], on1('pelvis'), part('hips'), { ends: [0, 0.08], inside });
  }
  who.outer = (y) => of(y).map((v) => v + ease + flare * Math.min(Math.max((1.03 - y) / (1.03 - Math.min(hem, 1)), 0), 1));
}
/** A garment that hangs open down its front, over what is worn: a jacket or a waistcoat. `gap` is half the
    opening at the hem and at the collar. */
function openShell(who, paint, ease, { hem = 0.98, gap = [0.085, 0.060], lining = DARK, armhole = 0, top = 1.505, extra = [] } = {}) {
  const of = who.outer;
  const row = (y, e, open, lift = 0) => {
    const ring = wrap(of, y, e), front = ring[0][2];
    ring[1][0] += armhole; ring[6][0] -= armhole;
    return [[open, y - lift, front + 0.006], [Math.max(ring[0][0], open + 0.012), y, front - 0.002], ...ring.slice(1, 7), [-Math.max(ring[0][0], open + 0.012), y, front - 0.002], [-open * 0.86, y - lift, front + 0.010]];
  };
  const between = (y) => gap[0] + (gap[1] - gap[0]) * (y - hem) / (1.42 - hem);
  const cut = (y) => row(y, ease, between(y));
  const part = (name) => paint[name] ?? paint;
  const cuts = (...ys) => [...ys, ...extra.filter((y) => y < ys[0] && y > ys.at(-1))].sort((a, b) => b - a).map(cut);
  cloth([row(top + ease * 0.5, ease * 0.5, gap[1] * 0.8), ...cuts(1.43, 1.32, 1.18), row(1.13, ease - 0.004, between(1.13))], on1('spine_03'), part('chest'), { thick: ease + 0.004, lining, middle: [0, 1.3, -0.02] });
  if (hem > 0.955) cloth([row(1.19, ease - 0.006, between(1.19)), ...cuts(1.18, 1.07, hem + 0.01).slice(1, -1), row(hem, ease + 0.012, gap[0], 0.012)], on1('spine_01'), part('waist'), { thick: ease + 0.002, lining, middle: [0, 1.1, -0.02] });
  else {
    cloth([row(1.19, ease - 0.006, between(1.19)), row(0.97, ease - 0.004, between(0.97))], on1('spine_01'), part('waist'), { thick: ease + 0.002, lining, middle: [0, 1.1, -0.02] });
    cloth([row(1.03, ease - 0.004, between(1.03)), row(0.92, ease + 0.008, between(0.92)), row(hem, ease + 0.020, gap[0], 0.012)], on1('pelvis'), part('hips'), { thick: ease + 0.002, lining, middle: [0, 0.9, -0.02] });
  }
  who.outer = (y) => (y < hem - 0.02 ? of(y) : of(y).map((v) => v + ease));
}
/** Both sleeves, down to `to` (metres from the middle: the elbow is at 0.466, the wrist at 0.735). */
function sleeves(who, paint, ease, { to = 0.715, cuff, wide = 0 } = {}) {
  for (const [side, s] of SIDES) {
    const at = (part, x, e = ease) => armRing(who, part, x, s, e);
    const shoulder = [armRing(who, UPPER, 0.105, s, 0.004).map(([x, y, z]) => [x - 0.008 * s, y, z]), at(UPPER, 0.180, ease + 0.004)];
    if (to < 0.45) {
      loft([...shoulder, at(UPPER, (0.18 + to) / 2), at(UPPER, to, ease + 0.006 + wide)], on1(`upperarm_${side}`), paint, { ends: [0, 0.03], inside: DARK });
      continue;
    }
    loft([...shoulder, at(UPPER, 0.290), at(UPPER, 0.400), at(UPPER, 0.466), at(UPPER, 0.505, ease * 0.4)], on1(`upperarm_${side}`), paint);
    const end = to - (cuff ? 0.040 : 0);
    loft([at(FORE, 0.424, ease * 0.4), at(FORE, 0.466, ease - 0.001), ...(end > 0.60 ? [at(FORE, 0.560, ease + 0.004)] : []), at(FORE, end, ease + 0.002 + wide)], on1(`lowerarm_${side}`), paint, { ends: [0, 0.03], inside: DARK });
    if (cuff) loft([at(FORE, end - 0.004, ease), at(FORE, end, ease + 0.013), at(FORE, to, ease + 0.013), at(FORE, to + 0.004, ease - 0.004)], on1(`lowerarm_${side}`), cuff);
  }
}
/** Trousers down to `to`: tucked into boots at 0.36, over shoes at 0.10. */
function legs(who, paint, ease, { to = 0.36, wide = 0, cuff, blouse } = {}) {
  loft([wrap(who.trunk, 1.035, ease * 0.7), wrap(who.trunk, 0.90, ease), wrap(who.trunk, 0.792, ease - 0.010)], on1('pelvis'), paint);
  for (const [side, s] of SIDES) {
    const at = (part, y, e = ease, shift) => legRing(who, part, y, s, e, shift);
    loft([at(THIGH, 0.965, ease * 0.4), at(THIGH, 0.840), at(THIGH, 0.660, ease + 0.004), at(THIGH, 0.532, ease + 0.004), at(THIGH, 0.475, ease * 0.4)], on1(`thigh_${side}`), paint);
    const steps = [0.590, 0.532, 0.420, ...(to < 0.3 ? [0.240] : []), to];
    loft(steps.map((y, i) => at(CALF, y, i === 0 ? ease * 0.4 : i === 1 ? ease + 0.003 : ease + 0.008 + (blouse && i === steps.length - 1 ? blouse : wide * (0.532 - y) / 0.43))), on1(`calf_${side}`), paint, { ends: [0, 0.03], inside: DARK });
    if (cuff) loft([at(CALF, to + 0.050, ease + wide), at(CALF, to + 0.046, ease + 0.020 + wide), at(CALF, to - 0.008, ease + 0.022 + wide), at(CALF, to - 0.010, ease + wide)], on1(`calf_${side}`), cuff);
  }
  const was = who.outer;
  who.outer = (y) => (y > 1.035 ? was(y) : was(y).map((v, i) => Math.max(v, who.trunk(y)[i] + ease)));
}
function kneePatch(who, side, paint, ease, thick = 0.018) {
  const s = side === 'l' ? 1 : -1, [w, d] = along(CALF, 0.515);
  hull(moved(both([0.044, 0.058, -0.012], [0.052, -0.070, -0.012], [0.036, 0.040, thick], [0.040, -0.052, thick]), [legX(who) * s, 0.515, (d * who.limbs + ease) * 0.90 - 0.004], [2, 0, side === 'l' ? 3 : -4]), on1(`calf_${side}`), paint);
}
function belt(who, y, paint, buckle, high = 0.026) {
  const of = who.outer;
  loft([wrap(of, y - high, 0.004), wrap(of, y - high + 0.004, 0.012), wrap(of, y + high - 0.004, 0.012), wrap(of, y + high, 0.004)], trunkBone(y), paint);
  if (buckle) hull(block([0, y, of(y)[1] + 0.012], [0.034, high + 0.004, 0.012]), trunkBone(y), buckle);
}
/** A collar lying round the neck, `open` before. */
function collar(who, paint, ease, { high = 0.055, open = 0.05 } = {}) {
  const at = (y, e, o) => { const [w, f, b] = who.trunk(1.50); return [[o, y - 0.050, f + e + 0.030], [w * 0.75 + e, y - 0.022, f * 0.75 + e], [w + e, y, 0.0], [w * 0.7 + e, y + 0.012, -b * 0.8 - e], [0, y + 0.016, -b - e], [-w * 0.7 - e, y + 0.012, -b * 0.8 - e], [-w - e, y, 0.0], [-w * 0.75 - e, y - 0.022, f * 0.75 + e], [-o, y - 0.050, f + e + 0.030]]; };
  cloth([at(1.490, ease + 0.034, open + 0.030), at(1.500 + high, ease + 0.006, open)], on1('neck_01'), paint, { thick: 0.022, middle: [0, 1.5, -0.02] });
}

// --- Head and face. ---

const cap = (rows, to, paint, options) => loft(rows.map(([y, w, f, b, off]) => girth(y, w, f, -b, off)), to, paint, options);
function beanie(paint, fold) {
  const to = on1('Head');
  cap([[1.748, 0.106, 0.108, 0.124], [1.752, 0.120, 0.124, 0.138], [1.816, 0.124, 0.126, 0.144], [1.822, 0.108, 0.108, 0.128]], to, fold);
  cap([[1.805, 0.112, 0.112, 0.132], [1.876, 0.114, 0.104, 0.142, [0, -0.012]], [1.936, 0.078, 0.052, 0.112, [0, -0.034]], [1.958, 0.030, 0.016, 0.050, [0, -0.052]]], to, paint);
}
function strawHat(straw, ribbonPaint) {
  const to = on1('Head'), sides = 12;
  cap([[1.786, 0.114, 0.114, 0.132], [1.836, 0.112, 0.110, 0.130], [1.838, 0.106, 0.104, 0.124], [1.905, 0.094, 0.090, 0.108], [1.930, 0.060, 0.046, 0.076], [1.915, 0.026, 0.020, 0.040]], to, [ribbonPaint, straw, straw, straw, straw]);
  // The brim, wide and gone soft, broken off at one place.
  const reach = [1, 1.02, 0.98, 1.03, 1, 0.97, 1.02, 0.99, 0.80, 0.74, 0.97, 1.02], drop = [-0.020, -0.004, 0.006, -0.004, -0.020, -0.034, -0.030, -0.022, 0.000, 0.012, -0.010, -0.030];
  const ring = (r, share) => Array.from({ length: sides }, (_, k) => {
    const angle = k / sides * 2 * Math.PI, far = r * (share ? reach[k] : 1);
    return [Math.cos(angle) * far, 1.800 + share * drop[k], Math.sin(angle) * far * 1.08 - 0.008];
  });
  loft([ring(0.100, 0), ring(0.262, 1).map(([x, y, z]) => [x, y - 0.006, z]), ring(0.262, 1).map(([x, y, z]) => [x, y + 0.010, z]), ring(0.100, 0).map(([x, y, z]) => [x, y + 0.026, z])], to, [stuff(0x7a6a48), straw, straw]);
}
function hardHat(shellPaint, worn, band_) {
  const to = on1('Head');
  cap([[1.768, 0.126, 0.124, 0.142], [1.786, 0.129, 0.128, 0.146], [1.852, 0.122, 0.116, 0.136], [1.908, 0.090, 0.078, 0.098], [1.932, 0.044, 0.034, 0.050]], to, [worn, shellPaint, shellPaint, shellPaint], { ends: [0, 0] });
  hull(both([0.108, 1.770, 0.092], [0.112, 1.786, 0.086], [0.070, 1.758, 0.186], [0.074, 1.770, 0.186], [0.030, 1.760, 0.202], [0.030, 1.773, 0.202]), to, shellPaint);
  hull(both([0.020, 1.850, 0.124], [0.020, 1.925, 0.070], [0.018, 1.953, 0.010], [0.018, 1.950, -0.050], [0.020, 1.860, -0.140], [0.020, 1.900, 0.0]), to, shellPaint);
  // Ear defenders, their arms on the shell.
  for (const s of [-1, 1]) {
    hull(moved(pouch(0.034, 0.044, 0.034, 0.012), [0.108 * s, 1.700, -0.012], [0, 90 * s, 0]), to, band_);
    hull(moved(block([0, 0, 0], [0.007, 0.045, 0.010]), [0.136 * s, 1.768, -0.014], [0, 0, 4 * s]), to, DARK);
  }
}
function helmet(paint, webbing, metal) {
  const to = on1('Head');
  const rim = [1.768, 1.722, 1.690, 1.668, 1.668, 1.690, 1.722, 1.768];
  loft([girth(rim, 0.118, 0.120, -0.136), girth(rim.map((y) => y + 0.012), 0.138, 0.140, -0.158), girth([1.832, 1.826, 1.820, 1.812, 1.812, 1.820, 1.826, 1.832], 0.138, 0.134, -0.158), girth(1.908, 0.104, 0.090, -0.116), girth(1.944, 0.050, 0.038, -0.060)], to, paint);
  // A band round it, with something kept in it.
  loft([girth([1.806, 1.796, 1.786, 1.780, 1.780, 1.786, 1.796, 1.806], 0.136, 0.132, -0.156), girth([1.810, 1.800, 1.790, 1.784, 1.784, 1.790, 1.800, 1.810], 0.145, 0.143, -0.165), girth([1.834, 1.826, 1.816, 1.808, 1.808, 1.816, 1.826, 1.834], 0.144, 0.141, -0.165), girth([1.838, 1.830, 1.820, 1.812, 1.812, 1.820, 1.830, 1.838], 0.132, 0.128, -0.150)], to, webbing);
  hull(moved(block([0, 0, 0], [0.034, 0.026, 0.010]), [0.118, 1.830, 0.096], [-14, 52, 6]), to, metal);
}
function gasMask(rubber, glass, tin) {
  const to = on1('Head');
  hull(both([0.092, 1.780, 0.098], [0.112, 1.740, 0.046], [0.110, 1.640, 0.036], [0.060, 1.560, 0.080], [0.030, 1.545, 0.120], [0.040, 1.775, 0.122], [0.066, 1.690, 0.130], [0.040, 1.620, 0.158], [0.050, 1.580, 0.135], [0.016, 1.700, 0.150], [0.022, 1.655, 0.170], [0.090, 1.700, 0.092]), to, rubber);
  // Two eyepieces in tin rims, a light lying across each, and the canister to one side of the snout.
  const round = (r, z, sides = 7) => Array.from({ length: sides }, (_, k) => [r * Math.cos((k + 0.2) / sides * 6.2832), r * Math.sin((k + 0.2) / sides * 6.2832), z]);
  for (const s of [-1, 1]) {
    const place = (points) => moved(points, [0.048 * s, 1.716, 0.121], [-4, 20 * s, 0]);
    loft([place(round(0.036, 0)), place(round(0.036, 0.022)), place(round(0.027, 0.024))], to, tin, { ends: [0, 0], inside: glass });
    facet(place([[-0.012, 0.018, 0.0250], [-0.021, 0.004, 0.0250], [0.004, -0.020, 0.0250], [0.014, -0.014, 0.0250]]), to, scale([0.55, 0.62, 0.62], 0.55));
    hull(block([0.108 * s, 1.700, -0.030], [0.006, 0.013, 0.080]), to, rubber);
  }
  const can = (points) => moved(points, [0.042, 1.592, 0.128], [22, 30, 0]);
  loft([can(round(0.030, -0.01)), can(round(0.032, 0.026)), can(round(0.050, 0.030)), can(round(0.050, 0.082)), can(round(0.040, 0.088))], to, [rubber, tin, tin, tin], { inside: rubber });
}

// --- Torso. ---

function undershirt(who, paint) {
  const of = who.trunk;
  loft([wrap(of, 1.12, -0.008), wrap(of, 1.18, 0.008), wrap(of, 1.32, 0.008), wrap(of, [1.425, 1.36, 1.37, 1.44, 1.44, 1.37, 1.36, 1.425], 0.008)], on1('spine_03'), paint);
  loft([wrap(of, 1.20, -0.002), wrap(of, 0.95, 0.008)], on1('spine_01'), paint);
  loft([wrap(of, 1.00, 0.006), wrap(of, [0.905, 0.92, 0.91, 0.895, 0.905, 0.92, 0.93, 0.90], 0.018)], on1('pelvis'), paint, { ends: [0, 0.03], inside: DARK });
  who.outer = (y) => of(y).map((v) => v + 0.008);
  // Its straps over the shoulders.
  for (const s of [-1, 1]) {
    const front = (x, y) => surface(who, x * s, y), back = (x, y) => surface(who, x * s, y, -1);
    ribbon([front(0.076, 1.400), front(0.080, 1.445), ...crest(who, 0.088 * s), back(0.080, 1.450), back(0.076, 1.400)], on1('spine_03'), paint, 0.080, 0.011);
  }
}
function shorts(who, paint, hem) {
  loft([wrap(who.trunk, 1.000, 0.010), wrap(who.trunk, 0.992, 0.016), wrap(who.trunk, 0.955, 0.016), wrap(who.trunk, 0.90, 0.020), wrap(who.trunk, 0.792, 0.008)], on1('pelvis'), [hem, hem, paint, paint]);
  for (const [side, s] of SIDES) {
    loft([legRing(who, THIGH, 0.965, s, 0.006), legRing(who, THIGH, 0.850, s, 0.016), legRing(who, THIGH, 0.690, s, 0.032, [0.008, -0.006, 0.010, -0.004, 0.006, -0.010])], on1(`thigh_${side}`), paint, { ends: [0, 0.05], inside: DARK });
  }
}
function hoodie(who, paint, rib, cord) {
  shell(who, paint, 0.020, { hem: 0.880, flare: 0.012, blouse: 0.006 });
  sleeves(who, paint, 0.016, { to: 0.735, cuff: rib });
  // The hood lies down the back, and stands round the neck.
  const [w, , b] = who.trunk(1.5);
  loft([girth(1.470, w + 0.040, 0.088, -b - 0.050), girth([1.500, 1.545, 1.575, 1.560, 1.560, 1.575, 1.545, 1.500], w + 0.050, 0.104, -b - 0.078), girth([1.535, 1.590, 1.615, 1.600, 1.600, 1.615, 1.590, 1.535], w + 0.020, 0.082, -b - 0.044), girth([1.530, 1.565, 1.580, 1.570, 1.570, 1.580, 1.565, 1.530], w - 0.010, 0.050, -b + 0.010)], on1('neck_01'), paint, { inside: DARK });
  hull(both([0.105, 1.565, -b - 0.030], [0.070, 1.580, -b - 0.090], [0.085, 1.440, -b - 0.060], [0.030, 1.390, -b - 0.075], [0.040, 1.430, -b - 0.110], [0.09, 1.47, -b]), on1('spine_03'), paint);
  for (const [s, long] of [[-1, 0.13], [1, 0.10]]) {
    const top = surface(who, 0.036 * s, 1.47), low = surface(who, 0.036 * s, 1.47 - long);
    ribbon([{ at: add(top.at, [0, 0, 0.030]), n: [0, 0, 1] }, { at: add(low.at, [0, 0, 0.004]), n: [0, 0, 1] }], on1('spine_03'), cord, 0.011, 0.010);
  }
  pocket(who, [0, 0.965], [0.090, 0.058], rib, { d: 0.014 });
}
function canvasJacket(who, paint, fleece, trim) {
  openShell(who, paint, 0.022, { hem: 0.972, gap: [0.096, 0.066], lining: fleece });
  slopes(who, paint, 0.034, 0.080);
  sleeves(who, paint, 0.036, { to: 0.690, wide: 0.004, cuff: trim });
  collar(who, fleece, 0.040, { high: 0.034, open: 0.060 });
  for (const s of [-1, 1]) pocket(who, [0.138 * s, 1.050], [0.034, 0.046], paint, { d: 0.016, flap: trim });
}
/** Checked by its faces, two reds, sleeves turned up. */
function flannelShirt(who, red, deep, seam) {
  const check = (info) => (((info.r ?? 0) + (info.k ?? 0)) % 2 ? red : deep)(info);
  shell(who, check, 0.018, { hem: 0.955, blouse: 0.010 });
  sleeves(who, check, 0.020, { to: 0.610, cuff: red });
  collar(who, red, 0.012, { high: 0.030, open: 0.022 });
  ribbon([surface(who, 0, 1.45), surface(who, 0, 1.32), surface(who, 0, 1.17)], on1('spine_03'), seam, 0.030, 0.006);
}
function boilerSuit(who, paint, seam) {
  shell(who, paint, 0.024, { hem: 0.840, flare: 0.004, blouse: 0.014 });
  sleeves(who, paint, 0.022, { to: 0.720, cuff: seam });
  legs(who, paint, 0.022, { to: 0.300, wide: 0.010 });
  collar(who, paint, 0.014, { high: 0.036, open: 0.026 });
  ribbon([surface(who, 0, 1.46), surface(who, 0, 1.32), surface(who, 0, 1.17)], on1('spine_03'), seam, 0.022, 0.006);
}
function fieldJacket(who, paint, worn) {
  shell(who, paint, 0.030, { hem: 0.800, flare: 0.030, blouse: 0.004 });
  sleeves(who, paint, 0.030, { to: 0.715, cuff: worn });
  collar(who, worn, 0.024, { high: 0.046, open: 0.036 });
  for (const s of [-1, 1]) pocket(who, [0.120 * s, 0.888], [0.052, 0.056], paint, { d: 0.028, flap: worn });
  ribbon([surface(who, 0.012, 1.0), surface(who, 0.012, 0.815)], on1('pelvis'), worn, 0.036, 0.008);
}

// --- Over the torso. ---

function dungarees(who, paint, seam, brass, patch) {
  legs(who, paint, 0.024, { to: 0.330, wide: 0.010 });
  const of = who.outer;
  // The waist, the bib before and the yoke behind, and the straps crossing to it.
  loft([wrap(of, 0.93, 0.010), wrap(of, 1.035, 0.012), wrap(of, 1.055, 0.004)], on1('spine_01'), [paint, seam]);
  const bib = (y, w, off) => [-w, -w * 0.45, w * 0.45, w].map((x) => { const { at, n } = surface(who, x, y); return add(at, scale(n, off)); });
  cloth([bib(1.030, 0.142, 0.022), bib(1.180, 0.116, 0.024), bib(1.345, 0.100, 0.018)], on1('spine_03'), paint, { thick: 0.032, middle: [0, 1.2, -0.3] });
  pocket(who, [0, 1.255], [0.060, 0.044], seam, { d: 0.036 });
  const yoke = (y, w) => [w, w * 0.4, -w * 0.4, -w].map((x) => { const { at, n } = surface(who, x, y, -1); return add(at, scale(n, 0.018)); });
  cloth([yoke(1.030, 0.130), yoke(1.180, 0.080), yoke(1.290, 0.044)], on1('spine_03'), paint, { thick: 0.024, middle: [0, 1.2, 0.3] });
  for (const s of [-1, 1]) {
    ribbon([surface(who, 0.076 * s, 1.300), surface(who, 0.096 * s, 1.420), ...crest(who, 0.104 * s), surface(who, 0.080 * s, 1.420, -1), surface(who, 0.018 * s, 1.230, -1)], on1('spine_03'), paint, 0.044, 0.013);
    const { at } = surface(who, 0.078 * s, 1.322);
    hull(moved(block([0, 0, 0], [0.018, 0.018, 0.008]), add(at, [0, 0, 0.030]), [-6, 0, 45]), on1('spine_03'), brass);
  }
  kneePatch(who, 'l', patch, 0.030);
  who.outer = (y) => of(y).map((v) => v + (y < 1.34 ? 0.014 : 0));
}
/** The waistcoat road crews wear, its bands gone grey. */
function hiVis(who, paint, strip) {
  const under = who.outer;
  const bands = [1.235, 1.075], half = 0.023;
  const banded = (info) => (bands.some((y) => Math.abs(info.at[1] - y) < half) ? strip : paint)(info);
  openShell(who, banded, 0.014, { hem: 1.005, gap: [0.062, 0.040], armhole: 0.018, top: 1.498, extra: bands.flatMap((y) => [y - half, y + half]) });
  slopes(who, paint, 0.034, 0.066, 0.160);
  const over = who.outer;
  for (const s of [-1, 1]) ribbon([surface(who, 0.112 * s, 1.250), surface(who, 0.112 * s, 1.320), surface(who, 0.114 * s, 1.435), ...crest(who, 0.114 * s), surface(who, 0.112 * s, 1.430, -1), surface(who, 0.110 * s, 1.255, -1)], on1('spine_03'), strip, 0.046, 0.008);
  who.outer = (y) => over(y).map((v, i) => Math.max(v, under(y)[i]));
}
/** A belt with what a fitter needs in reach of the left hand, and nothing in the way of the right. */
function toolBelt(who, leather, dark, steel, wood) {
  belt(who, 0.955, leather, steel, 0.030);
  const pelvis = on1('pelvis');
  const hip = (x, way = 1) => surface(who, x, 0.91, way);
  for (const [x, w, h] of [[0.135, 0.054, 0.070], [-0.120, 0.044, 0.054]]) {
    const { at, n } = hip(x), turn = [0, Math.atan2(n[0], n[2]) * 180 / Math.PI, 0];
    hull(moved(pouch(w, h, 0.060, 0.014), add(at, [0, -0.030, 0]), turn), pelvis, dark);
    hull(moved(pouch(w + 0.004, 0.022, 0.066, 0.006), add(at, [0, 0.030, 0]), turn), pelvis, leather);
  }
  // A hammer hangs in its loop, and a screwdriver and a spanner stand in the pouch.
  const side = add([who.outer(0.93)[0] + 0.020, 0.80, -0.060], [0, 0, 0]);
  hull(moved(block([0, 0, 0], [0.013, 0.150, 0.015]), side, [6, 0, 3]), pelvis, wood);
  hull(moved(both([0.018, 0.016, -0.070], [0.016, 0.020, 0.045], [0.018, -0.016, 0.045], [0.004, -0.014, -0.078]), add(side, [-0.006, 0.155, 0.016]), [6, 0, 3]), pelvis, steel);
  const { at } = hip(0.135);
  hull(moved(block([0, 0, 0], [0.012, 0.034, 0.012]), add(at, [0.014, 0.076, 0.030]), [8, 0, -8]), pelvis, stuff(0xa3602f));
  hull(moved(block([0, 0, 0], [0.012, 0.036, 0.006]), add(at, [-0.024, 0.078, 0.042]), [4, 0, 10]), pelvis, steel);
}
function plateVest(who, paint, dark, steel) {
  const chest = on1('spine_03'), of = who.outer;
  const plate = (way, high) => {
    const z = (y) => way * of(y)[way > 0 ? 1 : 2], d = (v) => v * way;
    hull(both([0.128, 1.100, z(1.18) - d(0.02)], [0.128, 1.110, z(1.18) + d(0.030)], [0.146, 1.340, z(1.32) - d(0.02)], [0.140, 1.335, z(1.32) + d(0.030)], [0.092, high, z(1.42) - d(0.02)], [0.086, high - 0.010, z(1.40) + d(0.024)], [0.100, 1.150, z(1.18) + d(0.046)], [0.108, 1.320, z(1.32) + d(0.046)]), chest, paint);
  };
  plate(1, 1.440);
  plate(-1, 1.450);
  loft([wrap(of, 1.135, 0.006), wrap(of, 1.140, 0.020), wrap(of, 1.255, 0.020), wrap(of, 1.260, 0.006)], chest, dark);
  for (const s of [-1, 1]) ribbon([surface(who, 0.110 * s, 1.390), surface(who, 0.118 * s, 1.450), ...crest(who, 0.120 * s), surface(who, 0.110 * s, 1.430, -1), surface(who, 0.100 * s, 1.380, -1)], chest, dark, 0.066, 0.024);
  const front = of(1.18)[1] + 0.046;
  // Three magazines and their flaps, one flap up and its pouch empty; a radio on the left breast.
  for (const [x, empty] of [[-0.082, false], [0, false], [0.082, true]]) {
    const at = [x, 1.165, front - 0.004];
    hull(moved(pouch(0.036, 0.062, 0.040, 0.008), at, [-3, 0, 0]), chest, paint);
    if (empty) hull(block([x, 1.226, front + 0.016], [0.027, 0.004, 0.012]), chest, DARK);
    hull(moved(block([0, 0, 0], empty ? [0.036, 0.024, 0.005] : [0.038, 0.020, 0.026]), add(at, empty ? [0.002, 0.082, 0.010] : [0, 0.050, 0.022]), empty ? [-18, 0, 5] : [-3, 0, 0]), chest, dark);
  }
  hull(block([0.096, 1.345, of(1.32)[1] + 0.052], [0.027, 0.052, 0.018]), chest, DARK);
  hull(moved(block([0, 0, 0], [0.005, 0.075, 0.005]), [0.114, 1.455, of(1.32)[1] + 0.046], [-8, 0, -6]), chest, steel);
  who.outer = (y) => (y > 1.09 && y < 1.46 ? of(y).map((v, i) => v + (i ? 0.044 : 0.020)) : of(y).map((v) => v + (y > 1.46 ? 0.016 : 0)));
}
/** A rain poncho, its hood up: a bell from the neck, deeper before and behind than over the arms. */
function poncho(who, paint, lining, cord) {
  const chest = on1('spine_03'), to = on1('Head'), of = who.outer;
  const bell = [[0.90, 0.356, 0.366, 0.256], [1.12, 0.322, 0.272, 0.232], [1.33, 0.286, 0.206, 0.208], [1.500, 0.206, 0.136, 0.166], [1.554, 0.104, 0.084, 0.108]];
  const ring = (y, at = y) => { const [w, f, b] = along(bell, at); return girth(y, w, f, -b); };
  cloth([ring(1.554), ring(1.500), ring(1.33), ring(1.12), ring([0.845, 0.925, 0.950, 0.835, 0.850, 0.955, 0.915, 0.810], 0.90)], chest, paint, { thick: 0.014, lining, closed: true, middle: [0, 1.2, 0] });
  for (const [side, s] of SIDES) {
    const at = (x, e, shift) => armRing(who, UPPER, x, s, e).map(([a, y, z], k) => [a + (shift?.[k] ?? 0) * s, y, z]);
    loft([at(0.108, 0.020, Array(6).fill(-0.024)), at(0.185, 0.044), at(0.300, 0.056), at(0.440, 0.074, [0.03, -0.02, 0.02, -0.03, 0.04, -0.01])], on1(`upperarm_${side}`), paint, { ends: [0, 0.05], inside: lining });
  }
  who.outer = (y) => (y > 0.9 ? along(bell, y) : of(y));
  who.over = 0.022;
  who.bell = true;
  // The hood: arches from the crown's back to its edge round the face, and the throat closed under it.
  const arch = (z, w, top, low, lean = 0) => [[0.55 * w, low, z + 0.020 + lean], [w, low + 0.050, z + lean], [w * 1.02, 1.700, z], [w * 0.80, top - 0.050, z - 0.004], [w * 0.30, top, z - 0.010], [-w * 0.30, top - 0.004, z - 0.010], [-w * 0.80, top - 0.054, z - 0.004], [-w * 1.02, 1.700, z], [-w, low + 0.050, z + lean], [-0.55 * w, low, z + 0.020 + lean]];
  const back = arch(-0.155, 0.085, 1.850, 1.560);
  cloth([arch(0.128, 0.122, 1.905, 1.520, -0.012), arch(0.086, 0.136, 1.935, 1.505), arch(-0.030, 0.142, 1.945, 1.490), arch(-0.120, 0.120, 1.915, 1.500), back], to, paint, { thick: 0.016, lining, middle: [0, 1.7, -0.02] });
  facet([...back].reverse(), to, paint({ at: mean(back) }), 0, true);
  for (const s of [-1, 1]) hull(moved(block([0, 0, 0], [0.006, 0.052, 0.006]), [0.040 * s, 1.470, 0.165], [-16, 0, 5 * s]), chest, cord);
}

// --- Feet and hands. ---

function socks(who, wool, heel) {
  for (const [side, s] of SIDES) {
    const x = legX(who) * s, at = (points) => points.map(([a, y, z]) => [x + a, y, z]);
    loft([legRing(who, CALF, 0.330, s, 0.004), legRing(who, CALF, 0.326, s, 0.013), legRing(who, CALF, 0.270, s, 0.012), legRing(who, CALF, 0.180, s, 0.010), legRing(who, CALF, 0.095, s, 0.006)], on1(`calf_${side}`), [wool, heel, wool, wool]);
    hull(at(both([0.040, 0.150, -0.085], [0.042, 0.150, 0.016], [0.046, 0.004, -0.104], [0.054, 0.004, 0.120], [0.040, 0.074, 0.112], [0.036, 0.080, -0.114])), on1(`foot_${side}`), wool);
    hull(at(both([0.046, 0.090, -0.100], [0.050, 0.004, -0.108], [0.048, 0.008, -0.050], [0.030, 0.050, -0.120])), on1(`foot_${side}`), heel);
    hull(at(both([0.055, 0.004, 0.090], [0.040, 0.076, 0.096], [0.056, 0.004, 0.180], [0.044, 0.044, 0.184], [0.030, 0.004, 0.222], [0.024, 0.030, 0.216])), on1(`ball_${side}`), side === 'l' ? heel : wool);
  }
}
function boots(who, upper, sole, toe) {
  for (const [side, s] of SIDES) boot(s, side, upper, sole, toe, legX(who) * s);
}
/** Low canvas shoes: a pale rubber wall, a rounder toe. */
function trainers(who, canvas, rubber, toe) {
  for (const [side, s] of SIDES) {
    const x = legX(who) * s, foot = on1(`foot_${side}`), ball = on1(`ball_${side}`), at = (points) => points.map(([a, y, z]) => [x + a, y, z]);
    hull(at(both([0.050, 0.150, -0.096], [0.052, 0.142, 0.020], [0.062, 0.036, -0.118], [0.072, 0.036, 0.122], [0.048, 0.104, 0.104], [0.050, 0.120, -0.112])), foot, canvas);
    hull(at(both([0.072, 0.036, 0.092], [0.048, 0.106, 0.088], [0.070, 0.036, 0.185], [0.048, 0.076, 0.190], [0.040, 0.036, 0.235], [0.030, 0.062, 0.226])), ball, toe);
    hull(at(both([0.070, 0.046, -0.122], [0.082, 0.046, 0.122], [0.066, 0.004, -0.120], [0.078, 0.004, 0.120])), foot, rubber);
    hull(at(both([0.082, 0.046, 0.092], [0.078, 0.046, 0.192], [0.044, 0.046, 0.248], [0.078, 0.004, 0.092], [0.074, 0.004, 0.188], [0.040, 0.010, 0.240])), ball, rubber);
    hull(at(both([0.022, 0.150, 0.026], [0.022, 0.146, 0.014], [0.018, 0.112, 0.102], [0.018, 0.100, 0.100])), foot, rubber);
  }
}
/** Rubber boots, wide at the mouth. */
function wellies(who, rubber, sole) {
  boots(who, rubber, sole, rubber);
  for (const [side, s] of SIDES) {
    const at = (y, r) => band('y', [legX(who) * s, y, -0.018], r * 1.08, r);
    loft([at(0.160, 0.082), at(0.300, 0.106), at(0.392, 0.124), at(0.396, 0.108), at(0.360, 0.096)], on1(`calf_${side}`), [rubber, rubber, sole, DARK], { ends: [0, 0], inside: DARK });
  }
}
function gloves(who, paint, cuff, { fingers, handStyle = 'default' } = {}) {
  hands(who, paint, handStyle === 'refined' ? REFINED_GLOVE : 0.007, { fingers, handStyle, defaultEase: 0.007 });
  if (!cuff) return;
  for (const [side, s] of SIDES) {
    const flare = (fore) => loft([[0.676, 0.012], [0.680, 0.034], [0.742, 0.020], [0.752, 0.006]].map(([x, ease]) => armRing(who, fore, x, s, ease)), on1(`lowerarm_${side}`), cuff);
    if (handStyle !== 'refined') { flare(FORE); continue; }
    dryRun(() => flare(FORE));
    isolated(`cuff-refined:${side}:${who.limbs}:${who.soft ? 1 : 0}`, () => flare(FORE_REFINED));
  }
}

// --- Packs: each stands on y = 0 with its back to z = 0 and its outer face to +z. ---

const tube = (points, r, to, paint, sides = 4) => {
  loft(points.map((p, i) => {
    const way = unit(sub(points[Math.min(i + 1, points.length - 1)], points[Math.max(i - 1, 0)])), side = unit(cross(way, Math.abs(way[1]) < 0.9 ? [0, 1, 0] : [0, 0, 1])), up = cross(side, way);
    return Array.from({ length: sides }, (_, k) => { const angle = (k + 0.5) / sides * 2 * Math.PI; return add(p, add(scale(side, Math.cos(angle) * r), scale(up, Math.sin(angle) * r))); });
  }), to, paint);
};
const rollAcross = (at, r, half, to, paint, inside) => loft([-half, -half + 0.014, half - 0.014, half].map((x, i) => band('x', [at[0] + x, at[1], at[2]], i % 3 ? r : r * 0.78, i % 3 ? r : r * 0.78, 7)), to, paint, { inside });
/** The straps of a pack that nobody wears, hanging slack from its back. */
function slackStraps(x, high, low, paint) {
  for (const s of [-1, 1]) ribbon([[x * s, high, 0], [(x + 0.020) * s, high - 0.05, -0.070], [(x + 0.028) * s, low + 0.10, -0.076], [x * s, low, 0]].map((at, i) => ({ at, n: unit([0, [0.8, 0.4, -0.4, -0.8][i], -1]) })), STATIC, paint, 0.050, 0.013);
}
function smallPack(paint, dark, strap, { patch = stuff(0xa26a35), tin = stuff(0x8d9291, { shift: 0.08 }) } = {}) {
  hull(both([0.148, 0.000, -0.005], [0.138, 0.000, 0.120], [0.158, 0.050, 0.158], [0.158, 0.060, -0.005], [0.150, 0.300, 0.148], [0.150, 0.320, -0.005], [0.105, 0.390, 0.090], [0.095, 0.410, 0.010]), STATIC, paint);
  hull(moved(pouch(0.112, 0.082, 0.058, 0.018), [0, 0.112, 0.152]), STATIC, dark);
  hull(moved(pouch(0.114, 0.018, 0.066, 0.008), [0, 0.184, 0.150]), STATIC, paint);
  hull(moved(block([0, 0, 0], [0.118, 0.010, 0.010]), [0, 0.312, 0.141], [-28, 0, 0]), STATIC, dark);
  ribbon([{ at: [-0.030, 0.396, 0.03], n: [-0.7, 0.7, 0] }, { at: [-0.024, 0.436, 0.03], n: [-0.5, 0.8, 0] }, { at: [0.024, 0.436, 0.03], n: [0.5, 0.8, 0] }, { at: [0.030, 0.396, 0.03], n: [0.7, 0.7, 0] }], STATIC, strap, 0.030, 0.010);
  // A bottle in the side pocket, and a mend in another stuff.
  const ring = (y, r) => band('y', [0.186, y, 0.076], r, r, 6);
  loft([ring(0.040, 0.034), ring(0.225, 0.036), ring(0.250, 0.018), ring(0.275, 0.018)], STATIC, [tin, tin, dark]);
  loft([ring(0.020, 0.036), ring(0.030, 0.046), ring(0.130, 0.046), ring(0.134, 0.034)], STATIC, dark);
  facet([[-0.128, 0.215, 0.1572], [-0.060, 0.205, 0.1572], [-0.064, 0.268, 0.1562], [-0.122, 0.276, 0.1562]], STATIC, patch({ at: [0, 0, 0] }));
}
function armyPack(paint, dark, strap, { roll = stuff(0x7a745a), steel = stuff(0x7b7a72) } = {}) {
  hull(both([0.176, 0.000, -0.005], [0.166, 0.000, 0.170], [0.186, 0.060, 0.205], [0.186, 0.060, -0.005], [0.180, 0.420, 0.190], [0.176, 0.460, -0.005], [0.150, 0.470, 0.150]), STATIC, paint);
  hull(both([0.180, 0.440, -0.015], [0.186, 0.385, 0.215], [0.176, 0.460, 0.216], [0.150, 0.520, 0.160], [0.150, 0.530, 0.010], [0.186, 0.420, 0.030]), STATIC, dark);
  for (const s of [-1, 1]) {
    hull(moved(pouch(0.082, 0.112, 0.070, 0.016), [0.182 * s, 0.155, 0.095], [0, 90 * s, 0]), STATIC, paint);
    hull(moved(pouch(0.086, 0.030, 0.078, 0.010), [0.182 * s, 0.258, 0.095], [0, 90 * s, 0]), STATIC, dark);
    hull(moved(pouch(0.078, 0.098, 0.068, 0.016), [0.088 * s, 0.128, 0.200]), STATIC, paint);
    hull(moved(pouch(0.081, 0.026, 0.076, 0.008), [0.088 * s, 0.216, 0.199]), STATIC, dark);
    hull(block([0.088 * s, 0.340, 0.206], [0.015, 0.075, 0.012]), STATIC, strap);
    hull(block([0.088 * s, 0.360, 0.222], [0.021, 0.014, 0.006]), STATIC, steel);
  }
  // A groundsheet rolled on top.
  rollAcross([0, 0.572, 0.080], 0.066, 0.215, STATIC, roll, stuff(0x4f4a3a));
  for (const s of [-1, 1]) loft([band('x', [0.110 * s - 0.014, 0.572, 0.080], 0.073, 0.073, 7), band('x', [0.110 * s + 0.014, 0.572, 0.080], 0.073, 0.073, 7)], STATIC, strap);
}
function framePack(paint, dark, strap, { bed = stuff(0x5d6a70), alloy = stuff(0x9a9a92, { shift: 0.08 }), rope = stuff(0xa08c62, { shift: 0.2 }), soot = stuff(0x33302c), pan = stuff(0x74736c) } = {}) {
  for (const s of [-1, 1]) tube([[0.150 * s, 0.012, 0.075], [0.158 * s, 0.050, 0.012], [0.162 * s, 0.860, 0.012]], 0.0145, STATIC, alloy, 3);
  for (const y of [0.052, 0.850]) tube([[-0.160, y, 0.012], [0.160, y, 0.012]], 0.0135, STATIC, alloy, 3);
  // The bag in two halves, lid over them, a pocket each side.
  hull(both([0.176, 0.210, 0.014], [0.166, 0.200, 0.220], [0.194, 0.260, 0.262], [0.196, 0.270, 0.014], [0.186, 0.460, 0.248], [0.186, 0.465, 0.014]), STATIC, dark);
  hull(both([0.182, 0.455, 0.014], [0.182, 0.455, 0.232], [0.196, 0.500, 0.250], [0.190, 0.690, 0.225], [0.186, 0.720, 0.014]), STATIC, paint);
  hull(both([0.194, 0.700, 0.006], [0.196, 0.650, 0.262], [0.184, 0.728, 0.262], [0.150, 0.778, 0.200], [0.150, 0.788, 0.030]), STATIC, paint);
  hull(moved(pouch(0.128, 0.070, 0.056, 0.018), [0, 0.348, 0.252]), STATIC, paint);
  for (const s of [-1, 1]) {
    hull(moved(pouch(0.080, 0.080, 0.058, 0.016), [0.190 * s, 0.580, 0.125], [0, 90 * s, 0]), STATIC, dark);
    hull(moved(block([0, 0, 0], [0.013, 0.115, 0.010]), [0.108 * s, 0.592, 0.252], [-4, 0, 0]), STATIC, strap);
  }
  // The bedroll above, the rope coiled on one side, the pot tied on the other.
  rollAcross([0, 0.872, 0.110], 0.088, 0.285, STATIC, bed, stuff(0x98917e));
  for (const s of [-1, 1]) loft([[-0.014, 0.086], [-0.013, 0.096], [0.013, 0.096], [0.014, 0.086]].map(([x, r]) => band('x', [0.140 * s + x, 0.872, 0.110], r, r, 7)).slice(1, 3), STATIC, strap, { ends: [false, false] });
  const coil = Array.from({ length: 7 }, (_, i) => {
    const angle = i / 6 * 2 * Math.PI, c = [0.226, 0.372 + Math.sin(angle) * 0.108, 0.140 + Math.cos(angle) * 0.074], out = [0, Math.sin(angle), Math.cos(angle)];
    return [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([a, b]) => add(c, add([a * 0.028, 0, 0], scale(out, b * 0.022))));
  });
  loft(coil, STATIC, rope, { ends: [false, false] });
  const pot = (points) => moved(points, [-0.262, 0.330, 0.130], [0, 0, 78]);
  const round = (y, r) => pot(Array.from({ length: 6 }, (_, k) => [Math.cos(k / 6 * 6.2832) * r, y, Math.sin(k / 6 * 6.2832) * r]));
  loft([round(0.062, 0.076), round(-0.054, 0.090), round(-0.066, 0.099)], STATIC, [soot, pan], { inside: soot });
  tube([[-0.246, 0.420, 0.130], [-0.226, 0.500, 0.125], [-0.180, 0.540, 0.110]], 0.009, STATIC, strap, 3);
}
function satchel(paint, dark, strap, { brass = stuff(0x8d7a4c) } = {}) {
  hull(both([0.150, 0.000, 0.000], [0.144, 0.004, 0.085], [0.160, 0.050, 0.112], [0.160, 0.060, 0.000], [0.150, 0.250, 0.070], [0.150, 0.262, 0.000]), STATIC, dark);
  hull(both([0.164, 0.268, -0.006], [0.160, 0.284, 0.040], [0.166, 0.238, 0.104], [0.160, 0.100, 0.134], [0.166, 0.110, 0.112], [0.158, 0.240, 0.030]), STATIC, paint);
  for (const s of [-1, 1]) {
    hull(moved(block([0, 0, 0], [0.014, 0.072, 0.007]), [0.082 * s, 0.120, 0.130], [-12, 0, 0]), STATIC, strap);
    hull(moved(block([0, 0, 0], [0.020, 0.013, 0.008]), [0.082 * s, 0.092, 0.139], [-12, 0, 0]), STATIC, brass);
  }
}
/** Its long strap, let down round it. */
function satchelStrap(paint) {
  ribbon([[-0.160, 0.230, 0.030], [-0.205, 0.180, 0.035], [-0.250, 0.040, 0.060], [-0.240, 0.010, 0.150], [-0.120, 0.010, 0.215], [0.060, 0.010, 0.235], [0.215, 0.010, 0.170], [0.240, 0.040, 0.070], [0.200, 0.190, 0.035], [0.160, 0.230, 0.030]].map((at, i) => ({ at, n: unit([[-0.8, -1, -1, -0.4, 0, 0, 0.4, 1, 1, 0.8][i], [0.6, 0.2, 0.3, 1, 1, 1, 1, 0.3, 0.2, 0.6][i], 0]) })), STATIC, paint, 0.040, 0.010);
}
function duffel(paint, dark, strap, { patch = stuff(0x9a8a68) } = {}) {
  const ring = (x, r, sag = 0) => band('x', [x, 0.150 - sag, 0.160], 0, 0, 8).map((p, k) => {
    const angle = (k + 0.5) / 8 * 2 * Math.PI;
    return [p[0], Math.max(0.150 + Math.cos(angle) * r - sag, 0), 0.160 + Math.sin(angle) * r * 1.08];
  });
  loft([ring(-0.360, 0.112), ring(-0.345, 0.150), ring(-0.180, 0.164, 0.004), ring(0.060, 0.156, 0.016), ring(0.250, 0.164), ring(0.345, 0.146), ring(0.360, 0.110)], STATIC, [dark, paint, paint, paint, paint, dark], { inside: dark });
  hull(both([0.300, 0.302, 0.148], [0.300, 0.302, 0.176], [0.300, 0.316, 0.162]).map(([x, y, z]) => [x, y - 0.006, z]), STATIC, dark);
  for (const x of [-0.185, 0.185]) {
    loft([ring(x - 0.022, 0.166), ring(x - 0.020, 0.176), ring(x + 0.020, 0.176), ring(x + 0.022, 0.166)], STATIC, strap);
  }
  for (const s of [-1, 1]) ribbon([[-0.185, 0.270, 0.160 + 0.105 * s], [-0.120, 0.372, 0.160 + 0.070 * s], [0.110, 0.366, 0.160 + 0.076 * s], [0.185, 0.270, 0.160 + 0.105 * s]].map((at) => ({ at, n: unit([0, 0.4, s]) })), STATIC, strap, 0.034, 0.012);
  facet(moved([[-0.05, -0.036, 0], [0.056, -0.030, 0], [0.050, 0.036, 0], [-0.046, 0.032, 0]], [0.010, 0.150, 0.332], [0, 0, 3]), STATIC, patch({ at: [0, 0, 0] }));
}
/** Puts a pack on the wearer's back, its foot at `y`, with its straps over what they wear. */
function onBack(who, build, y, high, strap, { x = 0.118, wide = 0.054, sternum } = {}) {
  const chest = on1('spine_03');
  const back = Math.max(...[0.1, 0.4, 0.7].map((k) => who.outer(Math.min(y + high * k, 1.44))[2]));
  carry(build, chest, [0, y, -back + 0.012], [0, 180, 0]);
  const top = Math.min(1.45, y + high * 0.94);
  for (const s of [-1, 1]) {
    ribbon([{ at: [(x - 0.010) * s, top, -back - 0.01], n: [0, 0.3, -1] }, ...crest(who, x * s).reverse(), ...(who.bell ? [surface(who, (x + 0.004) * s, 1.495)] : []), surface(who, (x + 0.006) * s, 1.420), surface(who, (x + 0.012) * s, 1.320), surface(who, (x + 0.034) * s, 1.200), { at: [(who.outer(1.14)[0] + 0.004) * s, 1.140, -0.020], n: [s, 0, 0.2] }, { at: [(x + 0.030) * s, 1.110, -back - 0.004], n: [0.4 * s, 0, -1] }], chest, strap, wide, 0.016);
  }
  if (sternum) ribbon([surface(who, -x - 0.01, 1.335), surface(who, 0, 1.330), surface(who, x + 0.01, 1.335)].map(({ at, n }) => ({ at: add(at, scale(n, 0.010)), n })), chest, sternum, 0.024, 0.012);
}
/** Slings a bag at the left hip, its strap over the right shoulder. */
function atHip(who, build, strap) {
  const [w] = who.outer(0.88);
  carry(build, on1('pelvis'), [w + 0.014, 0.735, -0.030], [0, 84, -4]);
  const front = [[0.150, 1.080], [0.055, 1.210], [-0.030, 1.330], [-0.086, 1.430]].map(([x, y]) => surface(who, x, y));
  const back = [[-0.080, 1.430], [-0.020, 1.310], [0.060, 1.190], [0.145, 1.080]].map(([x, y]) => surface(who, x, y, -1));
  ribbon([...front, ...crest(who, -0.104), ...back], on1('spine_03'), strap, 0.050, 0.018);
  ribbon([surface(who, 0.140, 1.095), { at: [w + 0.020, 0.985, 0.075], n: [0.8, 0, 0.6] }], on1('spine_01'), strap, 0.050, 0.018);
  ribbon([surface(who, 0.135, 1.095, -1), { at: [w + 0.020, 0.985, -0.130], n: [0.8, 0, -0.6] }], on1('spine_01'), strap, 0.050, 0.018);
}

// --- The people. `hold` lays down what someone carries, on their bones, before the model is ended. ---

const muddy = (from, to) => (at) => 0.7 * toward(1, from, to)(at);
const SOLE = () => stuff(0x2a2521, { dirt: 0x5d5140, soiled: () => 0.4 });
const PACKS = {
  'small pack': () => smallPack(stuff(0x4c5d74, { shift: 0.12, dirt: 0x5a5040, soiled: toward(1, 0.12, 0.0) }), stuff(0x39434f), stuff(0x33302e)),
  'medium pack': () => armyPack(stuff(0x575440, { shift: 0.15, dirt: 0x4a4030, soiled: toward(1, 0.16, 0.0) }), stuff(0x454332), stuff(0x35322a)),
  'large pack': () => framePack(stuff(0x8a4c33, { shift: 0.13, dirt: 0x5c4332, soiled: () => 0.18 }), stuff(0x5f3a2c), stuff(0x37302a)),
  satchel: () => satchel(stuff(0x857655, { shift: 0.12, dirt: 0x5a4d38, soiled: () => 0.2 }), stuff(0x635740), stuff(0x4a3828)),
  duffel: () => duffel(stuff(0x4d5650, { shift: 0.13, dirt: 0x55493a, soiled: toward(1, 0.12, 0.0) }), stuff(0x373d39), stuff(0x6d6048)),
};
/** Their straps when nobody wears them. */
const SLACK = {
  'small pack': () => slackStraps(0.090, 0.350, 0.060, stuff(0x34383f)),
  'medium pack': () => slackStraps(0.105, 0.420, 0.070, stuff(0x45432f)),
  'large pack': () => slackStraps(0.105, 0.680, 0.280, stuff(0x4a3f34)),
  satchel: () => satchelStrap(stuff(0x6f6248)),
};

function doll(stances, { hold, handStyle = 'default' } = {}) {
  seed('doll');
  const who = person({ skin: stuff(0xb08d74, { shift: 0.05 }), hair: stuff(0x40332a), stubble: stuff(0x94745f, { shift: 0.05 }) });
  body(who, { bare: true, handStyle });
  cropped(who);
  undershirt(who, stuff(0xb0aea4, { shift: 0.06 }));
  shorts(who, stuff(0x66707a, { shift: 0.10 }), stuff(0x8b8877));
  socks(who, stuff(0x7a766c, { dirt: 0x574c3c, soiled: toward(1, 0.06, 0.0) }), stuff(0x7e4f3c));
  hold?.(who);
  return finish({ height: 1.86, stances });
}
function scavenger(stances, { hold, handStyle = 'default' } = {}) {
  seed('scavenger');
  const who = person({ skin: stuff(0xb9947c, { shift: 0.05 }), hair: stuff(0x4a2f22), hips: 1.03, waist: 0.84, chest: 0.88, limbs: 0.88, bust: 0.022, jaw: 0.84, soft: true });
  body(who, { handStyle });
  legs(who, stuff(0x474a52, { shift: 0.14, dirt: 0x5a5040, soiled: muddy(0.45, 0.08) }), 0.012, { to: 0.130, wide: 0.004, cuff: stuff(0x6f757c) });
  kneePatch(who, 'r', stuff(0x6e5a48), 0.014, 0.012);
  trainers(who, stuff(0x7c4336, { dirt: 0x54483a, soiled: () => 0.25 }), stuff(0xa09883, { dirt: 0x5d5140, soiled: () => 0.35 }), stuff(0x9c947f));
  hoodie(who, stuff(0x587170, { shift: 0.11 }), stuff(0x465a5a), stuff(0xb3ab96));
  canvasJacket(who, stuff(0x8a7147, { shift: 0.14, dirt: 0x55452f, soiled: (at) => (Math.abs(at[0]) > 0.3 ? 0.6 * toward(0, 0.5, 0.72)(at) : 0.5 * toward(1, 1.10, 0.98)(at)) }), stuff(0xa69a80, { shift: 0.15 }), stuff(0x6c5636));
  plaited(who);
  beanie(stuff(0x84493a, { shift: 0.14 }), stuff(0x9a5b48, { shift: 0.12 }));
  gloves(who, stuff(0x3f3a35), undefined, { fingers: who.skin, handStyle });
  onBack(who, () => PACKS['small pack'](), 1.085, 0.41, stuff(0x34383f));
  hold?.(who);
  return finish({ height: 1.86, stances });
}
function farmHand(stances, { hold, handStyle = 'default' } = {}) {
  seed('farm hand');
  const who = person({ skin: stuff(0xb08468, { shift: 0.06 }), hair: stuff(0x8f897c, { shift: 0.12 }), hips: 0.98, waist: 1.02, belly: 0.022, chest: 1.0 });
  who.brow = 0x7d776a;
  body(who, { handStyle });
  flannelShirt(who, stuff(0x8a4334, { shift: 0.10 }), stuff(0x50322b, { shift: 0.10 }), stuff(0x9c5c49));
  dungarees(who, stuff(0x5a6c80, { shift: 0.13, dirt: 0x5b4e3b, soiled: muddy(0.70, 0.25) }), stuff(0x495a6d), stuff(0xa8924f, { shift: 0.05 }), stuff(0x7d6a50));
  wellies(who, stuff(0x3e4438, { shift: 0.14, dirt: 0x5f5340, soiled: toward(1, 0.20, 0.0) }), stuff(0x6e6550, { dirt: 0x5d5140, soiled: () => 0.4 }));
  cropped(who, false);
  bearded(who, 1);
  strawHat(stuff(0xb39a62, { shift: 0.13 }), stuff(0x5a3a2e));
  atHip(who, () => PACKS.satchel(), stuff(0x6f6248));
  hold?.(who);
  return finish({ height: 1.95, stances });
}
function utilityWorker(stances, { hold, handStyle = 'default' } = {}) {
  seed('utility worker');
  const who = person({ skin: stuff(0x72503c, { shift: 0.06 }), hair: stuff(0x26211e), stubble: stuff(0x4c372b, { shift: 0.05 }), hips: 1.05, waist: 1.16, belly: 0.030, chest: 1.08, limbs: 1.08, jaw: 1.06 });
  who.brow = 0x201a17;
  body(who, { handStyle });
  boilerSuit(who, stuff(0x3f4d60, { shift: 0.14, dirt: 0x3a352d, soiled: (at) => (Math.abs(at[0]) > 0.35 ? 0.4 : muddy(0.60, 0.20)(at)) }), stuff(0x323d4c));
  boots(who, stuff(0x7b5b38, { shift: 0.12, dirt: 0x544634, soiled: toward(1, 0.17, 0.02) }), SOLE(), stuff(0x8d8a80, { shift: 0.12 }));
  kneePatch(who, 'l', stuff(0x2f2d2b), 0.030, 0.030);
  kneePatch(who, 'r', stuff(0x2f2d2b), 0.030, 0.030);
  hiVis(who, stuff(0x9c6238, { shift: 0.10, dirt: 0x6b4a30, soiled: () => 0.30 }), stuff(0xaeaea2, { shift: 0.08, dirt: 0x77746a, soiled: () => 0.25 }));
  toolBelt(who, stuff(0x6b4c30), stuff(0x4c3725), stuff(0x8a8a84, { shift: 0.08 }), stuff(0x9a7a4e));
  cropped(who, false);
  hull(both([0.052, 1.640, 0.112], [0.012, 1.654, 0.132], [0.056, 1.618, 0.110], [0.014, 1.630, 0.138]), on1('Head'), who.hair);
  hardHat(stuff(0xa8925a, { shift: 0.09 }), stuff(0x8a7434), stuff(0x54534e));
  gloves(who, stuff(0x9a8a66, { dirt: 0x4a3f30, soiled: toward(0, 0.80, 1.0) }), stuff(0x5f6a70), { handStyle });
  hold?.(who);
  return finish({ height: 1.96, stances });
}
function soldier(stances, { hold, handStyle = 'default' } = {}) {
  seed('soldier');
  const who = person({ skin: stuff(0xa98a74, { shift: 0.05 }), hair: stuff(0x3a3029), chest: 1.04, limbs: 1.02 });
  body(who, { handStyle });
  legs(who, stuff(0x5f5648, { shift: 0.15, dirt: 0x4c4135, soiled: muddy(0.60, 0.25) }), 0.022, { to: 0.355, blouse: 0.034 });
  boots(who, stuff(0x332c27, { shift: 0.14, dirt: 0x5d5140, soiled: toward(1, 0.15, 0.02) }), SOLE(), stuff(0x3a322c, { dirt: 0x5d5140, soiled: () => 0.4 }));
  fieldJacket(who, stuff(0x5f6044, { shift: 0.13, dirt: 0x4c4431, soiled: (at) => (Math.abs(at[0]) > 0.3 ? 0.4 * toward(0, 0.5, 0.72)(at) : 0.6 * toward(1, 0.95, 0.80)(at)) }), stuff(0x54563a));
  for (const [side, s] of SIDES) hull(moved(pouch(0.054, 0.066, 0.034, 0.010), [0.190 * s, 0.690, -0.006], [0, 90 * s, 0]), on1(`thigh_${side}`), stuff(0x554c3f));
  kneePatch(who, 'l', stuff(0x2e2c28), 0.030, 0.034);
  plateVest(who, stuff(0x877553, { shift: 0.12, dirt: 0x574a36, soiled: () => 0.2 }), stuff(0x5c523d), stuff(0x55534d));
  cropped(who, false);
  gasMask(stuff(0x33322f, { shift: 0.12 }), stuff(0x1c2426, { shift: 0.05 }), stuff(0x6a6b60, { shift: 0.10 }));
  helmet(stuff(0x565a3e, { shift: 0.14, dirt: 0x453d2e, soiled: () => 0.18 }), stuff(0x3a3a2c), stuff(0x9a9684));
  gloves(who, stuff(0x4a4335), undefined, { handStyle });
  onBack(who, () => PACKS['medium pack'](), 0.965, 0.46, stuff(0x45432f));
  hold?.(who);
  return finish({ height: 1.95, stances });
}
function traveller(stances, { hold, handStyle = 'default' } = {}) {
  seed('traveller');
  const who = person({ skin: stuff(0x8d6348, { shift: 0.06 }), hair: stuff(0x2f2722, { shift: 0.16 }), hips: 0.96, waist: 0.94, chest: 0.98, limbs: 0.98 });
  body(who, { handStyle });
  bearded(who, 1.15);
  const wool = stuff(0x8a7f68, { shift: 0.14 });
  legs(who, stuff(0x5d5142, { shift: 0.14, dirt: 0x4b4032, soiled: muddy(0.65, 0.30) }), 0.020, { to: 0.370 });
  kneePatch(who, 'r', stuff(0x73664e), 0.024);
  boots(who, stuff(0x5f412c, { shift: 0.14, dirt: 0x5d5140, soiled: toward(1, 0.17, 0.02) }), SOLE(), stuff(0x553a29, { dirt: 0x5d5140, soiled: () => 0.4 }));
  for (const [side, s] of SIDES) loft([[0.408, 0.094], [0.398, 0.114], [0.338, 0.117], [0.326, 0.094]].map(([y, r]) => band('y', [legX(who) * s, y, -0.018], r * 1.06, r)), on1(`calf_${side}`), wool);
  shell(who, wool, 0.012, { hem: 0.96, shoulders: false });
  sleeves(who, wool, 0.018, { to: 0.725, cuff: stuff(0x6f6652) });
  poncho(who, stuff(0x3f5a5c, { shift: 0.13, dirt: 0x54503f, soiled: (at) => 0.55 * toward(1, 1.00, 0.72)(at) }), stuff(0x2a3a3b, { shift: 0.08 }), stuff(0x9a907a));
  gloves(who, stuff(0x4d3b2c), undefined, { fingers: who.skin, handStyle });
  onBack(who, () => PACKS['large pack'](), 0.830, 0.72, stuff(0x4a3f34), { x: 0.128, wide: 0.060, sternum: stuff(0x37302a) });
  hold?.(who);
  return finish({ height: 2.0, stances });
}

// --- How they stand. ---

/** The other way round: the left limbs do what the right did. */
function mirrored(rows) {
  const other = Object.entries(bone).reduce((all, [name, i]) => { all[i] = bone[name.replace(/_([lr])$/, (_, s) => (s === 'l' ? '_r' : '_l'))] ?? i; return all; }, []);
  return rows.map((_, i) => {
    const b = Math.floor(i / 12), r = Math.floor(i / 4) % 3, c = i % 4;
    if (b >= other.length) return rows[i];
    return rows[other[b] * 12 + r * 4 + c] * ((r === 0) === (c === 0) ? 1 : -1);
  });
}
/** A pose as someone `tall` times the library's height has it, their lower foot on the ground. */
function standing(rows, tall = 1) {
  const last = STATIC * 12, sized = rows.map((v, i) => (i < last ? v * tall : v));
  const soles = SIDES.flatMap(([side, s]) => [[`foot_${side}`, -0.12], [`foot_${side}`, 0.11], [`ball_${side}`, 0.10], [`ball_${side}`, 0.24]].map(([name, z]) => {
    const m = bone[name] * 12 + 4;
    return sized[m] * 0.1 * s + sized[m + 1] * 0.004 + sized[m + 2] * z + sized[m + 3];
  }));
  const low = Math.min(...soles);
  return sized.map((v, i) => (i < last && i % 12 === 7 ? v - low : v));
}

function gear() {
  // The library's fighter's stance let down: feet closer, knees nearly straight, one hand resting on something.
  const calm = (seconds, bends) => pose('Idle_Loop', seconds, bends);
  const stands = {
    doll: stance(standing(calm(0, { Head: [-7, 0, 0], thigh_l: [2, 0, -4], calf_l: [9, 0, 0], foot_l: [-11, 0, 4], thigh_r: [-23, 0, 2], calf_r: [15, 0, 0], foot_r: [8, 0, -2], upperarm_l: [0, 12, 0], lowerarm_l: [0, -34, 0], upperarm_r: [-24, 3, 0], lowerarm_r: [15, -2, 0] }))),
    // Holds a strap of the pack.
    scavenger: stance(standing(mirrored(calm(0.7, { Head: [-11, -10, 3], thigh_r: [-24, 0, 4], calf_r: [-3, 0, 0], foot_r: [27, 0, -4], thigh_l: [23, 0, -5], calf_l: [-20, 0, 0], foot_l: [-3, 0, 5], upperarm_r: [-34, 24, -24], lowerarm_r: [-56, 32, 0], hand_r: [-21, 15, 0], upperarm_l: [7, 11, 4], lowerarm_l: [-21, -27, -4] })), 0.93)),
    // A hand on the bag.
    'farm hand': stance(standing(calm(1.4, { Head: [-9, 8, -3], thigh_l: [5, 0, -2], calf_l: [1, 0, 0], foot_l: [-6, 0, 2], thigh_r: [-23, 0, -1], calf_r: [14, 0, 0], foot_r: [9, 0, 1], upperarm_l: [0, 16, 0], lowerarm_l: [-31, -5, 1], upperarm_r: [-30, 9, -2], lowerarm_r: [16, -9, 0] }), 0.99)),
    // The left hand at the tools.
    'utility worker': stance(standing(mirrored(calm(2.0, { Head: [-9, 6, 0], thigh_l: [4, 0, -3], calf_l: [-1, 0, 0], foot_l: [-3, 0, 3], thigh_r: [-22, 0, -1], calf_r: [10, 0, 0], foot_r: [12, 0, 1], upperarm_r: [-36, -8, -2], lowerarm_r: [11, 5, 7], upperarm_l: [8, -2, 3], lowerarm_l: [-21, -3, -3] })), 0.99)),
    soldier: stance(standing(calm(0.4, { Head: [-7, 14, 0], thigh_l: [2, 0, -3], calf_l: [1, 0, 0], foot_l: [-3, 0, 3], calf_r: [-23, 0, 0], foot_r: [23, 0, 0], upperarm_l: [7, 5, 0], lowerarm_l: [-26, 6, 0], upperarm_r: [-26, 15, -6], lowerarm_r: [7, -19, -1] }), 1.02)),
    traveller: stance(standing(mirrored(calm(1.1, { spine_02: [4, 0, 0], Head: [-12, -7, 2], thigh_r: [-24, 0, 2], calf_r: [-1, 0, 0], foot_r: [25, 0, -2], thigh_l: [24, 0, -3], calf_l: [-18, 0, 0], foot_l: [-6, 0, 3], upperarm_r: [-43, -9, -6], lowerarm_r: [23, 8, 8], upperarm_l: [6, -4, 2], lowerarm_l: [-18, -8, -2] })), 1.03)),
  };
  const people = { doll, scavenger, 'farm hand': farmHand, 'utility worker': utilityWorker, soldier, traveller };
  const models = Object.fromEntries(Object.entries(people).map(([name, build]) => [name, build([poses[stands[name]]])]));
  for (const [name, build] of Object.entries(PACKS)) {
    seed(name);
    build();
    SLACK[name]?.();
    models[name] = finish({ height: -0.01, reach: 0.3 });
  }
  const show = Object.entries(models).map(([name, mesh], i) => [mesh, stands[name] ?? 0, i * 1.3, 0, 0, 0]);
  return { models, show };
}

export { gear, doll, scavenger, farmHand, utilityWorker, soldier, traveller };
