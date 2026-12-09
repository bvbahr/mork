// Pitch evidence (scripts/pitch.sh): three scripted players stand side by side, pitched up, level and down, and a
// fourth client shoots their dolls. The seats are 2 m apart along x, at x -15.25, -13.25 and -11.25 m, all at
// z -23.25 m, facing +z, on ground that worldgen makes level at voxel y -70 (feet at -34.5 m) under every seat and
// a voxel around it: a player stands on the highest column its collider overlaps, which is wider than a voxel. The
// viewpoints look at them from in front and to their left (+x), a little above; the ground straight in front
// rises over their feet. The client draws no crowd, so the dolls are the players'.
local base = import 'base.jsonnet';
local overlay = import '../lib/overlay.libsonnet';

overlay.change(base, {
  'server.json': { players: { spawn_x: -31, spawn_z: -47, spawn_spacing_voxels: 4 } },
  'client.json': {
    window: { width: 1920, height: 1080 },
    visit: { centre: [-2, -5, -3] },
    world: { actors: 0, view_distance: { horizontal_m: 16, vertical_m: 16 } },
  },
  'view.json': {
    render: { width: 1920, height: 1080 },
    fov_y_degrees: 40,
    camera: {
      travel_ms: 500,
      viewpoints: [
        { name: 'quarter', eye_m: [-8.25, -32.0, -18.75], target_m: [-13.25, -33.5, -23.25], hold_ms: 1000 },
        { name: 'profile', eye_m: [-7.25, -32.5, -19.75], target_m: [-13.25, -33.5, -23.25], hold_ms: 1000 },
      ],
    },
  },
})
