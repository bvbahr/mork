// The scenes round three of the look study is photographed in (task/look-study, never merged): the things of gear,
// arms, buildings and vehicle stood together on the levelled clearing (MORK_LOOK_GENTLE=yard). Each scene is written
// about the clearing's middle as who looks at it sees it: metres to their right, metres toward them, and a yaw, 0
// facing them; then a lift, and the height of a floor to stand on in place of the ground. By day the light comes over their left shoulder.
import { STATIC, block, finish, hull, pose, poses, seed, stance, stuff } from './modelling.mjs';
import { survivorFacet } from './people.mjs';
import * as clothes from './gear.mjs';
import { holds, rack } from './arms.mjs';
import {
  REM870_SPEC, REM870_STYLIZED_SPEC, rem870Bench, rem870CompareBench, rem870Holds, rem870MatrixHolds,
} from './rem870.mjs';
import {
  M16A2_SPEC, M16A2_STYLIZED_SPEC, m16a2Bench, m16a2CompareBench, m16a2DisplayStand, m16a2Holds,
} from './m16a2.mjs';
import { AKM_SPEC, AKM_STYLIZED_SPEC, akmBench, akmCompareBench, akmDisplayStand, akmHolds } from './akm.mjs';
import { MP5_SPEC, MP5_STYLIZED_SPEC, mp5Bench, mp5CompareBench, mp5DisplayStand, mp5Holds } from './mp5.mjs';
import { buildings } from './buildings.mjs';
import { car } from './vehicle.mjs';

const MIDDLE = [55, 165], YAW = -40;

/** Someone holding one of the arms' holds, as the hold was made: at the library's own height. */
function holding(build, name) {
  const { rows, hold } = holds()[name];
  const at = stance(rows);
  return [build([rows], { torch: false, hold }), at];
}
/** The survivor with a burning torch: whose flame the client's torch light follows, when they are placed first. */
function torchBearer() {
  const at = stance(pose('Idle_Torch_Loop', 0.4));
  return [survivorFacet([poses[at]], { torch: true }), at];
}
/** Something to be placed first, far behind who looks: the client's torch light is always at the first thing placed. */
const unlit = () => [trestle(1), 0, 0, 38];
/** The height the trestle and what lies on it stand at, metres in the world: the ground there, near enough. */
const TABLE = -7.98;
/** A trestle of three planks, `wide` metres, its top half a metre up. */
function trestle(wide) {
  seed('trestle');
  const plank = stuff(0x7d7462, { shift: 0.12 }), leg = stuff(0x5d4c3c, { shift: 0.12 });
  for (const z of [-0.21, 0, 0.21]) hull(block([0, 0.475, z], [wide / 2, 0.025, 0.098]), STATIC, plank);
  for (const s of [-1, 1]) for (const z of [-0.22, 0.22]) hull(block([s * (wide / 2 - 0.3), -0.15, z], [0.04, 0.60, 0.04]), STATIC, leg);
  return finish({ height: -0.01, reach: 0.4 });
}

