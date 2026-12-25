// The look study's tools and weapons (task/look-study, never merged): each laid down round the middle of the right
// hand's grip, pointing along +z with its top at +y, its edge or striking face at -y and a gun's right side at -x.
import {
  STATIC, P, vertices, pose, sub, add, scale, dot, cross, unit, random, mean, seed, stuff, facet, loft, hull, moved, block,
  finish, stance, carry, on1, bone,
} from './modelling.mjs';
import { survivorFacet } from './people.mjs';

// --- What they are made of. ---

const RUST = 0x6b4631, STEEL = 0x74777a, BRIGHT = 0xb9bbb4;
/** Steel, here and there rusted. */
const steel = (hex = STEEL, rusted = 0.12) => stuff(hex, { shift: 0.14, dirt: RUST, soiled: () => rusted });
/** Paint on steel, worn through in places. */
const painted = (hex, worn = 0.12, under = 0x8b8a84) => stuff(hex, { shift: 0.12, dirt: under, soiled: () => worn });
const bright = () => stuff(BRIGHT, { shift: 0.10 });
const timber = (hex) => stuff(hex, { shift: 0.15, dirt: 0x4c3a2a, soiled: () => 0.18 });
const blued = () => stuff(0x3d4144, { shift: 0.16, dirt: 0x6d6a64, soiled: () => 0.08 });
const duct = () => stuff(0x9a9b95, { shift: 0.10, dirt: 0x6c6a62, soiled: () => 0.25 });
const cloth = () => stuff(0x35322f, { shift: 0.14 });
const hollow = () => stuff(0x141312, { shift: 0.05 });

// --- What they are made with. ---

