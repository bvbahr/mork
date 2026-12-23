// The look study's figures (task/look-study, never merged), built from this source alone: people, trees, rocks and
// props, as low-poly meshes in vertex colours, each face on one bone. The people are built on the bones of
// Quaternius' Universal Animation Library (CC0) and stand in poses sampled from its clips; its file is read from the
// path given and is not part of the repository.
//
//   node client/look/figures.mjs <UAL1_Standard.glb> <out.bin> [--facet] [--stage day|cave|show]
//
// Without --facet it writes round one's figures. With it, the faceted ones, at the places of the day and night
// stage, in the cavern, or all in a row to look at (`show`). The client reads <out.bin> through
// MORK_LOOK_FIGURES (client/src/look.c, `load_figures`).
import { readFileSync, writeFileSync } from 'node:fs';
import { parseArgs } from 'node:util';

const { values: options, positionals: [glbPath, outPath] } = parseArgs({
  allowPositionals: true,
  options: { facet: { type: 'boolean' }, stage: { type: 'string', default: 'day' } },
});

// --- The library's skeleton and clips. ---

const file = readFileSync(glbPath);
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

// --- Meshes. ---

const linear = (hex) => [16, 8, 0].map((shift) => ((hex >> shift & 255) / 255) ** 2.2);
const CLOTH = 7, SKIN = 8, STONE = 2;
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

/** Triangles of `points` ({ p, bones }), outward from `middle`, in `colour`; `round` shades them smoothly. */
function surface(triangles, colour, layer, round) {
  const normals = new Map();
  const oriented = triangles.map(({ corners, middle }) => {
    let [a, b, c] = corners;
    let n = cross(sub(b.p, a.p), sub(c.p, a.p));
    if (dot(n, sub(scale(add(add(a.p, b.p), c.p), 1 / 3), middle)) < 0) {
      [b, c] = [c, b];
      n = scale(n, -1);
    }
    for (const at of [a, b, c]) normals.set(at, add(normals.get(at) ?? [0, 0, 0], n));
    return { corners: [a, b, c], n };
  });
  for (const { corners, n } of oriented) {
    if (Math.hypot(...n) < 1e-9) continue;
    for (const at of corners) {
      const normal = unit(add(scale(unit(n), 1 - round), scale(unit(normals.get(at)), round)));
      vertices.push(...at.p, ...normal, ...(at.colour ?? colour), layer, ...at.bones, 0);
    }
  }
}

/** The end of a piece past its joint, so that a bend leaves no gap: `joint` moved along `way`, narrowed. */
function knob(joint, way) {
  const reach = 0.6 * Math.min(Math.hypot(...joint.u), Math.hypot(...joint.v));
  return { ...joint, at: add(joint.at, scale(unit(way), reach)), u: scale(joint.u, 0.72), v: scale(joint.v, 0.72) };
}

/** Tubes through `rings`: { at, u, v, bones: [a, b, share of a], colour? }, u and v its half axes. Each
    piece hangs on one bone, as mork draws its mobs: where the bone with the larger share changes, one
    piece ends and the next begins, a little into each other. */
function tube(rings, ...rest) {
  const main = ({ bones: [a, b, share] }) => share >= 0.5 ? a : b;
  const mixed = ({ bones: [a, b, share] }) => a !== b && share < 1;
  const piece = (own, id) => closed(own.map((ring) => ({ ...ring, bones: [id, id, 1] })), ...rest);
  let own = [rings[0]];
  for (let r = 1; r < rings.length; r++) {
    const before = rings[r - 1], after = rings[r];
    if (main(before) === main(after)) {
      own.push(after);
      continue;
    }
    const way = sub(after.at, before.at);
    const joint = mixed(before) ? before : mixed(after) ? after : {
      ...before,
      ...Object.fromEntries(['at', 'u', 'v'].map((key) => [key, scale(add(before[key], after[key]), 0.5)])),
    };
    piece([...own, ...(joint === before ? [] : [joint]), knob(joint, way)], main(before));
    own = [knob(joint, scale(way, -1)), joint, ...(joint === after ? [] : [after])];
  }
  piece(own, main(rings.at(-1)));
}

function closed(rings, sides, colour, layer = CLOTH, round = 0.75, turn = 0.5) {
  const points = rings.map(({ at, u, v, bones, colour: own }) =>
    Array.from({ length: sides }, (_, k) => {
      const angle = (k + turn) / sides * 2 * Math.PI;
      return { p: add(at, add(scale(u, Math.cos(angle)), scale(v, Math.sin(angle)))), bones, colour: own };
    }));
  const triangles = [];
  for (let r = 0; r + 1 < rings.length; r++) {
    const middle = scale(add(rings[r].at, rings[r + 1].at), 0.5);
    for (let k = 0; k < sides; k++) {
      const a = points[r][k], b = points[r][(k + 1) % sides], c = points[r + 1][k], d = points[r + 1][(k + 1) % sides];
      triangles.push({ corners: [a, b, d], middle }, { corners: [a, d, c], middle });
    }
  }
  const caps = [];
  for (const [r, other] of [[0, 1], [rings.length - 1, rings.length - 2]]) {
    const ends = points[r].map((q) => ({ ...q }));
    for (let k = 1; k + 1 < sides; k++) caps.push({ corners: [ends[0], ends[k], ends[k + 1]], middle: rings[other].at });
  }
  surface(triangles, colour, layer, round);
  surface(caps, colour, layer, 0);
}

const on = (a, b = a, share = 1) => [bone[a], bone[b], share];
/** A level ring at `at`, `wide` across x and `deep` along z. */
const level = (at, wide, deep, bones, colour) => ({ at, u: [wide, 0, 0], v: [0, 0, deep], bones, colour });
const box = (at, half, bones, colour, layer = CLOTH) =>
  tube([-1, 1].map((end) => ({
    at: add(at, [0, end * half[1], 0]),
    u: [half[0] * Math.SQRT2, 0, 0], v: [0, 0, half[2] * Math.SQRT2], bones,
  })), 4, colour, layer, 0);

