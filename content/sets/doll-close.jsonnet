// Assembly and gait evidence: a crowd of one, the base set's player doll, walking as the crowd drives
// it, forward along its heading; this is not grounded-gameplay evidence.
local base = import 'base.jsonnet';
local overlay = import '../lib/overlay.libsonnet';

overlay.change(base, {
  'client.json': {
    window: { width: 2560, height: 1440 },
    world: { actors: 1, actor_kind: base['actors.json'].player },
  },
  'view.json': {
    render: { width: 2560, height: 1440 },
    fov_y_degrees: 50,
    camera: {
      travel_ms: 500,
      viewpoints: [
        { name: 'close', eye_m: [2, 9.1, -6], target_m: [0, 8.9, 1], hold_ms: 1000 },
        { name: 'side', eye_m: [8, 9.1, 1], target_m: [0, 8.9, 1], hold_ms: 1000 },
      ],
    },
  },
})
