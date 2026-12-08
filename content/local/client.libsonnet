local ids = import '../packs.libsonnet';

{
  "net_threads": 1,
  "worker_threads": 2,
  "window": { "width": 1280, "height": 720 },
  "visit": { "ticks": 20, "timeout_ms": 30000, "centre": [0, 1, 0] },
  "world": {
    "view_distance": { "horizontal_m": 128, "vertical_m": 48, "coarse_beyond_m": [48, 96] },
    "spare_slots": 64,
    "actors": 3,
    "remote_actors": 16,
    "remote_blend_per_second": 12,
    "remote_carry_ms": 250,
    "mesh_pages_per_column": [72, 21, 13]
  },
  // The crowd's actors mix every kind; a scenario of one kind names it here.
  "crowd_kind": null,
  "controls": { "full_turn_ms": 2850, "place_block": ids.buildingBlocks + ":brick" },
  "pump": {
    "events": 256,
    "completions": 256,
    "held_changes": 128,
    "view_distance_looks": 4096,
    "held_looks": 4096,
    "mesh_looks": 512,
    "retries": 256
  }
}