const SCENES = {
  /** What people wear, from the front; to the right the same from behind; to the left the packs alone, on a trestle. */
  gear() {
    const { models, show } = clothes.gear();
    const at = Object.fromEntries(show.map(([mesh, own]) => [Object.keys(models).find((name) => models[name] === mesh), own]));
    const people = ['doll', 'scavenger', 'farm hand', 'utility worker', 'soldier', 'traveller'];
    const packs = Object.keys(models).filter((name) => !people.includes(name));
    return [
      unlit(),
      ...people.map((name, i) => [models[name], at[name], (i - 2.5) * 1.15, 14, [-6, 14, 10, 4, -6, -16][i]]),
      ...people.slice(1).map((name, i) => [models[name], at[name], 13 + (i - 2) * 1.25, 14, 180 + [38, 30, 0, -28, -38][i]]),
      [trestle(packs.length * 0.9 + 0.2), 0, -13, 14, 0, 0, TABLE],
      ...packs.map((name, i) => [models[name], 0, -13 + (i - (packs.length - 1) / 2) * 0.9, 13.85, 24, 0.5, TABLE]),
    ];
  },
  /** The board of tools and weapons, and to its right five people, each with one in their hands. */
  arms() {
    const people = [['shotgun, low', clothes.farmHand, 44], ['pistol, aimed', clothes.scavenger, 48], ['fire axe, ready', clothes.traveller, -12], ['rifle, at the shoulder', clothes.soldier, 42], ['torch and crowbar', clothes.utilityWorker, 24]];
    return [
      unlit(),
      [rack(), 0, 0, 14, 0],
      ...people.map(([name, build, yaw], i) => [...holding(build, name), 13 + (i - 2) * 1.5, i % 2 ? 13.4 : 14, yaw]),
    ];
  },
  rural({ night = false } = {}) {
    const { models: m } = buildings({ lit: night, only: ['farmhouse', 'barn', 'plank fence', 'power pole'] });
    return [
      [...torchBearer(), 3.4, 6.2, -20],
      [m.farmhouse, 0, -7.5, -2, 14],
      [m.barn, 0, 9.5, -9, -24],
      [car('kept', { lamps: night }), 0, 0.2, 5.4, -38],
      [m['plank fence'], 0, -14.6, 2.6, 6], [m['plank fence'], 0, -17.7, 2.3, 4],
      [m['plank fence'], 0, 16.4, -1.2, -10], [m['plank fence'], 0, 19.4, -0.6, -12],
      [m['power pole'], 0, 1.6, -11, 20],
    ];
  },
  utility() {
    const { models: m } = buildings({ only: ['garage', 'pump house', 'water tower', 'wire fence', 'power pole'] });
    return [
      [...holding(clothes.utilityWorker, 'torch and crowbar'), -1.2, 5.2, -10],
      [m.garage, 0, -8, -3, 16],
      [m['pump house'], 0, 9.5, -4.5, -16],
      [m['water tower'], 0, 1.5, -15, 0],
      [car('plain'), 0, -9.4, 5.2, -52],
      [m['wire fence'], 0, 17.4, -3.6, -22], [m['wire fence'], 0, 20.2, -2.4, -24],
      [m['power pole'], 0, -18, -9, 10],
    ];
  },
  military({ night = false } = {}) {
    const { models: m } = buildings({ lit: night, only: ['checkpoint', 'command', 'wire fence', 'sandbag wall', 'road barrier'] });
    return [
      ...(night ? [[...torchBearer(), 1.5, 9, -160]] : []),
      [...holding(clothes.soldier, 'rifle, at the shoulder'), 2.6, 4.6, 20],
      [m.command, 0, -7, -11, 20],
      [m.checkpoint, 0, 8.5, 0, -10],
      [car('wreck'), 0, -6.4, 6.2, -34],
      [m['road barrier'], 0, -2.2, 3.0, 12], [m['road barrier'], 0, -12.4, 1.6, 24],
      [m['sandbag wall'], 0, -1.4, -2.6, 8],
      ...[0, 1, 2].map((i) => [m['wire fence'], 0, 16.6 + i * 2.95, -3 + i * 0.6, -12]),
    ];
  },
  /** The car's three states, side by side. */
  cars() {
    return [[car('plain'), 0, -5.8, 13.4, -44], [car('kept'), 0, 0, 14, -36], [car('wreck'), 0, 6.2, 13.6, -30], [...holding(clothes.farmHand, 'shotgun, low'), 2.9, 15.4, -8]];
  },
  /** Gunsmith display bench comparing the blueprint Remington 870 against the old shotgun, with two survivors holding it. */
  rem870() {
    const h = rem870Holds(1.15);
    const holdOne = (build, key) => {
      const { rows, hold } = h[key];
      const at = stance(rows);
      return [build([rows], { torch: false, hold }), at];
    };
    return [
      unlit(),
      [rem870Bench(), 0, 0, 14, 0],
      [...holdOne(clothes.farmHand, 'rem870, low'), 2.3, 14.1, 34],
      [...holdOne(clothes.soldier, 'rem870, aimed'), 4.0, 13.9, 44],
    ];
  },
  /** Controlled 2x2 study (default vs refined hands x 1:1 vs stylized Remington 870 at 1.0x length). */
  'rem870-matrix'() {
    const cells = [
      { handStyle: 'default', spec: REM870_SPEC },
      { handStyle: 'refined', spec: REM870_SPEC },
      { handStyle: 'default', spec: REM870_STYLIZED_SPEC },
      { handStyle: 'refined', spec: REM870_STYLIZED_SPEC },
    ];
    const soldierX = [-4.5, -1.5, 1.5, 4.5];
    const farmerX = [10.5, 13.5, 16.5, 19.5];
    const placed = [
      unlit(),
      [rem870CompareBench(), 0, -9.5, 14.0, 0],
    ];
    const built = cells.map(({ handStyle, spec }) => ({
      handStyle,
      holds: rem870MatrixHolds({ spec, handStyle, gunScale: 1.0 }),
    }));
    built.forEach(({ handStyle, holds: h }, i) => {
      const { rows, hold } = h['rem870, aimed'];
      const at = stance(rows);
      placed.push([clothes.soldier([rows], { torch: false, hold, handStyle }), at, soldierX[i], 14.0, 44]);
    });
    built.forEach(({ handStyle, holds: h }, i) => {
      const { rows, hold } = h['rem870, low'];
      const at = stance(rows);
      placed.push([clothes.farmHand([rows], { torch: false, hold, handStyle }), at, farmerX[i], 12.0, 34]);
    });
    return placed;
  },
  /** The M16A2 at its true size: on a stand to walk round, on a board and bench, and in two survivors' hands. */
  m16a2() {
    const h = m16a2Holds();
    const holding = (build, name) => {
      const { rows, hold } = h[name], at = stance(rows);
      return [build([rows], { torch: false, hold, handStyle: 'refined' }), at];
    };
    return [
      unlit(),
      [m16a2DisplayStand(), 0, -4.2, 15.0, 90],
      [m16a2Bench(), 0, 0, 14, 0],
      [...holding(clothes.farmHand, 'm16a2, low'), 2.6, 14.1, 56],
      [...holding(clothes.soldier, 'm16a2, aimed'), 4.6, 13.9, 44],
    ];
  },
  /** C4 stylized M16A2 study: freestanding 360° C4 stand, 1:1 vs C4 compare bench, and side-by-side Soldier & Farm Hand holds. */
  'm16a2-c4'() {
    const refH = m16a2Holds({ spec: M16A2_SPEC, gunScale: 1.0 });
    const c4H = m16a2Holds({ spec: M16A2_STYLIZED_SPEC, gunScale: 1.0 });
    const holdOne = (h, build, name) => {
      const { rows, hold } = h[name], at = stance(rows);
      return [build([rows], { torch: false, hold, handStyle: 'refined' }), at];
    };
    return [
      unlit(),
      [m16a2DisplayStand({ spec: M16A2_STYLIZED_SPEC, gunScale: 1.0 }), 0, -5.5, 15.5, 90],
      [m16a2CompareBench({ gunScale: 1.0 }), 0, 0, 14.0, 0],
      [...holdOne(refH, clothes.soldier, 'm16a2, aimed'), 3.2, 14.2, 44],
      [...holdOne(c4H, clothes.soldier, 'm16a2, aimed'), 4.9, 14.2, 44],
      [...holdOne(refH, clothes.farmHand, 'm16a2, low'), 8.4, 14.2, 50],
      [...holdOne(c4H, clothes.farmHand, 'm16a2, low'), 10.1, 14.2, 50],
    ];
  },
  /** The AKM at its true size: on a stand to walk round, on a board and bench, and in two survivors' hands. */
  akm() {
    const h = akmHolds();
    const holding = (build, name) => {
      const { rows, hold } = h[name], at = stance(rows);
      return [build([rows], { torch: false, hold, handStyle: 'refined' }), at];
    };
    return [
      unlit(),
      [akmDisplayStand(), 0, -4.2, 15.0, 90],
      [akmBench(), 0, 0, 14, 0],
      [...holding(clothes.farmHand, 'akm, low'), 2.6, 14.1, 56],
      [...holding(clothes.soldier, 'akm, aimed'), 4.6, 13.9, 44],
    ];
  },
  /** The C4 AKM beside the true-size one: on a stand to walk round, under it on a board, and each in the same two survivors' hands. */
  'akm-c4'() {
    const holding = (spec, build, name) => {
      const { rows, hold } = akmHolds({ spec })[name], at = stance(rows);
      return [build([rows], { torch: false, hold, handStyle: 'refined' }), at];
    };
    return [
      unlit(),
      [akmDisplayStand({ spec: AKM_STYLIZED_SPEC }), 0, -5.5, 15.5, 90],
      [akmCompareBench(), 0, 0, 14.0, 0],
      [...holding(AKM_SPEC, clothes.soldier, 'akm, aimed'), 3.2, 14.2, 44],
      [...holding(AKM_STYLIZED_SPEC, clothes.soldier, 'akm, aimed'), 4.9, 14.2, 44],
      [...holding(AKM_SPEC, clothes.farmHand, 'akm, low'), 8.4, 14.2, 50],
      [...holding(AKM_STYLIZED_SPEC, clothes.farmHand, 'akm, low'), 10.1, 14.2, 50],
    ];
  },
  /** The MP5 at its true size: on a stand to walk round, on a board and bench, and in two survivors' hands. */
  mp5() {
    const h = mp5Holds();
    const holding = (build, name) => {
      const { rows, hold } = h[name], at = stance(rows);
      return [build([rows], { torch: false, hold, handStyle: 'refined' }), at];
    };
    return [
      unlit(),
      [mp5DisplayStand(), 0, -4.2, 15.0, 90],
      [mp5Bench(), 0, 0, 14, 0],
      [...holding(clothes.farmHand, 'mp5, low'), 2.6, 14.1, 56],
      [...holding(clothes.soldier, 'mp5, aimed'), 4.6, 13.9, 44],
    ];
  },
  /** The C4 MP5 beside the true-size one: on a stand to walk round, under it on a board, and each in the same two survivors' hands. */
  'mp5-c4'() {
    const holding = (spec, build, name) => {
      const { rows, hold } = mp5Holds({ spec })[name], at = stance(rows);
      return [build([rows], { torch: false, hold, handStyle: 'refined' }), at];
    };
    return [
      unlit(),
      [mp5DisplayStand({ spec: MP5_STYLIZED_SPEC }), 0, -5.5, 15.5, 90],
      [mp5CompareBench(), 0, 0, 14.0, 0],
      [...holding(MP5_SPEC, clothes.soldier, 'mp5, aimed'), 3.2, 14.2, 44],
      [...holding(MP5_STYLIZED_SPEC, clothes.soldier, 'mp5, aimed'), 4.9, 14.2, 44],
      [...holding(MP5_SPEC, clothes.farmHand, 'mp5, low'), 8.4, 14.2, 50],
      [...holding(MP5_STYLIZED_SPEC, clothes.farmHand, 'mp5, low'), 10.1, 14.2, 50],
    ];
  },
};

/** A scene by its name; a name ending in `-night` is the scene with its lamps and windows lit. */
export function yard(name) {
  stance(pose('Idle_Loop', 0));
  const night = name.endsWith('-night');
  const scene = night ? name.slice(0, -6) : name;
  const c = Math.cos(YAW * Math.PI / 180), s = Math.sin(YAW * Math.PI / 180);
  const show = SCENES[scene]({ night })
    .map(([mesh, at, right, ahead, yaw = 0, lift = 0, floor]) => [mesh, at, MIDDLE[0] + c * right + s * ahead, MIDDLE[1] - s * right + c * ahead, YAW + yaw, lift, floor]);
  return { models: Object.fromEntries(show.map(([mesh], i) => [i, mesh])), show };
}
