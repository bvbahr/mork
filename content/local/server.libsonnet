{
  "tick_hz": 30,
  "port": 7777,
  "threads": 2,
  "idle_timeout_ms": 10000,
  "join_patience_ms": 5000,
  "content_patience_ms": 30000,
  "capacity": {
    "players": 8,
    "pending_joins": 8,
    "joins_in_flight": 8,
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
    "view_distance": { "horizontal_m": 128, "vertical_m": 48 },
    "generation_threads": 2,
    "digests_per_tick": 8,
    "column_digests_per_tick": 2,
    "desk_requests_per_tick": 24,
    "answers_per_tick": 512,
    "stream_kbit_per_s": 8000,
    "sim_reach": { "horizontal_m": 16, "vertical_m": 16 },
    "chunk_loads_per_tick": 6,
    "load_ticks": 2,
    "interest": { "horizontal_m": 96, "vertical_m": 48 },
    "mobs": {}
  },
  "players": {
    "input_lead_ticks": 15,
    "stale_after_ticks": 15,
    "spawn_x": 0,
    "spawn_z": 0,
    "spawn_spacing_voxels": 32,
    "keep_character_after_s": 600
  },
  // A server is built on before a game is played on it: whoever joins may fly.
  "devtools": {
    "grant": "everyone"
  }
}