/** One material for each side of a ring in turn, over and over. */
const round = (...paints) => (info) => paints[(info.k ?? 0) % paints.length](info);
/** A ring of `cut`: its planes in `flat`, the cut corners between them in `edge`. */
const edged = (flat, edge) => round(flat, edge);
/** A ring across z at `z`: a box, `wide` to each side, from `low` to `high`, its corners cut by `c`. */
const cut = (z, wide, low, high, c = 0.006, x = 0) => [[wide, low + c], [wide, high - c], [wide - c, high], [c - wide, high], [-wide, high - c], [-wide, low + c], [c - wide, low], [wide - c, low]].map(([a, y]) => [a + x, y, z]);
/** The same across y at `y`, from `back` to `front`. */
const level = (y, wide, back, front, c = 0.006) => cut(y, wide, back, front, c).map(([a, b, h]) => [a, h, b]);
/** A round ring across z. */
const ring = (z, r, y = 0, sides = 8, x = 0) => Array.from({ length: sides }, (_, k) => {
  const angle = (k + 0.5) / sides * 2 * Math.PI;
  return [x + Math.cos(angle) * r, y + Math.sin(angle) * r, z];
});
/** A bar bent along `path`, [z, y, half its height, half its width, x] at each of its rings. */
function bar(path, paint, { sides = 6, turn = 0.5, ...rest } = {}) {
  loft(path.map(([z, y, high, wide = high, x = 0], i) => {
    const [a, b] = [path[Math.max(i - 1, 0)], path[Math.min(i + 1, path.length - 1)]];
    const long = Math.hypot(b[0] - a[0], b[1] - a[1]), along = [(b[0] - a[0]) / long, (b[1] - a[1]) / long];
    return Array.from({ length: sides }, (_, k) => {
      const angle = (k + turn) / sides * 2 * Math.PI, off = Math.sin(angle) * high;
      return [x + Math.cos(angle) * wide, y + along[0] * off, z - along[1] * off];
    });
  }), STATIC, paint, rest);
}
/** The triangles of a flat outline, which may turn inward. */
function ears(line) {
  const left = line.map((_, i) => i), found = [];
  const side = (a, b, c) => (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
  while (left.length > 3) {
    const at = left.findIndex((i, k) => {
      const [a, b, c] = [line[left.at(k - 1)], line[i], line[left[(k + 1) % left.length]]];
      return side(a, b, c) > 1e-10 && !left.some((j) => ![a, b, c].includes(line[j]) && side(a, b, line[j]) >= 0 && side(b, c, line[j]) >= 0 && side(c, a, line[j]) >= 0);
    });
    if (at < 0) break;
    found.push([left.at(at - 1), left[at], left[(at + 1) % left.length]]);
    left.splice(at, 1);
  }
  return [...found, left];
}
/** A plate of the shape `outline`, [z, y] in turn, `thick` to each side of `x`, its edges cut by `bevel`. */
function slab(outline, thick, paint, { bevel = 0, edge = paint, rim = paint, x = 0 } = {}) {
  const count = outline.length;
  const turning = outline.reduce((sum, [z, y], i) => sum + z * outline[(i + 1) % count][1] - outline[(i + 1) % count][0] * y, 0);
  const line = turning > 0 ? outline : [...outline].reverse();
  const inward = line.map((p, i) => {
    const q = line[(i + 1) % count], long = Math.hypot(q[0] - p[0], q[1] - p[1]);
    return [(p[1] - q[1]) / long, (q[0] - p[0]) / long];
  });
  const small = bevel === 0 ? line : line.map(([z, y], i) => {
    const a = inward.at(i - 1), b = inward[i], k = bevel / Math.max(1 + a[0] * b[0] + a[1] * b[1], 0.5);
    return [z + (a[0] + b[0]) * k, y + (a[1] + b[1]) * k];
  });
  const put = (points, by) => points.map(([z, y]) => [x + by, y, z]);
  const rings = bevel === 0 ? [put(line, -thick), put(line, thick)]
    : [put(small, -thick), put(line, bevel - thick), put(line, thick - bevel), put(small, thick)];
  for (let r = 0; r + 1 < rings.length; r++) {
    const [from, to] = [rings[r], rings[r + 1]], of = rings.length === 2 || r === 1 ? rim : edge;
    for (let i = 0; i < count; i++) {
      const next = (i + 1) % count, quad = [from[i], to[i], to[next], from[next]];
      facet(quad, STATIC, of({ at: mean(quad), k: i }), 0, false);
    }
  }
  const parts = ears(small);
  for (const [points, flip] of [[rings[0], false], [rings.at(-1), true]]) {
    const colour = paint({ at: mean(points), k: 0 });
    for (const part of parts) {
      const face = part.map((i) => points[i]);
      facet(flip ? face.reverse() : face, STATIC, colour, 0, false);
    }
  }
}
/** A blade along z: at each of `rows` its [z, back, shoulder, edge] heights, `thick` to each side at the back. */
function blade(rows, thick, side, back = side, x = 0) {
  const keen = bright();
  loft(rows.map(([z, top, mid, low]) => [[x + thick, top, z], [x - thick, top, z], [x - thick, mid, z], [x, low, z], [x + thick, mid, z]]), STATIC, round(back, side, keen, keen, side));
}

// --- Tools. ---

function crowbar() {
  const paint = painted(0x45606a, 0.16), iron = steel(0x6b6a66, 0.25), tape = cloth();
  bar([[-0.235, 0.052, 0.005, 0.025], [-0.185, 0.022, 0.013, 0.021], [-0.135, 0.002, 0.0165], [-0.088, 0, 0.0165], [0.255, 0, 0.0165], [0.330, -0.010, 0.0165], [0.374, -0.044, 0.0165], [0.378, -0.092, 0.0165], [0.345, -0.128, 0.0155, 0.020]],
    [bright(), iron, paint, paint, paint, paint, paint, iron]);
  bar([[-0.085, 0, 0.0205], [0.080, 0, 0.0205]], tape);
  // The claw, split in two.
  for (const s of [-1, 1]) loft([[0.350, -0.124, 0.015, 0.010], [0.300, -0.133, 0.011, 0.0095], [0.250, -0.120, 0.003, 0.007]].map(([z, y, high, wide], i) => [[-wide, -high], [wide, -high], [wide, high], [-wide, high]].map(([a, b]) => [s * (0.0115 + i * 0.0045) + a, y + b, z])), STATIC, [iron, bright()]);
}

function hammer() {
  const wood = timber(0x8a6a48), iron = steel(0x66696c, 0.10), face = bright(), tape = cloth();
  loft([cut(-0.140, 0.014, -0.020, 0.020, 0.007), cut(-0.128, 0.0185, -0.026, 0.026, 0.008), cut(-0.060, 0.0165, -0.022, 0.022, 0.008), cut(0.070, 0.0155, -0.021, 0.021, 0.008), cut(0.105, 0.012, -0.017, 0.017, 0.006), cut(0.236, 0.013, -0.018, 0.018, 0.006)], STATIC, [wood, tape, tape, wood, wood]);
  // The head, its face down and its claw up and back.
  loft([level(-0.098, 0.022, 0.186, 0.230, 0.010), level(-0.088, 0.027, 0.181, 0.235, 0.011), level(-0.056, 0.027, 0.181, 0.235, 0.011), level(-0.044, 0.018, 0.190, 0.226, 0.008), level(-0.026, 0.021, 0.186, 0.230, 0.007), level(0.026, 0.021, 0.186, 0.230, 0.007), level(0.040, 0.018, 0.190, 0.224, 0.006)],
    STATIC, [face, iron, iron, iron, iron, iron], { inside: face });
  for (const s of [-1, 1]) {
    loft([[0.030, 0.208, 0.016, 0.0100, 0.0105], [0.070, 0.200, 0.011, 0.0105, 0.0125], [0.103, 0.178, 0.006, 0.0095, 0.0155], [0.122, 0.148, 0.0015, 0.0070, 0.0175]].map(([y, z, thick, wide, x]) => [[-wide, -thick], [wide, -thick], [wide, thick], [-wide, thick]].map(([a, b]) => [s * x + a, y + b * 0.5, z + b])), STATIC, [iron, iron, face]);
  }
}

/** A blade seen from its edge: rows of [y, back z, front z, half as thick], the middle of each `bow` lower. */
const wedge = (rows, paints, at = (points) => points) => loft(rows.map(([y, from, to, thick, bow = 0]) => at([[thick, y, from], [thick, y - bow, (from + to) / 2], [thick, y, to], [-thick, y, to], [-thick, y - bow, (from + to) / 2], [-thick, y, from]])), STATIC, paints);

function fireAxe() {
  const wood = timber(0x96754e), red = painted(0x83352a, 0.10), face = bright(), iron = steel(0x6b6a66, 0.2), tape = cloth();
  bar([[-0.335, -0.030, 0.022, 0.015], [-0.322, -0.027, 0.031, 0.019], [-0.285, -0.014, 0.027, 0.018], [-0.200, 0.004, 0.021, 0.0165], [0.020, 0.004, 0.0205, 0.016], [0.250, 0, 0.022, 0.016], [0.512, 0, 0.024, 0.015]], wood, { sides: 8 });
  bar([[0.330, 0, 0.026, 0.020], [0.395, 0, 0.026, 0.020]], tape, { sides: 8 });
  wedge([[0.040, 0.412, 0.492, 0.022], [-0.036, 0.412, 0.494, 0.023], [-0.070, 0.402, 0.502, 0.019, 0.002], [-0.160, 0.362, 0.540, 0.0125, 0.013], [-0.204, 0.348, 0.554, 0.001, 0.020]], [red, red, red, face]);
  // The pick at its back.
  wedge([[0.036, 0.424, 0.480, 0.018], [0.092, 0.428, 0.468, 0.0145], [0.140, 0.420, 0.446, 0.010], [0.196, 0.398, 0.403, 0.002]], [red, red, iron]);
}

function shovel() {
  const wood = timber(0x84664a), grip = stuff(0x38322c), iron = steel(0x64635e, 0.28), worn = bright();
  bar([[-0.430, 0.004, 0.017], [-0.200, -0.002, 0.0185], [0.100, 0.002, 0.0185], [0.290, 0, 0.0185]], wood);
  // The handle's fork and its bar.
  for (const s of [-1, 1]) loft([[-0.410, 0.008, 0.011], [-0.462, 0.036, 0.011], [-0.505, 0.060, 0.010], [-0.560, 0.066, 0.010]].map(([z, x, w]) => [[-w, -0.015], [w, -0.015], [w, 0.015], [-w, 0.015]].map(([a, b]) => [s * x + a, b, z])), STATIC, iron);
  loft([-0.082, 0.082].map((x) => [0, 1, 2, 3, 4, 5].map((k) => [x, 0.0195 * Math.cos(k * Math.PI / 3), -0.553 + 0.0195 * Math.sin(k * Math.PI / 3)])), STATIC, grip);
  bar([[0.215, 0, 0.022], [0.300, 0.002, 0.025], [0.365, 0.006, 0.018, 0.032]], iron);
  // The blade: a ridge down it, its sides up, trodden flat along the shoulders.
  const row = (z, wide, side, mid, t = 0.0035) => [[-wide, side + t, z], [-wide * 0.42, mid + t, z], [wide * 0.42, mid + t, z], [wide, side + t, z], [wide, side - t, z], [wide * 0.42, mid - t, z], [-wide * 0.42, mid - t, z], [-wide, side - t, z]];
  loft([row(0.322, 0.106, 0.024, 0.010, 0.007), row(0.338, 0.110, 0.022, 0.004), row(0.470, 0.112, 0.022, -0.006), row(0.560, 0.088, 0.020, -0.004), row(0.618, 0.046, 0.016, 0.004), row(0.642, 0.012, 0.012, 0.008, 0.002)], STATIC, [iron, iron, iron, worn, worn]);
}

function wrench() {
  const red = painted(0x7a4434, 0.16), dark = stuff(0x3f2822), iron = steel(0x6f7274, 0.12), face = bright();
  loft([cut(-0.190, 0.010, -0.015, 0.015, 0.005), cut(-0.178, 0.0155, -0.024, 0.024, 0.007), cut(0.120, 0.0165, -0.022, 0.024, 0.007), cut(0.180, 0.021, -0.034, 0.030, 0.008), cut(0.236, 0.023, -0.040, 0.030, 0.008), cut(0.250, 0.021, -0.040, 0.028, 0.006)], STATIC, red);
  for (const s of [-1, 1]) hull(block([s * 0.0165, 0, -0.030], [0.001, 0.010, 0.125]), STATIC, dark);
  // The heel jaw's teeth, and the hook jaw through its housing.
  slab([[0.246, 0.014], [0.246, -0.044], [0.262, -0.044], [0.272, -0.037], [0.262, -0.031], [0.272, -0.023], [0.262, -0.017], [0.272, -0.009], [0.262, -0.003], [0.268, 0.008]], 0.019, iron, { rim: face });
  slab([[0.090, 0.030], [0.318, 0.030], [0.318, 0.004], [0.308, -0.004], [0.318, -0.010], [0.308, -0.018], [0.318, -0.025], [0.308, -0.033], [0.318, -0.040], [0.316, -0.056], [0.346, -0.062], [0.382, -0.030], [0.392, 0.026], [0.372, 0.062], [0.340, 0.072], [0.090, 0.066]], 0.018, iron, { bevel: 0.005, edge: face });
  loft([cut(0.196, 0.026, 0.020, 0.080, 0.008), cut(0.240, 0.026, 0.020, 0.080, 0.008)], STATIC, red);
  loft([ring(0.138, 0.030, 0.048), ring(0.145, 0.035, 0.048), ring(0.177, 0.035, 0.048), ring(0.184, 0.030, 0.048)], STATIC, round(face, iron));
}

/** The electric torch, its glass lit or dead. */
function handTorch(lit = true) {
  const yellow = painted(0xb0892f, 0.05, 0x6a5a36), black = stuff(0x2b2a28), glass = lit ? undefined : [stuff(0xa9b0a4, { shift: 0.04 }), stuff(0xd3d6c4, { shift: 0.04 })];
  loft([ring(-0.135, 0.020), ring(-0.128, 0.026), ring(-0.092, 0.026), ring(-0.090, 0.023)], STATIC, black);
  loft([ring(-0.092, 0.0235), ring(0.098, 0.0235), ring(0.146, 0.046)], STATIC, yellow);
  loft([ring(0.140, 0.050), ring(0.147, 0.055), ring(0.182, 0.055), ring(0.189, 0.052), ring(0.189, 0.045), ring(0.176, 0.040)], STATIC, black, { ends: [0, false] });
  const pane = ring(0.177, 0.042);
  if (lit) facet(pane, STATIC, [1, 0.86, 0.55], -1);
  else for (const [from, paint] of [[[0, 1, 2, 3, 4], glass[0]], [[4, 5, 6, 7, 0], glass[1]]]) facet(from.map((k) => pane[k]), STATIC, paint({ at: pane[0] }));
  hull([[0.010, 0.020, 0.030], [-0.010, 0.020, 0.030], [0.010, 0.020, 0.075], [-0.010, 0.020, 0.075], [0.007, 0.030, 0.040], [-0.007, 0.030, 0.040], [0.007, 0.030, 0.062], [-0.007, 0.030, 0.062]], STATIC, black);
}

function bowSaw() {
  const paint = painted(0x91633c, 0.12), iron = steel(0x55585a, 0.10), face = bright(), tape = cloth(), dark = stuff(0x3a3835);
  bar([[-0.022, -0.128, 0.015], [-0.010, -0.070, 0.015], [0.000, 0.070, 0.015], [0.026, 0.118, 0.015], [0.082, 0.142, 0.015], [0.400, 0.112, 0.015], [0.505, 0.050, 0.015], [0.548, -0.040, 0.015], [0.560, -0.128, 0.015]], paint);
  bar([[-0.0085, -0.062, 0.0205], [0.0005, 0.076, 0.0205]], tape);
  for (const z of [-0.022, 0.560]) hull(block([0, -0.128, z], [0.017, 0.017, 0.017]), STATIC, dark);
  const teeth = 13, from = -0.026, step = 0.590 / teeth;
  slab([[from, -0.112], ...Array.from({ length: teeth }, (_, i) => [[from + i * step, -0.139], [from + (i + 0.62) * step, -0.156]]).flat(), [from + teeth * step, -0.139], [from + teeth * step, -0.112]], 0.0035, iron, { rim: face });
}

// --- To strike and stab with. ---

function machete() {
  const iron = steel(0x55575a, 0.16), back = steel(0x46484a, 0.1), grip = timber(0x5d4030), cord = stuff(0x9a865f, { shift: 0.18 }), rivet = bright();
  blade([[0.070, 0.022, -0.012, -0.020], [0.110, 0.022, -0.020, -0.032], [0.225, 0.024, -0.024, -0.038], [0.236, 0.024, -0.023, -0.028], [0.250, 0.024, -0.025, -0.040], [0.352, 0.027, -0.030, -0.047], [0.362, 0.028, -0.030, -0.036], [0.374, 0.028, -0.031, -0.050], [0.470, 0.031, -0.036, -0.057], [0.524, 0.020, -0.034, -0.050], [0.560, -0.006, -0.022, -0.026]], 0.0050, iron, back);
  loft([cut(-0.108, 0.014, -0.040, 0.012, 0.006), cut(-0.098, 0.0185, -0.043, 0.020, 0.008), cut(-0.070, 0.0170, -0.026, 0.020, 0.008), cut(0.066, 0.0170, -0.022, 0.024, 0.008), cut(0.082, 0.0170, -0.026, 0.026, 0.008)], STATIC, grip);
  for (const z of [-0.050, -0.018, 0.014]) loft([cut(z - 0.012, 0.0205, -0.028, 0.026, 0.009), cut(z + 0.012, 0.0205, -0.028, 0.026, 0.009)], STATIC, cord);
  hull(block([0, 0.001, 0.056], [0.020, 0.006, 0.006]), STATIC, rivet);
}

function nailBat() {
  const wood = timber(0x9b7b53), end = stuff(0x6d4b38, { shift: 0.2, dirt: 0x3d1a14, soiled: () => 0.6 }), tape = stuff(0x8b8372, { shift: 0.14, dirt: 0x5b5345, soiled: () => 0.4 }), nail = stuff(0x9b9a92, { shift: 0.2, dirt: RUST, soiled: () => 0.3 }), wrap = duct();
  loft([ring(-0.262, 0.024), ring(-0.254, 0.034), ring(-0.238, 0.034), ring(-0.222, 0.0205), ring(0.075, 0.0215), ring(0.200, 0.026), ring(0.350, 0.036), ring(0.500, 0.044), ring(0.610, 0.045), ring(0.640, 0.038), ring(0.648, 0.024)], STATIC, [wood, wood, wood, tape, wood, wood, wood, end, end, end]);
  for (const [z, r] of [[0.225, 0.0300], [0.262, 0.0325]]) loft([ring(z - 0.016, r), ring(z + 0.016, r + 0.002)], STATIC, wrap);
  // Driven through every way, some of them bent.
  for (const [z, angle, long, lean] of [[0.392, 95, 0.060, 0.010], [0.410, 268, 0.062, -0.012], [0.438, 10, 0.055, 0.016], [0.452, 180, 0.060, 0], [0.478, 70, 0.066, 0.018], [0.496, 285, 0.066, 0.004], [0.520, 130, 0.055, -0.014], [0.540, 225, 0.060, 0.012], [0.556, 88, 0.064, 0.020], [0.572, 340, 0.055, 0], [0.590, 262, 0.062, 0.024], [0.606, 105, 0.045, 0.030]]) {
    const out = [Math.cos(angle * Math.PI / 180), Math.sin(angle * Math.PI / 180), 0], side = cross([0, 0, 1], out);
    const foot = add(scale(out, 0.034), [0, 0, z]), tip = add(scale(out, 0.034 + long), [0, 0, z + lean]);
    hull([add(foot, scale(side, 0.0080)), add(foot, scale(side, -0.0080)), add(foot, [0, 0, 0.0100]), add(foot, [0, 0, -0.0060]), tip], STATIC, nail);
  }
}

function spear() {
  const pole = timber(0x7a6147), wrap = duct(), handle = stuff(0x2b2824), iron = steel(0x9b9d9b, 0.06), rivet = bright();
  bar([[-0.720, 0.004, 0.015], [-0.480, -0.007, 0.0185], [-0.120, 0.005, 0.0185], [0.200, -0.005, 0.0190], [0.560, 0.002, 0.0175], [0.612, 0.004, 0.011]], pole);
  // A kitchen knife laid along the pole's end, and the tape round both.
  loft([cut(0.392, 0.010, 0.014, 0.048, 0.005), cut(0.408, 0.0145, 0.008, 0.054, 0.006), cut(0.566, 0.0145, 0.012, 0.052, 0.006)], STATIC, handle);
  for (const z of [0.482, 0.546]) hull(block([0, 0.038, z], [0.0165, 0.006, 0.006]), STATIC, rivet);
  blade([[0.560, 0.050, 0.014, 0.006], [0.576, 0.053, -0.010, -0.030], [0.720, 0.052, 0.002, -0.024], [0.830, 0.042, 0.014, -0.002], [0.890, 0.022, 0.018, 0.015]], 0.0050, iron);
  for (const [z, long, low, high] of [[0.440, 0.024, -0.022, 0.060], [0.514, 0.017, -0.021, 0.060]]) loft([cut(z - long, 0.022, low, high - 0.003, 0.012), cut(z, 0.024, low - 0.002, high, 0.013), cut(z + long, 0.022, low, high - 0.002, 0.012)], STATIC, wrap);
  // A strip of it come loose.
  loft([[0.452, -0.016, 0.004], [0.462, -0.062, 0.003], [0.440, -0.096, 0.002]].map(([z, y, t]) => [[t, y, z - 0.016], [t, y, z + 0.016], [-t, y, z + 0.016], [-t, y, z - 0.016]]), STATIC, wrap);
  // Cloth where the hands go.
  const rag = stuff(0x6d5245, { shift: 0.2 });
  for (const z of [-0.420, 0]) bar([[z - 0.080, 0.000, 0.0225], [z + 0.080, 0.000, 0.0225]], rag);
}

function sledge() {
  const wood = timber(0x8d6c47), iron = steel(0x55585b, 0.18), face = bright(), tape = cloth(), ringed = stuff(0xa88a2e);
  bar([[-0.400, 0, 0.022, 0.019], [-0.388, 0, 0.028, 0.023], [-0.330, 0, 0.024, 0.020], [0.150, 0, 0.0225, 0.0185], [0.525, 0, 0.025, 0.020]], wood, { sides: 8 });
  bar([[0.330, 0, 0.0285, 0.0235], [0.412, 0, 0.0285, 0.0235]], tape, { sides: 8 });
  bar([[0.298, 0, 0.0265, 0.0220], [0.330, 0, 0.0265, 0.0220]], ringed, { sides: 8 });
  const head = (y, r, c) => level(y, r, 0.460 - r, 0.460 + r, c);
  loft([head(-0.125, 0.036, 0.016), head(-0.112, 0.046, 0.019), head(-0.052, 0.050, 0.020), head(0.052, 0.050, 0.020), head(0.112, 0.046, 0.019), head(0.125, 0.036, 0.016)], STATIC, [face, iron, iron, iron, face], { inside: steel(0x8a8b87, 0.1) });
}

// --- Firearms. None is any maker's. ---
// Each is drawn in life's own measure, its bore, trigger, grip and sights where such a gun has them, and then all six
// are made larger by the one factor `GUN`: enough for these fists, and no part is out of scale with another.

const GUN = 1.15;

/** The guard round a trigger, bent through `path`, [z, y] at each corner, and the trigger, hung from [z, y]. */
function guard(path, [z, y], metal, lever = metal) {
  bar(path.map(([a, b]) => [a, b, 0.0036, 0.0055]), metal, { sides: 4 });
  bar([[z, y + 0.002, 0.0042, 0.0035], [z - 0.0025, y - 0.012, 0.0036, 0.0035], [z + 0.0035, y - 0.026, 0.0022, 0.0035]], lever, { sides: 4 });
}
/** The dark of a muzzle. */
const bore = (z, r, y) => facet(ring(z + 0.0008, r, y, 6), STATIC, hollow()({ at: [0, 0, 0] }));
/** A box on a gun: its middle [y, z], half its size [x, y, z]. */
const box = ([y, z], size, paint, x = 0) => hull(block([x, y, z], size), STATIC, paint);
/** Flat patches on a gun's two flanks (its right one where `right`), for a slot, a port or a groove: the middle [y, z],
    half the size [y, z] and how far out the flank is, which may go by the height. */
function patch([y, z], [high, long], out, paint, right = false) {
  const at = (s, a, b) => [s * ((typeof out === 'number' ? out : out(y + a)) + 0.0009), y + a, z + b];
  for (const s of right ? [-1] : [1, -1]) {
    const face = [at(s, -high, long), at(s, -high, -long), at(s, high, -long), at(s, high, long)];
    facet(s > 0 ? face : face.reverse(), STATIC, paint({ at: [0, y, z] }));
  }
}

function pistol() {
  const metal = stuff(0x3a3d40, { shift: 0.12 }), worn = stuff(0x8d8e89, { shift: 0.14 }), frame = stuff(0x54575a, { shift: 0.12, dirt: 0x8b8a84, soiled: () => 0.08 }), grip = timber(0x68452f), dark = hollow(), brass = stuff(0xb89b5c);
  // The slide, its top edges worn bright, and the end of the barrel in it.
  loft([cut(-0.033, 0.0120, 0.025, 0.049, 0.004), cut(-0.029, 0.0140, 0.024, 0.051, 0.005), cut(0.145, 0.0140, 0.024, 0.051, 0.005), cut(0.152, 0.0115, 0.025, 0.048, 0.005)], STATIC, edged(metal, worn));
  loft([ring(0.148, 0.0078, 0.0385), ring(0.155, 0.0078, 0.0385)], STATIC, worn);
  bore(0.155, 0.0055, 0.0385);
  for (const z of [-0.022, -0.014, -0.006]) patch([0.0375, z], [0.0085, 0.0021], 0.0140, dark);
  // The port, and the barrel's bright breech in it.
  box([0.0460, 0.066], [0.0075, 0.0060, 0.0200], dark, -0.0075);
  box([0.0455, 0.066], [0.0070, 0.0040, 0.0165], worn, -0.0085);
  loft([cut(-0.044, 0.0095, 0.013, 0.020, 0.003), cut(-0.030, 0.0130, 0.006, 0.025, 0.004), cut(0.080, 0.0130, 0.007, 0.025, 0.004), cut(0.088, 0.0125, 0.012, 0.025, 0.004), cut(0.124, 0.0120, 0.015, 0.025, 0.004)], STATIC, frame);
  // The grip leans back, a plate of wood on each side, tape round it and the magazine's foot below.
  slab([[-0.030, 0.012], [-0.0235, 0.000], [-0.0425, -0.068], [0.009, -0.074], [0.018, -0.040], [0.025, -0.010], [0.029, 0.012]], 0.0135, frame, { bevel: 0.004 });
  slab([[-0.0165, 0.002], [0.0185, 0.002], [0.0130, -0.030], [0.0040, -0.066], [-0.0350, -0.061], [-0.0240, -0.022]], 0.0165, grip, { bevel: 0.003 });
  slab([[-0.0300, -0.018], [0.0215, -0.024], [0.0165, -0.046], [-0.0365, -0.040]], 0.0174, duct());
  slab([[-0.0435, -0.068], [-0.0455, -0.076], [0.0100, -0.082], [0.0110, -0.074]], 0.0125, metal);
  guard([[0.024, -0.004], [0.034, -0.022], [0.068, -0.022], [0.080, -0.012], [0.083, 0.011]], [0.050, 0.008], metal);
  box([0.0530, -0.021], [0.0095, 0.0032, 0.0045], metal);
  box([0.0525, 0.139], [0.0020, 0.0032, 0.0050], brass);
  // The hammer, down.
  slab([[-0.030, 0.026], [-0.030, 0.040], [-0.038, 0.049], [-0.045, 0.047], [-0.040, 0.037], [-0.037, 0.026]], 0.0042, frame);
}

function revolver() {
  const metal = stuff(0x3d4144, { shift: 0.12 }), worn = stuff(0x9a9b95, { shift: 0.14 }), iron = stuff(0x64676a, { shift: 0.12 }), flute = stuff(0x2b2e30, { shift: 0.1 }), grip = timber(0x7a4d33), dark = hollow();
  // The frame: a strap over the cylinder, a straight front, and a back that slopes from the hammer to its hump.
  slab([[0.083, 0.061], [0.012, 0.061], [0.007, 0.050], [-0.027, 0.030], [-0.029, 0.020], [-0.016, 0.006], [0.022, 0.001], [0.074, 0.007], [0.083, 0.017]], 0.0090, metal, { bevel: 0.0025, edge: worn });
  loft([ring(0.012, 0.0130, 0.0345), ring(0.0235, 0.0185, 0.0345)], STATIC, metal);
  // The cylinder, wider than its window: six flutes, deepest before.
  patch([0.0345, 0.0468], [0.0145, 0.0230], 0.0090, dark);
  const drum = (z, r, deep) => Array.from({ length: 18 }, (_, k) => {
    const angle = (Math.floor(k / 3) + [0.27, 0.50, 0.73][k % 3] + 0.5) / 6 * 2 * Math.PI, out = k % 3 === 1 ? r * 0.92 - deep : r;
    return [Math.cos(angle) * out, 0.0345 + Math.sin(angle) * out, z];
  });
  loft([drum(0.0260, 0.0205, -0.0008), drum(0.0370, 0.0205, -0.0008), drum(0.0640, 0.0205, 0.0040), drum(0.0675, 0.0185, 0.0030)], STATIC, [iron, round(flute, flute, iron), worn], { inside: iron });
  // The barrel, a rib along its top and the ejector's rod below.
  loft([ring(0.081, 0.0098, 0.046), ring(0.182, 0.0088, 0.046), ring(0.186, 0.0076, 0.046)], STATIC, [metal, worn], { ends: [false, 0] });
  box([0.0555, 0.132], [0.0040, 0.0050, 0.0500], metal);
  bore(0.186, 0.0055, 0.046);
  bar([[0.081, 0.0330, 0.0044], [0.128, 0.0330, 0.0044]], iron, { sides: 4, ends: [false, false] });
  box([0.0340, 0.134], [0.0050, 0.0060, 0.0070], metal);
  hull([[0.146, 0.060], [0.180, 0.060], [0.179, 0.067], [0.172, 0.067]].flatMap(([z, y]) => [[0.0022, y, z], [-0.0022, y, z]]), STATIC, metal);
  box([0.0620, 0.0165], [0.0060, 0.0030, 0.0045], metal);
  // The hammer, its spur out behind, and the grip that curls under the hand.
  slab([[0.011, 0.042], [0.012, 0.057], [0.003, 0.060], [-0.008, 0.065], [-0.019, 0.064], [-0.018, 0.059], [-0.007, 0.054], [-0.004, 0.038]], 0.0036, iron);
  slab([[-0.0275, 0.025], [-0.0195, 0.006], [-0.0250, -0.016], [-0.0475, -0.066], [-0.0430, -0.074], [-0.0100, -0.077], [-0.0030, -0.066], [0.0035, -0.044], [0.0115, -0.018], [0.0190, 0.003], [0.0150, 0.014]], 0.0155, grip, { bevel: 0.005 });
  patch([0.0050, -0.0020], [0.0026, 0.0026], 0.0155, worn);
  guard([[0.021, 0.004], [0.026, -0.015], [0.038, -0.023], [0.057, -0.021], [0.071, 0.010]], [0.045, 0.006], metal, iron);
}

function shotgun() {
  const metal = blued(), worn = stuff(0x7e7f7b, { shift: 0.12 }), wood = timber(0x6b4a35), pale = timber(0x9c835e), wrap = duct(), iron = steel(0x7d7e7a, 0.2), rubber = stuff(0x2e2b28), dark = hollow(), groove = stuff(0x33241b, { shift: 0.05 });
  // The receiver, its top in line with the barrel's and rounded down to the stock.
  loft([cut(0.034, 0.0150, 0.010, 0.049, 0.006), cut(0.064, 0.0170, 0.006, 0.0615, 0.007), cut(0.232, 0.0170, 0.006, 0.0615, 0.007), cut(0.238, 0.0150, 0.008, 0.0600, 0.007)], STATIC, edged(metal, worn));
  patch([0.0440, 0.158], [0.0095, 0.0330], 0.0170, dark, true);
  bar([[0.234, 0.048, 0.0140], [0.300, 0.048, 0.0125], [0.732, 0.048, 0.0118]], metal, { sides: 8 });
  bar([[0.234, 0.0205, 0.0130], [0.628, 0.0205, 0.0130], [0.630, 0.0205, 0.0148], [0.652, 0.0205, 0.0148]], [metal, worn, worn], { turn: 0 });
  loft([cut(0.600, 0.0150, 0.006, 0.0620, 0.007), cut(0.616, 0.0150, 0.006, 0.0620, 0.007)], STATIC, worn);
  bore(0.732, 0.0090, 0.048);
  box([0.0615, 0.722], [0.0026, 0.0034, 0.0032], stuff(0xb89b5c));
  // The slide: a grooved sleeve of wood round the tube.
  loft([cut(0.318, 0.0185, 0.001, 0.0390, 0.008), cut(0.330, 0.0225, -0.004, 0.0420, 0.010), cut(0.490, 0.0225, -0.004, 0.0420, 0.010), cut(0.504, 0.0180, 0.002, 0.0380, 0.008)], STATIC, wood);
  for (const z of [0.354, 0.382, 0.410, 0.438, 0.466]) patch([0.0190, z], [0.0125, 0.0036], 0.0225, groove);
  // The stock: its wrist and heel of two woods, a steel strap down the break and tape round both ends of that.
  loft([cut(0.040, 0.0145, 0.008, 0.0470, 0.007), cut(-0.024, 0.0160, -0.036, 0.0240, 0.008), cut(-0.048, 0.0165, -0.045, 0.0200, 0.008), cut(-0.070, 0.0175, -0.041, 0.0260, 0.008), cut(-0.118, 0.0185, -0.054, 0.0240, 0.009)], STATIC, wood);
  loft([cut(-0.112, 0.0195, -0.053, 0.0250, 0.009), cut(-0.284, 0.0210, -0.110, 0.0080, 0.009)], STATIC, pale);
  loft([cut(-0.282, 0.0215, -0.111, 0.0090, 0.008), cut(-0.300, 0.0215, -0.115, 0.0070, 0.008)], STATIC, rubber);
  hull(moved(block([0, 0, 0], [0.0212, 0.0065, 0.060]), [0, -0.020, -0.128], [-9, 0, 0]), STATIC, iron);
  for (const [z, high, low] of [[-0.086, 0.028, -0.048], [-0.172, 0.022, -0.074]]) loft([cut(z + 0.014, 0.0220, low + 0.002, high + 0.001, 0.010), cut(z - 0.014, 0.0228, low - 0.007, high, 0.010)], STATIC, wrap);
  guard([[0.044, 0.008], [0.049, -0.018], [0.060, -0.025], [0.094, -0.024], [0.110, 0.008]], [0.074, 0.006], metal);
}

function huntingRifle() {
  const wood = timber(0x6b4a36), scuffed = timber(0x92724f), metal = blued(), worn = stuff(0x85867f, { shift: 0.12 }), scope = stuff(0x33363a, { shift: 0.14 }), rubber = stuff(0x2c2926), wrap = stuff(0x5f6149, { shift: 0.2, dirt: 0x3f4032, soiled: () => 0.3 });
  // The stock in one piece: butt, comb, a wrist that curls down behind the trigger, and the long fore-end.
  loft([cut(-0.282, 0.0200, -0.098, 0.018, 0.009), cut(-0.086, 0.0190, -0.047, 0.028, 0.009), cut(-0.062, 0.0165, -0.046, 0.018, 0.008), cut(-0.036, 0.0160, -0.043, 0.015, 0.008), cut(0.000, 0.0155, -0.018, 0.022, 0.008), cut(0.034, 0.0185, -0.008, 0.035, 0.008), cut(0.190, 0.0205, -0.008, 0.039, 0.009), cut(0.440, 0.0160, 0.012, 0.041, 0.008), cut(0.466, 0.0110, 0.021, 0.039, 0.005)], STATIC,
    [wood, wood, wood, wood, wood, wood, wood, scuffed]);
  loft([cut(-0.280, 0.0205, -0.099, 0.019, 0.009), cut(-0.298, 0.0205, -0.103, 0.017, 0.009)], STATIC, rubber);
  bar([[0.205, 0.046, 0.0150], [0.270, 0.046, 0.0120], [0.746, 0.046, 0.0095], [0.764, 0.046, 0.0102]], [metal, metal, worn]);
  bore(0.764, 0.0065, 0.046);
  bar([[-0.024, 0.046, 0.0105], [-0.004, 0.046, 0.0140], [0.006, 0.046, 0.0175], [0.210, 0.046, 0.0175]], [worn, worn, metal], { sides: 8 });
  box([0.0530, 0.112], [0.0040, 0.0080, 0.0330], hollow(), -0.0132);
  // The bolt's arm, down at its right.
  loft([[-0.014, 0.046, 0.0062], [-0.034, 0.036, 0.0052], [-0.048, 0.016, 0.0050]].map(([x, y, r]) => [[0, r], [-r, 0], [0, -r], [r, 0]].map(([a, b]) => [x + a * 0.6, y + b * 0.8 + a * 0.4, 0.030 + (b - a) * 0.6])), STATIC, worn);
  hull([[-0.041, 0.014, 0.028], [-0.061, 0.004, 0.028], [-0.051, 0.018, 0.028], [-0.052, -0.002, 0.028], [-0.051, 0.008, 0.017], [-0.051, 0.008, 0.039]], STATIC, worn);
  bar([[-0.047, 0.085, 0.0205], [-0.003, 0.085, 0.0205], [0.019, 0.085, 0.0135], [0.161, 0.085, 0.0135], [0.195, 0.085, 0.0225], [0.265, 0.085, 0.0240]], scope, { sides: 8 });
  // Its glasses: dark, with the sky across a part of each.
  for (const [z, r, back] of [[-0.0475, 0.0165, true], [0.2655, 0.0195, false]]) {
    const pane = ring(z, r, 0.085), half = (from) => { const face = from.map((k) => pane[k]); return back ? face.reverse() : face; };
    facet(half([1, 2, 3, 4]), STATIC, stuff(0x7d93a0)({ at: pane[0] }));
    facet(half([4, 5, 6, 7, 0, 1]), STATIC, stuff(0x22303a)({ at: pane[0] }));
  }
  for (const z of [0.036, 0.142]) box([0.0700, z], [0.0100, 0.0130, 0.0090], worn);
  box([0.1010, 0.092], [0.0085, 0.0070, 0.0085], scope);
  // Rag bound round the fore-end.
  loft([cut(0.316, 0.0215, -0.001, 0.0610, 0.010), cut(0.366, 0.0205, 0.003, 0.0610, 0.010)], STATIC, wrap);
  box([-0.0085, 0.136], [0.0110, 0.0030, 0.0360], metal);
  guard([[0.030, -0.006], [0.035, -0.026], [0.046, -0.034], [0.078, -0.033], [0.095, -0.006]], [0.062, -0.008], metal);
}

function submachineGun() {
  const metal = stuff(0x4d5250, { shift: 0.13, dirt: 0x7c7c76, soiled: () => 0.08 }), worn = stuff(0x8b8c86, { shift: 0.12 }), dark = stuff(0x2f3132), grip = stuff(0x553a2d, { shift: 0.14 }), rod = stuff(0x45484a, { shift: 0.12 }), black = hollow();
  loft([cut(-0.054, 0.0160, 0.032, 0.074, 0.007), cut(-0.046, 0.0195, 0.028, 0.078, 0.009), cut(0.194, 0.0195, 0.028, 0.078, 0.009), cut(0.202, 0.0170, 0.032, 0.074, 0.008)], STATIC, edged(metal, worn));
  patch([0.0600, 0.132], [0.0085, 0.0270], 0.0195, black, true);
  // What holds the trigger, under it.
  slab([[-0.036, 0.034], [-0.030, 0.012], [0.094, 0.012], [0.104, 0.034]], 0.0150, dark, { bevel: 0.003 });
  // The barrel in its jacket, pierced, and a stub of it beyond.
  loft([ring(0.198, 0.0185, 0.053), ring(0.310, 0.0185, 0.053), ring(0.318, 0.0150, 0.053)], STATIC, dark);
  for (const z of [0.220, 0.250, 0.280]) {
    patch([0.0530, z], [0.0046, 0.0085], 0.0171, black);
    patch([0.0651, z + 0.015], [0.0032, 0.0085], (y) => 0.0242 - (y - 0.053), black);
  }
  loft([ring(0.312, 0.0095, 0.053), ring(0.346, 0.0095, 0.053)], STATIC, worn);
  bore(0.346, 0.0060, 0.053);
  slab([[-0.024, 0.016], [-0.020, 0.002], [-0.042, -0.066], [-0.038, -0.074], [-0.002, -0.078], [0.004, -0.068], [0.013, -0.030], [0.022, 0.016]], 0.0155, grip, { bevel: 0.005 });
  // The magazine, straight, and its housing.
  loft([[0.032, 0.100, 0.150], [-0.014, 0.103, 0.150]].map(([y, a, b]) => level(y, 0.0165, a, b, 0.004)), STATIC, metal);
  loft([[-0.010, 0.108, 0.146], [-0.132, 0.114, 0.152], [-0.142, 0.111, 0.155]].map(([y, a, b]) => level(y, 0.0120, a, b, 0.003)), STATIC, [dark, worn]);
  guard([[0.018, 0.012], [0.026, -0.010], [0.037, -0.018], [0.069, -0.017], [0.084, 0.014]], [0.048, 0.014], metal);
  // The stock: a frame of steel rod and a plate, folded out.
  bar([[-0.044, 0.064, 0.0060], [-0.288, 0.060, 0.0060]], rod, { sides: 4 });
  bar([[-0.044, 0.038, 0.0060], [-0.120, 0.030, 0.0060], [-0.286, -0.026, 0.0060]], rod, { sides: 4 });
  slab([[-0.280, 0.070], [-0.292, 0.070], [-0.300, 0.030], [-0.298, -0.036], [-0.284, -0.040], [-0.288, 0.030]], 0.0180, dark);
  box([0.0850, -0.030], [0.0090, 0.0080, 0.0070], dark);
  box([0.0840, 0.184], [0.0045, 0.0085, 0.0060], dark);
  box([0.0660, 0.090], [0.0100, 0.0055, 0.0060], worn, 0.026);
}

function serviceRifle() {
  const metal = stuff(0x43474a, { shift: 0.13, dirt: 0x77776f, soiled: () => 0.08 }), worn = stuff(0x84857f, { shift: 0.12 }), dark = stuff(0x2d2f30), olive = stuff(0x5c6147, { shift: 0.13, dirt: 0x84806a, soiled: () => 0.12 }), rag = stuff(0x8d7d5f, { shift: 0.18 }), black = hollow();
  // The receiver in two halves: the long upper, and the lower with the magazine's well.
  loft([cut(-0.044, 0.0165, 0.034, 0.070, 0.007), cut(0.218, 0.0195, 0.032, 0.073, 0.008)], STATIC, edged(metal, worn));
  slab([[-0.042, 0.038], [-0.034, 0.014], [0.086, 0.012], [0.091, -0.003], [0.172, 0.002], [0.186, 0.038]], 0.0170, metal);
  patch([0.0560, 0.131], [0.0085, 0.0310], 0.0190, black, true);
  // The fore-end: six-sided and long, slots down it.
  bar([[0.214, 0.052, 0.0285, 0.0240], [0.446, 0.052, 0.0265, 0.0220], [0.468, 0.052, 0.0195, 0.0170]], olive, { turn: 0 });
  for (const z of [0.256, 0.300, 0.344, 0.388]) patch([0.0640, z], [0.0040, 0.0130], (y) => (1 - (y - 0.052) / (1.732 * 0.0277)) * 0.0234, black);
  bar([[0.460, 0.052, 0.0098], [0.614, 0.052, 0.0094]], metal);
  bar([[0.460, 0.0695, 0.0060], [0.496, 0.0695, 0.0060]], metal);
  loft([ring(0.608, 0.0120, 0.052), ring(0.656, 0.0120, 0.052)], STATIC, dark, { inside: worn });
  patch([0.052, 0.633], [0.0022, 0.0140], 0.0111, black);
  bore(0.656, 0.0065, 0.052);
  // The gas block, and the post of the front sight on it.
  slab([[0.490, 0.040], [0.520, 0.040], [0.520, 0.062], [0.512, 0.077], [0.490, 0.077]], 0.0105, metal);
  slab([[0.493, 0.076], [0.511, 0.076], [0.506, 0.098], [0.499, 0.098]], 0.0040, dark);
  // The rail with its rear sight, the grip and the bent magazine: 68 mm from front to back, for a round of 57.
  loft([cut(-0.034, 0.0095, 0.070, 0.079, 0.002), cut(0.206, 0.0095, 0.071, 0.080, 0.002)], STATIC, dark);
  slab([[-0.026, 0.078], [0.008, 0.078], [0.002, 0.094], [-0.004, 0.100], [-0.018, 0.100]], 0.0100, metal);
  slab([[-0.024, 0.018], [-0.020, 0.004], [-0.043, -0.066], [-0.040, -0.075], [-0.004, -0.080], [0.002, -0.070], [0.011, -0.030], [0.022, 0.016]], 0.0155, olive, { bevel: 0.005 });
  const spine = [[0.131, 0.006]];
  for (const lean of [5, 13, 21]) { const [z, y] = spine.at(-1), a = lean * Math.PI / 180; spine.push([z + Math.sin(a) * 0.057, y - Math.cos(a) * 0.057]); }
  const side = (by) => spine.map(([z, y], i) => { const a = (1 + 8 * i) * Math.PI / 180; return [z + Math.cos(a) * by, y + Math.sin(a) * by]; });
  slab([...side(-0.0340), ...side(0.0340).reverse()], 0.0125, dark, { bevel: 0.003, edge: worn });
  // A rib pressed down its flanks.
  const [fore, aft] = [side(0.0080), side(-0.0080)], rib = stuff(0x454949, { shift: 0.1 });
  for (let i = 0; i + 1 < spine.length; i++) for (const s of [1, -1]) {
    const face = [fore[i], aft[i], aft[i + 1], fore[i + 1]].map(([z, y]) => [s * 0.0133, y, z]);
    facet(s < 0 ? face : face.reverse(), STATIC, rib({ at: face[0] }));
  }
  guard([[0.018, 0.012], [0.026, -0.012], [0.037, -0.020], [0.071, -0.019], [0.086, 0.012]], [0.048, 0.012], metal);
  box([0.0600, 0.186], [0.0060, 0.0050, 0.0060], worn, -0.0240);
  // The stock, cloth bound on it for the cheek.
  loft([cut(-0.040, 0.0150, 0.030, 0.068, 0.007), cut(-0.106, 0.0150, 0.024, 0.068, 0.007), cut(-0.124, 0.0165, 0.010, 0.069, 0.008), cut(-0.274, 0.0185, -0.045, 0.068, 0.008)], STATIC, olive);
  loft([cut(-0.272, 0.0195, -0.047, 0.070, 0.007), cut(-0.290, 0.0195, -0.051, 0.068, 0.007)], STATIC, dark);
  loft([cut(-0.136, 0.0195, 0.002, 0.072, 0.009), cut(-0.192, 0.0205, -0.019, 0.072, 0.009)], STATIC, rag);
}

/** A gun as `ARMS` has a thing, made larger by `GUN`, and its left hand's grip with it. */
const gun = (build, { second, ...rest }) => ({ build: () => carry(build, STATIC, [0, 0, 0], [0, 0, 0], GUN), ...(second && { second: scale(second, GUN) }), ...rest });

/** Every thing: `build` lays it down, `second` is the left hand's grip where it takes two, `side` turns it so that
    it shows its best side when it lies along z with its right side to whoever looks. `lean` is how far the right
    fist stands up from the thing's own line, in degrees (0 round a haft, 78 round a pistol's grip), and `slip`
    how far along itself the fist is moved. */
const ARMS = {
  crowbar: { build: crowbar },
  hammer: { build: hammer },
  'fire axe': { build: fireAxe, second: [0, -0.004, -0.255] },
  shovel: { build: shovel, second: [0, 0, -0.553], side: [0, 0, 90] },
  wrench: { build: wrench },
  torch: { build: handTorch },
  'bow saw': { build: bowSaw, lean: 90 },
  machete: { build: machete },
  bat: { build: nailBat, second: [0, 0, -0.150] },
  spear: { build: spear, second: [0, 0, -0.420] },
  sledge: { build: sledge, second: [0, 0, -0.300] },
  pistol: gun(pistol, { lean: 76, slip: 0.040 }),
  revolver: gun(revolver, { lean: 72, slip: 0.040 }),
  shotgun: gun(shotgun, { second: [0, 0.016, 0.410], lean: 52 }),
  'hunting rifle': gun(huntingRifle, { second: [0, 0.018, 0.235], lean: 52 }),
  'submachine gun': gun(submachineGun, { second: [0, 0.053, 0.255], lean: 74, slip: 0.042 }),
  'service rifle': gun(serviceRifle, { second: [0, 0.050, 0.315], lean: 74, slip: 0.042 }),
};

// --- The hold: hands put to things, and the arms bent to follow. ---

// A turn here is its three columns: where it takes the axes x, y and z.
const by = (m, v) => [0, 1, 2].map((r) => m[0][r] * v[0] + m[1][r] * v[1] + m[2][r] * v[2]);
const after = (a, b) => b.map((column) => by(a, column));
const back = (m) => [0, 1, 2].map((r) => m.map((column) => column[r]));
/** The degrees about x, y and z, in that order, that make the turn `m`. */
const angles = (m) => [Math.atan2(m[1][2], m[2][2]), Math.asin(-Math.min(Math.max(m[0][2], -1), 1)), Math.atan2(m[0][1], m[0][0])].map((v) => v * 180 / Math.PI);
const about = (axis, degrees) => {
  const [c, s] = [Math.cos(degrees * Math.PI / 180), Math.sin(degrees * Math.PI / 180)];
  return [[[1, 0, 0], [0, c, s], [0, -s, c]], [[c, 0, -s], [0, 1, 0], [s, 0, c]], [[c, s, 0], [-s, c, 0], [0, 0, 1]]][axis];
};
/** The turn that takes the arm of `side` (1 left, -1 right) from its rest, straight out with the palm down and the
    thumb before, to one along `way` with the thumb toward `thumb`. */
function limb(side, way, thumb) {
  const f = unit(way), t = unit(sub(thumb, scale(f, dot(thumb, f)))), up = side < 0 ? cross(f, t) : cross(t, f);
  return [scale(f, side), up, t];
}
/** Where in a fist the thing lies: along the fingers, off the palm, along the thumb, from the wrist. */
const FIST = [0.084, 0.052, 0];
const inFist = (side, [far, off, along]) => add(P(side < 0 ? 'hand_r' : 'hand_l'), [side * far, -off, along]);

/** How the thing `name` lies in the right hand at rest: `by` and `turn`, as `carry` takes them. */
function rightHand(name, fist = FIST) {
  const lean = (ARMS[name].lean ?? 0) * Math.PI / 180;
  // The hand as the thing sees it, turned about: the palm to its left, the thumb up its line.
  const turn = back(limb(-1, [0, -Math.cos(lean), Math.sin(lean)], [0, Math.sin(lean), Math.cos(lean)]));
  return { by: inFist(-1, add(fist, [0, 0, ARMS[name].slip ?? 0])), turn: angles(turn), rows: turn };
}

/** The thumb's own axes at rest, as a turn: along it, the hinge that the clips bend its joints about, and across both. */
function thumbAxes(suffix) {
  const along = unit(sub(P(`thumb_02_${suffix}`), P(`thumb_01_${suffix}`))), hinge = unit(cross([0, 0, 1], along));
  return [along, hinge, cross(along, hinge)];
}

/** The rows of `clip` at `seconds` with the arms bent so that the hands are where `hands` says. Each of its
    `right` and `left`: `turn` of the hand from its rest, `wrist` its place, `elbow` the way that sticks out,
    `curl`, how far the two joints of its fingers close, `index`, the same of its index finger alone and how far that is
    swung up off the others, and `thumbPose`, how the thumb lies, in degrees that mean the same on either hand:
    [`flex` across the palm toward the little finger, `oppose` out before the palm, `roll` about itself, which turns the way
    that it bends from across the palm to toward the fingertips, `bend` of its outer joint]. What `thumbPose` leaves out is
    straight; without it the outer joint stays as the clip has it, since the hands made before it are to keep their stance. */
function reach(clip, seconds, bends, hands) {
  const rows = pose(clip, seconds, bends), all = { ...bends };
  const turnOf = (b) => [0, 1, 2].map((c) => [0, 1, 2].map((r) => rows[b * 12 + r * 4 + c]));
  const joint = (name) => add(by(turnOf(bone[name]), P(name)), [3, 7, 11].map((k) => rows[bone[name] * 12 + k]));
  for (const [suffix, side, hand] of [['r', -1, hands.right], ['l', 1, hands.left]]) {
    if (hand === undefined) continue;
    const [shoulder, elbow, wrist] = ['upperarm', 'lowerarm', 'hand'].map((name) => joint(`${name}_${suffix}`));
    const upper = Math.hypot(...sub(elbow, shoulder)), fore = Math.hypot(...sub(wrist, elbow));
    const way = sub(hand.wrist, shoulder), far = Math.min(Math.hypot(...way), (upper + fore) * 0.998), to = unit(way);
    if (Math.hypot(...way) > upper + fore) console.log(`${hand.name}: the ${suffix} hand is ${((Math.hypot(...way) - upper - fore) * 100).toFixed(1)} cm short`);
    const out = unit(sub(hand.elbow, scale(to, dot(hand.elbow, to))));
    const near = (upper ** 2 + far ** 2 - fore ** 2) / (2 * far);
    const bent = add(shoulder, add(scale(to, near), scale(out, Math.sqrt(Math.max(upper ** 2 - near ** 2, 0)))));
    let done = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];
    const set = (name, want) => {
      const turn = after(want, back(after(done, turnOf(bone[`${name}_${suffix}`]))));
      all[`${name}_${suffix}`] = angles(turn);
      done = after(turn, done);
    };
    const thumb = hand.turn[2], [first, second] = hand.curl ?? [88, 92];
    set('upperarm', limb(side, sub(bent, shoulder), scale(out, -1)));
    set('lowerarm', limb(side, sub(add(shoulder, scale(to, far)), bent), thumb));
    set('hand', hand.turn);
    const palm = done;
    set('middle_01', after(hand.turn, about(2, -side * first)));
    set('middle_02', after(hand.turn, about(2, -side * (first + second))));
    done = palm;
    const [iFirst, iSecond, iLift = 0] = hand.index ?? [first, second];
    const indexBase = iLift ? after(hand.turn, about(1, side * iLift)) : hand.turn;
    set('index_01', after(indexBase, about(2, -side * iFirst)));
    set('index_02', after(indexBase, about(2, -side * (iFirst + iSecond))));
    done = palm;
    if (hand.thumbPose === undefined) {
      set('thumb_01', hand.turn);
      continue;
    }
    const [flex, oppose = 0, roll = 0, bend = 0] = hand.thumbPose, axes = thumbAxes(suffix);
    const bone1 = after(hand.turn, after(axes, after(about(2, -side * oppose), after(about(1, flex), about(0, side * roll)))));
    set('thumb_01', after(bone1, back(axes)));
    set('thumb_02', after(after(bone1, about(1, bend)), back(axes)));
  }
  return pose(clip, seconds, all);
}

