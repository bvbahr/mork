// The look study's figures (task/look-study, never merged), built from this source alone: a survivor, a
// zombie, a pine, a bare tree and a rock, as low-poly meshes in vertex colours, each face on one bone. The people are built on the bones of Quaternius' Universal Animation Library (CC0) and stand in
// poses sampled from its clips; its file is read from the path given and is not part of the repository.
//
//   node client/look/figures.mjs <UAL1_Standard.glb> <out.bin>
//
// The client reads <out.bin> through MORK_LOOK_FIGURES (client/src/look.c, `load_figures`).
import { readFileSync, writeFileSync } from 'node:fs';

const [glbPath, outPath] = process.argv.slice(2);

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

/** The bones' rows, rest to posed, of `clip` at `seconds`. */
function pose(clip, seconds) {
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
      world.set(node, parent.has(node) ? times(of(parent.get(node)), own) : own);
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

const degrees = Math.PI / 180;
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

const out = [vertices.length / 14, BONES, poses.length, placed.length, ...vertices, ...poses.flat(),
  ...placed.flatMap(([mesh, at, x, z, yaw, lift]) => [mesh.first, mesh.count, at, x, z, yaw * degrees, lift, mesh.height])];
writeFileSync(outPath, Buffer.from(new Float32Array(out).buffer));
const triangles = (mesh) => mesh.count / 3;
console.log(`survivor ${triangles(survivor)} triangles, zombie ${triangles(zombie)}, pine ${triangles(pines[0])}, rock ${triangles(rocks[0])}; ${BONES} bones`);
