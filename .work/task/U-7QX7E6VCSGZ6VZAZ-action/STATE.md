---
phase: execute
parent: U-LZQRHTQUBT7L3MAF
awaiting: owner
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - 'slice/avatar PLAN.md step 5''s done-when criteria hold: a second and a third client see break and place on the tick the edit lands, alike; 8-player bandwidth measured; shots'
  - CI green on the branch
---

# task/action

## Purpose
A player's dig and place show on its doll on every client: the server's build state, the wire record, the protocol bump and the action layer (slice/avatar PLAN.md step 5, DESIGN.md)

## Scope
In: the server's last build per actor (kind and the tick it took effect, set only by a build that changed the world);
the actor record's last build on the wire (kind and a u16 saturating age in ticks, +3 B, PROTOCOL_DIGEST re-pinned;
a doll whose action clip outlasts the age told at the fastest tick rate is refused at load); the
client deriving a doll's action from it on one time base (re-anchored to the age told, played on by frame dt); the
doll's action layer (content: the layer's bone, its fade, the bone each role aims with; the strike over the walk,
faded in and out, its striking shoulder turned by the whole pitch); a three-client scenario; shots; the 8-player
bandwidth measured on the reference machine.
Out: the client's own player's strike (it draws no doll of itself); sounds; hit reactions; mobs striking (a mob ignores
an action); any change to the jab's clip.

## Context & constraints
State, not events (D-X64KZJS6PXJEYSZI): the last build travels as state in every snapshot, so a lost datagram loses
nothing and a client joining late sees a strike in progress at its phase. The order of the layers is DESIGN section 3's:
turn, action, pitch, aim. Aim is the residual pitch at the striking shoulder (D-T4XN34WA533CVCBK). Static allocation
(D-PSG42SGCEEZ762OS): the table's doll state grows by one `Option<Action>`, no allocation on set or pump. The protocol's
digest is derived from source (D-4Y4EBIKXBMFBDA77); the ALPN stays.


## Next
Awaiting the owner: the strike's look and the jab's 90 ms fade, on the sheet drive-calls/2026-12-10-action/2026-12-10-action.ask.json (dert shelf). Merged to main f828c217; then apply the answers (content/packs/mork.body.libsonnet for a rework) and close.

## Evidence
- Two watchers see a place and a break start on the tick the edit lands, and alike:
  `server/tests/doll.rs` `two_watchers_see_a_place_and_a_break_start_on_the_tick_the_edit_lands_and_alike` passes
  (one run: Place applied at tick 139, Break at 154; each watcher drew 4 to 5 frames of each strike, a frame after
  each snapshot, every one of both watchers deriving the build's kind and the edit's tick; 5 runs of 5 passed).
- Shots: `scripts/action.sh` (content/sets/action.jsonnet; headless players build by `--break-every/--place-every`,
  which the headless client now plays) drawn in software on the build host: two builders mid-strike beside one
  standing by. The scenario runs in CI's Scenarios step; run 48484090323's shots (at f2bcc672, fetched with
  scripts/ci-shots.sh) are on the dert shelf, drive-calls/2026-12-10-action/ci-action: http://10.11.1.15:8765/_/s/7bopjafcwb
- 8-player bandwidth, measured on the reference machine at 9e9f145b (`mise run deploy U-7QX7E6VCSGZ6VZAZ world
  --ignored --exact dig::eight_players_building_in_view`, exit 0, others 0.7 % of the CPU, governor powersave;
  logs copied to the dert shelf, drive-calls/2026-12-10-action/bandwidth-9e9f145b: http://10.11.1.15:8765/_/s/ka7taipf34): eight players 2 m apart, all in one
  another's interest, at 30 Hz: standing 137 kbit/s to the busiest; building, a build each every 4 ticks (562 sent,
  278 breaks and 281 placings applied in 10 s), 174 kbit/s; tick busy p99 416..419 us thread CPU; 0 missed ticks.
  Both within the steady (256) and burst (8000 kbit/s) limits. That run had a 2 B last build (a u8 age); the review
  widened the age to u16, 3 B an actor (35 B record), which adds by arithmetic 8 x 1 B x 8 bit x 30 Hz = 1.92 kbit/s:
  about 139 kbit/s standing and 176 building; the last build is 8 x 3 B x 30 Hz = 5.8 kbit/s of it.
