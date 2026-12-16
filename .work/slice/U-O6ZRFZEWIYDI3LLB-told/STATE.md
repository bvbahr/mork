---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-15
success_criteria:
  - 'Tracer: the clean and impaired demo servers run a horde set with at least 48 zombies within the sim''s 16 m reach of the spawn; two players following them see every one, and the owner has seen it in play'
  - 'Wire: module and scenario tests show the own actor and the K highest-priority others (K from content, 16 by default) told every tick, every other told actor sent within 0.5 s, and overload handled by the owner-approved policy (call 4) and counted'
  - 'Expiry and ordering: under the scripted loss trace of the milestone''s DESIGN.md, no ghost outlives E_t (48 ticks, 1.6 s, by default) after its last heard word and no living actor within the trace is expired; module tests pass for a previously unheard update arriving past the expiry horizon, a word after its actor''s departure, every departure repeat lost, a late departure repeat keeping its own tick and removing neither a re-entered actor nor a new occupant, 32 unseen replacements taken as a new actor (also as the first packet after complete silence, the old actor and its light retired before incarnations are compared), a word at exactly E_t, reordering within and across ticks, and a freed slot held back past E_t; beyond the trace the only effect is a counted pop'
  - 'Consumers: the client''s receive path, remotes, placement judgement (conservative on incomplete or overloaded told sets), the test view and the replica''s actor lights each take partial snapshots, each held by a regression test written before the sender changed (separated parts, a missing part, silent ticks at the floor, light-slot pressure without a panic, a carried light put away and taken out across parts)'
  - 'Identity: the server keys actors, hunt targets, desk handles and wander streams by a generational handle, and the wire keeps the slot as its id'
  - 'Remotes: the client''s remote table lies in the session block, sized from the announced actor capacity, indexed by id with the per-slot watermarks beside it, held by the counting-allocator test; a remote is kept until departure, replacement or expiry, and a teleport snaps it'
  - 'Scale gate: on the reference machine scenario-world runs R128 concentrated and spread with the busiest of eight concurrent full-view clients at most 500 kbit/s steady and tick CPU p99 at most 8 ms, and the frame scenario holds D128 told by the server by day; D-CBCY4M2MH23FPM7A says 500 kbit/s and world.steady holds the horde figure. A tick gate that fails before tiers moves by name to slice 5, and a frame gate that fails before crowd-draw moves to slice 2''s merged rerun (at the latest slice 8), each recorded in the milestone, so the slice closes on the rest'
---

# slice/told

## Purpose
Milestone horde's slice 1, the frontier's tracer for criterion 4: two players follow a horde of more than 31 server zombies and see every one of them, within the 500 kbit/s steady downlink. Today a client is told at most the nearest 31 actors a tick in one datagram that every consumer takes as the whole set, so the horde cannot be seen at all.

## Scope
In:
- the unchanged-sender baseline: the shared world scenario's hunt extended to 32 and then 128 desk-spawned hunters, and eight concurrent full-view clients, before anything else changes;
- D-CBCY4M2MH23FPM7A amended to 500 kbit/s steady down (owner, 2026-12-13, link-1m), at the first step's start;
- the server's generational actor handle (desk, hunt targets, wander streams), the wire keeping the slot;
- the wire's decision record, then the bounded per-client sender: parts of a tick under a byte budget from content, class guarantees, departures with their own tick, the expiry horizon and the server's slot reuse bound;
- every consumer of the actors frame made safe for partial snapshots, with regression tests before the sender changes;
- the client's remote table in the session block, expiry by E_t, and teleports snapped;
- a 48-zombie demo set on the clean and impaired demo servers;
- the scale gate at R128 and D128.

Out:
- stepping actors beyond the sim's 16 m reach, and activity tiers: slice 5 (tiers), which carries B-AKJYSKDQR6PKSYQO's stepping half;
- the actors' draw cost: slice 2 (crowd-draw);
- the steady uplink and the edit-burst criteria of B-2A7BOWBMRMBGMAOP, which stay in that item;
- the meshing workers' scratch of B-YPZKNWQ6F4WOIWVI, which stays in that item;
- a smaller actor record or a wider incarnation (identity is protected by time, not width);
- predicting other actors (D-ZCXI4AUT53R6AEKI; slice 7 measures the verdict).

