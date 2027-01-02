// The places of the base set's map that sets, tests and runs stand on, each named once: a spawn voxel, the height of
// the ground there (the topmost solid voxel, or the floor under a roof), and what the place promises. A test holds
// every promise against the map (`core/src/world/ground/places_tests.rs`), so that a change of the map that moves a
// place fails by the place's name. Voxels are half a metre. They are natural ground or a road wherever that will do,
// as houses change with each step of their finish.

export interface Place {
  spawn: [x: number, z: number];
  ground: number;
  sky: 'open' | 'roofed';
  // No sky light reaches the air a body stands in at the spawn and about it.
  dark?: true;
  under: 'road' | 'natural';
  // Over a square about the spawn, without a building: the most the ground's height differs, and for a natural place
  // no road.
  level?: { metres: number; within_voxels: number };
  // A building's door: its wall's voxel coordinate on the axis it faces, its lower one along the wall, and the way
  // out of it.
  door?: { wall: number; lateral: number; facing: Facing };
  // A wall's voxel with open air on the side it faces.
  wall?: { voxel: Voxel; facing: Facing; block: string };
  // Between two columns, both counted, without a building or a plant: the most the ground's height differs.
  even?: { from: Column; to: Column; within_voxels: number };
  // Single columns by their topmost voxel, for a rise or a step that a picture shows, and the block it is of where the
  // picture is of that block.
  tops?: readonly { at: Column; top: number; block?: string }[];
  // Whole faces: each voxel between two, both counted, is of one of the blocks, each of the blocks is there, and as
  // many voxels before each are open.
  faces?: readonly { from: Voxel; to: Voxel; facing: Facing; blocks: readonly string[]; open_voxels: number }[];
  // In at least so many chunk columns of a rectangle, counted from the one of the column `from`, the ground reaches the
  // top voxel of its chunk, so that a block cracked there is at the edge of two chunks.
  full_chunks?: { from: Column; wide: number; deep: number; at_least: number };
  // No ground or building higher than the voxel over a square about the spawn, so that an eye above it sees as far.
  lookout?: { metres: number; top: number };
  // The homes of hordes, each of which a body walks to from the spawn, or from anywhere as far beside the way as the
  // circle about a home reaches, without a step of more than one voxel and with no building in the way; and how far
  // from a home the nearest building is at least, so that a horde that roams stays on open land.
  homes?: { at: readonly Column[]; circle_metres: number; no_building_metres: number };
}

export type Facing = '+x' | '-x' | '+z' | '-z';
type Column = readonly [x: number, z: number];
type Voxel = readonly [x: number, y: number, z: number];

const BRICK = 'mork.building-blocks:brick';
const WOOD = 'mork.building-blocks:wood';
const CONCRETE = 'mork.manufactured-blocks:concrete';
const GLASS = 'mork.structures:glass';

