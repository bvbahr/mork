---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - Scenario tests show a lit player seen and chased and a dark one not
  - The zombie's kind and perception values come from content, and the zombie is posed by the composer on every client
  - The owner sees it hunt in play
---

# slice/zombie

## Purpose
Milestone criterion 6 (PLAN slice 12), as the frontier's hunt tracer: the server simulates one zombie that perceives players by sight and light, from content values, and chases them by steering and collision only (enemies are dumb, D-T5XZ24HUDQ6WR2KP; pathing is horde's).

## Scope
In:
- a zombie kind in shared content that selects sight and hunt mechanisms, with a shared `seen_from_level` and a sight range that shrinks with worse light;
- perception in core, from the client's own light code (sky, block, carried; cone coverage here is by module test);
- residency's column tops, and one availability policy for perception's inputs;
- a server mobs table stepped after players, with a bounded per-tick light table;
- mob spawns from server content (a keyed map) and from the operator desk;
- hunt phases in `night.rs`'s glowstick test, with the nightfall set's night held, and the shared world's measured hunt phase;
- the chase stance on the wire;
- wander and climbing when blocked;
- retiring the direct mob calls from the public header (PLAN task 4);
- the owner's play.

Out:
- contact, attack and damage (survival-loop);
- flow fields, activity tiers and abstract hordes (horde);
- a game spawn rule (backlog);
- judging cone hunting in play and supplying the flashlight (night shipped the flashlight and the never-darker checks);
- persisting mobs (built in closed slice/persist, D-REPCQO4RHZF3I3F3);
- smarter stalkers (D-T5XZ24HUDQ6WR2KP).

## Context & constraints
- **Already true:**
  - Players step first, then mobs in actor-id order; residency is still held around players only (B-AKJYSKDQR6PKSYQO, D-4CXQJOFPTWSCCYRH).
  - `Interest::select` already replicates every actor in the table.
  - `remotes.rs` already spawns a figure for any wire kind.
  - `movement::step` and `MoveInput` already serve a mob's brain.
  - The server assembles perception light from the core's light model.
- **Must stay true:**
  - per-build determinism (D-276Z5EFVMZJ73CIW);
  - static allocation and zero allocation in steady ticks (D-PSG42SGCEEZ762OS, D-NQZOY45L24TQMRQ7);
  - the 8 ms tick;
  - one sim light model, with the picture never darker than the sim (D-DN5S2O3ILYK6OQWP);
  - the shared threshold (D-IKUFEJPLYD5D3JUI);
  - mechanisms in fixed tables selected by kind (D-JVZKFAZKHJMQBQBJ);
  - the same rules for every actor (D-PEN2IMC2LDAPWBO2);
  - the actor record at its datagram limit (L-LV4XWVD3MPHJB3NI, D-WVI7RZ4E2DOVIKAN);
  - the C API as a contract.
- **Resources:**
  - the pinned bestiary's `shambler` model;
  - `Beam::light_at` and its walk (beam closed with night, 82a90e40);
  - the shared world scenario, and the nightfall set's clock;
  - the reference machine for the measured run, through a bare `mise run deploy U-45X757YODQ7ARBVM scenario-world`.
- The design is in DESIGN.md and the ordered tasks in PLAN.md. Task 4 ran as task/zombie-mob-calls without the owner and merged at d09d5e41: the bench's crowd moved into the core and the C API's actor calls were retired (D-SMS3YQGY5HXLLELU). Task 5, criterion 3, is asked on sheet 2026-12-15-owner-gates (question zombie-hunt).