## Context & constraints
- **Design:** the milestone's DESIGN.md (Replication, Expiry and ordering, Each consumer changes with the wire) is this slice's design; the wire's own decision record (step 3) settles the format of parts, departures and priorities. PLAN.md here orders the work.
- **Already true:** the milestone's DESIGN.md, What exists, lists the code each step changes: `Interest::select` keeps the nearest 31, `Sim::tell` sends one `Actors` datagram a tick, every consumer takes it as the whole set, and the replica's `tell_light` panics past its slots.
- **Must stay true:**
  - the cornerstones: per-build determinism (D-276Z5EFVMZJ73CIW); static allocation sized from declared capacities, each enlarged table's footprint stated at freeze and held by zero-allocation tests (D-PSG42SGCEEZ762OS); the authoritative server, whose clients never write table actors (D-B55FU43Y54ZJ5EEM, D-SMS3YQGY5HXLLELU); mechanisms in the engine with counts, K, L and the byte budget in content (D-3POLEMZNRYHNLS6C);
  - the actor record has no spare byte (L-LV4XWVD3MPHJB3NI, D-WVI7RZ4E2DOVIKAN);
  - an actor the client cannot light is told to the slots as unlit (D-SQ2DTK2XMIEMFHXM), and a carried light belongs to its actor even when it is not drawn (D-KVS3DS6QHWFJRKUP);
  - clients never predict other actors (D-ZCXI4AUT53R6AEKI).
