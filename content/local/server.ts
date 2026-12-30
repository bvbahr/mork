import viewDistance from './view_distance.ts';

export default {
  tick_hz: 30,
  port: 7777,
  threads: 2,
  idle_timeout_ms: 10000,
  join_patience_ms: 5000,
  content_patience_ms: 30000,
  capacity: {
    players: 8,
    pending_joins: 8,
    joins_in_flight: 8,
    control_streams: 1,
    input_streams: 1,
    // At 64 kbit/s up, either stream has four seconds of credit. Neither can starve the other.
    stream_receive_bytes: 32768,
    receive_bytes: 65536,
    // A quarter second at the 8 Mbit/s chunk burst, rounded up.
    send_bytes: 262144,
    // No client datagrams in play. Outbound, one second at 500 kbit/s steady.
    datagram_receive_bytes: 1024,
    datagram_send_bytes: 65536,
    // Regression threshold for the measured network-worker peak above an idle server, not a quota.
    network_peak_bytes: 131072,
    input_ring: 256,
    outbox: 64,
    answers_in_flight: 256,
    chunk_answers_in_flight: 32,
    loads_in_flight: 16,
    operator_requests: 32,
    actors: 16,
    characters: 256,
  },
  world: {
    checkpoint_s: 20,
    terrain_seed: 1618033988749,
    max_edited_chunks: 1024,
    max_felled_columns: 65536,
    view_distance: viewDistance.server,
    generation_threads: 2,
    digests_per_tick: 8,
    column_digests_per_tick: 2,
    desk_requests_per_tick: 22,
    desk_spawn_weight: 21,
    answers_per_tick: 512,
    stream_kbit_per_s: 8000,
    sim_reach: { horizontal_m: 16, vertical_m: 16 },
    chunk_loads_per_tick: 6,
    load_ticks: 2,
    interest: { horizontal_m: 96, vertical_m: 48 },
    // Another player within 64 m ranks above every zombie, and so is told at the freshest word (the owner, 2026-12-22,
    // `players-first` and `near-player`). A player farther off is not worth a place a zombie at arm's length would have.
    // What a tick has left over repeats the word of a zombie that hunts the client's player within 6 m and is not told
    // every tick, once that word is 3 ticks old (the owner's example). A player closes on a chasing zombie at up to
    // 8 m/s, 0.8 m in 3 ticks, so 6 m starts the turn before the zombie is within 5 m, where slice/told-close's
    // measurement counted it as close.
    told: {
      others_every_tick: 16,
      bytes_per_tick: 1536,
      losses_covered: 2,
      delay_ms: 100,
      near_player_m: 64,
      close_hunter_m: 6,
      close_turn_ticks: 3,
    },
    // A mob looks at each player on every fourth tick the sim runs (the owner, 2026-12-22, `every-fourth`): it notices
    // one who comes into view, or loses one behind a new wall or a light put out, up to 3 ticks late, may miss a
    // glimpse shorter than 4, and a horde's looks cost a quarter of looking every tick.
    look_every_ticks: 4,
    // What the kinds that bash leave behind (the owner: a block is whole again after a minute). 2048 blocks is far
    // more than a horde hits at once, and 4 breaks a tick is 120 a second, past what 100 hunters at a hit a second
    // break.
    bash: { damaged_blocks: 2048, breaks_per_tick: 4, damage_lasts_s: 60 },
    // Fixed table and unfolding/folding distances for herding kinds (slice/hordes). Margins add to
    // `world.interest.horizontal_m` so a server with another reach keeps the same separation between
    // unfolding (reach + 64 m), joining (64 m) and folding (reach + 128 m). The base game seeds none.
    herds: {
      max_herds: 64,
      max_members: 2048,
      max_per_herd: 128,
      unfold_margin_m: 64,
      fold_margin_m: 128,
      join_radius_m: 64,
      near_radius_m: 8,
      wide_radius_m: 32,
      widen_after_s: 10,
      fold_after_s: 60,
      body_area_m2: 4,
      edited_margin_m: 16,
    },
    herd_seeds: {} as Record<string, unknown>,
    mobs: {} as Record<string, unknown>,
  },
  players: {
    input_lead_ticks: 15,
    stale_after_ticks: 15,
    spawn_x: 0,
    spawn_z: 0,
    spawn_spacing_voxels: 32,
    keep_character_after_s: 600,
  },
  // How the server sends: BBR (experimental in quinn) with the tick's number first. In the impaired-link trials it
  // updated the game clock more smoothly and joined a slow link within the timeout where cubic did not, at the cost of
  // rarer, longer gaps on a shared link (owner, 2026-12-17, bbr-default = bbr-now).
  sending: {
    congestion: 'bbr',
    tick_first: true,
  },
  // A server is built on before a game is played on it: whoever joins may fly.
  devtools: {
    grant: 'everyone',
  },
};