/** A person of `c`'s colours: broad hands, boots and coat, so that the outline reads far away. */
function person(c, { hood, pack, torn }) {
  const first = vertices.length / 14;
  const z = -0.03;
  // The coat: from its skirt up over the chest to the collar.
  tube([
    level([0, 0.70, z], torn ? 0.19 : 0.235, torn ? 0.15 : 0.19, on('pelvis'), c.hem),
    level([0, 0.80, z], 0.205, 0.165, on('pelvis'), c.hem),
    level([0, 0.97, z], 0.175, 0.135, on('pelvis', 'spine_01', 0.6)),
    level([0, 1.10, z], 0.170, 0.130, on('spine_01', 'spine_02', 0.5)),
    level([0, 1.27, z + 0.01], 0.205, 0.150, on('spine_02', 'spine_03', 0.5)),
    level([0, 1.40, z], 0.215, 0.145, on('spine_03')),
    level([0, 1.48, z], 0.135, 0.105, on('spine_03')),
    level([0, 1.52, z], 0.075, 0.075, on('spine_03', 'neck_01', 0.4)),
  ], 8, c.coat);
  tube([
    level([0, 0.945, z], 0.192, 0.152, on('pelvis')),
    level([0, 1.000, z], 0.188, 0.148, on('pelvis', 'spine_01', 0.6)),
  ], 8, c.belt, SKIN);
  box([0, 0.973, z + 0.145], [0.030, 0.028, 0.014], on('pelvis'), c.metal, 5);
  // The head: a jaw, a brow that shades the eyes, a nose.
  tube([
    level([0, 1.47, -0.010], 0.062, 0.062, on('neck_01')),
    level([0, 1.57, 0.004], 0.060, 0.062, on('neck_01', 'Head', 0.4)),
  ], 7, c.skin, SKIN);
  tube([
    level([0, 1.560, 0.035], 0.050, 0.055, on('Head'), c.beard),
    level([0, 1.590, 0.025], 0.076, 0.090, on('Head'), c.beard),
    level([0, 1.640, 0.018], 0.088, 0.104, on('Head')),
    level([0, 1.700, 0.012], 0.092, 0.104, on('Head')),
    level([0, 1.775, 0.004], 0.090, 0.106, on('Head')),
    level([0, 1.830, -0.004], 0.056, 0.070, on('Head')),
  ], 8, c.skin, SKIN);
  tube([
    { at: [0, 1.705, 0.108], u: [0.010, 0, 0], v: [0, 0.008, 0], bones: on('Head') },
    { at: [0, 1.665, 0.140], u: [0.020, 0, 0], v: [0, 0.014, 0], bones: on('Head') },
    { at: [0, 1.655, 0.100], u: [0.022, 0, 0], v: [0, 0.014, 0], bones: on('Head') },
  ], 4, c.skin, SKIN, 0);
  for (const side of [-1, 1]) {
    box([side * 0.036, 1.697, 0.103], [0.014, 0.009, 0.008], on('Head'), c.eye, 5);
    box([side * 0.038, 1.720, 0.106], [0.024, 0.008, 0.012], on('Head'), c.beard, SKIN);
  }
  if (hood) {
    // A wool cap turned up at its rim, and a scarf round the neck.
    tube([
      level([0, 1.725, 0.002], 0.104, 0.118, on('Head'), c.scarf),
      level([0, 1.768, 0.000], 0.106, 0.120, on('Head'), c.scarf),
      level([0, 1.772, 0.000], 0.099, 0.113, on('Head')),
      level([0, 1.840, -0.010], 0.080, 0.092, on('Head')),
      level([0, 1.885, -0.020], 0.034, 0.040, on('Head')),
    ], 8, c.cap);
    tube([
      level([0, 1.470, -0.015], 0.125, 0.120, on('spine_03', 'neck_01', 0.7)),
      level([0, 1.515, 0.000], 0.118, 0.122, on('neck_01')),
      level([0, 1.565, -0.004], 0.088, 0.092, on('neck_01')),
    ], 8, c.scarf);
  } else {
    tube([
      level([0, 1.745, -0.012], 0.097, 0.100, on('Head')),
      level([0, 1.815, -0.012], 0.084, 0.088, on('Head')),
      level([0, 1.850, -0.012], 0.040, 0.044, on('Head')),
    ], 7, c.beard, SKIN);
  }
  if (pack) {
    box([0, 1.26, -0.245], [0.135, 0.175, 0.075], on('spine_02', 'spine_03', 0.5), c.pack, SKIN);
    tube([
      { at: [-0.175, 1.475, -0.235], u: [0, 0.055, 0], v: [0, 0, 0.055], bones: on('spine_03') },
      { at: [0.175, 1.475, -0.235], u: [0, 0.055, 0], v: [0, 0, 0.055], bones: on('spine_03') },
    ], 7, c.roll);
    for (const side of [-1, 1]) box([side * 0.115, 1.33, 0.105], [0.020, 0.150, 0.014], on('spine_03'), c.belt, SKIN);
  }
  if (hood) {
    // The torch lies along the grip, across the palm; a layer below 0 burns: its colour is drawn as it is.
    const grip = add(P('hand_l'), [0.085, -0.045, 0]);
    const across = (z, wide, colour) => ({ at: add(grip, [0, 0, z]), u: [wide, 0, 0], v: [0, wide, 0], bones: on('hand_l'), colour });
    tube([across(-0.16, 0.016), across(0.10, 0.018), across(0.34, 0.022)], 6, linear(0x5b4636), SKIN);
    tube([across(0.28, 0.032), across(0.33, 0.038), across(0.40, 0.034)], 6, linear(0x2c241d), SKIN);
    tube([
      across(0.37, 0.034, [1, 0.42, 0.10]), across(0.43, 0.052, [1, 0.60, 0.20]),
      across(0.51, 0.036, [1, 0.78, 0.38]), across(0.62, 0.004, [1, 0.62, 0.22]),
    ], 6, [1, 0.6, 0.2], -1);
  }
  for (const [side, s] of [['l', 1], ['r', -1]]) {
    const bare = torn && side === 'r';
    const [shoulder, elbow, wrist] = ['upperarm', 'lowerarm', 'hand'].map((name) => P(`${name}_${side}`));
    const ring = (at, high, deep, bones, colour) => ({ at, u: [0, high, 0], v: [0, 0, deep], bones, colour });
    const sleeve = bare ? c.skin : undefined;
    tube([
      ring(add(shoulder, [-0.05 * s, -0.005, 0.02]), 0.072, 0.082, on('spine_03', `upperarm_${side}`, 0.6)),
      ring(add(shoulder, [0.03 * s, 0, 0.01]), 0.078, 0.078, on(`upperarm_${side}`)),
      ring(add(shoulder, [0.15 * s, 0, 0]), 0.064, 0.064, on(`upperarm_${side}`)),
      ring(elbow, 0.056, 0.056, on(`upperarm_${side}`, `lowerarm_${side}`, 0.5), sleeve),
      ring(add(elbow, [0.10 * s, 0, 0]), bare ? 0.044 : 0.056, bare ? 0.044 : 0.056, on(`lowerarm_${side}`), sleeve),
      ring(add(wrist, [-0.03 * s, 0, 0]), bare ? 0.032 : 0.050, bare ? 0.032 : 0.050, on(`lowerarm_${side}`), sleeve),
    ], 7, c.coat);
    // A mitten of a hand, its fingers one shape on the middle finger's bones.
    tube([
      ring(add(wrist, [-0.045 * s, 0, 0]), 0.036, 0.042, on(`lowerarm_${side}`)),
      ring(add(wrist, [0.030 * s, 0, 0.006]), 0.030, 0.052, on(`hand_${side}`)),
      ring(add(wrist, [0.095 * s, 0, 0.006]), 0.027, 0.054, on(`hand_${side}`)),
      ring(add(wrist, [0.140 * s, 0, 0.004]), 0.022, 0.046, on(`middle_01_${side}`)),
      ring(add(wrist, [0.180 * s, 0, 0.000]), 0.014, 0.034, on(`middle_02_${side}`)),
    ], 6, c.glove, SKIN);
    tube([
      ring(add(wrist, [0.030 * s, 0, 0.048]), 0.018, 0.016, on(`hand_${side}`)),
      ring(add(wrist, [0.085 * s, -0.008, 0.078]), 0.013, 0.012, on(`hand_${side}`)),
    ], 5, c.glove, SKIN);
    const [hip, knee, ankle] = ['thigh', 'calf', 'foot'].map((name) => P(`${name}_${side}`));
    tube([
      level(add(hip, [0.004 * s, -0.02, z]), 0.098, 0.112, on('pelvis', `thigh_${side}`, 0.4)),
      level(add(hip, [0.006 * s, -0.16, z + 0.01]), 0.094, 0.104, on(`thigh_${side}`)),
      level(add(knee, [0, 0.05, 0.004]), 0.070, 0.076, on(`thigh_${side}`, `calf_${side}`, 0.7)),
      level(add(knee, [0, -0.06, 0]), 0.066, 0.072, on(`calf_${side}`)),
      level(add(knee, [0, -0.16, -0.010]), 0.072, 0.078, on(`calf_${side}`)),
    ], 7, c.legs);
    tube([
      level(add(knee, [0, -0.115, -0.010]), 0.086, 0.092, on(`calf_${side}`), c.fur),
      level(add(knee, [0, -0.175, -0.012]), 0.086, 0.092, on(`calf_${side}`), c.fur),
      level(add(knee, [0, -0.185, -0.012]), 0.074, 0.080, on(`calf_${side}`)),
      level(add(ankle, [0, 0.04, 0.004]), 0.056, 0.066, on(`calf_${side}`, `foot_${side}`, 0.4)),
      level(add(ankle, [0, -0.03, 0.020]), 0.060, 0.088, on(`foot_${side}`)),
      level(add(ankle, [0, -0.10, 0.024]), 0.062, 0.098, on(`foot_${side}`)),
    ], 7, c.boots, SKIN);
    const toe = P(`ball_${side}`);
    tube([
      { at: add(toe, [0, 0.040, -0.09]), u: [0.056, 0, 0], v: [0, 0.052, 0], bones: on(`foot_${side}`) },
      { at: add(toe, [0, 0.030, 0.00]), u: [0.062, 0, 0], v: [0, 0.044, 0], bones: on(`foot_${side}`, `ball_${side}`, 0.5) },
      { at: add(toe, [0, 0.018, 0.07]), u: [0.046, 0, 0], v: [0, 0.032, 0], bones: on(`ball_${side}`) },
    ], 7, c.boots, SKIN);
  }
  return { first, count: vertices.length / 14 - first, height: 1.85 };
}

const STILL = [STATIC, STATIC, 1];

function pine(tall) {
  const first = vertices.length / 14;
  const lean = [(random() - 0.5) * 0.5, 0, (random() - 0.5) * 0.5];
  const at = (share) => add([0, tall * share, 0], scale(lean, share));
  tube([[-0.05, 0.26], [0.04, 0.17], [0.5, 0.11], [0.98, 0.03]].map(([share, wide]) => level(at(share), wide, wide, STILL)),
    6, linear(0x5b4636), SKIN);
  // Boughs in tiers: each a skirt of spikes that hangs outward, darker below.
  const tiers = 7;
  for (let t = 0; t < tiers; t++) {
    const share = 0.24 + 0.72 * t / tiers;
    const wide = tall * 0.235 * (1 - t / (tiers + 0.6)) * (0.85 + 0.3 * random());
    const spikes = 7;
    const shade = 0.75 + 0.5 * t / tiers;
    const top = { p: at(share + 0.17), bones: STILL, colour: scale(linear(0x5d7a45), shade) };
    const turn = random() * 6.28;
    const triangles = [];
    const edge = Array.from({ length: spikes * 2 }, (_, k) => {
      const angle = turn + k / (spikes * 2) * 2 * Math.PI;
      const out = wide * (k % 2 === 0 ? 1 + 0.3 * random() : 0.58);
      return {
        p: add(at(share), [Math.cos(angle) * out, k % 2 === 0 ? -tall * 0.035 : tall * 0.02, Math.sin(angle) * out]),
        bones: STILL, colour: scale(linear(k % 2 === 0 ? 0x4c6b3a : 0x2f4a2b), shade),
      };
    });
    const under = { p: at(share + 0.05), bones: STILL, colour: linear(0x1f3020) };
    for (let k = 0; k < edge.length; k++) {
      const next = edge[(k + 1) % edge.length];
      triangles.push({ corners: [edge[k], next, top], middle: at(share - 0.05) });
      triangles.push({ corners: [{ ...edge[k], colour: under.colour }, { ...next, colour: under.colour }, under], middle: at(share + 0.3) });
    }
    surface(triangles, linear(0x4c6b3a), SKIN, 0.35);
  }
  return { first, count: vertices.length / 14 - first, height: -tall };
}

function rock(size) {
  const first = vertices.length / 14;
  const rings = [[-0.35, 0.95], [0.15, 1.05], [0.55, 0.75], [0.8, 0.32]];
  const skew = [random() * 0.5, random() * 0.5];
  tube(rings.map(([y, wide]) => ({
    at: [size * y * skew[0], size * y * 0.8, size * y * skew[1]],
    u: [size * wide * (0.85 + 0.3 * random()), size * 0.12 * (random() - 0.5), 0],
    v: [0, size * 0.12 * (random() - 0.5), size * wide * (0.7 + 0.3 * random())], bones: STILL,
  })), 7, linear(0x8b8880), STONE, 0.1, random());
  return { first, count: vertices.length / 14 - first, height: -0.01 };
}

/** Round one's figures, poses and places. */
function roundOne() {
  const survivor = person({
    coat: linear(0x5d6f7d), hem: linear(0x485661), belt: linear(0x4a3324), metal: linear(0xb09a62), skin: linear(0xc99a7a),
    beard: linear(0x5e3a22), eye: linear(0x201812), cap: linear(0x7c3a2c), scarf: linear(0xa8894f), pack: linear(0x6e4f35),
    roll: linear(0x8a8468), glove: linear(0x4d3a2a), legs: linear(0x4b4a55), boots: linear(0x3f2e23), fur: linear(0x9a8b74),
  }, { hood: true, pack: true, torn: false });
  const zombie = person({
    coat: linear(0x6b6a62), hem: linear(0x4c463d), belt: linear(0x33291f), metal: linear(0x5c5648), skin: linear(0x9b9c88),
    beard: linear(0x39402f), eye: linear(0xd8c46a), cap: linear(0x39402f), scarf: linear(0x5a2a22), pack: linear(0x4d3a2a),
    roll: linear(0x4d3a2a), glove: linear(0x8b8c78), legs: linear(0x3f4550), boots: linear(0x2f261f), fur: linear(0x3f4550),
  }, { hood: false, pack: false, torn: true });
  const pines = [6.5, 8.5, 10.5].map(pine);
  const rocks = [0.5, 0.9, 1.4].map(rock);

  const poses = [pose('Idle_Torch_Loop', 0.4), pose('Walk_Loop', 0.28), pose('Jog_Fwd_Loop', 0.2)];

  /** Places in the world's metres: x, z, the way it faces, and how far it is sunk or lifted. */
  const placed = [
    [survivor, 0, 52.35, 189.4, -35, 0],
    [zombie, 1, 51.4, 185.6, 20, 0],
    [zombie, 1, 60, 176, -140, 0],
    [survivor, 2, 40, 196, 40, 0],
    [pines[2], 0, 45.2, 184.5, 20, -0.2], [pines[1], 0, 42.6, 187.5, 70, -0.2], [pines[0], 0, 58.8, 184.2, 130, -0.2],
    [pines[2], 0, 61.5, 180.2, 200, -0.2], [pines[1], 0, 65, 184.6, 10, -0.2], [pines[1], 0, 38.5, 178, 300, -0.2],
    [pines[2], 0, 35, 184, 240, -0.2], [pines[0], 0, 37.5, 191.5, 90, -0.2], [pines[2], 0, 68.5, 174, 15, -0.2],
    [pines[1], 0, 62, 168, 80, -0.2], [pines[2], 0, 70, 162, 160, -0.2], [pines[0], 0, 76, 170, 250, -0.2],
    [pines[2], 0, 78, 156, 30, -0.2], [pines[1], 0, 30, 172, 60, -0.2], [pines[2], 0, 33, 164, 140, -0.2],
    [rocks[1], 0, 47.6, 188.6, 30, 0], [rocks[0], 0, 48.7, 188.9, 100, 0], [rocks[2], 0, 57.6, 187.2, 200, 0],
    [rocks[2], 0, 40.8, 183.4, 20, 0], [rocks[0], 0, 55.0, 190.6, 60, 0],
  ];
  return { models: { survivor, zombie, pine: pines[0], rock: rocks[0] }, poses, placed };
}

