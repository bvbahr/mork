// The scenes round three of the look study is photographed in (task/look-study, never merged): the things of gear,
// arms, buildings and vehicle stood together on the levelled clearing (MORK_LOOK_GENTLE=yard). Each scene is written
// about the clearing's middle as who looks at it sees it: metres to their right, metres toward them, and a yaw, 0
// facing them; then a lift, and the height of a floor to stand on in place of the ground. By day the light comes over their left shoulder.
import { STATIC, add, block, finish, hull, pose, poses, seed, stance, stuff } from './modelling.mjs';
import { survivorFacet } from './people.mjs';
import * as clothes from './gear.mjs';
import { holds, rack } from './arms.mjs';
import { buildings, cellsOf } from './buildings.mjs';
import { GAME, STUDY, dress } from './dress.mjs';
import { FROM_FARMHOUSE, house } from './house.mjs';
import { car } from './vehicle.mjs';

/** Shifts a pose's bone translations along y by `dy`, leaving the static bone alone. */
function shiftPose(rows, dy) {
  const last = STATIC * 12;
  return rows.map((v, i) => (i < last && i % 12 === 7 ? v + dy : v));
}

/** One of the study's people standing on the farmhouse front slope (`x = +0.5, z = 1.8` in building coords):
    either upright at the height the 0.6 m upright box gives on `study`, `steps` or `slants`, or `posed` by hand
    with both feet flat on the 45-degree slant. */
