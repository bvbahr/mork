import { ids } from '../packs.ts';
import viewDistance from './view_distance.ts';

export default {
  net_threads: 1,
  worker_threads: 2,
  window: { width: 1280, height: 720 },
  visit: { ticks: 20, timeout_ms: 30000, centre: [0, 1, 0] },
  world: {
    view_distance: viewDistance.client,
    // Where an actor's mesh gives way to a coarser one, and the share of triangles that one keeps: about a pixel of
    // error at each start. Provisional, judged in motion.
    actor_lod: [{ from_m: 20, keeps: 0.5 }, { from_m: 35, keeps: 0.25 }],
    // From where an actor is posed once in `every` frames instead of each, drawn as last posed between: where its
    // mesh is coarsest (the last `actor_lod` start) and it is small on screen, so a pose at most `every - 1` frames
    // old is least seen. Provisional, judged in motion. `every: 1` poses every actor every frame.
    actor_pose: { far_from_m: 35, every: 2 },
    // A kind whose own mesh has at most so many vertices is drawn depth first, up to the first `actor_lod` start: its
    // depth, then its light on the pixels seen alone. That pays its vertices twice, and saves lighting what a nearer
    // body covers. On the reference machine a crowd at arm's length won 2.9 ms by it with 528 vertices a body, and lost
    // 0.9 ms of the mean with 4,828 (2026-12-29); nothing between was measured. 0 draws none so.
    actor_depth_first_vertices: 1000,
    spare_slots: 64,
    // Ordinary play stands no client-only crowd: a player meets only the server's mobs, which the server knows and
    // which hunt. A bench or trial that wants a crowd sets its own count.
    actors: 0,
    // A crowd mixes every kind; a scenario of one kind names it here.
    actor_kind: null as string | null,
    // Or a count a kind, which adds up to `actors`: a crowd of the mix a workload names.
    actor_counts: {} as Record<string, number>,
    // Or the crowd framed by distance, as a horde closing in would stand: a share of it, nearest first, in each band
    // between the distances the levels and the far pose change at, from `nearest_m` to `depth_m` past the last, and
    // `front_percent` of each band within `front_degrees` in front (+z): where they stand, a walker's circle centred
    // there and its walk taking it up to a couple of metres off. No shares, the grid.
    crowd_bands: { percent: [] as number[], nearest_m: 2, depth_m: 15, front_percent: 80, front_degrees: 90 },
    // The most of the server's actors the client draws, its own among them: a server announcing more is declined.
    // The milestone's horde of 256 is the bound; every set this repo ships announces at most it.
    remote_actors: 256,
    remote_easing: { blend_per_s: 12, turn_left_percent: 5, step_ms: 200, snap_m: 3 },
    mesh_pages_per_column: [72, 21, 13],
    // A build a tick for the round trips of the longest lead the server allows would need more; at the rtt a
    // player plays at, a tenth of a second, this holds the builds in flight, the landed ones waiting for their
    // chunk's edit, and room to spare.
    predicted_builds: 32,
    // Shown slots for drawing chunks with predicted builds: 2 * C = 54 for the 5 m reach box bound (C = 27),
    // giving each chunk in reach a second slot for rebuilding while meshes pin the old one.
    predicted_slots: 54,
  },
  // Ticks every input is stamped further ahead than the round trip asks, so that a lost upstream packet's retransmit
  // lands before the input falls due. 0 is the settled rule (D-3DHMLFXBHQKGS7FD); a set that trials a longer lead
  // names its ticks here (`horde-lead-trial.content.ts`).
  input_lead_margin_ticks: 0,
  controls: {
    full_turn_ms: 2850,
    // F held this long grabs a ladder; a release sooner lets go.
    hold_ms: 500,
    place_block: `${ids.buildingBlocks}:wood`,
    kit_slot_keys: ['1', '2', '3', '4', '5', '6', '7', '8', '9'],
    // Where block-game players look for the debug text; F9 sits clear of Alt+F4.
    debug_text_key: 'F3',
    profile_key: 'F9',
    // Where browsers keep their developer tools; nothing else here takes it.
    devtools_key: 'F12',
    // The pane for how far the player sees. F8 is free beside the other function keys.
    view_settings_key: 'F8',
    // A tenth of a degree a count.
    mouse: { full_turn_counts: 3600, invert_pitch: false },
  },
  pump: {
    events: 256,
    completions: 256,
    held_changes: 128,
    view_distance_checks: 4096,
    held_checks: 4096,
    mesh_checks: 512,
    retries: 256,
  },
  profiling: {
    // A minute of frames at 60 a second, so a profile taken after a stutter still holds it.
    frames_kept: 3600,
    // Long enough for a figure to hold still, short enough to be of what was just seen.
    window_ms: 1000,
    profiles_kept: 8,
  },
  debug_text: {
    // The owner's four steps: the state lines with the compact figures for play, the table in their
    // place for a closer look with the world beside it, the compact figures alone, then nothing.
    cycle: ['state-and-figures', 'state-and-table', 'figures', 'hidden'],
    // Play shows the state lines and the figures; a scripted run keeps its state lines alone, so
    // its shots hold still.
    play_start: 'state-and-figures',
    scripted_start: 'state',
    // A few times a second: the digits hold still long enough to read.
    redraw_ms: 250,
    profile_shown_ms: 5000,
  },
  // On until BETA; the server still grants each mechanism or not (server.ts's devtools.grant).
  devtools: {
    enabled: true,
    tools: [
      { id: 'flight', words: `${ids.ui}:flight`, key: 'F', mechanism: 'fly' },
      { id: 'noclip', words: `${ids.ui}:noclip`, key: 'N', mechanism: 'fly_through' },
    ],
  },
  // The floor keeps a small machine able to play; the share lets a large one see farther without one
  // game taking the machine.
  memory_budget: { floor_mib: 2048, system_share: 0.125 },
  // The client's own content and the content of the servers it joined last.
  content_cache_entries: 32,
};