export default {
  // The gravel road 150 m south of the first village, where `new-ground` spawns, and from over which the coarse looks
  // see as far as the land is held.
  road_spawn: { spawn: [-705, 331], ground: 11, sky: 'open', under: 'road', lookout: { metres: 128, top: 32 } },
  // For pictures: the same road, where 12 m of it and its verges lie level to the voxel.
  stage: { spawn: [-705, 342], ground: 11, sky: 'open', under: 'road', level: { metres: 12, within_voxels: 0 } },
  // For hordes and crowds.
  field: { spawn: [-690, 787], ground: 8, sky: 'open', under: 'natural', level: { metres: 55, within_voxels: 1 } },
  // For the load scenario's roof, desk edits, ring and pursuit, in the spawn's square of the map.
  scenario: { spawn: [-745, 324], ground: 12, sky: 'open', under: 'natural', level: { metres: 32, within_voxels: 1 } },
  // For what needs the dark: inside a road's tunnel, where no sky light reaches. A house's panes may come to be
  // seen through.
  tunnel: { spawn: [-444, 4283], ground: 58, sky: 'roofed', dark: true, under: 'road' },
  // Before the north door of a brick house of the first village, with level ground for a player to stand back and a pack
  // to come to the door: none of it may walk into a pit (B-B5ZEXVWFV2NOFQQK).
  door: {
    spawn: [-700, 564],
    ground: 10,
    sky: 'open',
    under: 'natural',
    door: { wall: 570, lateral: -700, facing: '-z' },
    even: { from: [-718, 556], to: [-690, 566], within_voxels: 1 },
  },
  // Two metres west of the same house's west wall.
  brick_wall: {
    spawn: [-714, 575],
    ground: 11,
    sky: 'open',
    under: 'natural',
    wall: { voxel: [-710, 14, 575], facing: '-x', block: BRICK },
  },
  // For a row of walkers seen side by side, longer than the stage is level.
  meadow: {
    spawn: [-776, 694],
    ground: 10,
    sky: 'open',
    under: 'natural',
    even: { from: [-782, 688], to: [-742, 700], within_voxels: 1 },
  },
  // For a body's size against the world: level ground before the steps of a lone house's north door, one and two voxels
  // over it. The land itself lies in slopes and has no such measure.
  doorsteps: {
    spawn: [-2248, -65],
    ground: -3,
    sky: 'open',
    under: 'natural',
    door: { wall: -58, lateral: -2252, facing: '-z' },
    even: { from: [-2262, -66], to: [-2236, -63], within_voxels: 0 },
    tops: [
      { at: [-2252, -61], top: -2 },
      { at: [-2252, -60], top: -1 },
    ],
  },
  // For a flashlight that lights the upper half of a body alone: from the spawn the land rises to a crest and falls
  // behind it to where the body stands.
  crest: {
    spawn: [-3056, -3856],
    ground: 137,
    sky: 'open',
    under: 'natural',
    even: { from: [-3064, -3858], to: [-3048, -3840], within_voxels: 5 },
    tops: [
      { at: [-3056, -3850], top: 139 },
      { at: [-3056, -3842], top: 136 },
    ],
  },
  // For cracks on each kind of block: a brick shop's west wall with a dirt road before it and the ground rising to it,
  // a ladder on its stairs' wall seen through the room before that, and a concrete shop's west wall behind it.
  shops: {
    spawn: [-10644, 7684],
    ground: 7,
    sky: 'open',
    under: 'natural',
    faces: [
      {
        from: [-10638, 10, 7676],
        to: [-10638, 17, 7691],
        facing: '-x',
        blocks: [BRICK, GLASS, WOOD],
        open_voxels: 7,
      },
      {
        from: [-10620, 10, 7678],
        to: [-10620, 13, 7679],
        facing: '-x',
        blocks: ['mork.structures:ladder_px'],
        open_voxels: 16,
      },
      {
        from: [-10580, 10, 7680],
        to: [-10580, 17, 7695],
        facing: '-x',
        blocks: [CONCRETE, GLASS, WOOD],
        open_voxels: 12,
      },
    ],
    tops: [
      { at: [-10645, 7696], top: 7, block: 'mork.natural-world:dirt' },
      { at: [-10644, 7679], top: 7 },
      { at: [-10642, 7679], top: 8 },
      { at: [-10639, 7679], top: 9 },
    ],
  },
  // For cracks in as many chunks as one picture can hold.
  plain: {
    spawn: [1392, -240],
    ground: -1,
    sky: 'open',
    under: 'natural',
    full_chunks: { from: [1312, -304], wide: 9, deep: 8, at_least: 64 },
  },
  // For a horde that travels, far from any settlement: it lives 250 m south of the spawn and roams 150 m.
  far_country: {
    spawn: [7808, 7756],
    ground: 0,
    sky: 'open',
    under: 'natural',
    homes: { at: [[7808, 8256]], circle_metres: 16, no_building_metres: 214 },
  },
  // The same country, for a night among four hordes that live 75 m from the spawn on every side and roam 115 m.
  far_night: {
    spawn: [7808, 8256],
    ground: 6,
    sky: 'open',
    under: 'natural',
    homes: {
      at: [
        [7808, 8406],
        [7808, 8106],
        [7958, 8256],
        [7658, 8256],
      ],
      circle_metres: 16,
      no_building_metres: 179,
    },
  },
} as const satisfies Record<string, Place>;