function roofBody(mode, square) {
  const upright = shiftPose(pose('Idle_Loop', 1.4, {
    Head: [-9, 8, -3],
    thigh_l: [13, 0, -2], calf_l: [3, 0, 0], foot_l: [-16, 0, 2],
    thigh_r: [-16, 0, -1], calf_r: [12, 0, 0], foot_r: [4, 0, 1],
    upperarm_l: [0, 16, 0], lowerarm_l: [-31, -5, 1],
    upperarm_r: [-30, 9, -2], lowerarm_r: [16, -9, 0],
  }), 0.008);
  const posed = pose('Idle_Loop', 1.4, {
    Head: [-4, 0, 0], spine_02: [-6, 0, 0],
    upperarm_l: [8, 12, 0], lowerarm_l: [-28, -8, 0],
    upperarm_r: [-18, 6, -4], lowerarm_r: [14, -10, 0],
    thigh_l: [-8.7, 0, -2], calf_l: [17, 0, 0], foot_l: [36.7, 0, 2],
    thigh_r: [-57.3, 0, -1], calf_r: [84.3, 0, 0], foot_r: [18, 0, 1],
  });
  const rows = mode === 'posed' ? posed : upright;
  const at = stance(rows);
  const mesh = clothes.farmHand([rows]);
  // Height in building local metres:
  // - study: 0.6 m box max y over [0.2..0.8] x [1.5..2.1] on the study roof model = 5.9758 (0.318 m above 5.6577)
  // - steps: step d = 3 (z in [1.5, 2.0]) top = 5.50 (sole flat on step)
  // - slants: 0.6 m box uphill edge z = 1.50 on y = 7.5 - z = 6.00 (0.30 m above slope 5.70)
  // - posed: slope 5.70 lowered by 0.107 so all four sole corners of both boots rest within 0..4 mm of y = 7.5 - z
  const localY = { study: 5.9758, steps: 5.5, slants: 6.0, posed: 5.7 - 0.107 }[mode];
  if (localY === undefined) throw new Error(`unknown roof body mode ${mode}`);
  const y = square.floor + localY;
  // Floor far below and lifted back so stand_figures does not snap the feet down onto the roof facets.
  return [mesh, at, square.origin[0] + 0.5, square.origin[1] + 1.8, 0, 20, y - 20];
}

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
  rural({ night = false, walled, roof = null, house = false } = {}) {
    const { models: m } = buildings({ lit: night, only: [...(house ? [] : ['farmhouse']), 'barn', 'plank fence', 'power pole'], walled, roof });
    return [
      [...torchBearer(), 3.4, 6.2, -20],
      ...(house ? [] : [[m.farmhouse, 0, -7.5, -2, 14]]),
      [m.barn, 0, 9.5, -9, -24],
      [car('kept', { lamps: night }), 0, 0.2, 5.4, -38],
      [m['plank fence'], 0, -14.6, 2.6, 6], [m['plank fence'], 0, -17.7, 2.3, 4],
      [m['plank fence'], 0, 16.4, -1.2, -10], [m['plank fence'], 0, 19.4, -0.6, -12],
      [m['power pole'], 0, 1.6, -11, 20],
    ];
  },
  /** The game's own house alone, which is blocks and their dress. */
  house: () => [unlit()],
  utility({ walled } = {}) {
    const { models: m } = buildings({ only: ['garage', 'pump house', 'water tower', 'wire fence', 'power pole'], walled });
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
  /** The buildings of rural, utility and military as one place, with a car and four dressed people: what the cost
      tour (client/src/look_tour.h) judges the models by. */
  place() {
    const { models: m } = buildings({ only: ['farmhouse', 'barn', 'plank fence', 'garage', 'pump house', 'water tower', 'checkpoint', 'command', 'wire fence', 'sandbag wall', 'road barrier', 'power pole'] });
    return [
      [...holding(clothes.farmHand, 'shotgun, low'), -3.4, 5.4, 14],
      [...holding(clothes.utilityWorker, 'torch and crowbar'), -1.2, 4.6, -10],
      [...holding(clothes.soldier, 'rifle, at the shoulder'), 2.6, 4.8, 20],
      [...holding(clothes.traveller, 'fire axe, ready'), 4.6, 6.0, -24],
      [car('kept'), 0, 0.6, 1.2, -38],
      [m.farmhouse, 0, -9, -5, 16],
      [m.barn, 0, 10, -8, -24],
      [m['water tower'], 0, 0, -20, 0],
      [m.garage, 0, -18, 2, 30],
      [m['pump house'], 0, 17, 1, -30],
      [m.command, 0, -21, -11, 24],
      [m.checkpoint, 0, 22, -10, -20],
      [m['plank fence'], 0, -13, 6, 6], [m['plank fence'], 0, -16, 5.7, 4],
      [m['wire fence'], 0, 13, 6, -12], [m['wire fence'], 0, 15.9, 6.6, -12],
      [m['sandbag wall'], 0, -6, 3.4, 8],
      [m['road barrier'], 0, 7.4, 4.6, -12],
      [m['power pole'], 0, -2, -12, 20], [m['power pole'], 0, 7, -17, 10],
    ];
  },
  /** The car's three states, side by side. */
  cars() {
    return [[car('plain'), 0, -5.8, 13.4, -44], [car('kept'), 0, 0, 14, -36], [car('wreck'), 0, 6.2, 13.6, -30], [...holding(clothes.farmHand, 'shotgun, low'), 2.9, 15.4, -8]];
  },
};

/** The building of each scene whose walls the world can hold as blocks, and where the scene stands it: metres to
    the right, toward who looks, and its yaw. */
const WALLED = { rural: ['farmhouse', -7.5, -2, 14], house: ['farmhouse', -7.5, -2, 14], utility: ['garage', -8, -3, 16] };
/** How far a squared building is moved from there, metres along the world's x, up and z, so that its outer faces and
    wall tops lie on whole metres, where a far chunk's cells end: what a cell holds anywhere fills it, and a wall
    ending inside one stands out through the models on it. */
const ONTO_METRES = { farmhouse: [0.5, -0.5, 0.5], garage: [0, 0, 0] };
/** The floor of a building's foundation in the world, metres: the clearing's ground. */
export const GROUND = -8;

