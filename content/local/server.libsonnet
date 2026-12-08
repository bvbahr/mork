{
  "tick_hz": 30,
  "port": 7777,
  "threads": 2,
  "idle_timeout_ms": 10000,
  "join_patience_ms": 5000,
  "capacity": {
    "players": 8,
    "pending_joins": 8,
    "input_ring": 256,
    "outbox": 64,
    "answers_in_flight": 256,
    "chunk_answers_in_flight": 32,
    "loads_in_flight": 16,
    "operator_requests": 32,
    "actors": 16,
    "characters": 256
  },
  "world": {
    "terrain_seed": 1618033988749,
    "max_edited_chunks": 1024,
    "view_distance_horizontal_m": 128,
    "view_distance_vertical_m": 48,
    "generation_threads": 2,
    "digests_per_tick": 8,
    "column_digests_per_tick": 2,
    "desk_requests_per_tick": 24,
    "answers_per_tick": 512,
    "stream_kbit_per_s": 8000,
    "sim_horizontal_m": 16,
    "sim_vertical_m": 16,
    "chunk_loads_per_tick": 6,
    "load_ticks": 2,
    "interest_horizontal_m": 96,
    "interest_vertical_m": 48
  },
  "players": {
    "input_lead_ticks": 15,
    "stale_after_ticks": 15,
    "spawn_x": 0,
    "spawn_z": 0,
    "spawn_spacing_voxels": 32,
    "spawn_height_m": 6,
    "keep_character_after_s": 600
  }
}
