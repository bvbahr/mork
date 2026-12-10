---
phase: execute
parent: U-LZQRHTQUBT7L3MAF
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
the actor record's last build on the wire (kind and saturating age in ticks, +2 B, PROTOCOL_DIGEST re-pinned); the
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
Shots (scripts/action.sh, content/sets/action.jsonnet, a headless builder), then the 8-player bandwidth run, CI.

## Evidence
- Two watchers see a place and a break start on the tick the edit lands, and alike:
  `server/tests/doll.rs` `two_watchers_see_a_place_and_a_break_start_on_the_tick_the_edit_lands_and_alike` passes
  (one run: Place applied at tick 143, Break at 158; each watcher saw 13 frames, every one deriving the edit's tick,
  the two lists equal).
- Only a build that changed the world is told: `server/src/sim.rs` `two_players_building_on_one_voxel_at_one_tick_change_it_once`.
- The strike over the walk, its fades and its aim: `core/tests/doll_gaits.rs`
  `a_strike_poses_the_upper_body_over_the_walk_fades_in_and_out_and_follows_the_look`; the table's action:
  `core/tests/actor_table.rs` `a_dolls_build_plays_on_from_where_it_was_set_and_ends_with_its_clip`; the client's
  derivation: `capi/src/remotes/tests.rs`.

## Harvest
- [ ] decision: a consequence of D-X64KZJS6PXJEYSZI: an actor's last build travels as state, its kind and its age in
  ticks saturating at 255, which plays nothing; a clip longer than 254 ticks is cut (at the 1000 Hz most a server ticks,
  0.254 s: the jab's 0.45 s plays whole up to 564 Hz)
- [ ] decision (slice/avatar DESIGN): the bone a strike aims with is content per role (`action.aim.breaking/placing`),
  as the jab strikes with the left arm; the layer's bone and its fade are content too
- [ ] process: owner judges in play the 90 ms fade in and out of the jab (content/packs/mork.body.libsonnet)
- perf: a striking doll costs one more clip sample and a slerp over the ~30 bones below the spine, and the actor record
  grows 2 B (34 B); the 8-player bandwidth is to be measured on the reference machine

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 the last build on the server and the wire, the client's action and the doll's action layer
