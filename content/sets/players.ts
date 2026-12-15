// What the eight players' frame sets share (frame-players, frame-eyes; `harness run frame-players`,
// whose definitions are in tools/harness/src/run/frame_run.rs): the base set, its
// view distance and its view, with the server's eight seats on walkers.content.ts's stage, the flat roof of a building
// of the base set's terrain seed, whose top face is at -6.0 m. The players spawn standing on the roof at voxel
// z -190 and x 36 to 64, 4 voxels apart, in the order they join, the windowed client's own player last, in the
// eighth seat; in metres the seats are at z -94.75 and x 18.25 to 32.25, 2 m apart, facing +z. The client draws no
// crowd, so the dolls are the players'. These numbers hold for the base set's terrain seed: a change to it moves them.

// The seats' row along z, the middle of the row along x, and the dolls' hips over the roof.
export const rowZ = -94.75;
export const middleX = 25.25;
export const hips = -5.1;

// The changes laid over the base set.
export const changes = {
  'server.json': { players: { spawn_x: 36, spawn_z: -190, spawn_spacing_voxels: 4 } },
  'client.json': { visit: { centre: [3, -1, -12] }, world: { actors: 0 } },
};