- **Owner calls** (sheet `drive-calls/2026-12-15-horde-and-backlog.ask.json`, answered 2026-12-15): call 2 is zombie-only, so step 2b (gorehorn's content) is dropped and D128 is 126 zombie_1 and two players' dolls; call 4 is the default (K 16, the lowest-priority actors leave the told set as counted departures, E_t 48 ticks), so step 3's wire decision may proceed. Calls 1 and 3 are the defaults.
- **Budgets** (D-CBCY4M2MH23FPM7A, the reference machine, powersave): tick CPU p99 8 ms; steady downlink 500 kbit/s per player after the amendment; the frame as the milestone states it.
- **Runs, named up front** (one serial queue on the reference machine): `mise run deploy U-O6ZRFZEWIYDI3LLB scenario-world` at step 1 (baseline) and step 6 (R128); the frame scenario with D128 told by the server at step 6.
- **Absorbed backlog:**
  - B-AKJYSKDQR6PKSYQO (Origin, below): its replication half; the stepping half is slice 5's.
  - B-DB445PHF25GQVI2G: the server adopts the generational handle (`server/src/actors.rs#ActorHandle`, as `core/src/actors/table.rs` has) for actors, hunt targets, desk calls and wander streams, and the wire keeps the slot as its id (owner, 2026-12-08; overarching reviews 43 and 46 found it a defect on main); done in step 2a.
  - B-NOR756USZ5J22677: another actor's blend eases a teleport; only a gap past `MAX_MOVE_METRES` (now `core/src/actors/position.rs`) goes there at once (`capi/src/remotes.rs#Remotes::advance`), unlike the own actor's step lag, which a teleport ends.
  - B-YPZKNWQ6F4WOIWVI, its remote half: `capi/src/remotes.rs#Remotes` keeps a `Vec<Remote>` found by linear search outside the session block.
  - B-2A7BOWBMRMBGMAOP, its steady downlink half: the busiest of eight full-view players over settled phases, join excluded, held to 500 kbit/s in `world.steady`, and D-CBCY4M2MH23FPM7A amended.
- **Edit bursts:** the owner's link-1m ruling also sets the edit-burst limit. The 2026-12-15 backlog cull moved B-JSYFN2YQEJG2PN7A's batching half into B-2A7BOWBMRMBGMAOP and dropped B-JSKIPV35F4COEEVF, so the burst criteria now live in B-2A7BOWBMRMBGMAOP, not in the two items the milestone's STATE and PLAN name.

### Origin
Promoted from backlog: B-AKJYSKDQR6PKSYQO Scale non-player actor stepping and replication to the horde

### Why
The zombie tracer steps and replicates mobs. The horde still needs activity tiers outside player-held ground and replication that fits the actor datagram.

### Notes
- Replication sends every actor's full state every tick, at most `protocol::MAX_ACTORS` a datagram, already at its assert's floor with no room for another actor byte (L-LV4XWVD3MPHJB3NI); that cannot carry a horde.
- Prerequisites: B-DB445PHF25GQVI2G (wrapping wire identities for actors) and B-2A7BOWBMRMBGMAOP (per-player bandwidth budget held in a test) land first; both say before mobs scale.


## Next
Steps 3c (`FrameActors` and the placement judgement take each bystander by its own age) and 3e (replica lights across parts), then step 4: the sender, the per-slot watermarks, the expiry and the remote table (4c). Until 4c the client drops a part of a tick older than the newest it has heard whole; the watermark ordering across ticks is 4c's, and the server still sends part 0 alone.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- 2a, the generational handle (de21364e): module tests pass: server/src/sim.rs desk_despawn_by_a_stale_handle_removes_no_new_occupant_past_the_wire_s_incarnations and desk_despawn_refuses_player_free_slot_and_stale_handle (stale desk handle), a_stale_hunt_target_reaches_no_new_occupant_of_its_slot_past_the_wire_s_incarnations and hunt_drops_target_on_despawn_and_when_another_actor_takes_its_slot (stale hunt target); server/src/mobs.rs wander_streams_differ_across_a_slots_occupants_past_the_wire_s_incarnations (streams past 32 spawns); server/src/actors.rs a_handle_kept_past_its_actor_reaches_neither_the_slot_nor_the_actor_that_took_it, a_slot_given_to_another_actor_is_another_generation_and_the_wire_wraps_it_to_its_incarnation, the_generation_starts_over_past_the_last_and_never_names_no_actor. Zero-allocation steady ticks: server/tests/allocation.rs passes in the full suite. check, analysis, test and CI run 49660706669 pass.
- Baseline, 1a and 1b, one scenario-world run on the reference machine (rob1, i7-6820HQ, powersave, unchanged sender, 59b113c9; the harness accepted and judged its figures: budget breaches only, no scenario check failed). Tick CPU p99/p95 us: stand8 335/303, hunt (1 hunter) 391/363, hunt32 13951/12671, hunt128 15871/14335, full8 1167/1087. Hunters active (mean per tick): hunt32 27.0, hunt128 103.2. Stalled mob-ticks: hunt32 0, hunt128 1962. World-light floods vs reuses: hunt32 5572/2404, hunt128 5638/2355. Actors in interest vs told per datagram: hunt32 40.0/31.0, hunt128 136.0/31.0 (the horde and the eight players, all within; a client is told 31). Busiest steady downlink, as observed standing: stand8 (control, reduced view) 153 kbit/s, full8 (eight 128/48 m clients) 153 kbit/s; neither is a figure `world.steady` judges yet (full8 joins it in step 6), and both are under 500. Budget breaches: world.tick (8000 us) at hunt32 p99 13951 and p95 12671, hunt128 p99 15871 and p95 14335, and the run's worst p99 17407 (p95 12543); every other budget holds (the largest figure `world.steady` judges is walk.steady, 145 kbit/s; burst 4687 kbit/s, generation 4159 us). The breach is there with the first 32 hunters and grows little to 128, floods near 5.6k at both; what drives it is not attributed here, since nothing measures it apart from the sender, so step 3's design takes it up. An earlier run of cf02da61 had its figures rejected by the harness (my interest floor failed) and is no baseline. The shortfall it showed (135.7 of 136 within) was real, and its cause is an inference from a diagnostic print in the sim's tell (since reverted) on a local debug run that reproduced 135.7: only one client (actor 7) lacked one actor, a stationary hunter (slot 126) about 14 m to the side and 48.06 to 49.1 m above it, over ticks 7598 to 7986, which is the edge of the 48 m vertical interest; and a snapshot of the crowd's and the hunters' positions showed them standing over a span of about 50 m of height (hunters from about -56 m to -5 m, the players from about -55 m to -31 m). The ground about the crowd is steep, so hunters spawned in the ring stood on ledges or in pits beyond a client's vertical interest. The snapshot and that print were of different ticks, so which ledge the hunter stood on was not traced. After the fix the same run reads 136.0 within; the desk's spawn now says where the mob stands, and the horde keeps only hunters within 16 m of the crowd's height.

- 3b, the receive path, and 3d, the test view (the server still sends one part): module tests pass. core/src/net/client.rs: the_parts_of_a_tick_are_each_taken_in_whatever_order_they_come (part 1 before part 0, then the next tick), a_part_heard_twice_or_of_a_tick_the_client_has_left_is_dropped_whole, a_part_that_never_comes_leaves_the_next_tick_heard_and_the_tick_never_whole (a missing part), ticks_of_no_actors_at_the_floor_are_heard_like_any_other (silent ticks at the floor, N = 15), a_part_that_disagrees_with_its_tick_on_the_last_is_a_failure_of_the_protocol. core/src/protocol.rs: the part byte and its refusals (past the last, a later part as part 0, part 0 as a later one), the told flags' two bits and the refusal of the rest, a departure's age and tick (and none before tick 0), counts past the bytes or a datagram, ActorsPart at its fullest, and a Welcome refused for each bound of 1 <= N < E_t <= 255 (a_welcome_that_says_an_expiry_not_past_the_floor_interval_is_refused); core/src/told.rs the shared rule by value (defaults 48; 159 Hz admitted, 160 refused) and core/src/content/server.rs the_told_wire_admits_the_tick_rates_its_expiry_fits_and_refuses_the_rest_naming_the_bound. capi/src/told.rs and capi/src/state.rs told_actors_ages_across_parts_and_holds_the_last_complete_part_when_pump_cap_splits_it: the told set across a later part sent before part 0, a silent tick (ages grow), a departure older and one newer than the actor's word, expiry past E_t, and a part split by the pump cap never shown. The wire moved PROTOCOL_DIGEST (pin 6865361521747273880). After astra's review: the told set's storage is made once at the session's start at its bounds (MAX_SERVER_ACTORS slots, 255 records a part; 2,378,676 B a client, reused across sessions; the wire refuses an actor id or a departure slot past MAX_SERVER_ACTORS at decoding, so the receive path fails with Protocol before any record is emitted, and the test view panics only as an internal invariant, never silently dropping), given back at shutdown, and held by capi/src/told.rs a_session_allocates_once_at_its_start_and_gives_it_all_back (counting allocator: new slots, departures, the highest slot, a second session, release checked before the told set is dropped) and the_highest_slot_a_server_may_declare_is_told; expiry is `newest - tick > E_t`, with the inclusive boundary tested at u64::MAX (the_horizon_is_inclusive_at_the_last_ticks_the_wire_holds).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: once 4a's parts land, L-LV4XWVD3MPHJB3NI and D-NTKW5HHXYHUXCDWG's "the datagram has no slack" stop binding: a field more on the actor record costs told budget, not one datagram's floor; amend or retire them then
- [ ] backlog: the per-tick `Tick` datagram (59 B a tick with transport, 14 kbit/s) says nothing part 0 of `Actors` does not, once a client has an actor; drop or fold it if the downlink needs room
- [ ] backlog: placement's near-actor flag, (b) in DESIGN.md, only with a proved geometric envelope, a conservative fallback and the owner's approval to narrow the criterion; only if the impaired demo shows the window rule withholding too often
- [ ] decision: D-PLHL4VJV6T22U665 is accepted (after five review rounds); nothing to record
- [ ] process: the scripted-client adapter (`server/tests/support`'s `told_actors`, fresh actors only) assumes the server tells every actor each tick; 4a's landing replaces that freshness assumption. The multipart sender must not ship without the consumer (3c, 3e) and watermark (4c) changes
- [ ] learning: the wire's receive half (tags, part byte, headers, departures, `expiry_ticks` and the shared bound) is 3b's, so 4a is the sender and the content values K and B alone; `world.told` (L and the delay) came with 3b because the `Welcome` carries E_t
- [ ] learning: a told tick's part 0 now holds 30 actors (header 37 B), one fewer than the old frame's 31; the replica's light slots are 31 on their own (`LIGHT_SLOTS`), 3e sizes them apart from `MAX_ACTORS`
- [ ] backlog: the client drops a part of an older tick whole and takes parts of the newest by a heard mask; 4c replaces that with the per-slot watermarks and raises the unresolved horizon

## Log
- 2026-12-15 initialized
- 2026-12-15 absorbed B-DB445PHF25GQVI2G and B-NOR756USZ5J22677 whole, and the remote half of B-YPZKNWQ6F4WOIWVI and the steady downlink half of B-2A7BOWBMRMBGMAOP; their code was checked to exist; scope, constraints and PLAN.md from the milestone's PLAN.md slice 1
- 2026-12-15 phase initialize → execute
- 2026-12-15 D-CBCY4M2MH23FPM7A amended to 500 kbit/s steady down (owner, 2026-12-13, link-1m); trials.json's world.steady follows
- 2026-12-15 1a and 1b: hordes of 32 and 128 and eight full-view clients in scenario-world; baseline run recorded in Evidence
- 2026-12-16 baseline accepted: the corrected scenario-world run's figures are in Evidence; world.tick breaks at hunt32 and hunt128
- 2026-12-16 3a designed: DESIGN.md settles parts, states and classes, departures, the completeness judgement and flags, values in content, the slot hold, and the budget; D-PLHL4VJV6T22U665 recorded (accepted after review); D-X64KZJS6PXJEYSZI's actor-delta consequence amended
- 2026-12-16 3a revised after astra's review (adopt with changes; 5 musts, 3 shoulds, 1 nit applied): a per-tick class invariant replaces the balanced average (B 1,536 = reservation 761 + class budget 775, every tick, departures included; no shedding at a physical capacity up to 325; 332 is the stable, departure-free told set); a word an expiry horizon dropped leaves its slot unresolved; 493.2 kbit/s is the modelled datagram envelope, 6.8 kbit/s left, the measured gate the proof; E_t ≤ 255 bounds the tick rates and `expiry_ticks` is a u8; held spawns refused apart and retried; skipped periods excluded from the timing guarantees; placement keeps the window rule (a)
- 2026-12-16 3a revised after astra's second review (adopt with changes; 5 musts applied): admissions all-or-nothing against reservations and the packed tick, deferred never shed for want of bytes today; shedding a bounded search with a specified exhaustion; K is the told set's top, so a K departure with no promotion finds class room at once (no parked state) and load refuses past 3 × floor((C − 1) / N) ≤ Q − 36 (C ≤ 3,705), which keeps the K guarantee; the packer and its proof at the defaults (two parts, 794 B spare); one conservative unresolved horizon; 1 ≤ N < E_t ≤ 255 on both sides; consistent with the shelf's amended send-phase rule (no eager refreshes)
- 2026-12-16 3a revised after astra's third review (adopt with changes; 2 musts, 2 shoulds applied): each tick's changes are one plan that settles the final K before any class transfer, so a provisionally promoted floor member keeps its class and deadline; shedding takes one globally ascending priority prefix; transitions split into guaranteed room and the admission check; the recovery script's phases pinned (complete at 64, held at 63 in the tick-48 variant)
- 2026-12-16 3a revised after astra's fourth review (adopt with changes; 1 must applied): placement is recomputed from the tick's starting charges for every candidate and shedding prefix, and the shedding order includes the plan's demotions, so an unplaced demotion is shed as a departure without subtracting bytes it never charged
- 2026-12-16 3b and 3d: the client takes every part of a tick (`Actors` as part 0, `ActorsPart`), the `Welcome` carries `expiry_ticks` under the shared 1 <= N < E_t <= 255 rule (`core/src/told.rs`, `world.told` in the server content), the test view's told set (`capi/src/told.rs`) shows each actor with its age; the server sends one part, as before, with its `untold` flag set when the interest holds more than it told
