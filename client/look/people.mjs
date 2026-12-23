// The look study's people (task/look-study, never merged): the survivor and the zombie, faceted.
import {
  P, add, scale, seed, stuff, toward, facet, sheet, loft, hull, moved, both, on1, block, girth, band, finish,
} from './modelling.mjs';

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

/** The survivor. `hold` lays down what the figure carries, on its bones, before the model is ended. */
function survivorFacet(stances, { torch, hold }) {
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
  hold?.();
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

export { boot, survivorFacet, zombieFacet };