/** A stance with `name` held: the thing's grip `at` a place, turned there by `aim` (degrees about x, y and z), both
    in the figure's own metres. `left` is the left hand, `fingers` and `thumb` the ways these point as the thing
    sees them, `off` how far its middle is from the palm; without it that arm stays as the clip has it, or as
    `other` (a hand as `reach` takes it) says. `curl`, `index` and `thumbPose` are those of `reach`, here for the right hand and
    in `left` for the left, whose `thumb` is the way the hand is turned and not how its thumb is bent. */
function held(name, { clip, seconds = 0, bends = {}, at, aim, elbow, curl, index, thumbPose, fist = FIST, left, other }) {
  const turn = after(about(2, aim[2]), after(about(1, aim[1]), about(0, aim[0]))), grip = rightHand(name, fist);
  const right = after(turn, back(grip.rows));
  const hands = { right: { name, turn: right, wrist: sub(at, by(right, sub(grip.by, P('hand_r')))), elbow, curl, index, thumbPose }, left: other };
  if (left !== undefined) {
    const own = after(turn, limb(1, left.fingers, left.thumb));
    const place = add(at, by(turn, add(ARMS[name].second ?? [0, 0, 0], left.shift ?? [0, 0, 0])));
    hands.left = { ...left, name, turn: own, wrist: sub(place, by(own, sub(inFist(1, [left.far ?? fist[0], left.off ?? fist[1], 0]), P('hand_l')))) };
  }
  return { rows: reach(clip, seconds, bends, hands), hold: () => carry(ARMS[name].build, on1('hand_r'), grip.by, grip.turn) };
}

