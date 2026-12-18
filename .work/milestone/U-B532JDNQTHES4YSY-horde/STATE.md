---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - With 256 actors of the owner's zombie-only workload (PLAN.md) in a client's view (counted as drawn), the frame scenario on the reference machine holds D-CBCY4M2MH23FPM7A's frame by day and at night with a glowstick and a flashlight carried in view (GPU p99 at most 14 ms with the actors' share at most 4 ms, main-thread CPU p99 at most 8 ms, no system over 3 ms in any frame, actors-pump and actors-script included), drawn as instanced rigid bones (D-BRIC4XEFD4VCJ7SO) with distance LOD in the mesh and in the composer
  - Scenario tests show pursuers reach a player where a steering-only control fails. A pursuer that has sensed a player routes to where it last sensed them, never to an unperceived player position. It acquires and re-acquires them by sight or by hearing their actions. On the pursuit courses it reaches them within a bounded time across a chunk boundary, around walls, and up and down staircases of whole-block steps. Without renewed perception it gives up when its memory expires. A pursuer whose body cannot climb (zombie_1 climbs neither ladders nor walls, D-5QXBUJ72AO4XZ4JQ) never routes up a ladder that a player climbs. A route through an edit is replanned. With 256 pursuers of eight players and an edit burst, the server tick holds 8 ms CPU p99 on the reference machine.
  - Activity tiers keep 512 live actors of the zombie-only workload within the server's 8 ms tick CPU p99 on the reference machine. Actors outside every player's volume live on in abstract regional hordes, 2,048 beside the live ones, seeded at world creation, which keep moving while the server runs, with or without players, and never while it is stopped. When a player's volume reaches a horde, it unfolds under the owner's catch-up policy (PLAN.md, call 5), with every placed member verified on standable ground with room for its body and out of every player's observation, and the count is conserved across pending unfolds and restarts. A scenario test covers no legal ground, two players approaching from opposite sides, and exhausted live capacity.
  - Per-entity snapshot priorities hold the busiest of eight concurrent full-view clients' steady downlink to 500 kbit/s with 256 actors in one player's interest, both concentrated near that player and spread across the interest. The own actor and a bounded set of the highest-priority others are sent every tick, and every other told actor at least every 0.5 s. What does not fit leaves the told set, lowest priority first, as counted departures (the owner's overload policy, PLAN.md, call 4). Under the defined loss trace, a client shows no actor longer than the derived expiry after its last word. The measured world scenario on the reference machine judges this. A decision records, from measurements under rtt-100, whether prediction widens to held items and whether other actors' shown positions need more than easing. Any reversal of clients never predicting other actors (D-ZCXI4AUT53R6AEKI) is the owner's call.
---

# milestone/horde

## Purpose
Reach the scale the game needs: hundreds of actors, some of them zombies, smooth on the reference machine in multiplayer.

## Scope
In:
- Replication at horde scale:
  - The server tells each client a prioritised share of its interest across several datagrams a tick, under a per-client byte budget, with a hard maximum age, bounded expiry and explicit departures.
  - Every client consumer of the actors frame is made to work with partial snapshots.
  - The client's remote table is sized from the server's announced capacity and laid in the session block.
- Drawing at horde scale: distance LOD of actor meshes and composer LOD (far actors posed less often), plus cheaper vertices if needed. These are measured on the target workload, keeping the existing crowd bench comparable.
- Activity tiers on the server (full, reduced and staggered, abstract regional hordes), with catch-up when a player's volume reaches an abstract horde, and the hordes persisted in the save.
- Navigation (D-ZCXI4AUT53R6AEKI):
  - local steering with separation;
  - a walkability graph per chunk and body class, with regions and portals (slice 5, carried from flow: drive-calls/2026-12-17-flow-regions);
  - bounded, shared flow fields per remembered goal place and body class (a pursuer routes to where it last saw or heard a player; the owner, drive-calls/2026-12-16-flow);
  - ladders as a block climbed by a body with the climbing ability, a player's, with the movement mode it needs; zombie_1 has none (D-5QXBUJ72AO4XZ4JQ).
- Content that places hordes in a world (seeded regional hordes at world creation, call 11), and demo hordes for the owner's play, the first in slice 1.
- The steady downlink budget set from the owner's target connection (B-2A7BOWBMRMBGMAOP: 500 kbit/s), measured at full view and held in `world.steady`.
- The measured decision on widening prediction (the owner's ruling of 2026-12-04 left only that to horde).

Out:
- Contact, attack, damage, death and bodies (survival-loop; D-HQ4LCC5R2F3YULII, B-W4TQ5CVEYA62KRNH), and zombie corpses as ground that zombies climb (B-RMV4ODXLXYLFTNGH). The walkability graph leaves room for ground that corpses make.
- Bashing: zombies destroying blocks to gain reach, built on survival-loop's block damage (call 8, D-3SOHCVQ423MB7P2D, amending D-ZCXI4AUT53R6AEKI). The walkability graph leaves room for its costed edge.
- A second hunting kind and the mix of kinds: the workloads are zombie-only (call 2), and the mix is survival-loop's content.
- Climbing walls and vaulting them: no zombie climbs (call 7), and some kinds vault later (B-5KNTTHYPVXJ4CNQU). No wall-climbing test kind is built (owner, 2026-12-16, drive-calls/2026-12-16-followups, horde-ladder-slice = drop-test).
- Hard collision between actors: soft separation only, so actors may brush through each other until survival-loop's contact (call 9).
- Smarter enemies (D-T5XZ24HUDQ6WR2KP), sound propagation over the region graph, night risers and spawn rules per player (survival-loop's dread).
- Building widened prediction: horde records the verdict, and building it is a unit of its own (call C3, answered yes on 2026-12-16). Predicting other actors reverses D-ZCXI4AUT53R6AEKI and waits for the owner's ruling on slice 7's verdict (call 12), though the owner leans toward predicting computer-controlled actors (C3's comment).
- The edit-burst limit the owner's link-1m ruling also sets: it is applied apart from horde, by B-2A7BOWBMRMBGMAOP's edit-burst criterion (its steady half is in slice told). The 8 Mbit/s streaming allowance is not an edit budget.
- Harness, CI and devtools work beyond what a horde slice's own measurement needs (owner, 2026-12-15: game-facing work first; AGENTS.md's pull rule). No measurement programme runs beyond each slice's named runs.

The slices, their order and the owner's calls are in PLAN.md; the shape of the work is in DESIGN.md.

## Context & constraints
- **Already true:**
  - Mobs are actors, stepped by the same `movement::step` after the players.
  - One hunting zombie kind perceives by sight and light, and chases by steering (slice/zombie).
  - The client draws actors as one instanced draw per occupied (kind, level) from a bone palette, composed by the core's composer, which is held to skelly-assets' fixtures (D-BRIC4XEFD4VCJ7SO). Each actor is drawn at the mesh level its distance picks, derived at load (D-R37EWRSJYI4E3JIJ).
  - The `actors` trial measures a client-only crowd of one kind (bogling) on the reference machine. 128 actors is the working frame reference, and that single kind's GPU share held at 256 (D-NDLPFZEBKPAENHEZ).
  - DESIGN.md lists what exists, with its code.
- **Not yet true at the pre-told baseline (plan drafted 2026-12-15), and binding on it; slice/told has since replaced the told-at-most-31 and 16-remotes lines with `Interest::rank`, `Sender::plan`, `Told` and the session-block `Remotes`:**
  - A client is told at most 31 actors a tick, the nearest, in one datagram that every consumer takes as the whole set. Its actor record has no spare byte (L-LV4XWVD3MPHJB3NI), and the C API fixes 31 light slots.
  - The shipped server holds 16 actors and the client 16 remotes.
  - The sim holds ground only within 16 m of players, so a mob farther away freezes.
  - Nothing paths, nothing climbs, and every solid is a whole voxel.
- **Must stay true:**
  - The cornerstones:
    - Per-build determinism (D-276Z5EFVMZJ73CIW). Tiers, staggering and abstract hordes follow tick, id and position, never load timing, and are validated by same-build replay. Bit-equality across platforms is worldgen's alone.
    - Static allocation sized from declared capacities (D-PSG42SGCEEZ762OS), with each enlarged table's footprint stated at freeze and held by zero-allocation tests.
    - An authoritative server (D-B55FU43Y54ZJ5EEM), whose clients never write table actors (D-SMS3YQGY5HXLLELU).
    - mork as a platform (D-3POLEMZNRYHNLS6C). Tiers, navigation and priorities are engine mechanisms; counts, kinds, abilities and horde density are deadvox's content.
  - The same rules for every actor (D-PEN2IMC2LDAPWBO2): a ladder is climbed by any body whose content gives it the ability, never by a rule for players alone.
  - Navigation data is derived and server-only, never sent or saved, and clients do not predict other actors (D-ZCXI4AUT53R6AEKI).
- **Budgets** (D-CBCY4M2MH23FPM7A, on the reference machine, powersave):
  - Frame: 60 fps at a 720p world, GPU p99 14 ms with actors 4 ms, main-thread p99 8 ms, no system over 3 ms in any frame.
  - Server tick: 8 ms CPU p99 of its 33.3 ms.
  - Downlink: 500 kbit/s steady per player (owner, 2026-12-13, link-1m). D-CBCY4M2MH23FPM7A is amended when slice 1 starts, as B-2A7BOWBMRMBGMAOP says.
  - Uplink: 64 kbit/s.
  - Players: eight a server.
- **Scale targets:** 256 in view, 512 live and 2,048 abstract are the owner's targets (call 1), not measured capacity.
- **Measuring:**
  - The reference machine, through `mise run deploy`, the smallest existing measured run first (`scenario-world` before `scenarios`, AGENTS.md's Adding a test, item 6).
  - Its deploy lock is one serial queue. Slices may be built in parallel, but their runs there take turns, and each slice names its runs up front.
- **Process:** frontier and depth slots (AGENTS.md's Drive), the frontier climbing PLAN.md's ladder. Each frontier slice is a tracer of full quality, played on the demo servers as soon as it changes what can be seen. The pull rule keeps harness work out unless a horde slice needs it.
- **Resources:** skelly-assets' pinned bestiary (`shambler` for zombie_1); the shared world scenario's hunt phase and the desk's `spawn_mob`; the `actors` trial.

## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- told tracer (step 5, 8ebe72a6) passed the owner's play on the clean and impaired demo servers; the stop counters are in told's Evidence; tracer note tracer-told.md.
- demo at bc4c1f70, stopped 2026-12-17 after 7.5 h for the update to main: the clean :7777 had no sessions; the impaired :7778 (demo-horde, 50 ms, 20 permille) had 3 sessions, all ended clean: actors in interest 3585428, told 3585395, untold 33, shed 0; inputs late 749, refused 0; want pushbacks 307; steps stalled 6; link dropped 1819 of 89155 datagrams sent; peak send 370 kbit/s
- 2026-12-18 slice/flow finalized: its success criteria are evidenced by its courses, and the owner played demo-pack clean and impaired (play/demo-pack); criterion 2 is not met by it alone: the ladder (slice 4) and slice 5's P256 gate (pursuit with an edit burst under the tick budget) remain, and flow's performance gaps stay in B-IZCKTFB64LTVZQRD, cold-start pursuit in B-4OPG7C7TW2V3CIVT

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-04 initialized
- 2026-12-04 owner (BR) ruled on review-1 finding 7: own-movement and block prediction and the content handshake move into shared-world; horde keeps only widening prediction; moddable keeps third-party packs
- 2026-12-15 scope, context and sharpened criteria drafted with DESIGN.md and PLAN.md (plan/horde), for the owner's calls; phase unchanged
- 2026-12-15 plan review 1 (revise first; 7 Must, 7 Should, 3 Nit) applied: bounded refresh with overload, partial-snapshot consumers, departure expiry, corrected baselines, catch-up conflicts, an executable order, a narrower first tracer
- 2026-12-15 plan review 2 (revise again; 5 Must, 5 Should, 2 Nit) applied: the replica's light lifecycle, an expiry and ordering contract from a defined loss trace, eight full-view clients, an integer workload table with a second hunting kind, an explicit catch-up exception
- 2026-12-15 plan review 3 (revise again; 2 Must, 4 Should, 2 Nit) applied: an expiry horizon in server ticks and a slot reuse bound against identity aliasing, verified placement with column tops as candidates only
- 2026-12-15 plan review 4 (revise again; 1 Must, 1 Should) applied: the receiver retires an actor on an arrival past its expiry before comparing incarnations, departure repeats keep their own tick, and sites use a ±48 m envelope
- 2026-12-15 phase initialize → execute
- 2026-12-15 slice/told (U-O6ZRFZEWIYDI3LLB) opened as the frontier, in execute; its steps 1 and 2a start on the defaults
- 2026-12-15 slice/crowd-draw (U-OU57ZJ47QSKW2V25) opened in the depth slot, in execute; its step 1a starts on the defaults
- 2026-12-15 owner answered the plan's calls (sheet drive-calls/2026-12-15-horde-and-backlog.ask.json): the defaults of C2 and calls 1, 3, 4, 5, 9, 10, 11 and 12; call 2 zombie-only; call 6 stair blocks (B-H2OKIPFGUELPROWL folded into slice 3 and dropped); call 7 no zombie climbs, bodies are climbable ground (D-5QXBUJ72AO4XZ4JQ, B-5KNTTHYPVXJ4CNQU, B-RMV4ODXLXYLFTNGH); call 8 bashing, blocks destroyed for reach, to survival-loop (D-3SOHCVQ423MB7P2D). Criteria, scope and PLAN.md settled except the points asked again on drive-calls/2026-12-16-followups: C3, zombie-corpse lifetime, player-corpse collision and dropping slice 4's wall-climbing test kind.
- 2026-12-16 owner answered drive-calls/2026-12-16-followups: C3 yes (measure and decide in horde, build later; the owner leans toward predicting computer-controlled actors, so slice 7 measures other actors by controller and its verdict addresses predicting mobs); slice 4 drops the wall-climbing test kind; player corpses solid ground and every corpse on one lifetime (D-5QXBUJ72AO4XZ4JQ, D-HQ4LCC5R2F3YULII)
- 2026-12-16 told tracer played and passed (drive-calls/2026-12-16-horde-play); tracer note tracer-told.md; B-FPSR2JNWHGAVWK66 and B-UTMPRMXBIGYPCOLT from the play
- 2026-12-16 direction review after told's tracer: no criterion closes; step 5 accepted; B-FPSR2JNWHGAVWK66 goes before step 6, crowd-draw 2b alongside, B-UTMPRMXBIGYPCOLT after step 6; three scope proposals on drive-calls/2026-12-16-after-told-tracer; backlog narrowing to follow
- 2026-12-16 PLAN.md gains the ladder of player-visible rungs the frontier climbs (owner, goal alignment: pick by the critical path to the next playable)
- 2026-12-16 owner (drive-calls/2026-12-16-goal-alignment): flow waits only for told's merged wire and tracer; told's step 6 does not wait on impaired-own-feel
- 2026-12-16 owner (drive-calls/2026-12-16-flow-1b, milestone-wording = adopt): criterion 2's pursuit sentence replaced by the last-seen-or-heard wording; with wander-hears = yes-now it no longer covers a pursuer woken by noise, so an amendment is asked again (flow's STATE.md, Next)
- 2026-12-17 review 64 findings 5 and 8: R128's figures kept as dated evidence from before BBR with the tick first and the final spread placement, the current-default gate closing at the next due reference-machine scenario-world run that records both R128 downlinks and the sending policy; R256's own spread requirement written into the workload table; D128 and whole-block stairs marked in progress; crowd-draw's moved gate conditional on told's D128
- 2026-12-17 owner (drive-calls/2026-12-17-flow-regions): slice-5: regions and portals leave flow for slice 5 with their first consumer; flow's 4a-ii and 4a-iii and their open findings carried into PLAN.md section 5, its row and Done-when gaining the regions, slice 3's Replanning and Data without them
