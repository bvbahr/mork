// The look study's figures (task/look-study, never merged), built from this source alone: people, trees, rocks and
// props, as low-poly meshes in vertex colours (modelling.mjs), written for the client to place.
//
//   node client/look/figures.mjs <UAL1_Standard.glb> <out.bin> [--stage <stage>]
//
// The stages: `day` (the default) the places of the day and night views, `cave` those in the cavern, `show` all of
// these models in a row to look at, and `gear`, `arms`, `buildings` and `vehicle`, each its own module's, in a row.
// The client reads <out.bin> through MORK_LOOK_FIGURES (client/src/look.c, `load_figures`).
import { writeFileSync } from 'node:fs';
import { parseArgs } from 'node:util';
import {
  STATIC, BONES, pose, poses, linear, vertices, sub, add, scale, dot, cross, unit, random, mean, blend, facing,
  seed, stuff, toward, facet, loft, hull, carve, moved, block, finish, stance,
} from './modelling.mjs';
import { survivorFacet, zombieFacet } from './people.mjs';

const { values: options, positionals: [, outPath] } = parseArgs({
  allowPositionals: true,
  options: { stage: { type: 'string', default: 'day' } },
});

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

/** The figures and their places, for the stages of round two. */
function figures() {
  const slump = { spine_01: [10, 0, 6], spine_02: [12, 0, 7], spine_03: [8, 6, 3], neck_01: [14, 0, -8], Head: [-14, 10, -18], clavicle_l: [0, 0, 6], clavicle_r: [0, 0, 12] };
  poses.push(
    pose('Idle_Torch_Loop', 0.4),
    pose('Walk_Loop', 0.28, { ...slump, upperarm_r: [-30, 0, -24], lowerarm_r: [-24, 0, 0], upperarm_l: [4, 0, -17] }),
    pose('Jog_Fwd_Loop', 0.2),
    pose('Walk_Loop', 0.80, { ...slump, Head: [-20, -12, 20], upperarm_l: [-66, 0, -14], lowerarm_l: [-10, 0, 0], upperarm_r: [-34, 0, -26] }),
  );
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
  return { models, stages: { show, day, cave } };
}

/** The stages whose models have a module of their own: it exports a function of the stage's name, which gives its
    `models` by name and `show`, all of them placed as [mesh, stance, x, z, yaw, lift]. The yard has a stage for each of
    its scenes, `yard:<scene>`. */
const MODULES = ['gear', 'arms', 'buildings', 'vehicle', 'yard', 'ground', 'drive'];

const degrees = Math.PI / 180;
const [module, scene] = options.stage.split(':');
const own = MODULES.includes(module) ? (await import(`./${module}.mjs`))[module](scene, figures) : undefined;
const { models, stages } = own === undefined ? figures() : { models: own.models, stages: { [options.stage]: own.show } };
const placed = stages[options.stage];
if (placed === undefined) throw new Error(`no stage ${options.stage}`);
if (poses.length === 0) poses.push(pose('Idle_Loop', 0));
/** A floor of this height stands a figure on the drawn ground; any other is its floor's height in metres. */
const ON_GROUND = -1_000_000;
const out = [vertices.length / 14, BONES, poses.length, placed.length, ...vertices, ...poses.flat(),
  ...placed.flatMap(([mesh, at, x, z, yaw, lift, floor = ON_GROUND]) =>
    [mesh.first, mesh.count, at, x, z, yaw * degrees, lift, mesh.height, floor])];
// The dress of the scene's house of blocks (dress.mjs), where it has one: the client's `load_dress` reads it.
if (own?.dressed !== undefined) {
  const { base, mesh, pieces } = own.dressed, owners = [], rows = [];
  for (const { first, count, needs, fallen } of pieces) {
    rows.push(first, count, owners.length, needs.length, fallen.length);
    owners.push(...needs, ...fallen);
  }
  out.push(mesh.length / 14, pieces.length, owners.length, ...base);
  for (const list of [mesh, rows, owners.flatMap((cell) => cell.map((v, i) => v + base[i] * 2))]) for (const v of list) out.push(v);
  const whole = pieces.filter((piece) => piece.whole), kinds = new Map();
  for (const { name, count } of whole) { const of = name.split(' ')[0], [n, sum] = kinds.get(of) ?? [0, 0]; kinds.set(of, [n + 1, sum + count / 3]); }
  console.log([...kinds].map(([of, [n, sum]]) => `${of} ${n}: ${sum}`).join(', '));
  console.log(`dress: ${whole.length} pieces of ${whole.reduce((sum, piece) => sum + piece.count / 3, 0)} triangles, ${pieces.length - whole.length} rests of ${pieces.reduce((sum, piece) => sum + (piece.whole ? 0 : piece.count / 3), 0)}`);
}
writeFileSync(outPath, Buffer.from(new Float32Array(out).buffer));
console.log(`${Object.entries(models).map(([name, mesh]) => `${name} ${mesh.count / 3}`).join(', ')} triangles; ${BONES} bones`);