/** Where `rows` puts the point `p` of the bone `name`. */
const carried = (rows, name, p) => [0, 4, 8].map((k) => bone[name] * 12 + k).map((r) => dot(rows.slice(r, r + 3), p) + rows[r + 3]);
/** `held`, with both hands where `opts` says. The arms of the skeleton are not quite straight at rest, which `held` takes them to
    be, so that it lets a hand miss its place by some millimetres: more than a notch is wide, and enough to part a palm from what it
    grips. Both hands are therefore sent as far to the other side. */
function seated(name, opts) {
  const { at, aim, fist = FIST, left } = opts, grip = rightHand(name, fist);
  const turn = after(about(2, aim[2]), after(about(1, aim[1]), about(0, aim[0])));
  const second = by(turn, add(ARMS[name].second ?? [0, 0, 0], left?.shift ?? [0, 0, 0]));
  const palm = left && inFist(1, [left.far ?? fist[0], left.off ?? fist[1], 0]);
  let sent = opts, found;
  for (let tries = 0; tries < 4; tries++) {
    found = held(name, sent);
    const right = sub(at, carried(found.rows, 'hand_r', grip.by));
    const other = left ? sub(add(at, second), carried(found.rows, 'hand_l', palm)) : [0, 0, 0], further = sub(other, right);
    // So far off is an arm too short, which sent further only has `held` report more than it lacks.
    if (Math.max(Math.hypot(...right), Math.hypot(...other)) > 0.02) break;
    sent = { ...sent, at: add(sent.at, right), left: left && { ...left, shift: add(sent.left.shift ?? [0, 0, 0], turn.map((axis) => dot(axis, further))) } };
  }
  return found;
}

