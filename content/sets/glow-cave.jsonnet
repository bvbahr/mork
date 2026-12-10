// Carried light in a cave (scripts/glow.sh glow-cave): glow.jsonnet's watched player with the glowstick, spawned
// instead over voxel column (108, -77) of the shipped world's terrain seed, where it falls through the ground's
// thin skin into a hollow under rock: floor at y -14, roof at y -6, open to the sky only some ten voxels off,
// so that at the player's eye the sky light is 1 and no block light reaches, as a probe of the lit world found
// it. The viewpoints are inside the hollow, 3 m off along -x and -z. glow-cave-unlit.jsonnet is the same with an
// empty spawn kit. These numbers hold for the base set's terrain seed and worldgen: a change to either moves them.
local overlay = import '../lib/overlay.libsonnet';

overlay.change(import 'glow.jsonnet', {
  // Since main's spawn-standing a player stands on its column's highest solid voxel, the rock over the hollow,
  // so the set no longer reaches the hollow: it shot it before that merge, and needs a way in to shoot it again.
  'server.json': { players: { spawn_x: 108, spawn_z: -77 } },
  'view.json': {
    camera: {
      viewpoints: [
        // The doll's column centre is (54.25, -38.25) m and its feet at -6.5 m.
        { name: 'west', eye_m: [51.25, -4.792, -38.25], target_m: [54.25, -5.6, -38.25], hold_ms: 1000 },
        { name: 'north', eye_m: [54.25, -4.792, -41.25], target_m: [54.25, -5.6, -38.25], hold_ms: 1000 },
      ],
    },
  },
})
