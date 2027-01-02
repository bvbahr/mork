// What the eight players' frame sets share (frame-players, frame-eyes; `harness run frame-players`,
// whose definitions are in tools/harness/src/run/frame_run.rs): the new ground, its view distance and its view, with the
// server's eight seats on the level stage (places.ts), a road whose top face is at 6.0 m. The players spawn there at
// voxel z 342 and x -719 to -691, 4 voxels apart, in the order they join, the windowed client's own player last, in the
// eighth seat; in metres the seats are at z 171.25 and x -359.25 to -345.25, 2 m apart, facing +z. The client draws no
// crowd, so the dolls are the players'. These numbers hold for the map: a change to it moves them.
import places from './places.ts';

const [STAGE_X, STAGE_Z] = places.stage.spawn;
const SPACING = 4;
// The first seat's voxel: the eight stand about the stage's middle.
const FIRST_X = STAGE_X - (7 * SPACING) / 2;

// The seats' row along z, the middle of the row along x, and the dolls' hips over the road, in metres.
export const rowZ = STAGE_Z / 2 + 0.25;
export const middleX = STAGE_X / 2 + 0.25;
export const hips = (places.stage.ground + 1) / 2 + 0.9;

// The changes laid over the new ground.
export const changes = {
  'server.json': { players: { spawn_x: FIRST_X, spawn_z: STAGE_Z, spawn_spacing_voxels: SPACING } },
  'client.json': {
    visit: { centre: [middleX, hips, rowZ].map((metres) => Math.floor(metres / 8)) },
    world: { actors: 0 },
  },
};