/** The soldier's right lens on the head at rest, metres. */
const LENS = [-0.048, 1.716, 0.140];
/** The soldier's stance behind a gun aimed level, as `held` takes it: the body bent as the gun's `aimed` says, and the gun where
    its line of sight goes through the lens, `eyeRelief` metres behind its rear sight, which is `up` over its grip and `on` ahead.
    `spine` is the turn of each of the three joints of the spine, and `clavicle` that of the right shoulder, for guns whose butt it
    has to come up or forward to. */
function sighted({ eyeRelief, spine, clavicle = [0, 0, 0], neck, head }, [up, on]) {
  const clip = 'Idle_Loop', bends = { spine_01: spine, spine_02: spine, spine_03: spine, clavicle_r: clavicle, neck_01: neck, Head: head };
  const [x, y, z] = carried(pose(clip, 0, bends), 'Head', LENS);
  return { clip, bends, at: [x, y - up, z + eyeRelief - on], aim: [0, 0, 0] };
}

/** People with things in their hands: the rows of the stance (for `stance`), and what `survivorFacet` is to `hold`. */
function holds() {
  // The chest turned to its right, the left shoulder before, and the face back over the sights.
  const bladed = { spine_01: [2, -14, 0], spine_02: [4, -14, 0], spine_03: [4, -12, 0], neck_01: [6, 14, 0], Head: [4, 22, -10] };
  const torchHand = { turn: limb(1, [-0.10, 1, 0.14], [0.16, 0.16, -1]), wrist: [0.265, 1.395, 0.255], elbow: [0.45, -1, 0.1] };
  const crowbarHeld = held('crowbar', { clip: 'Idle_Torch_Loop', seconds: 0.4, at: [-0.230, 1.080, 0.290], aim: [-38, 70, 0], elbow: [-1, -0.5, -0.4], other: { name: 'torch', ...torchHand } });
  return {
    'pistol, aimed': held('pistol', {
      clip: 'Pistol_Aim_Neutral', at: [-0.075, 1.435, 0.405], aim: [0, 0, 0], elbow: [-0.7, -1, 0],
      left: { fingers: [-0.80, 0.25, 0.30], thumb: [0.2, 0.7, 0.6], shift: [0.010, -0.050, 0.035], off: 0.070, elbow: [0.5, -1, 0] },
    }),
    'shotgun, low': held('shotgun', {
      clip: 'Idle_Loop', bends: { spine_01: [2, -8, 0], spine_02: [3, -8, 0], neck_01: [0, 8, 0], Head: [0, 10, 0] }, at: [-0.170, 1.135, 0.245], aim: [15, 60, 0], elbow: [-1, -0.2, -0.8],
      left: { fingers: [-0.50, 0.25, 0.83], thumb: [0.8, 0.2, 0.5], shift: [0, 0, -0.030], off: 0.074, far: 0.092, curl: [70, 60], elbow: [0.8, -1, 0] },
    }),
    'fire axe, ready': held('fire axe', {
      clip: 'Sword_Idle', bends: { spine_01: [-8, 6, 0], neck_01: [-6, 0, 0] }, at: [-0.200, 1.100, 0.250], aim: [-60, -32, 0], elbow: [-1, -0.6, -0.3],
      left: { fingers: [0, -1, 0], thumb: [0, 0, 1], elbow: [0.8, -0.8, -0.2] },
    }),
    'torch and crowbar': {
      rows: crowbarHeld.rows,
      hold: () => {
        crowbarHeld.hold();
        // Its glass out past the little finger, as one holds it by the ear.
        carry(ARMS.torch.build, on1('hand_l'), inFist(1, FIST), [0, 180, 90]);
      },
    },
    'rifle, at the shoulder': held('hunting rifle', {
      clip: 'Idle_Loop', bends: bladed, at: [-0.095, 1.472, 0.325], aim: [0, 0, 0], elbow: [-1, -0.55, 0],
      left: { fingers: [-0.50, 0.25, 0.83], thumb: [0.8, 0.2, 0.5], shift: [0, 0, 0.050], off: 0.074, far: 0.092, curl: [70, 60], elbow: [0.35, -1, 0] },
    }),
  };
}

