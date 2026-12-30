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
  wall?: { voxel: [x: number, y: number, z: number]; facing: Facing; block: string };
}

export type Facing = '+x' | '-x' | '+z' | '-z';

export default {
  // The gravel road 150 m south of the first village, where `new-ground` spawns.
  road_spawn: { spawn: [-705, 331], ground: 11, sky: 'open', under: 'road' },
  // For pictures: the same road, where 12 m of it and its verges lie level to the voxel.
  stage: { spawn: [-705, 342], ground: 11, sky: 'open', under: 'road', level: { metres: 12, within_voxels: 0 } },
  // For hordes and crowds.
  field: { spawn: [-690, 787], ground: 8, sky: 'open', under: 'natural', level: { metres: 55, within_voxels: 1 } },
  // For the load scenario's roof, desk edits, ring and pursuit, in the spawn's square of the map.
  scenario: { spawn: [-745, 324], ground: 12, sky: 'open', under: 'natural', level: { metres: 32, within_voxels: 1 } },
  // For what needs the dark: inside a road's tunnel, where no sky light reaches. A house's panes may come to be
  // seen through.
  tunnel: { spawn: [-444, 4283], ground: 58, sky: 'roofed', dark: true, under: 'road' },
  // Before the south door of a brick house of the first village.
  door: {
    spawn: [-700, 564],
    ground: 10,
    sky: 'open',
    under: 'natural',
    door: { wall: 570, lateral: -700, facing: '-z' },
  },
  // Two metres west of the same house's west wall.
  brick_wall: {
    spawn: [-714, 575],
    ground: 11,
    sky: 'open',
    under: 'natural',
    wall: { voxel: [-710, 14, 575], facing: '-x', block: 'mork.building-blocks:brick' },
  },
} as const satisfies Record<string, Place>;
