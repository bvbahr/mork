---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - With the proposed 256 actors of the approved workload in a client's view (counted as drawn), the frame scenario on the reference machine holds D-CBCY4M2MH23FPM7A's frame by day and at night with a glowstick and a flashlight carried in view (GPU p99 at most 14 ms with the actors' share at most 4 ms, main-thread CPU p99 at most 8 ms, no system over 3 ms in any frame, actors-pump and actors-script included), drawn as instanced rigid bones (D-BRIC4XEFD4VCJ7SO) with distance LOD in the mesh and in the composer
  - Scenario tests show pursuers reach a player where a steering-only control fails. A pursuer that has acquired a player keeps after them once they are out of sight and arrives within its reach in a bounded time, across a chunk boundary, around walls, up and down staircases of whole-block steps, up and down ladders, and up walls for a kind that climbs. A route through an edit is replanned. With the proposed 256 pursuers of eight players and an edit burst, the server tick holds 8 ms CPU p99 on the reference machine.
  - Activity tiers keep the proposed 512 live actors of the approved workload within the server's 8 ms tick CPU p99 on the reference machine. Actors outside every player's volume live on in abstract regional hordes, the proposed 2,048 beside the live ones, which keep moving while the server runs (with or without players, if the owner confirms that for deadvox). When a player's volume reaches a horde, it unfolds under the owner-approved catch-up policy, with every placed member verified on standable ground with room for its body and out of every player's observation, and the count is conserved across pending unfolds and restarts. A scenario test covers no legal ground, two players approaching from opposite sides, and exhausted live capacity.
  - Per-entity snapshot priorities hold the busiest of eight concurrent full-view clients' steady downlink to 500 kbit/s with the proposed 256 actors in one player's interest, both concentrated near that player and spread across the interest. The own actor and a bounded set of the highest-priority others are sent every tick, and every other told actor at least every 0.5 s. What does not fit is handled by the owner-approved overload policy and counted. Under the defined loss trace, a client shows no actor longer than the derived expiry after its last word. The measured world scenario on the reference machine judges this. A decision records, from measurements under rtt-100, whether prediction widens to held items and whether other actors' shown positions need more than easing. Any reversal of clients never predicting other actors (D-ZCXI4AUT53R6AEKI) is the owner's call.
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
  - a walkability graph per chunk and body class, with regions and portals;
  - a flow field per pursued player;
  - ladders as a climbable block, and climbing as a body ability selected in content, with the movement mode it needs.
- Content that places hordes in a world (seeded regional hordes at world creation), and demo hordes for the owner's play, the first in slice 1.
- A second hunting kind in content, so the horde is a mix of kinds and of body classes (PLAN.md, call 2).
- The steady downlink budget set from the owner's target connection (B-2A7BOWBMRMBGMAOP: 500 kbit/s), measured at full view and held in `world.steady`.
- The measured decision on widening prediction (the owner's ruling of 2026-12-04 left only that to horde).

Out:
- Contact, attack, damage, death and bodies (survival-loop; B-W4TQ5CVEYA62KRNH).
- Bashing through blocks as a costed path edge, by the default of the owner call in PLAN.md. That moves D-ZCXI4AUT53R6AEKI's "measured in horde" with it, through an amendment of that decision. The walkability graph leaves room for the edge.
- Stair blocks of two quarter-metre steps (B-H2OKIPFGUELPROWL, the owner's future note): staircases here are whole-block steps.
- Smarter enemies (D-T5XZ24HUDQ6WR2KP), sound propagation over the region graph, night risers and spawn rules per player (survival-loop's dread).
- Building widened prediction: horde records the verdict, and building it is a unit of its own after the owner rules.
- The edit-burst limit the owner's link-1m ruling also sets: it is applied apart from horde, by B-JSYFN2YQEJG2PN7A and B-JSKIPV35F4COEEVF. The 8 Mbit/s streaming allowance is not an edit budget.
- Harness, CI and devtools work beyond what a horde slice's own measurement needs (owner, 2026-12-15: game-facing work first; AGENTS.md's pull rule). No measurement programme runs beyond each slice's named runs.

The slices, their order and the owner's calls are in PLAN.md; the shape of the work is in DESIGN.md.

## Context & constraints
- **Already true:**
  - Mobs are actors, stepped by the same `movement::step` after the players.
  - One hunting zombie kind perceives by sight and light, and chases by steering (slice/zombie).
  - The client draws actors as one instanced draw per kind from a bone palette, composed by the core's composer, which is held to skelly-assets' fixtures.
  - The `actors` trial measures a client-only crowd of one kind (bogling) on the reference machine. 128 actors is the working frame reference, and that single kind's GPU share held at 256 (D-NDLPFZEBKPAENHEZ).
  - DESIGN.md lists what exists, with its code.
- **Not yet true, and binding on the plan:**
  - A client is told at most 31 actors a tick, the nearest, in one datagram that every consumer takes as the whole set. Its actor record has no spare byte (L-LV4XWVD3MPHJB3NI), and the C API fixes 31 light slots.
  - The shipped server holds 16 actors and the client 16 remotes.
  - The sim holds ground only within 16 m of players, so a mob farther away freezes.
  - Nothing paths, and nothing climbs.
- **Must stay true:**
  - The cornerstones:
    - Per-build determinism (D-276Z5EFVMZJ73CIW). Tiers, staggering and abstract hordes follow tick, id and position, never load timing, and are validated by same-build replay. Bit-equality across platforms is worldgen's alone.
    - Static allocation sized from declared capacities (D-PSG42SGCEEZ762OS), with each enlarged table's footprint stated at freeze and held by zero-allocation tests.
    - An authoritative server (D-B55FU43Y54ZJ5EEM), whose clients never write table actors (D-SMS3YQGY5HXLLELU).
    - mork as a platform (D-3POLEMZNRYHNLS6C). Tiers, navigation and priorities are engine mechanisms; counts, kinds, abilities and horde density are deadvox's content.
  - The same rules for every actor (D-PEN2IMC2LDAPWBO2): a player climbs a ladder as a zombie does.
  - Navigation data is derived and server-only, never sent or saved, and clients do not predict other actors (D-ZCXI4AUT53R6AEKI).
- **Budgets** (D-CBCY4M2MH23FPM7A, on the reference machine, powersave):
  - Frame: 60 fps at a 720p world, GPU p99 14 ms with actors 4 ms, main-thread p99 8 ms, no system over 3 ms in any frame.
  - Server tick: 8 ms CPU p99 of its 33.3 ms.
  - Downlink: 500 kbit/s steady per player (owner, 2026-12-13, link-1m). D-CBCY4M2MH23FPM7A is amended when slice 1 starts, as B-2A7BOWBMRMBGMAOP says.
  - Uplink: 64 kbit/s.
  - Players: eight a server.
- **Scale targets:** 256 in view, 512 live and 2,048 abstract are proposed targets awaiting the owner, not measured capacity.
- **Measuring:**
  - The reference machine, through `mise run deploy`, the smallest existing measured run first (`scenario-world` before `scenarios`, AGENTS.md's Adding a test, item 6).
  - Its deploy lock is one serial queue. Slices may be built in parallel, but their runs there take turns, and each slice names its runs up front.
- **Process:** frontier and depth slots (AGENTS.md's Drive). Each frontier slice is a tracer of full quality, played on the demo servers as soon as it changes what can be seen. The pull rule keeps harness work out unless a horde slice needs it.
- **Resources:** skelly-assets' pinned bestiary (`shambler` for zombie_1, more kinds for a mix); the shared world scenario's hunt phase and the desk's `spawn_mob`; the `actors` trial.

## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Plan revised after review 4. The owner's calls and confirmations come next (PLAN.md, with each call's gate), then the gate to execute. Slice 1 (told) opens as the frontier and slice 2 (crowd-draw) in the depth slot, once shared-world's zombie verdict and server-full-early free the slots. Slice 1's step 1 and the generational handle of step 2 may proceed on the defaults. Gorehorn's content in step 2 waits on call 2, and the wire decision in step 3 waits on call 4.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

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