/** Where each hangs on the board: its grip's place and its turn there. */
const LEVEL = [0, 90, 0], HEAD_UP = [0, 90, 90], HEAD_DOWN = [0, 90, -90];
const HUNG = {
  shovel: [-1.61, 1.42, HEAD_DOWN],
  'bow saw': [-1.36, 2.03, LEVEL], crowbar: [-1.14, 1.60, LEVEL], wrench: [-1.17, 1.21, LEVEL], hammer: [-1.27, 0.87, LEVEL], torch: [-0.83, 0.83, LEVEL],
  'hunting rifle': [-0.33, 1.98, LEVEL], 'service rifle': [-0.225, 1.62, LEVEL], shotgun: [-0.24, 1.26, LEVEL], 'submachine gun': [-0.255, 0.87, LEVEL], pistol: [0.238, 0.87, LEVEL], revolver: [0.514, 0.87, LEVEL],
  sledge: [0.74, 1.57, HEAD_UP], bat: [1.02, 1.49, HEAD_UP], 'fire axe': [1.32, 1.32, HEAD_UP], spear: [1.66, 1.30, HEAD_UP], machete: [0.88, 0.84, LEVEL],
};
/** A board of old painted planks on two posts, everything hung on it, its face toward +z. */
function rack() {
  seed('rack');
  const plank = stuff(0x929487, { shift: 0.09, dirt: 0x827b68, soiled: (at) => (at[1] < 0.8 ? 0.8 : 0) }), post = timber(0x5d4c3c), peg = stuff(0x3a332c);
  const rows = 7, low = 0.54, high = 0.246;
  for (let i = 0; i < rows; i++) {
    const y = low + (i + 0.5) * high, end = () => 1.83 + 0.05 * (random() - 0.5), tilt = 0.5 * (random() - 0.5);
    // Two lengths to a row, butted now here, now there.
    const at = [0.42, -0.65, 0.88, -0.30, -1.02, 0.60, -0.08][i];
    for (const [from, to] of [[-end(), at - 0.004], [at + 0.004, end()]]) hull(moved(block([0, 0, 0], [(to - from) / 2, high / 2 - 0.005, 0.018]), [(from + to) / 2, y, -0.020 - 0.004 * random()], [0, 0, tilt]), STATIC, plank);
  }
  for (const x of [-1.40, 0, 1.40]) hull(block([x, 1.03, -0.085], [0.055, 1.35, 0.045]), STATIC, post);
  for (const x of [-1.40, 1.40]) hull(moved(block([0, 0, 0], [0.045, 0.85, 0.040]), [x, 0.45, -0.50], [32, 0, 0]), STATIC, post);
  // Where a gun's pegs are, by its own measure.
  const guns = { 'hunting rifle': [[-0.150, -0.065], [0.225, -0.004]], 'service rifle': [[-0.075, 0.027], [0.300, 0.028]], shotgun: [[-0.140, -0.062], [0.275, 0.009]], 'submachine gun': [[-0.085, 0.030], [0.265, 0.036]], pistol: [[-0.037, 0.010], [0.106, 0.014]], revolver: [[0.158, 0.038]] };
  let own = false;
  for (const [name, [x, y, turn]] of Object.entries(HUNG)) {
    const { build, side } = ARMS[name];
    // From the guns on each thing's shades are its own, so that a change to one leaves the others' alone.
    own ||= name in guns;
    if (own) seed(name);
    carry(() => carry(build, STATIC, [0, 0, 0], side), STATIC, [x, y, 0.040], turn);
  }
  // The pegs: under what lies level, and either side of what stands.
  const level = { 'bow saw': [[0.10, 0.127], [0.40, 0.097]], crowbar: [[-0.12, -0.021], [0.24, -0.018]], wrench: [[-0.14, -0.024], [0.20, -0.040]], hammer: [[-0.09, -0.026], [0.13, -0.021]], torch: [[-0.10, -0.028], [0.08, -0.025]], machete: [[-0.02, -0.030], [0.32, -0.046]] };
  for (const [name, pegs] of Object.entries(guns)) level[name] = pegs.map((at) => scale(at, GUN));
  for (const [name, pegs] of Object.entries(level)) for (const [z, y] of pegs) hull(block([HUNG[name][0] + z, HUNG[name][1] + y - 0.009, 0.030], [0.009, 0.009, 0.045]), STATIC, peg);
  for (const [name, up, out] of [['sledge', 0.399, 0.036], ['bat', 0.280, 0.038], ['fire axe', 0.396, 0.034], ['spear', 0.376, 0.030], ['shovel', 0.523, 0.040]]) for (const s of [-1, 1]) hull(block([HUNG[name][0] + s * out, HUNG[name][1] + up, 0.030], [0.009, 0.009, 0.045]), STATIC, peg);
  return finish({ height: -0.01, reach: 0.16 });
}

export function arms() {
  stance(pose('Idle_Loop', 0));
  const models = {}, show = [];
  // One after another along x, side on, each with its middle where it stands.
  let x = 0;
  for (const [name, { build, side }] of Object.entries(ARMS)) {
    seed(name);
    carry(build, STATIC, [0, 0, 0], side);
    const mesh = models[name] = finish({ height: -0.01, reach: 0.10, floor: false });
    const along = Array.from({ length: mesh.count }, (_, i) => vertices[(mesh.first + i) * 14 + 2]).sort((a, b) => a - b);
    show.push([mesh, 0, x - along[0], 0, 90, 1]);
    x += along.at(-1) - along[0] + 0.30;
  }
  Object.entries(holds()).forEach(([name, { rows, hold }], i) => {
    models[name] = survivorFacet([rows], { torch: false, hold });
    show.push([models[name], stance(rows), x + 1 + i * 2, 0, 0, 0]);
  });
  models.rack = rack();
  show.push([models.rack, 0, x + 14, 0, 0, 0]);
  return { models, show };
}
export { ARMS, carried, holds, held, rightHand, rack, seated, sighted };