/** Blocks lie along the world's axes, so a scene with blocks is turned about its walled building until that stands
    square, and moved until its origin lies on a block's corner: `point` takes [x, z] of the study's scene there, and
    `theta` is how far that turns, in degrees of yaw. */
export function squared(scene) {
  const [building, right, ahead, yaw] = WALLED[scene];
  const turn = (degrees, [x, z]) => {
    const c = Math.cos(degrees * Math.PI / 180), s = Math.sin(degrees * Math.PI / 180);
    return [c * x + s * z, -s * x + c * z];
  };
  const [east, up, south] = ONTO_METRES[building];
  const from = turn(YAW, [right, ahead]).map((v, i) => v + MIDDLE[i]);
  const origin = from.map((v, i) => Math.round(v * 2) / 2 + [east, south][i]);
  const theta = -(YAW + yaw);
  const point = ([x, z]) => turn(theta, [x - from[0], z - from[1]]).map((v, i) => v + origin[i]);
  return { building, origin, floor: GROUND + up, theta, point };
}

/** Where the origin of the game's house's cells (house.mjs) lies in the world, in metres. */
export function houseBase() {
  const { origin, floor } = squared('house');
  return add([origin[0], floor, origin[1]], FROM_FARMHOUSE);
}

/** A scene by its name; `-night` in it is the scene with its lamps and windows lit, `-blocks` the scene squared
    and its building bare of walls, and `-roof` bare of roof too, for the world's roof blocks to stand in; `-slates`
    is that with the dress of the roof (dress.mjs) over blocks of the kinds `cellsOf` gives by that name. `-house` puts
    the game's own house in the farmhouse's place, dressed in the study's materials; and the scene `house` is that house
    alone at the step named after it (house.mjs), or bare. */
export function yard(name) {
  stance(pose('Idle_Loop', 0));
  const [scene, ...flags] = name.split('-');
  const step = scene === 'house' ? flags[0] : flags.includes('house') ? 'study' : undefined;
  const slates = step === undefined && flags.includes('slates'), roof = flags.includes('roof') || slates ? 'steps' : null;
  const square = flags.includes('blocks') || roof !== null || scene === 'house' || step !== undefined ? squared(scene) : undefined;
  const c = Math.cos(YAW * Math.PI / 180), s = Math.sin(YAW * Math.PI / 180);
  const things = SCENES[scene]({ night: flags.includes('night'), walled: square?.building, roof, house: step !== undefined });
  const show = things.map(([mesh, at, right, ahead, yaw = 0, lift = 0, floor]) => {
    let place = [MIDDLE[0] + c * right + s * ahead, MIDDLE[1] - s * right + c * ahead], turned = YAW + yaw;
    if (square !== undefined) {
      place = square.point(place);
      turned += square.theta;
      // The bare model stands where its blocks do, not on what is drawn there: its floor is given far below, so
      // that the client finds no surface near to stand it on, and it is lifted back.
      if (turned === 0 && place[0] === square.origin[0] && place[1] === square.origin[1]) {
        [floor, lift] = [square.floor - 10, lift + 10];
      }
    }
    return [mesh, at, ...place, turned, lift, floor];
  });
  const bodyAt = flags.indexOf('body');
  if (bodyAt >= 0 && square !== undefined) show.push(roofBody(flags[bodyAt + 1], square));
  let dressed;
  if (slates) {
    const { building, origin, floor } = square, base = [origin[0], floor, origin[1]];
    dressed = { ...dress(cellsOf(building, { roof: 'slates' }), STUDY, { ground: GROUND - floor, roofOnly: true }), base };
  } else if (step !== undefined) {
    const base = houseBase(), ground = GROUND - base[1], own = step === 'study';
    dressed = { ...dress(house(step), own ? STUDY : GAME, { ground, roofOnly: step === 'slates', worn: own, lit: flags.includes('night') }), base };
  }
  return { models: Object.fromEntries(show.map(([mesh], i) => [i, mesh])), show, dressed };
}