## Next
All criteria hold and Harvest is recorded; close, then close shared-world.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Design reviewed in five rounds by the review model (verdicts in the session scratchpad, U-45X757YODQ7ARBVM-verify{,2..5}.md); the close-out check: ready to code task 1 once the owner answers questions 1-4
- Sight and light merged at 5dd55a9c. The base-content hunt fix (24adcc54) and weighted desk (d29d548e) shipped before zombie-hunt closed (a6845fac).
- Three `scenario-world` runs at 544f8ffa on the reference machine passed (143239Z shelf fzmpexizz3, 143652Z shelf lhp7d2xvzu, 144439Z shelf caywqeb3g2). CPU p99 was 355–379 µs hunting against 299–315 µs standing eight. The desk's CPU p95 was 5,759–5,887 µs of 8,000.
- The clean demo server runs content set demo-zombie (main eaf59a45): two zombie_1 at 10 m and 17 m off the spawn; a client join under xvfb counted 3 actors.
- Demo redeployed on the clean demo server at main 6aba8deb with the owner's one-fixed zombie (10 m off the spawn), content 0x16cba2ead0eda687.
- Demo redeployed on the clean demo server at main ccc26dd1 (persist's tracer and flight descending on C), same content 0x16cba2ead0eda687; its data folder now keeps the world (world.save).

- Task 2 (merged to main at 6b71c473): the chase stance rides the top bit of the last-build kind byte (D-WVI7RZ4E2DOVIKAN amended on main). Protocol tests check the bit's round trip and every byte value 0..=255 at ages 0 and 1 (plus 65_534 and u16::MAX for valid tags); the server tells a mob chasing while it holds a target (seen, or walked to where it was last seen); the night phases see it set while chasing and clear after giving up; a `capi` test at rest drives a calm control in lockstep and checks mid-fade weight and composed palette divergence and reconvergence. No byte added, MAX_ACTORS unchanged, so no measured run.
- Task 3 (merged to main at 78aaf23b): idle wander is an optional mechanism on `KindContent` (`core/src/content/actors.rs#WanderContent`), validated at load (`core/src/content/actors/tests.rs#wander_bounds_and_player_prohibition_are_validated`, including `radius_m` and `goal_radius_m` against `WANDER_ARRIVAL_M`, following `D-P47MGYQK4IQPVQZO`) with mechanism selection structural and values tuning (`tools/content/tests/identity.rs`); `mork.bestiary:zombie_1` selects wander for the owner's speed-tells rule (2026-12-13), while `mork.test:hunter` omits it so existing night/allocation/perception tests stay isolated. Server module tests (`server/src/sim.rs#wander_is_deterministic_stays_within_radius_walks_slowly_and_pauses_in_slack_stance`, `wander_yields_to_chase_and_resumes_after_give_up`, `wander_abandons_blocked_leg_and_pauses`, `server/src/mobs.rs#open_ground_wander_at_max_tick_hz_does_not_false_stall_and_blocked_leg_still_stalls`) prove bit-identical wander across two runs from the same seed, distinct streams across seeds and slots, strict radius adherence, slow pace with slack pauses, zero steady-tick allocations, tick-scaled progress threshold without false stalls at `MAX_TICK_HZ`, and stall recovery. Core and server tests (`core/src/movement.rs#jump_clears_step_jumps_only_when_blocked_and_habitus_can_clear_it`, `jump_clears_step_bounds_apex_steps_and_height_for_low_gravity_habitus`, `server/src/sim.rs#chasing_mob_jumps_a_climbable_ledge`, `mob_skips_jumping_unclimbable_steppable_low_ceiling_or_idle_ledges`) prove bounded apex steps and held-neighbourhood probing, climbing one- and two-voxel ledges when habitus clears them while keeping `D-4DJW22T654YXHX4K`, skipping unclimbable walls/low ceilings (asserting chasing and ledge contact), and never jumping while idle. The measured `scenario-world` run at 78aaf23b on the reference machine passed every budget (20261214T001446Z): hunt CPU p99 375 µs, against 213 µs standing one and 331 µs standing eight, and the desk's CPU p95 5,951 µs, 74 % of the 8 ms tick. It covers `WanderState`'s footprint and chasing `jump_clears_step` while closing; idle `WanderState::step_intent` is unmeasured there. The last fix pass (re-review Shoulds and Nits) refuses wander content whose `pause_min_s` cannot bring a mob to rest (`core/src/content/actors/validate.rs#WanderContent::validate_against_tick`, `core/src/content/actors/tests.rs#wander_bounds_and_player_prohibition_are_validated`), refuses a gravity lost against `jump_speed` in a tick (`core/src/content/mod.rs#a_habitus_is_held_to_the_chunks_around_it_and_to_one_that_can_move`), proves the jump apex's closed-form tail below the cap (`core/src/movement.rs#jump_apex_tail_below_the_cap_sums_the_remaining_rise`, which fails with the tail replaced by `apex_y = max_y`), holds the pen test to a stall ending, and names one full-strength input (`core/src/movement.rs#FULL_INPUT`). On the build host after that pass: `mise run check` passed (31 s), `mise run test` passed (108 s suite / 3m00s wall, 1,107 Rust tests, 1,564 C unit checks, 631 UI checks), and `dev-proc check` returned `ok`.
- Task 4 (task/zombie-mob-calls, U-ALCI4C4HAUBSCBFS, merged to main at d09d5e41): the six actor calls left the C API and the crowd bench's crowd runs in the core (D-SMS3YQGY5HXLLELU). Crowd 128 and 256 on the reference machine, before and after, did not regress, and back-to-back runs of main, the tip and main again judged the earlier drift the host's; on the merged result check, analysis and test passed (the suite 94 s of 151); branch CI run 49588083944 passed; the re-review's verdict after review 1's two Musts were fixed: merge.
- Criterion 3: the owner played the night fixture (demo-zombie-night, :7779, e7bcce83) and judged the hunt at night good (drive-calls/2026-12-15-night-play.ask.json, 2026-12-15).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision (D-CK4TW5OW3IWJX3LO): perception is a pure core function over the client's own light code (an ActorBox flood under residency's tops, carried point lights as sources of one flood, cone beams through `Beam::light_at`), so that the sim and the picture cannot drift (D-DN5S2O3ILYK6OQWP); the glowstick tests do not establish how cone hunting feels
- [x] decision (D-U2CWQ3O45F3ORF2F): a target is seen iff one voxel of its body is in the field of view, lit at or above `seen_from_level`, within the viewer's range at that voxel's light, and in line of sight; a cull on the full range and field comes first, so a target out of sight costs no light
- [x] decision (D-V7BDVW6K5X63QNOG): what the sim does not hold it neither sees through nor lights: a target whose box chunk or column tops are not held is unseen for the tick and counted, never guessed as open sky or generated on the tick; chunks beyond the world's vertical span are laid from tops as the client lays them
- [x] decision (D-CG7N5XRSR635PIM2): `seen_from_level` is one shared level for every viewer, at the top of actors.json, chosen against the shipped curve: 4, so a moonlit player in the open is seen and only shade and caves hide (owner, 2026-12-11, against the recommended 5, to encourage carried lights used thoughtfully)
- [x] decision (D-QVO4KW3A7CC7GG3Z): sight range shrinks with worse light: a voxel lit at `L` is seen within `R × (s + (1 − s)(L − t)/(MAX_LIGHT − t))` from the threshold `t` up and not below it, linear in level because the picture's levels are even steps on screen; `R` is the kind's `sight.range_m`, `s` the shared `seen_range_at_threshold`, turned at load into a table per kind with an entry for each level (`core/src/content/actors/kinds.rs#LIGHT_LEVELS`) (owner, 2026-12-11: "sight range is impaired by worse lighting conditions")
- [x] decision (D-6RS3WXI5DUBCNRS2): a mob kind's key names its variant (`mork.bestiary:zombie_1`), so later variants sit beside it without a rename that renumbers kinds (owner, 2026-12-11)
- [x] decision (D-SAINYWY2CZTTDPCV): a kind selects mechanisms by optional content entries (`sight`, `hunt`, `wander`); hunt requires sight, the player kind selects none, selection is structural and their values are tuning
- [x] decision (D-BN5TKHGKJBAZO7PI): mobs are actors stepped by the same `step` from a `MoveInput` their brain writes, after the players and in id order, with their extra state in a server mobs table keyed by actor slot
- [x] decision (D-4OTYUR435IV4DNRU): each target's light is computed at most once a tick into a bounded table of per-voxel levels keyed by actor slot, with tick and incarnation, from one perception scratch made at start
- [x] decision (D-4CXQJOFPTWSCCYRH amended in place): every actor steps only where residency holds around it (D-4CXQJOFPTWSCCYRH widened), so a mob without held ground freezes where it stands, neither despawned nor given residency, until horde's tiers move it (owner, 2026-12-11)
- [x] decision (folded into D-V7BDVW6K5X63QNOG): residency holds its columns' seed tops, built on the generation pool with the column's load and published under residency's deterministic contract, so perception adds no generation on the tick
- [x] decision (folded into D-CK4TW5OW3IWJX3LO): line of sight is the beam's `Walk` through a narrow public query beside it; `OpacityBox::walk` keeps using `Walk` directly
- [x] decision (D-SRAKWAAKX66M42PW, structural): one `Sim::spawn_mob`, called from server content's keyed `world.mobs` (sorted-key order, on world creation only; restoration registers saved survivors directly without standing-position search or respawning removed mobs, `server/src/block.rs#Block::from_world`) and from the operator desk; the desk's spawn and removal keep its queue contract and cap, return typed errors, remove only a mob of matching id and incarnation, and mobs hold at most `capacity.actors` less `capacity.players`
- [x] decision (D-3YO6ARPK7A6DEFIM): `perception_lights` (successful evaluations) is published with `hunt_ticks` (every completed tick with a mob in the table) as one wrapping 32+32-bit atomic word, so a phase with a positive minimum of ticks can prove every tick lit every eligible player; unavailable attempts are counted apart
- [x] decision (D-REOPG6HUGDUPRJMU): the desk's perception read copies, under the desk's queue and cap, the verdict a mob actually reached for a target at the last completed tick, from a preallocated viewer-by-target table stamped with tick and both incarnations; any actor, a player above all, is a valid target, and a stale handle reads as no such mob or target; the read adds no lock beyond the desk's existing `try_lock`. It is the authority tests judge lit and dark on, since a client's figure light lacks chunks and trails its relighting
- [x] decision (folded into D-6SOY4R5SXJMLFWWL's Recalibration): the desk's mob requests are measured as named stress shapes (failed searches at the fixture, a search-edit mix and fresh-chunk edits, each within the weighted desk budget), not as a bound on every admissible tick; successful placement at the window's end, state-dependent edits and the tick's other work are stated as not covered
- [x] decision (D-6VVT7HQG2UV7QXUR): a voxel edit a test waits on is fenced by the desk edit's reply and then a perception read's completed tick, since no actors frame carries an edit
- [x] decision (D-NJDIHCU5LENP2WW6): the nightfall test set holds its night from 14:00 to 10:00 with a second night phase, so night tests have a window derived from `Day::sky_at` and the threshold
- [x] decision: amend D-WVI7RZ4E2DOVIKAN in place: a mob's chase stance rides in the last-build kind byte's unused top bit (refs protocol.rs#CHASE_FLAG); applied on main at task 2's merge
- [x] decision (D-2W3D3VATSZJSG4YY): a mob is told chasing for as long as it holds a target, seen or walked to where it was last seen, and clear once it gives up or drops the target
- [x] decision (folded into D-SAINYWY2CZTTDPCV): idle wander is an optional mechanism on a kind (refs `core/src/content/actors.rs#WanderContent`): selecting `wander` is structural so worlds agree on which kinds roam, its values are tuning so feel adjusts without invalidating saves, and the player kind may not select it because players are pilot-driven; test hunters omit it so sight-and-light scenarios stay isolated
- [x] decision (D-XHG43SCZO5D6CRO3): each wandering mob owns its own deterministic stream seeded from the world's secret and terrain seeds and its actor handle, pauses in its slack stance between legs, abandons blocked legs, and re-anchors home in a fresh slack pause after chasing ends (refs `server/src/mobs.rs#WanderStream`, `server/src/mobs.rs#WanderState`): per-mob streams isolate one mob's wander from other mobs' chases and stalls, seeding from the secret seed keeps unseen wander unpredictable to clients (D-FM5HROUS7T3JWQNK), and re-anchoring in a pause avoids cross-map treks back to spawn while making give-up readable
- [x] decision (D-ZJUQEWFEX5COOMCE): a blocked chasing mob jumps only when a grounded horizontal step is blocked past step height and the habitus's bounded jump apex clears the ledge with headroom, while idle mobs never jump (refs `core/src/movement.rs#jump_clears_step`, `server/src/sim.rs#Sim::step_mob`): preserves one-voxel auto-stepping (D-4DJW22T654YXHX4K), bounds apex probing to the held neighbourhood, and keeps calm idle shambling distinct from chasing
- [x] backlog (B-P4QVZO3FSG7XQSKZ): a game spawn rule for zombies (seeded places, night risers, count per player), from `secret_seed`
- [x] backlog (B-YHDP2UFC2B7ZGML2): a zombie that reaches a player: contact, attack and damage (survival-loop)
- [x] backlog (devtools, not recorded under game-facing first; in the closing commit): a developer spawn tool on the operator desk's `spawn_mob`
- [x] backlog (already built: `server/src/mobs.rs#CachedLight` keeps the world light by residency revision): cache a box's sky and block flood across ticks until an edit or a load changes it, if the measured tick needs it
- [x] backlog (engine perf, conditional and not game-facing; noted in D-CK4TW5OW3IWJX3LO's consequences): a shared voxel walk with the opacity box's coarse skip for both the beam and perception, if perception's line of sight shows in the measured tick
- [x] perf (in the closing commit): the hunt and weighted desk held the tick budget (Evidence). Moving targets remain B-YHZKS4NJBEIHOW4T. Task 3's wander allocates nothing in steady ticks (module test) and adds only plain data in `Mobs`; its measured `scenario-world` run on the reference machine (20261214T001446Z) held every budget and covers `WanderState`'s footprint and chasing `jump_clears_step` while closing, leaving idle `WanderState::step_intent` unmeasured there (it runs no light flood or voxel walk, only scalar arithmetic and a bounded number of stream draws per leg (`server/src/mobs.rs#WanderState::step_intent`)). Task 4's crowd bench comparison showed no regression (Evidence).

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 design and plan written, for review
- 2026-12-11 design revised after review (5 Must, 4 Should, 1 Nit)
- 2026-12-11 design revised after the verify pass (N1 to N5, findings 3 and 8, owner questions)
- 2026-12-11 design revised after the re-verify (R1 to R4); awaiting the owner's sheet drive-calls/2026-12-11-zombie
- 2026-12-11 design revised after the third verify (F1 to F4)
- 2026-12-11 design revised after the fourth verify: desk shapes measured as stress shapes, player targets valid, lock wording
- 2026-12-11 owner (2026-12-11): seen-level 4, not the recommended 5, tunable in content: "this is ofc tunable; but we want to encourage use of flashlights etc, but thoughtfully. Nevertheless, sight range is impaired by worse lighting conditions wrt visibility too"
- 2026-12-11 owner (2026-12-11): zombie-values shambler-slow (3.0 m/s, 12 m at full light, 120°, gives up after 5 s), drawn as `skelly.bestiary/shambler`, named `mork.bestiary.zombie_1` as "just `zombie` would be confusing when we add new variants", read as the key `mork.bestiary:zombie_1`
- 2026-12-11 owner (2026-12-11): no-ground freeze; at-reach stop; demo-zombies one-fixed; chase-stance show
- 2026-12-11 answers folded into DESIGN and PLAN: sight range shrinks with worse light (new), night phases reworked for level 4 with a candle-against-glowstick range phase, verdicts in the new test order
- 2026-12-12 task/zombie-sight merged (5dd55a9c): content, line of sight and core perception; steps 4-8 next
- 2026-12-12 demo set content/sets/demo-zombie.content.ts (base plus two zombie_1, 10 m and 17 m off the spawn) for the owner's play; a screenshot of a visit shows 3 actors, a zombie in view. Server content's spawn failures are silent (`spawn_content_mobs` drops the error), so the shot, not the log, is the proof
- 2026-12-13 task 2: the chase stance told on the wire and shown by the client; review fixes: the stance test at rest against a calm control, the last-build byte tested over every value
- 2026-12-13 chase stance hidden while walking (walk replaces the idle above 0.3 m/s): asked as chase-stance-moving on the owner sheet 2026-12-13-owner-calls, carbon-reviewed; non-blocking for tasks 2-3
- 2026-12-13 owner 2026-12-13 (chase-stance-moving: speed-tells): speed and pauses tell hunting while moving: task 3 wanders slowly with slack pauses, chase stays 3.0 m/s; judge in play, ask skelly-assets only if it under-reads
- 2026-12-13 task 2 merged; D-WVI7RZ4E2DOVIKAN amended in place on main
- 2026-12-13 task 3: idle wander (content-driven pace, pause range and radius on per-mob splitmix64 stream) and chasing climb (`jump_clears_step` when blocked and habitus clears the step) implemented and verified on task/zombie; awaiting review and lead's measured scenario-world deploy
- 2026-12-13 task 3 review fixes + review 45 unit doc fixes applied on task/zombie after merging main: bounded `jump_clears_step` apex steps and held-neighbourhood height, derived wander progress threshold from pace/acceleration/tick and validated wander radius against arrival distance, fixed negative climb tests and `WanderContent` validation shape (`D-P47MGYQK4IQPVQZO`), named mechanism literals and allow reasons in `mobs.rs`, tightened Harvest drafts and perf accounting, scrubbed host names/LAN URLs, and refreshed stale unit cursors
- 2026-12-14 task 3 last fix pass after the re-review: merged main (one `use` conflict in `server/src/sim.rs`), wander pause must let a mob come to rest, uncapped apex-tail test, one `FULL_INPUT`, a gravity that never falls back refused, `duration_ticks` moved to core beside `step_seconds`, doc nits
- 2026-12-15 task 4 started as task/zombie-mob-calls (U-ALCI4C4HAUBSCBFS), Sonnet coder
- 2026-12-15 task 4 merged at d09d5e41 and closed; held on the owner again for task 5
- 2026-12-16 owner (2026-12-16, sheet drive-calls/2026-12-15-horde-and-backlog, sw-unrun-slices = close-defer): close shared-world without playable and largest-view, horde for two-player play; with the night verdict (good, 2026-12-15) it releases the hold
- 2026-12-16 phase execute → finalize
- 2026-12-16 harvested: seventeen decisions, D-4CXQJOFPTWSCCYRH widened to every actor in place, the desk's stress shapes folded into D-6SOY4R5SXJMLFWWL's Recalibration, D-SRAKWAAKX66M42PW structural, two game-facing backlog items; devtools, done and perf items to the closing commit
