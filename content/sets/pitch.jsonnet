// Pitch evidence (scripts/pitch.sh): three scripted players stand side by side, looking up, level and down, and a
// fourth client shoots their dolls. The seats are 2 m apart along x on a flat of the base set's terrain, the first
// three at x -3.75, -1.75 and 0.25 m, all at z -1.75 m, standing about y -26 m, facing +z; the viewpoints look at
// them from in front and the right, a little above: the ground rises toward -x, so a camera on that side stands in a
// hill. The client draws no crowd, so the dolls are the players'.
local base = import 'base.jsonnet';
local overlay = import '../lib/overlay.libsonnet';

overlay.change(base, {
  'server.json': { players: { spawn_x: -8, spawn_z: -4, spawn_spacing_voxels: 4 } },
  'client.json': {
    window: { width: 1920, height: 1080 },
    visit: { centre: [0, -4, 0] },
    world: { actors: 0, view_distance: { horizontal_m: 16, vertical_m: 16 } },
  },
  'view.json': {
    render: { width: 1920, height: 1080 },
    fov_y_degrees: 40,
    camera: {
      travel_ms: 500,
      viewpoints: [
        { name: 'right', eye_m: [4.5, -24.2, 5.0], target_m: [-1.75, -25.0, -1.75], hold_ms: 1000 },
        { name: 'front', eye_m: [1.0, -24.4, 6.0], target_m: [-1.75, -25.0, -1.75], hold_ms: 1000 },
      ],
    },
  },
})
