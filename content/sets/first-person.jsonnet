// First-person evidence (scripts/first-person.sh): one scripted player stands in the first seat of the pitch set
// (content/sets/pitch.jsonnet), at x -15.25 m, z -23.25 m, facing +z on level ground, and the windowed client sees
// from its eyes as play does: looking ahead, down at its legs, down as steeply as play allows, jumping, walking,
// running, breaking and placing. The view is the base set's, as a player sees it; the client draws no crowd, so the
// only doll is the player's own.
local base = import 'base.jsonnet';
local overlay = import '../lib/overlay.libsonnet';

overlay.change(base, {
  'server.json': { players: { spawn_x: -31, spawn_z: -47, spawn_spacing_voxels: 4 } },
  'client.json': {
    visit: { centre: [-2, -5, -3] },
    world: { actors: 0, view_distance: { horizontal_m: 24, vertical_m: 16 } },
  },
})
