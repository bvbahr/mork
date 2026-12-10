// Gait evidence (scripts/walkers.sh): six scripted players, each holding the keys of one way of moving from
// once it lands (client/src/launch.h, --hold and --pace), stand, step sideways, walk, back away, jump and run,
// and a seventh client shoots their dolls. A player that goes somewhere also holds a turn key, at this set's
// turn rate, so that it goes round on a circle and stays in its viewpoint: at a walk's pace, 0.3 of the way,
// 1.5 m/s, its circle's radius is 0.68 m; at a run's, 5 m/s, 2.27 m.
//
// The stage is a building's flat roof of the base set's terrain seed, voxels x 36 to 67 and z -204 to -177,
// whose top face is at -6.0 m (roof): the open ground nowhere has a level patch a run's circle fits on, and a doll
// stepping down a slope is off the ground as often as on it. The players spawn high enough over the ground
// under the building to land on its roof, at voxel z -190 and x 36, 40, 44, 48, 52 and 56, in the order they
// join, the watching client's own player last, at 60. In metres the seats are at z -94.75 and x 18.25, 20.25,
// 22.25, 24.25, 26.25 and 28.25. One going forward, or backward turning the other way, goes round a centre
// +x of its seat; one stepping sideways round a centre +z of it, its circle reaching either side; the run's
// circle reaches 4.8 m along +x, short of the roof's edge at 34 m.
// These numbers hold for the base set's terrain seed: a change to it moves them.
local base = import 'base.jsonnet';
local overlay = import '../lib/overlay.libsonnet';

local z = -94.75;
// The dolls' hips over the roof, where the viewpoints look.
local hips = -5.1;
local walk = 0.68;
local run = 2.27;
// The roof's top face.
local roof = -6.0;
// A viewpoint `off` metres along +z of what it looks at, which is at x and dz along z from the seats' row.
local at(name, x, dz, off) = {
  name: name,
  eye_m: [x, -4.2, z + dz + off],
  target_m: [x, hips, z + dz],
  hold_ms: 1000,
};

overlay.change(base, {
  'server.json': {
    players: { spawn_x: 36, spawn_z: -190, spawn_spacing_voxels: 4, spawn_height_m: 20 },
  },
  'client.json': {
    window: { width: 1920, height: 1080 },
    visit: { centre: [3, -1, -12] },
    world: { actors: 0, view_distance: { horizontal_m: 24, vertical_m: 16 } },
  },
  'view.json': {
    render: { width: 1920, height: 1080 },
    fov_y_degrees: 35,
    camera: {
      travel_ms: 500,
      viewpoints: [
        // The six from in front and above, the run's circle included.
        { name: 'row', eye_m: [25.5, -0.5, -80.0], target_m: [25.5, hips, z], hold_ms: 1000 },
        at('idle', 18.25, 0, 3),
        at('strafe', 20.25, walk, 3),
        at('walk', 22.25 + walk, 0, 3),
        at('back', 24.25 + walk, 0, 3),
        // From just over the roof, its face edge on, so that a doll in the air shows clear of it.
        { name: 'jump', eye_m: [26.25, roof + 0.1, z + 7.5], target_m: [26.25, -4.6, z], hold_ms: 1000 },
        at('run', 28.25 + run, 0, 7.5),
      ],
    },
  },
})