- Every clip plays whole: an age is a u16 saturating at 65535, told up to 65534 ticks, so a clip of up to
  `LONGEST_BUILD_CLIP_SECONDS` (65.535 s) plays whole at the 1000 Hz most a server ticks; the base jab and hook
  (0.45 s, 450 ticks at 1000 Hz) do; a longer action clip is refused at load (`core/tests/doll.rs`
  `the_action_layer_is_below_the_root_aims_within_itself_and_fades_within_its_clips`, 65.536 s refused). The boundary:
  `core/src/protocol.rs` `a_last_build_s_age_saturates`; a strike told at age 65534, 8 ms before its clip's end,
  plays on through lost snapshots to the end and no further: `capi/src/remotes/tests.rs`
  `a_strike_told_as_its_age_nears_its_limit_plays_on_through_lost_snapshots_to_its_clip_s_end`.
- Only a build that changed the world is told: `server/src/sim.rs` `two_players_building_on_one_voxel_at_one_tick_change_it_once`.
- The strike over the walk, its fades and its aim: `core/tests/doll_gaits.rs`
  `a_strike_poses_the_upper_body_over_the_walk_fades_in_and_out_and_follows_the_look` (half way through each fade
  the layer's root is half way from the walk's turn to the clip's, and the hand is at neither; a weight of 1 across
  the interior fails it, checked by mutation); the table's action:
  `core/tests/actor_table.rs` `a_dolls_build_plays_on_from_where_it_was_set_and_ends_with_its_clip`; the client's
  derivation: `capi/src/remotes/tests.rs`.
- Merged to main f828c217: CI 48484090323 green on f2bcc672 (both jobs); the full suite on the merged tree 636 of 637, the one a_join_among_seven_idle_players_misses_no_tick passing alone 3 of 3 (B-LCRKFUSRH743OFQ5). Decisions D-N6QU5CUSP5XM562R and D-I6VP3EWLJR2UUE7C recorded on main.

## Harvest
- [x] decision (D-N6QU5CUSP5XM562R): a consequence of D-X64KZJS6PXJEYSZI: an actor's last build travels as state, its kind and its age in
  ticks, a u16 saturating at 65535, which plays nothing; no clip is cut: a doll whose action clip outlasts the age told
  at MAX_TICK_HZ (65.535 s at 1000 Hz) is refused at load
- [x] decision (D-I6VP3EWLJR2UUE7C): the bone a strike aims with is content per role (`action.aim.breaking/placing`),
  as the jab strikes with the left arm; the layer's bone and its fade are content too
- [ ] process: owner judges in play the 90 ms fade in and out of the jab (content/packs/mork.body.libsonnet)
- perf: a striking doll costs one more clip sample and a slerp over the ~30 bones below the spine, and the actor record
  grows 3 B (35 B), 5.8 kbit/s a player with eight in view at 30 Hz; the 8-player rate on the reference machine is
  measured there with the 2 B record: 137 kbit/s standing, 174 building, to the busiest of eight in view (about 139
  and 176 with the third byte, by arithmetic); gap: the pose cost of a striking doll is not timed (the frame runs pose
  no striking doll)
- [x] backlog (folded into slice/avatar PLAN step 7): perf: time the posing of striking dolls on the client, eight builders striking in view, on the
  reference machine (fold into slice/avatar's planned eight-animated-player measurement)
- [ ] process: owner judges the strike in the shots: a builder looking down at -0.1 turns bends its head and spine
  forward over the jab, and the far builder's arm passes into the block it placed

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 the last build on the server and the wire, the client's action and the doll's action layer
- 2026-12-10 shots (scripts/action.sh, the headless client builds), the 8-player in-view bandwidth scenario
- 2026-12-10 the 8-player bandwidth measured on the reference machine
- 2026-12-10 review: the age widened to u16 and long action clips refused at load; the fade test made independent
- 2026-12-10 main merged in (game time on the wire, the sky); PROTOCOL_DIGEST re-pinned over both changes
- 2026-12-10 main merged in (walkers, the headless client's walk): the headless client walks and builds