// --- Round two: the faceted figures. ---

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

function facet(points, bone, colour, layer = 0, thin = true) {
  const n = facing(points);
  if (Math.hypot(...n) > 1e-7) facets.push({ points, n: unit(n), colour, bone, layer, thin });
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

/** Ends a model: leaves out the faces that lie inside its other parts in all of `stances`, darkens each by
    what stands close over it (in the stance where that is least), and writes it. */
function finish({ height, reach = 0.4, dark = 0.55, stances = [undefined], floor = true }) {
  const first = vertices.length / 14;
  const RAYS = 32;
  const rays = Array.from({ length: RAYS }, (_, i) => {
    const up = Math.sqrt(1 - (i + 0.5) / RAYS), angle = i * 2.39996, out = Math.sqrt(1 - up * up);
    return [Math.cos(angle) * out, Math.sin(angle) * out, up];
  });
  const PROBES = [[0.31, 0.92, 0.24], [-0.83, 0.11, 0.55], [0.72, -0.35, 0.60], [0.13, -0.47, -0.87], [-0.42, 0.63, -0.65]].map(unit);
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
  facets.forEach(({ points, n, colour, bone: b, layer }, i) => {
    if (!seen[i]) return;
    const c = layer < 0 ? colour : scale(colour, 1 - dark * (1 - open[i]));
    for (let k = 1; k + 1 < points.length; k++) {
      if (Math.hypot(...facing([points[0], points[k], points[k + 1]])) < 1e-8) continue;
      for (const p of [points[0], points[k], points[k + 1]]) vertices.push(...p, ...n, ...c, layer, b, b, 1, 0);
    }
  });
  facets = [];
  return { first, count: vertices.length / 14 - first, height };
}

/** A boot, heavy at the toe, on a thick sole. */
function boot(s, side, upper, sole, trim, x = 0.102 * s) {
  const foot = on1(`foot_${side}`), ball = on1(`ball_${side}`), calf = on1(`calf_${side}`);
  const at = (points) => points.map(([a, y, z]) => [x + a, y, z]);
  loft([band('y', [x, 0.385, -0.018], 0.092, 0.092), band('y', [x, 0.25, -0.022], 0.092, 0.086), band('y', [x, 0.13, -0.03], 0.090, 0.080), band('y', [x, 0.075, -0.03], 0.060, 0.055)], calf, upper);
  // The foot's upper: heel, instep and the vamp down to the toe.
  hull(at(both([0.054, 0.185, -0.104], [0.058, 0.200, 0.034], [0.078, 0.110, -0.122], [0.082, 0.040, -0.124], [0.090, 0.040, 0.125], [0.074, 0.122, 0.098], [0.046, 0.148, 0.088])), foot, upper);
  hull(at(both([0.090, 0.038, 0.090], [0.074, 0.120, 0.085], [0.044, 0.142, 0.085], [0.088, 0.038, 0.205], [0.068, 0.102, 0.198], [0.056, 0.038, 0.258], [0.042, 0.088, 0.246])), ball, trim);
  hull(at(both([0.086, 0.046, -0.130], [0.096, 0.046, 0.122], [0.080, 0.014, -0.128], [0.090, 0.004, 0.120])), foot, sole);
  hull(at(both([0.096, 0.046, 0.090], [0.094, 0.046, 0.210], [0.060, 0.046, 0.270], [0.090, 0.004, 0.090], [0.086, 0.004, 0.205], [0.054, 0.012, 0.260])), ball, sole);
}

function survivorFacet(stances, { torch }) {
  seed('survivor');
  const muddy = toward(1, 0.62, 0.05);
  const coat = stuff(0x646964, { soiled: (at) => (Math.abs(at[0]) > 0.3 ? 0.5 * toward(0, 0.5, 0.72)(at) : 0.75 * toward(1, 0.93, 0.76)(at)) });
  const yoke = stuff(0x75644e), lining = stuff(0x2c2823), belt = stuff(0x3b2d23), metal = stuff(0x8d8468, { shift: 0.05 });
  const legs = stuff(0x4c4842, { soiled: (at) => 0.7 * muddy(at) }), patch = stuff(0x6a5d4a);
  const leather = stuff(0x46362a, { dirt: 0x5d5140, soiled: toward(1, 0.17, 0.03) }), sole = stuff(0x2a2521, { dirt: 0x5d5140, soiled: () => 0.5 });
  const glove = stuff(0x5a4532, { dirt: 0x33291f, soiled: toward(0, 0.80, 1.0) }), wool = stuff(0x8e8470), scarf = stuff(0x74594b);
  const skin = stuff(0xad8f79, { shift: 0.05 }), stubble = stuff(0x7b6757, { shift: 0.05 }), brow = stuff(0x4a372a), eye = stuff(0x1b1613);
  const canvas = stuff(0x5b4d3d), fur = stuff(0x958770, { shift: 0.16 }), sack = stuff(0x5e5742), sackDark = stuff(0x453f32), roll = stuff(0x7c7460);
  const [pelvis, waist, chest, neck, head] = ['pelvis', 'spine_01', 'spine_03', 'neck_01', 'Head'].map(on1);

  // The jacket: blouse over the belt, chest wide and flat before, a yoke of canvas on the shoulders.
  loft([girth(1.13, 0.168, 0.140, -0.160), girth(1.175, 0.192, 0.168, -0.176), girth(1.325, 0.216, 0.196, -0.180), girth(1.435, 0.222, 0.150, -0.168), girth(1.520, 0.110, 0.085, -0.120)],
    chest, [coat, coat, coat, yoke]);
  loft([girth(0.94, 0.160, 0.135, -0.150), girth(1.21, 0.168, 0.150, -0.156)], waist, coat);
  loft([girth(1.005, 0.172, 0.146, -0.158), girth([0.90, 0.875, 0.905, 0.88, 0.90, 0.87, 0.91, 0.885], 0.200, 0.180, -0.184), girth([0.785, 0.80, 0.79, 0.775, 0.785, 0.80, 0.79, 0.775], 0.226, 0.204, -0.214)],
    pelvis, coat, { ends: [0, 0.10], inside: lining });
  loft([girth(0.972, 0.187, 0.162, -0.172), girth(1.026, 0.183, 0.158, -0.168)], pelvis, belt);
  hull(block([-0.004, 0.999, 0.162], [0.036, 0.031, 0.012]), pelvis, metal);
  // The storm flap down its front, off the middle, and the pockets.
  const strip = (y, z, x = 0.018, w = 0.030, d = 0.014) => [[x - w, y, z + d], [x + w, y, z + d], [x + w, y, z - 0.02], [x - w, y, z - 0.02]];
  loft([strip(1.17, 0.163), strip(1.325, 0.196), strip(1.435, 0.150)], chest, coat);
  loft([strip(0.965, 0.155), strip(0.80, 0.200)], pelvis, coat);
  hull(moved(block([0, 0, 0], [0.052, 0.046, 0.020]), [-0.150, 0.862, 0.150], [8, -42, 0]), pelvis, yoke);
  hull(moved(block([0, 0, 0], [0.044, 0.058, 0.034]), [0.190, 0.935, 0.095], [4, 58, 0]), pelvis, belt);
  // The scarf, wound twice and slack, one end down the chest.
  loft([girth(1.455, 0.140, 0.125, -0.110), girth([1.495, 1.515, 1.53, 1.515, 1.53, 1.52, 1.53, 1.505], 0.150, 0.152, -0.122), girth([1.555, 1.55, 1.57, 1.585, 1.58, 1.59, 1.575, 1.56], 0.122, 0.142, -0.104), girth(1.60, 0.084, 0.088, -0.076)], neck, scarf);
  loft([[[-0.075, 1.50, 0.150], [-0.018, 1.50, 0.158], [-0.018, 1.49, 0.11], [-0.075, 1.49, 0.11]], [[-0.100, 1.345, 0.218], [-0.030, 1.335, 0.222], [-0.030, 1.335, 0.19], [-0.100, 1.345, 0.186]], [[-0.092, 1.245, 0.204], [-0.044, 1.215, 0.200], [-0.044, 1.215, 0.18], [-0.092, 1.245, 0.18]]], chest, scarf);

  // The head: a slab of a brow, wide cheekbones, a heavy jaw with some days' beard.
  hull(both([0.086, 1.80, 0.070], [0.086, 1.80, -0.090], [0.098, 1.69, -0.010], [0.090, 1.66, -0.090], [0.060, 1.600, -0.080], [0.060, 1.60, 0.03]), head, skin);
  hull(both([0.070, 1.775, 0.100], [0.102, 1.735, 0.045], [0.097, 1.690, 0.074], [0.100, 1.665, 0.000], [0.052, 1.626, 0.110], [0.080, 1.620, 0.040], [0.064, 1.740, 0.101]), head, skin);
  hull(both([0.056, 1.650, 0.106], [0.024, 1.652, 0.119], [0.094, 1.652, 0.030], [0.090, 1.660, -0.015], [0.040, 1.560, 0.118], [0.026, 1.556, 0.108], [0.080, 1.590, 0.050], [0.074, 1.604, -0.015], [0.044, 1.596, 0.127]), head, stubble);
  hull(both([0.090, 1.768, 0.092], [0.030, 1.764, 0.118], [0.094, 1.736, 0.090], [0.026, 1.727, 0.127], [0.080, 1.728, 0.098]), head, skin);
  hull(both([0, 1.738, 0.120], [0.015, 1.735, 0.105], [0.028, 1.662, 0.106], [0.020, 1.654, 0.118], [0.013, 1.668, 0.156], [0.010, 1.655, 0.148]), head, skin);
  hull(block([0.003, 1.618, 0.118], [0.027, 0.0040, 0.008]), head, eye);
  for (const s of [-1, 1]) {
    hull(moved(block([0, 0, 0], [0.021, 0.0105, 0.006]), [0.044 * s, 1.713, 0.103], [0, 0, 6 * s]), head, eye);
    hull(moved(block([0, 0, 0], [0.031, 0.0085, 0.010]), [0.055 * s, 1.739, 0.112], [0, 16 * s, 8 * s]), head, brow);
  }
  // The cap: canvas over fur, its flaps down and one of them loose.
  loft([girth(1.768, 0.120, 0.112, -0.128), girth([1.852, 1.845, 1.85, 1.855, 1.855, 1.85, 1.845, 1.852], 0.126, 0.120, -0.136), girth(1.922, 0.078, 0.060, -0.092, [0.006, -0.012])], head, canvas);
  hull(both([0.094, 1.764, 0.100], [0.066, 1.764, 0.134], [0.104, 1.852, 0.108], [0.070, 1.866, 0.146], [0.062, 1.780, 0.150]), head, fur);
  for (const [s, out] of [[-1, 0], [1, 13]]) {
    const flap = [[0, 0.02, -0.070], [0, 0.02, 0.052], [0.030, 0.01, -0.064], [0.030, 0.01, 0.044], [0.036, -0.10, -0.060], [0.036, -0.10, 0.036], [0, -0.12, -0.062], [0, -0.12, 0.040], [0.006, -0.190, -0.030], [0.026, -0.182, -0.028], [0.006, -0.186, 0.018], [0.026, -0.180, 0.014]];
    hull(moved(flap.map(([x, y, z]) => [x * s, y, z]), [0.102 * s, 1.80, 0], [0, 0, out * s]), head, fur);
  }
  hull(both([0.088, 1.80, -0.105], [0.080, 1.80, -0.148], [0.082, 1.645, -0.100], [0.066, 1.640, -0.138]), head, fur);

  // The pack, wider below, its lid strapped, a bedroll across the top and a crowbar down one side.
  hull(both([0.170, 1.06, -0.150], [0.150, 1.02, -0.330], [0.185, 1.12, -0.350], [0.185, 1.12, -0.150], [0.150, 1.46, -0.150], [0.140, 1.44, -0.335], [0.185, 1.16, -0.375], [0.120, 1.07, -0.385]), chest, sack);
  hull(both([0.158, 1.475, -0.145], [0.160, 1.405, -0.150], [0.148, 1.485, -0.330], [0.156, 1.385, -0.372], [0.120, 1.375, -0.392], [0.110, 1.50, -0.240]), chest, sackDark);
  hull(moved(block([0, 0, 0], [0.085, 0.085, 0.040]), [0.015, 1.215, -0.385], [-6, 0, 0]), chest, sackDark);
  for (const s of [-1, 1]) hull(block([0.085 * s, 1.30, -0.374], [0.014, 0.135, 0.016]), chest, belt);
  loft([-0.262, -0.250, 0.235, 0.268].map((x, i) => band('x', [x, 1.555 + (i > 1 ? 0.012 : 0), -0.235], i % 3 ? 0.078 : 0.052, i % 3 ? 0.078 : 0.052)), chest, roll);
  for (const x of [-0.13, 0.13]) loft([band('x', [x - 0.016, 1.558, -0.235], 0.085, 0.085), band('x', [x + 0.016, 1.558, -0.235], 0.085, 0.085)], chest, belt);
  const iron = stuff(0x5a4238, { shift: 0.2 });
  hull(moved(block([0, 0, 0], [0.014, 0.33, 0.014]), [-0.205, 1.33, -0.30], [0, 0, 5]), chest, iron);
  hull(moved(block([0, 0, 0], [0.014, 0.014, 0.055]), [-0.234, 1.655, -0.262], [24, 0, 5]), chest, iron);
  for (const s of [-1, 1]) {
    const strap = [[0.112, 1.44, -0.160, 0], [0.116, 1.535, -0.040, 0], [0.122, 1.448, 0.148, 1], [0.128, 1.325, 0.196, 1], [0.160, 1.150, 0.110, 1]];
    loft(strap.map(([x, y, z, front], i) => {
      const w = 0.026, t = 0.016;
      const n = i === 0 ? [0, 0, -1] : i === 1 ? [0, 1, 0] : [0, 0.12, 1];
      return [[x - w, y, z], [x + w, y, z - front * 0.012], add([x + w, y, z - front * 0.012], scale(n, t)), add([x - w, y, z], scale(n, t))].map(([a, ...rest]) => [a * s, ...rest]);
    }), chest, belt);
  }

  if (torch) {
    const grip = add(P('hand_l'), [0.095, -0.050, 0.005]), hand = on1('hand_l');
    const stick = (z, wide, sides = 5, x = 0, y = 0) => Array.from({ length: sides }, (_, k) => {
      const angle = k / sides * 2 * Math.PI;
      return add(grip, [Math.cos(angle) * wide + x, Math.sin(angle) * wide + y, z]);
    });
    loft([stick(-0.20, 0.025), stick(0.08, 0.022, 5, 0.005), stick(0.34, 0.027)], hand, stuff(0x5b4838));
    loft([stick(0.22, 0.032), stick(0.255, 0.054), stick(0.36, 0.060), stick(0.42, 0.040)], hand, stuff(0x2f2822, { shift: 0.25 }));
    const burning = (...colours) => { let i = 0; return () => colours[i++ % colours.length]; };
    loft([stick(0.36, 0.044), stick(0.43, 0.074, 5, 0.004), stick(0.54, 0.052, 5, -0.010, 0.006), stick(0.71, 0.002, 5, 0.012, 0.010)], hand,
      [burning([1, 0.30, 0.05], [1, 0.36, 0.07]), burning([1, 0.48, 0.11], [1, 0.58, 0.17], [1, 0.42, 0.09]), burning([1, 0.70, 0.26], [1, 0.80, 0.40], [1, 0.62, 0.20])], { layer: -1 });
    loft([stick(0.40, 0.032, 4, 0.048, -0.014), stick(0.47, 0.027, 4, 0.062, -0.018), stick(0.585, 0.002, 4, 0.066, -0.006)], hand, burning([1, 0.50, 0.12], [1, 0.62, 0.20]), { layer: -1 });
  }

  for (const [side, s] of [['l', 1], ['r', -1]]) {
    const [upper, fore, hand, finger, tip, thumb, thigh, calf] = ['upperarm', 'lowerarm', 'hand', 'middle_01', 'middle_02', 'thumb_01', 'thigh', 'calf'].map((name) => on1(`${name}_${side}`));
    const arm = (x, high, deep, y = 0, z = 0) => band('x', [x * s, 1.441 + y, -0.066 + z], high, deep);
    loft([arm(0.105, 0.045, 0.050), arm(0.180, 0.114, 0.112, 0.004, 0.006), arm(0.275, 0.108, 0.106), arm(0.300, 0.088, 0.092), arm(0.400, 0.078, 0.084), arm(0.466, 0.076, 0.080), arm(0.510, 0.044, 0.046)], upper, [yoke, yoke, yoke, coat, coat, coat]);
    loft([arm(0.424, 0.044, 0.046), arm(0.466, 0.074, 0.080), arm(0.560, 0.082, 0.088), arm(0.652, 0.070, 0.074), arm(0.700, 0.060, 0.064)], fore, coat);
    loft([arm(0.640, 0.072, 0.076), arm(0.648, 0.088, 0.092), arm(0.698, 0.092, 0.096), arm(0.706, 0.072, 0.076)], fore, wool);
    // Hands in work gloves, a block and a folded slab.
    loft([arm(0.690, 0.050, 0.056), arm(0.765, 0.046, 0.062)], fore, glove);
    const palm = (x, y, z) => [[x * s, 1.441 + y, -0.062 + z], [x * s, 1.441 - y, -0.062 + z], [x * s, 1.441 + y * 0.8, -0.062 - z], [x * s, 1.441 - y * 0.8, -0.062 - z]];
    hull([...palm(0.735, 0.040, 0.050), ...palm(0.790, 0.048, 0.074), ...palm(0.868, 0.042, 0.072)], hand, glove);
    hull([...palm(0.850, 0.040, 0.070), ...palm(0.912, 0.036, 0.066)], finger, glove);
    hull([...palm(0.896, 0.036, 0.066), ...palm(0.962, 0.030, 0.056), ...palm(0.985, 0.016, 0.044)], tip, glove);
    hull([[0.752, 1.440, -0.030], [0.752, 1.395, -0.030], [0.790, 1.440, 0.004], [0.785, 1.375, -0.020], [0.850, 1.400, 0.040], [0.865, 1.360, 0.030], [0.840, 1.360, 0.000], [0.872, 1.380, 0.012]].map(([x, y, z]) => [x * s, y, z]), thumb, glove);

    const leg = (y, wide, deep, z = -0.002, x = 0.102) => band('y', [x * s, y, z], deep, wide);
    loft([leg(0.965, 0.090, 0.105, -0.01), leg(0.84, 0.118, 0.132, -0.004, 0.106), leg(0.66, 0.104, 0.116), leg(0.532, 0.091, 0.104), leg(0.475, 0.054, 0.060)], thigh, legs);
    loft([leg(0.590, 0.054, 0.060), leg(0.532, 0.091, 0.104), leg(0.435, 0.103, 0.113, -0.014), leg(0.372, 0.106, 0.114, -0.018), leg(0.345, 0.074, 0.080, -0.018)], calf, legs);
    hull(moved([[-0.046, 0.055, 0], [0.046, 0.055, 0], [-0.056, -0.110, -0.004], [0.056, -0.110, -0.004], [-0.036, 0.036, 0.022], [0.036, 0.036, 0.022], [-0.040, -0.060, 0.026], [0.040, -0.060, 0.026]], [0.102 * s, 0.515, 0.084]), calf, patch);
    loft([leg(0.402, 0.094, 0.100, -0.018), leg(0.392, 0.116, 0.122, -0.018), leg(0.332, 0.118, 0.124, -0.018), leg(0.322, 0.094, 0.098, -0.018)], calf, wool);
    boot(s, side, leather, sole, leather);
  }
  return finish({ height: 1.92, stances });
}

function zombieFacet(stances) {
  seed('zombie');
  const shirt = stuff(0x595549, { shift: 0.18, dirt: 0x423a2e, soiled: (at) => 0.9 * toward(1, 1.10, 0.72)(at) }), inside = stuff(0x26221d);
  const jeans = stuff(0x434a50, { shift: 0.16, dirt: 0x494233, soiled: (at) => 0.8 * toward(1, 0.50, 0.12)(at) });
  const flesh = stuff(0x8c8d78, { shift: 0.10, dirt: 0x5f5a49, soiled: (at) => (Math.abs(at[0]) > 0.3 ? 0.5 * toward(0, 0.55, 0.85)(at) : 0.7 * toward(1, 0.45, 0.05)(at)) });
  const pale = stuff(0x969680, { shift: 0.07 }), blood = stuff(0x3d120e, { shift: 0.15 }), hair = stuff(0x35302a), hollow = stuff(0x211713, { shift: 0.05 }), teeth = stuff(0xa39a7e), eye = stuff(0xc9c39a, { shift: 0 });
  const leather = stuff(0x3a3029, { dirt: 0x554a3a, soiled: () => 0.35 }), sole = stuff(0x26211d), belt = stuff(0x2f261f);
  const [pelvis, waist, chest, neck, head] = ['pelvis', 'spine_01', 'spine_03', 'neck_01', 'Head'].map(on1);

  // The shirt hangs open over what is under it, one shoulder of it slipped, its hem in long tatters.
  const vest = stuff(0x969180, { shift: 0.08, dirt: 0x6f6756, soiled: () => 0.35 });
  const open = (info) => (info.k === 7 ? vest : shirt)(info);
  loft([girth(1.12, 0.150, 0.118, -0.140), girth(1.20, 0.172, 0.138, -0.156, [0.004, 0]), girth(1.33, 0.190, 0.158, -0.176), girth([1.44, 1.43, 1.44, 1.46, 1.46, 1.44, 1.42, 1.43], 0.200, 0.110, -0.166), girth([1.475, 1.485, 1.50, 1.51, 1.51, 1.50, 1.47, 1.455], 0.092, 0.066, -0.110)], chest, open);
  loft([girth(0.93, 0.150, 0.120, -0.136), girth(1.19, 0.152, 0.120, -0.142)], waist, open);
  loft([girth(1.03, 0.154, 0.122, -0.140), girth([0.90, 0.92, 0.89, 0.91, 0.88, 0.90, 0.92, 0.90], 0.182, 0.158, -0.170), girth([0.665, 0.81, 0.645, 0.80, 0.69, 0.86, 0.70, 0.80], 0.208, 0.194, -0.206)],
    pelvis, open, { ends: [0, 0.16], inside });
  // Its two edges stand off the breast, and curl at the hem.
  const edge = (x, y, z, out, wide) => [[x, y, z], [x + wide, y, z - 0.012], [x + wide * 0.9, y, z + out], [x - wide * 0.25, y, z + out * 1.4]];
  loft([edge(0.074, 1.215, 0.135, 0.018, 0.045), edge(0.086, 1.335, 0.156, 0.020, 0.050), edge(0.070, 1.452, 0.100, 0.026, 0.050)], chest, shirt);
  loft([edge(-0.070, 1.200, 0.133, 0.018, -0.045), edge(-0.084, 1.335, 0.156, 0.022, -0.050), edge(-0.082, 1.440, 0.106, 0.026, -0.050)], chest, shirt);
  loft([edge(0.098, 0.655, 0.192, 0.012, 0.030), edge(0.084, 0.90, 0.158, 0.018, 0.045), edge(0.070, 1.03, 0.120, 0.020, 0.045)], pelvis, shirt);
  loft([edge(-0.100, 0.790, 0.174, 0.026, -0.040), edge(-0.082, 0.90, 0.158, 0.022, -0.045), edge(-0.068, 1.03, 0.120, 0.020, -0.045)], pelvis, shirt);
  // Three rips down its back.
  const back = (y) => (y > 1.33 ? -0.176 + (y - 1.33) / 0.11 * 0.010 : -0.156 - (y - 1.20) / 0.13 * 0.020) - 0.0035;
  for (const [x, high, low, wide] of [[0.050, 1.415, 1.345, 0.013], [0.012, 1.425, 1.342, 0.017], [-0.028, 1.405, 1.350, 0.011]]) {
    facet([[x, high], [x + wide, high - 0.02], [x - 0.018, low], [x - 0.026, low + 0.006]].map(([a, y]) => [a, y, back(y)]), chest, inside({ at: [0, 0, 0] }));
  }
  // Old blood from the mouth, down the breast.
  const stain = (points, z) => facet(points.map(([x, y]) => [x, y, z(y)]), chest, blood({ at: [0, 0, 0] }));
  const breast = (y) => (y > 1.33 ? 0.158 + (y - 1.33) / 0.105 * (0.110 - 0.158) : 0.138 + (y - 1.20) / 0.13 * 0.020) + 0.0035;
  stain([[-0.036, 1.43], [-0.052, 1.385], [-0.022, 1.33], [0.030, 1.33], [0.054, 1.40], [0.040, 1.432]], breast);
  stain([[-0.022, 1.33], [-0.012, 1.262], [0.003, 1.33]], breast);
  stain([[0.003, 1.33], [0.018, 1.215], [0.030, 1.33]], breast);

  loft([band('y', [0, 1.43, -0.02], 0.066, 0.068), band('y', [0.004, 1.54, 0.002], 0.056, 0.056), band('y', [0.004, 1.62, 0.012], 0.044, 0.044)], neck, flesh);
  // The head: bald but for a few hanks, the eyes sunk, the jaw hanging askew.
  hull(both([0.060, 1.862, -0.010], [0.062, 1.850, -0.075], [0.098, 1.800, -0.030], [0.074, 1.812, 0.078], [0.096, 1.740, 0.030], [0.094, 1.715, -0.090], [0.058, 1.680, -0.108], [0.066, 1.655, -0.030], [0.060, 1.765, 0.100]), head, pale);
  hull(both([0.064, 1.765, 0.099], [0.096, 1.742, 0.046], [0.098, 1.692, 0.066], [0.046, 1.650, 0.104], [0.070, 1.668, 0.020], [0.036, 1.640, 0.100]), head, pale);
  hull(both([0.086, 1.782, 0.084], [0.030, 1.778, 0.112], [0.092, 1.750, 0.088], [0.028, 1.744, 0.120], [0.078, 1.742, 0.092]), head, pale);
  hull(both([0.012, 1.742, 0.106], [0.020, 1.680, 0.102], [0.009, 1.684, 0.134], [0, 1.738, 0.116]), head, pale);
  hull(both([0.036, 1.660, 0.090], [0.034, 1.570, 0.086], [0.050, 1.650, 0.045], [0.044, 1.60, 0.040]), head, hollow);
  hull(moved(both([0.036, 1.592, 0.096], [0.050, 1.575, 0.074], [0.034, 1.536, 0.112], [0.048, 1.556, 0.070], [0.078, 1.655, 0.012], [0.070, 1.600, 0.006], [0.058, 1.640, -0.020]), [0.014, 0, 0], [0, 0, 0]), head, flesh);
  hull(block([0.002, 1.641, 0.096], [0.030, 0.009, 0.007]), head, teeth);
  hull(moved(block([0, 0, 0], [0.026, 0.007, 0.006]), [0.014, 1.594, 0.094], [0, 0, 5]), head, teeth);
  facet([[-0.018, 1.586, 0.0995], [0.000, 1.541, 0.1150], [0.028, 1.541, 0.1150], [0.040, 1.588, 0.0990]], head, blood({ at: [0, 0, 0] }));
  for (const s of [-1, 1]) hull(moved(block([0, 0, 0], [0.024, 0.017, 0.006]), [0.046 * s, 1.722, 0.098], [0, 14 * s, -8 * s]), head, hollow);
  hull(block([0.043, 1.720, 0.1015], [0.0095, 0.0085, 0.005]), head, eye);
  hull(block([-0.046, 1.717, 0.1005], [0.0065, 0.0060, 0.005]), head, eye);
  for (const s of [-1, 1]) hull([[0.094, 1.735, -0.01], [0.094, 1.690, -0.005], [0.114, 1.745, -0.030], [0.100, 1.70, -0.035], [0.096, 1.74, -0.04]].map(([x, y, z]) => [x * s, y, z]), head, pale);
  hull([[-0.020, 1.876, 0.034], [-0.080, 1.846, 0.040], [-0.110, 1.79, 0.010], [-0.112, 1.78, -0.050], [-0.045, 1.892, -0.050], [-0.085, 1.835, -0.110], [0.030, 1.868, -0.100], [0.020, 1.884, -0.03], [-0.02, 1.75, -0.12]], head, hair);
  hull([[0.075, 1.790, -0.090], [-0.090, 1.80, -0.085], [0.060, 1.690, -0.122], [-0.070, 1.650, -0.128], [0.0, 1.80, -0.118]], head, hair);
  sheet([[-0.108, 1.80, 0.010], [-0.108, 1.79, -0.06], [-0.118, 1.625, -0.020]], head, hair);
  sheet([[-0.104, 1.78, -0.050], [-0.080, 1.75, -0.115], [-0.100, 1.575, -0.090]], head, hair);
  sheet([[-0.02, 1.70, -0.124], [0.062, 1.71, -0.118], [0.030, 1.585, -0.125]], head, hair);

  for (const [side, s] of [['l', 1], ['r', -1]]) {
    const [upper, fore, hand, thigh, calf] = ['upperarm', 'lowerarm', 'hand', 'thigh', 'calf'].map((name) => on1(`${name}_${side}`));
    const bare = side === 'r';
    const arm = (x, high, deep, shift, y = 0) => band('x', [x * s, 1.441 + y, -0.066], high, deep, 6, shift?.map((v) => v * s));
    // One sleeve is gone below the shoulder, the other hangs open from the elbow.
    if (bare) {
      loft([arm(0.105, 0.036, 0.042), arm(0.185, 0.094, 0.094), arm(0.255, 0.092, 0.094), arm(0.300, 0.100, 0.102, [0.035, -0.02, 0.05, -0.01, 0.055, -0.03])], upper, shirt, { ends: [0, 0.07], inside });
      loft([arm(0.23, 0.052, 0.056), arm(0.34, 0.058, 0.062), arm(0.440, 0.042, 0.046), arm(0.466, 0.050, 0.052), arm(0.500, 0.032, 0.034)], upper, flesh);
    } else {
      loft([arm(0.105, 0.036, 0.042), arm(0.185, 0.094, 0.094), arm(0.330, 0.080, 0.084), arm(0.466, 0.068, 0.072), arm(0.505, 0.042, 0.044)], upper, shirt);
    }
    loft([arm(0.432, 0.032, 0.034), arm(0.466, 0.048, 0.050), arm(0.545, 0.056, 0.060), arm(0.700, 0.036, 0.040), arm(0.755, 0.030, 0.038)], fore, flesh);
    if (!bare) loft([arm(0.424, 0.042, 0.044), arm(0.466, 0.069, 0.074), arm(0.550, 0.084, 0.088), arm(0.640, 0.096, 0.100, [0.05, -0.05, 0.03, -0.02, 0.09, -0.04])], fore, shirt, { ends: [0, 0.10], inside });
    // Hands too long, their fingers hooked.
    const palm = (x, y, z) => [[x * s, 1.441 + y, -0.064 + z], [x * s, 1.441 - y, -0.064 + z], [x * s, 1.441 + y * 0.8, -0.064 - z], [x * s, 1.441 - y * 0.8, -0.064 - z]];
    const gory = bare ? stuff(0x47201a) : flesh;
    hull([...palm(0.735, 0.026, 0.036), ...palm(0.800, 0.032, 0.058), ...palm(0.872, 0.026, 0.060)], hand, flesh);
    for (const [name, z, long] of [['index', -0.022, 1], ['middle', -0.064, 1.12], ['pinky', -0.106, 0.95]]) {
      const piece = (x, r) => [[x * s, 1.441 + r, z], [x * s, 1.441, z + r * 1.05], [x * s, 1.441 - r, z], [x * s, 1.441, z - r * 1.05]];
      const start = Math.abs(P(`${name}_01_${side}`)[0]);
      loft([piece(start - 0.02, 0.019), piece(start + 0.048 * long, 0.018)], on1(`${name}_01_${side}`), flesh);
      loft([piece(start + 0.030 * long, 0.019), piece(start + 0.090 * long, 0.015), piece(start + 0.145 * long, 0.004)], on1(`${name}_02_${side}`), gory);
    }
    hull([[0.752, 1.435, -0.035], [0.752, 1.405, -0.030], [0.785, 1.435, -0.008], [0.850, 1.385, 0.022], [0.880, 1.350, 0.032], [0.845, 1.365, 0.004]].map(([x, y, z]) => [x * s, y, z]), on1(`thumb_01_${side}`), gory);

    const leg = (y, wide, deep, shift, z = -0.004, x = 0.094) => band('y', [x * s, y, z], deep, wide, 6, shift);
    if (bare) {
      loft([leg(0.965, 0.086, 0.098), leg(0.84, 0.098, 0.112), leg(0.66, 0.084, 0.096), leg(0.532, 0.078, 0.090), leg(0.475, 0.046, 0.05)], thigh, jeans);
      loft([leg(0.590, 0.046, 0.050), leg(0.532, 0.080, 0.092), leg(0.44, 0.092, 0.104, [0.03, -0.05, 0.02, -0.07, 0.04, -0.03])], calf, jeans, { ends: [0, 0.06], inside });
      loft([leg(0.530, 0.050, 0.054), leg(0.38, 0.054, 0.064, undefined, -0.016), leg(0.20, 0.036, 0.042, undefined, -0.028), leg(0.09, 0.036, 0.044, undefined, -0.036)], calf, flesh);
      facet([[0.092 * s - 0.018, 0.40, 0.0425], [0.092 * s + 0.020, 0.41, 0.0425], [0.092 * s + 0.010, 0.27, 0.0175]], calf, blood({ at: [0, 0, 0] }));
      const x = 0.092 * s;
      const at = (points) => points.map(([a, y, z]) => [x + a, y, z]);
      hull(at(both([0.034, 0.120, -0.075], [0.036, 0.125, 0.010], [0.040, 0.0, -0.100], [0.048, 0.0, 0.120], [0.036, 0.060, 0.115], [0.030, 0.050, -0.110])), on1(`foot_${side}`), flesh);
      hull(at(both([0.050, 0.0, 0.095], [0.036, 0.062, 0.100], [0.050, 0.0, 0.180], [0.040, 0.026, 0.185], [0.020, 0.0, 0.200])), on1(`ball_${side}`), flesh);
    } else {
      loft([leg(0.965, 0.086, 0.098), leg(0.84, 0.100, 0.114), leg(0.66, 0.086, 0.098), leg(0.532, 0.078, 0.088), leg(0.475, 0.046, 0.05)], thigh, jeans);
      loft([leg(0.590, 0.046, 0.050), leg(0.532, 0.078, 0.088), leg(0.38, 0.090, 0.100, undefined, -0.014), leg(0.22, 0.106, 0.118, [0.03, -0.03, 0.05, -0.04, 0.02, -0.05], -0.02)], calf, jeans, { ends: [0, 0.08], inside });
      boot(s, side, leather, sole, leather, 0.094 * s);
    }
  }
  return finish({ height: 1.72, stances });
}

/** A pine of few heavy tiers, some boughs of them short or gone, with `stubs` of branches on its bare trunk. */
function pineFacet(name, tall, { tiers, gone, bare = 0.20, stubs = true }) {
  seed(name);
  const lean = [(random() - 0.5) * tall * 0.05, 0, (random() - 0.5) * tall * 0.05];
  const at = (share, x = 0, z = 0) => add([x, tall * share, z], scale(lean, share * share));
  const bark = stuff(0x51453a, { shift: 0.2 });
  const ring = (share, wide, sides = 5) => Array.from({ length: sides }, (_, k) => {
    const angle = k / sides * 2 * Math.PI + 0.3;
    return at(share, Math.cos(angle) * wide, Math.sin(angle) * wide);
  });
  const foot = 0.022 * tall;
  loft([ring(-0.03, foot * 1.9), ring(0.035, foot * 1.15), ring(0.5, foot * 0.75), ring(0.93, foot * 0.2)], STATIC, bark);
  for (let i = 0; i < 4; i++) {
    const share = bare * (0.45 + 0.2 * i), angle = i * 2.3 + random(), long = tall * (0.035 + 0.045 * random());
    const from = at(share), to = add(from, [Math.cos(angle) * long, long * 0.15, Math.sin(angle) * long]);
    const across = scale([-Math.sin(angle), 0, Math.cos(angle)], foot * 0.3), up = [0, foot * 0.35, 0];
    const before = vertices.length;
    loft([[add(from, across), add(from, up), sub(from, across), sub(from, up)], [across, up, scale(across, -1), scale(up, -1)].map((v) => add(to, scale(v, 0.45)))], STATIC, bark);
    // Built and dropped, so that the chances the boughs are made by stay the same.
    if (!stubs) vertices.length = before;
  }
  for (let t = 0; t < tiers; t++) {
    const share = t / (tiers - 0.2);
    const step = (0.95 - bare) / tiers;
    const low = bare + step * t * (1.06 - 0.06 * share), high = Math.min(low + step * (t === tiers - 1 ? 1.5 : 1.62), 1);
    const wide = tall * 0.245 * (1 - share * 0.80) * (0.9 + 0.2 * random());
    const sides = 7, turn = random() * 6.28;
    const green = stuff(t % 2 ? 0x46523c : 0x4d5940, { shift: 0.16, dirt: 0x56513f, soiled: () => (t === 0 ? 0.35 : 0.10) });
    const under = stuff(0x2b3126, { shift: 0.1 });
    const tilt = [(random() - 0.5) * 0.20, (random() - 0.5) * 0.20];
    const boughs = Array.from({ length: sides }, (_, k) => {
      const lost = gone.some(([a, b]) => a === t && b === k);
      const angle = turn + (k + 0.3 * (random() - 0.5)) / sides * 2 * Math.PI;
      const out = wide * (lost ? 0.26 : 0.80 + 0.36 * random());
      return { angle, out, y: -(lost ? -0.01 : 0.020 + 0.030 * random()) * tall };
    });
    const top = at(high, 0, 0);
    const point = (angle, out, y) => {
      const x = Math.cos(angle) * out, z = Math.sin(angle) * out;
      return add(at(low, x, z), [0, y + tilt[0] * x + tilt[1] * z, 0]);
    };
    const heart = at(low + 0.03);
    boughs.forEach((bough, k) => {
      const next = boughs[(k + 1) % sides];
      const nextAngle = next.angle + (k + 1 === sides ? 2 * Math.PI : 0);
      const between = (bough.angle + nextAngle) / 2, notch = point(between, Math.min(bough.out, next.out) * 0.66, 0.014 * tall);
      const tip = point(bough.angle, bough.out, bough.y), other = point(next.angle, next.out, next.y);
      const tone = green({ at: tip });
      for (const [points, k2] of [[[tip, top, notch], 1], [[notch, top, other], 0.86]]) facet(points, STATIC, scale(tone, k2));
      // Beneath, a thick edge and then the dark.
      const lip = (p) => add(blend(p, heart, 0.22), [0, -0.012 * tall, 0]);
      for (const [a, b] of [[tip, notch], [notch, other]]) {
        facet([a, b, lip(b), lip(a)], STATIC, scale(tone, 0.55));
        facet([lip(a), lip(b), heart], STATIC, under({ at: heart }));
      }
    });
  }
  return finish({ height: -tall, reach: tall * 0.10, dark: 0.6, floor: false });
}

/** A dead tree: angular limbs, each forking or snapped short. */
function deadFacet(tall) {
  seed('dead');
  const bark = stuff(0x6a6055, { shift: 0.2, dirt: 0x453c32, soiled: (at) => 0.35 + 0.5 * toward(1, tall * 0.3, 0)(at) }), wood = stuff(0x9a8a6c);
  const limb = (path, sides, snapped) => {
    const rings = path.map(([p, r], i) => {
      const way = unit(sub(path[Math.min(i + 1, path.length - 1)][0], path[Math.max(i - 1, 0)][0]));
      const u = unit(cross(way, Math.abs(way[1]) > 0.9 ? [1, 0, 0] : [0, 1, 0])), v = cross(way, u);
      return Array.from({ length: sides }, (_, k) => {
        const angle = k / sides * 2 * Math.PI + 0.4;
        const jag = snapped && i === path.length - 1 ? (k % 2 ? 1 : -0.6) * r * 1.3 : 0;
        return add(add(p, scale(way, jag)), add(scale(u, Math.cos(angle) * r), scale(v, Math.sin(angle) * r)));
      });
    });
    loft(rings, STATIC, bark, { ends: [0, snapped ? 0.02 : 0], inside: snapped ? wood : bark });
  };
  const t = tall;
  limb([[[0, -0.03 * t, 0], 0.050 * t], [[0.004 * t, 0.045 * t, 0], 0.031 * t], [[0.022 * t, 0.26 * t, 0.006 * t], 0.025 * t], [[-0.006 * t, 0.46 * t, 0.018 * t], 0.021 * t], [[0.018 * t, 0.64 * t, 0], 0.015 * t], [[0.010 * t, 0.80 * t, -0.012 * t], 0.011 * t]], 6, true);
  for (const [angle, long] of [[0.4, 0.07], [2.2, 0.085], [3.9, 0.065], [5.2, 0.08]]) limb([[[0, 0.035 * t, 0], 0.020 * t], [[Math.cos(angle) * long * t, -0.02 * t, Math.sin(angle) * long * t], 0.008 * t]], 4, false);
  const branch = (from, r, ...steps) => {
    let at = scale(from, t);
    const path = [[at, r * t]];
    for (const [dx, dy, dz, wide] of steps) { at = add(at, scale([dx, dy, dz], t)); path.push([at, wide * t]); }
    return path;
  };
  limb(branch([0.016, 0.335, 0.010], 0.020, [0.085, 0.045, 0.030, 0.016], [0.055, 0.095, -0.010, 0.012], [0.080, 0.050, 0.035, 0.0025]), 5, false);
  limb(branch([0.145, 0.445, 0.032], 0.011, [0.060, 0.000, -0.045, 0.007], [0.055, 0.050, -0.030, 0.0015]), 4, false);
  limb(branch([0.098, 0.380, 0.040], 0.010, [0.030, -0.020, 0.050, 0.0065]), 4, true);
  limb(branch([-0.004, 0.450, 0.016], 0.018, [-0.085, 0.050, 0.010, 0.015], [-0.045, 0.100, 0.040, 0.010], [-0.080, 0.040, 0.010, 0.002]), 5, false);
  limb(branch([-0.132, 0.585, 0.060], 0.010, [-0.005, 0.085, 0.020, 0.006], [0.035, 0.060, 0.010, 0.0015]), 4, false);
  limb(branch([-0.086, 0.498, 0.026], 0.009, [-0.060, -0.015, -0.020, 0.0065], [-0.030, 0.030, -0.030, 0.0015]), 4, false);
  limb(branch([0.004, 0.540, 0.010], 0.015, [0.020, 0.050, -0.085, 0.011], [-0.030, 0.080, -0.050, 0.007], [0.030, 0.060, -0.040, 0.0015]), 4, false);
  limb(branch([0.016, 0.660, -0.002], 0.012, [0.060, 0.050, 0.020, 0.008], [0.015, 0.085, 0.030, 0.0015]), 4, false);
  limb(branch([0.018, 0.225, 0.004], 0.018, [-0.055, 0.020, -0.045, 0.013]), 5, true);
  limb(branch([0.010, 0.390, 0.012], 0.013, [0.010, 0.015, 0.065, 0.009]), 4, true);
  return finish({ height: -tall, reach: 0.5, floor: false });
}

/** A rock split along its grain, `size` metres high at most: one block or some that leaned apart. */
function rockFacet(name, size, blocks) {
  seed(name);
  const stone = ({ at, n }) => {
    const c = linear(n[1] > 0.55 ? 0x8b8a80 : n[1] < 0.1 ? 0x67655f : 0x78766e);
    return scale(at[1] < size * 0.16 && random() < 0.5 ? blend(c, linear(0x4f4a3e), 0.6) : c, 0.88 + 0.24 * random());
  };
  for (const { planes, by = [0, 0, 0], turn = [0, 0, 0], chips = 4 } of blocks) {
    // Its edges are chipped: small cuts, each taking a corner that sticks out.
    const cuts = planes.some(([n]) => n[1] < -0.8) ? [...planes] : [...planes, [[0, -1, 0], 0.25]];
    for (let i = 0; i < chips; i++) {
      const angle = random() * 6.28, n = unit([Math.cos(angle), 0.15 + 0.9 * random(), Math.sin(angle)]);
      cuts.push([n, Math.max(...carve(cuts).map((p) => dot(p, n))) - 0.03 - 0.07 * random()]);
    }
    hull(moved(carve(cuts).map((p) => scale(p, size)), scale(by, size), turn), STATIC, stone);
  }
  return finish({ height: -0.01, reach: size * 0.5, dark: 0.7 });
}

function drumFacet() {
  seed('drum');
  const sides = 10, r = 0.292;
  const dent = ([x, y, z]) => {
    const near = Math.max(0, 1 - Math.hypot((x - 0.20) / 0.24, (y - 0.50) / 0.26, (z - 0.22) / 0.24));
    return add([x, y, z], scale(unit([x, 0, z]), -0.13 * near ** 0.7));
  };
  const ring = (y, wide = r) => Array.from({ length: sides }, (_, k) => {
    const angle = (k + 0.5) / sides * 2 * Math.PI;
    return dent([Math.cos(angle) * wide, y, Math.sin(angle) * wide]);
  });
  const old = stuff(0x4f5a58, { shift: 0.12 }), rust = stuff(0x684a39, { shift: 0.22 }), deep = stuff(0x463427, { shift: 0.2 });
  // Rust has the foot, and one side of it nearly to the top.
  const patchy = (most) => (info) => {
    const here = most + 0.42 * Math.cos((info.k - 1.5) / sides * 2 * Math.PI) + 0.22 * (random() - 0.5);
    return (here > 0.92 ? deep : here > 0.5 ? rust : old)(info);
  };
  const lip = patchy(0.55), hoop = patchy(0.35);
  loft([ring(0), ring(0.02, r + 0.014), ring(0.045, r + 0.014), ring(0.055), ring(0.285), ring(0.300, r + 0.015), ring(0.325, r + 0.015), ring(0.340), ring(0.565), ring(0.580, r + 0.015), ring(0.605, r + 0.015), ring(0.620), ring(0.845), ring(0.855, r + 0.014), ring(0.885, r + 0.014), ring(0.885, r - 0.020), ring(0.862, r - 0.024)],
    STATIC, [deep, lip, lip, patchy(0.52), lip, lip, hoop, patchy(0.26), hoop, hoop, hoop, patchy(0.10), hoop, lip, lip, deep], { inside: rust });
  loft([0.862, 0.888].map((y) => Array.from({ length: 6 }, (_, k) => [0.13 + 0.042 * Math.cos(k * Math.PI / 3), y, -0.10 + 0.042 * Math.sin(k * Math.PI / 3)])), STATIC, deep);
  return finish({ height: -0.01, reach: 0.3 });
}

function crateFacet() {
  seed('crate');
  const wood = stuff(0x756a58, { shift: 0.2, dirt: 0x4f4536, soiled: toward(1, 0.35, 0.0) }), frame = stuff(0x605646, { shift: 0.16, dirt: 0x453b2e, soiled: toward(1, 0.3, 0.0) }), split = stuff(0xa08c68), dark = stuff(0x1f1a15);
  const h = 0.36;
  hull(block([0, h, 0], [h - 0.035, h - 0.03, h - 0.035]), STATIC, dark);
  const quarter = (points, q) => moved(points, [0, 0, 0], [0, q * 90, 0]);
  const slack = () => (random() - 0.5) * 2;
  for (let q = 0; q < 4; q++) {
    for (let row = 0; row < 4; row++) {
      const y = 0.105 + row * 0.170;
      const at = [0.004 * slack(), y, h - 0.022];
      if (q === 0 && row === 2) {
        // The broken plank: what is left of it at each end, splintered, and the dark between.
        for (const [s, long, dip] of [[-1, 0.20, 5], [1, 0.30, -7]]) {
          const plank = [[s * h, 0.074], [s * h, -0.074], [s * (h - long * 0.72), 0.074], [s * (h - long), 0.030], [s * (h - long * 0.70), 0.004], [s * (h - long * 1.12), -0.040], [s * (h - long * 0.8), -0.074]];
          const pieces = [[0, 2, 3, 4], [0, 4, 5, 6, 1]];
          for (const piece of pieces) hull(moved(piece.flatMap((i) => [[plank[i][0], plank[i][1], 0.013], [plank[i][0], plank[i][1], -0.013]]), add(at, [0, 0, s > 0 ? 0.016 : 0.004]), [0, s * 5, dip]), STATIC, ({ at: p, n }) => (Math.abs(n[2]) < 0.5 && Math.abs(p[0]) < 0.2 ? split : wood)({ at: p }));
        }
        continue;
      }
      hull(quarter(moved(block([0, 0, 0], [h - 0.004, 0.077, 0.014 + 0.004 * random()]), at, [0, 0, 0.9 * slack()]), q), STATIC, wood);
    }
    hull(quarter(block([h - 0.030, h, h + 0.002], [0.052, h + 0.004, 0.018]), q), STATIC, frame);
    hull(quarter(block([-h + 0.030, h, h + 0.002], [0.052, h + 0.004, 0.018]), q), STATIC, frame);
  }
  for (let i = 0; i < 4; i++) hull(moved(block([0, 0, 0], [h + 0.018, 0.015, 0.086]), [i === 3 ? 0.03 : 0.004 * slack(), 2 * h + 0.010 + (i === 3 ? 0.018 : 0), -0.272 + i * 0.181], [i === 3 ? -4 : 0, i === 3 ? 7 : 1.2 * slack(), i === 3 ? 2 : 0]), STATIC, wood);
  return finish({ height: -0.01, reach: 0.3 });
}

function signFacet() {
  seed('sign');
  const steel = stuff(0x6d6b64, { shift: 0.18, dirt: 0x64493a, soiled: (at) => 0.35 + toward(1, 0.35, 0)(at) }), yellow = stuff(0xba922c, { shift: 0.10, soiled: () => 0 }), rusty = stuff(0x6a4632, { shift: 0.2 }), black = stuff(0x1f1c19, { shift: 0.05 }), back = stuff(0x77766f, { dirt: 0x64493a, soiled: () => 0.4 });
  const post = (y, x, z, w = 0.030) => [[x - w, y, z - w], [x + w, y, z - w], [x + w, y, z + w], [x - w, y, z + w]];
  loft([post(-0.15, 0, 0), post(0.52, 0.004, 0), post(0.66, 0.034, 0.014, 0.023), post(1.60, 0.262, 0.080, 0.028)], STATIC, steel);
  // The plate hangs on the bent post, one corner of it folded back.
  const place = (points) => moved(points, [0.196, 1.36, 0.100], [4, 0, -16]);
  const r = 0.36, fold = 0.42;
  const bend = (x, y, z) => { const over = Math.max(0, x / r - fold); return [x - over * 0.10, y, z + over * 0.30]; };
  const plate = (k, z) => {
    // Its corners cut; the right one is bent toward whoever reads it.
    const c = 0.035, e = k * r;
    return [[0 + c * k, e - c * k], [-c * k, e - c * k], [-e + c * k, c * k], [-e + c * k, -c * k], [-c * k, -e + c * k], [c * k, -e + c * k], [e - c * k, -c * k], [e - c * k, c * k]].map(([x, y]) => [x, y, z]);
  };
  const cutBy = (points, keep) => points.flatMap((p, i) => {
    const q = points[(i + 1) % points.length], side = (v) => (v[0] / r - fold) * keep;
    const kept = side(p) >= 0 ? [p] : [];
    return side(p) * side(q) < 0 ? [...kept, blend(p, q, side(p) / (side(p) - side(q)))] : kept;
  });
  const lay = (points, paint) => {
    for (const keep of [-1, 1]) {
      const part = cutBy(points, keep);
      if (part.length < 3) continue;
      const flat = place(part.map(([x, y, z]) => bend(x, y, z)));
      facet(flat, STATIC, paint({ at: mean(flat) }));
    }
  };
  const front = plate(1, 0.006);
  const face = [...front].reverse();
  const outward = facing(face)[2] > 0 ? (v) => v : (v) => [...v].reverse();
  lay(outward(face), black);
  lay(outward([...plate(0.90, 0.009)].reverse()), yellow);
  lay([...outward([...plate(1, -0.006)].reverse())].reverse(), back);
  const mark = (points) => lay(facing(points)[2] > 0 ? points : [...points].reverse(), black);
  mark([[-0.036, 0.170, 0.012], [0.036, 0.170, 0.012], [0.021, -0.040, 0.012], [-0.021, -0.040, 0.012]]);
  mark([[-0.028, -0.082, 0.012], [0.028, -0.082, 0.012], [0.028, -0.138, 0.012], [-0.028, -0.138, 0.012]]);
  const flake = (points) => lay(facing(points)[2] > 0 ? points : [...points].reverse(), rusty);
  flake([[-0.030, -0.292, 0.010], [0.030, -0.292, 0.010], [0.075, -0.225, 0.010], [0.010, -0.205, 0.010], [-0.050, -0.245, 0.010]]);
  flake([[-0.290, 0.030, 0.010], [-0.245, 0.060, 0.010], [-0.215, 0.020, 0.010], [-0.262, -0.005, 0.010], [-0.290, -0.020, 0.010]]);
  flake([[0.045, 0.262, 0.010], [0.105, 0.205, 0.010], [0.070, 0.195, 0.010], [0.030, 0.235, 0.010]]);
  const hole = (x, y, s) => mark(Array.from({ length: 5 }, (_, k) => [x + s * Math.cos(k * 1.2566), y + s * Math.sin(k * 1.2566), 0.0125]));
  hole(-0.125, 0.040, 0.015); hole(-0.085, 0.085, 0.012); hole(0.115, 0.075, 0.015);
  return finish({ height: -0.01, reach: 0.25 });
}

/** Round two's figures, poses and places for the stage asked for. */
function facetStage() {
  const slump = { spine_01: [10, 0, 6], spine_02: [12, 0, 7], spine_03: [8, 6, 3], neck_01: [14, 0, -8], Head: [-14, 10, -18], clavicle_l: [0, 0, 6], clavicle_r: [0, 0, 12] };
  const poses = [
    pose('Idle_Torch_Loop', 0.4),
    pose('Walk_Loop', 0.28, { ...slump, upperarm_r: [-30, 0, -24], lowerarm_r: [-24, 0, 0], upperarm_l: [4, 0, -17] }),
    pose('Jog_Fwd_Loop', 0.2),
    pose('Walk_Loop', 0.80, { ...slump, Head: [-20, -12, 20], upperarm_l: [-66, 0, -14], lowerarm_l: [-10, 0, 0], upperarm_r: [-34, 0, -26] }),
  ];
  const survivor = survivorFacet([poses[0], poses[2]], { torch: true });
  const runner = survivorFacet([poses[2]], { torch: false });
  const zombie = zombieFacet([poses[1], poses[3]]);
  const pines = [
    pineFacet('pine low', 5.6, { tiers: 4, gone: [[0, 2], [1, 5]], bare: 0.16 }),
    pineFacet('pine mid', 8.4, { tiers: 5, gone: [[0, 1], [0, 2], [2, 4]], bare: 0.20 }),
    pineFacet('pine tall', 11.2, { tiers: 6, gone: [[0, 3], [0, 4], [1, 0], [3, 2], [3, 3]], bare: 0.24, stubs: false }),
  ];
  const dead = deadFacet(7.4);
  const rocks = [
    rockFacet('rock low', 0.62, [
      { planes: [[[0.42, 1, 0.20], 0.56], [[1, 0.02, 0.35], 0.56], [[-1, 0.12, 0.25], 0.62], [[0.25, 0.10, 1], 0.46], [[-0.15, 0.06, -1], 0.50], [[-0.8, 0.45, 0.9], 0.68], [[0.9, 0.30, -0.8], 0.66], [[-0.7, 0.8, -0.6], 0.66]], turn: [4, 0, 7], chips: 5 },
      { planes: [[[-0.4, 1, 0.2], 0.24], [[1, 0.2, 0.3], 0.24], [[-1, 0.3, 0.2], 0.24], [[0, 0.3, 1], 0.20], [[0, 0.2, -1], 0.22]], by: [0.62, 0, 0.48], turn: [0, 30, 0], chips: 1 },
    ]),
    rockFacet('rock mid', 1.05, [
      { planes: [[[-0.30, 1, 0.1], 0.74], [[1, 0.10, 0], 0.16], [[-1, 0.4, 0.2], 0.72], [[0.1, 0.25, 1], 0.55], [[0, 0.2, -1], 0.60], [[-0.7, 0.6, 0.9], 0.78], [[-0.5, 0.7, -0.9], 0.80]], turn: [0, 0, 4] },
      { planes: [[[0.45, 1, 0.1], 0.50], [[-1, -0.10, 0], -0.24], [[1, 0.35, 0.1], 0.82], [[0.15, 0.2, 1], 0.50], [[0, 0.3, -1], 0.50], [[0.8, 0.5, 0.8], 0.84]], turn: [0, -5, -9], by: [0.05, -0.02, 0.05] },
      { planes: [[[0.3, 1, 0.2], 0.17], [[1, 0.2, 0.3], 0.20], [[-1, 0.3, 0.2], 0.22], [[0, 0.3, 1], 0.17], [[0, 0.2, -1], 0.18]], by: [0.10, 0, 0.78], turn: [0, 50, 0], chips: 1 },
    ]),
    // The high one is cracked across as well: its head has slid a little on its foot.
    rockFacet('rock high', 1.55, [
      { planes: [[[-0.10, 1, 0.12], 0.46], [[1, 0.10, 0.12], 0.36], [[-1, 0.22, 0], 0.50], [[0, 0.16, 1], 0.46], [[0.1, 0.22, -1], 0.52], [[-0.8, 0.5, 0.9], 0.68]], chips: 2 },
      { planes: [[[0.34, 1, 0.05], 0.98], [[0.10, -1, -0.12], -0.47], [[1, 0.10, 0.12], 0.36], [[-1, 0.26, 0], 0.50], [[0, 0.16, 1], 0.46], [[0.1, 0.22, -1], 0.52], [[-0.8, 0.5, 0.9], 0.70], [[-0.4, 0.9, -0.8], 0.96]], by: [-0.035, 0, 0.045], turn: [0, 5, 0], chips: 5 },
      { planes: [[[0.6, 1, 0.15], 0.72], [[-1, -0.10, -0.12], -0.42], [[1, 0.30, -0.1], 0.90], [[0.2, 0.18, 1], 0.50], [[0, 0.3, -1], 0.42], [[0.9, 0.4, 0.9], 0.94]], turn: [0, -5, -8], by: [0.04, -0.03, 0.03] },
      { planes: [[[-0.3, 1, 0.5], 0.32], [[1, 0.2, 0.3], 0.30], [[-1, 0.3, 0.2], 0.32], [[0, 0.3, 1], 0.32], [[0, 0.2, -1], 0.30]], by: [-0.26, 0, 0.64], turn: [0, 24, 0], chips: 2 },
    ]),
  ];
  const drum = drumFacet(), crate = crateFacet(), sign = signFacet();
  const models = { survivor, runner, zombie, 'pine low': pines[0], 'pine mid': pines[1], 'pine tall': pines[2], dead, 'rock low': rocks[0], 'rock mid': rocks[1], 'rock high': rocks[2], drum, crate, sign };
  const standing = { zombie: 1, runner: 2 };
  const show = [...Object.entries(models).map(([name, mesh], i) => [mesh, standing[name] ?? 0, i * 3, 0, 0, 0]), [zombie, 3, 45, 0, 0, 0]];
  const [low, mid, tall] = pines, [chip, stone, crag] = rocks;
  // Round one's places, two of its pines dead, and the props by the survivor and against the building's wall.
  const day = [
    [survivor, 0, 52.35, 189.4, -35, 0],
    [zombie, 1, 51.4, 185.6, 20, 0],
    [zombie, 3, 60, 176, -140, 0.05],
    [runner, 2, 40, 196, 40, -0.05],
    [tall, 0, 45.2, 184.5, 20, -0.2], [mid, 0, 42.6, 187.5, 70, -0.2], [dead, 0, 58.8, 184.2, 130, -0.2],
    [tall, 0, 61.5, 180.2, 200, -0.2], [mid, 0, 65, 184.6, 10, -0.2], [mid, 0, 38.5, 178, 300, -0.2],
    [tall, 0, 35, 184, 240, -0.2], [dead, 0, 37.5, 191.5, 250, -0.2], [tall, 0, 68.5, 174, 15, -0.2],
    [mid, 0, 62, 168, 80, -0.2], [tall, 0, 70, 162, 160, -0.2], [low, 0, 76, 170, 250, -0.2],
    [tall, 0, 78, 156, 30, -0.2], [mid, 0, 30, 172, 60, -0.2], [tall, 0, 33, 164, 140, -0.2],
    [stone, 0, 47.6, 188.6, 30, -0.05], [chip, 0, 48.7, 188.9, 100, -0.05], [crag, 0, 57.6, 187.2, 200, -0.1],
    [crag, 0, 40.8, 183.4, 20, -0.1], [chip, 0, 55.0, 190.6, 60, -0.05],
    [sign, 0, 49.9, 187.6, 14, 0], [crate, 0, 50.3, 185.0, 24, -0.04], [drum, 0, 53.3, 186.4, 200, -0.04],
    [crate, 0, 47.5, 181.7, -9, -0.04], [drum, 0, 48.6, 181.6, 25, -0.04],
  ];
  // The cavern, by the floor heights its author read off (their cave.txt): the bearer has turned to what
  // comes out of the far daylight.
  const cave = [
    [survivor, 0, 151.4, 124.6, 142, 0, -20.0],
    [zombie, 1, 154.9, 122.4, -58, 0, -19.0],
    [zombie, 3, 157.6, 123.6, -81, 0.05, -19.0],
    [crag, 0, 156.0, 128.0, 160, -0.15, -20.0], [stone, 0, 150.0, 121.2, 75, -0.42, -20.0],
    [chip, 0, 148.6, 126.9, 20, -0.1, -21.0], [chip, 0, 154.6, 122.0, 230, -0.1, -19.0],
    [stone, 0, 162.0, 126.4, 300, -0.15, -19.0],
    [crate, 0, 152.7, 127.2, -62, -0.06, -20.5], [drum, 0, 153.9, 126.6, 95, -0.05, -20.0],
    // What fell from the roof, most of each stone sunk in the floor.
    [chip, 0, 150.9, 122.5, 200, -0.30, -19.8], [chip, 0, 149.3, 122.0, 310, -0.30, -20.4],
    [stone, 0, 153.4, 120.9, 140, -0.45, -19.0], [chip, 0, 152.7, 121.5, 45, -0.16, -19.2],
    [chip, 0, 152.3, 120.7, 100, -0.28, -19.1], [stone, 0, 158.6, 126.6, 20, -0.40, -19.5],
    [chip, 0, 157.6, 126.0, 150, -0.18, -19.5], [chip, 0, 159.6, 125.7, 260, -0.26, -19.2],
    [chip, 0, 148.3, 123.6, 80, -0.24, -21.0], [stone, 0, 156.9, 120.2, 250, -0.50, -18.5],
    [chip, 0, 156.0, 120.8, 330, -0.20, -18.7], [chip, 0, 154.3, 128.4, 60, -0.22, -20.5],
    [crag, 0, 161.6, 121.6, 110, -0.55, -18.2], [chip, 0, 160.4, 122.2, 190, -0.20, -18.3],
  ];
  const stages = { show, day, cave };
  if (stages[options.stage] === undefined) throw new Error(`no stage ${options.stage}`);
  return { models, poses, placed: stages[options.stage] };
}

const degrees = Math.PI / 180;
const { models, poses, placed } = options.facet ? facetStage() : roundOne();
/** A floor of this height stands a figure on the drawn ground; any other is its floor's height in metres. */
const ON_GROUND = -1_000_000;
const out = [vertices.length / 14, BONES, poses.length, placed.length, ...vertices, ...poses.flat(),
  ...placed.flatMap(([mesh, at, x, z, yaw, lift, floor = ON_GROUND]) =>
    [mesh.first, mesh.count, at, x, z, yaw * degrees, lift, mesh.height, floor])];
writeFileSync(outPath, Buffer.from(new Float32Array(out).buffer));
console.log(`${Object.entries(models).map(([name, mesh]) => `${name} ${mesh.count / 3}`).join(', ')} triangles; ${BONES} bones`);
