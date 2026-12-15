---
phase: initialize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - With 256 server-driven actors of the horde's kinds in a client's view, the frame scenario on the reference machine holds D-CBCY4M2MH23FPM7A's frame by day and at night with the players' carried lights (GPU p99 at most 14 ms with the actors' share at most 4 ms, main-thread CPU p99 at most 8 ms, no system over 3 ms in any frame, actors-pump and actors-script included), drawn as instanced rigid bones (D-BRIC4XEFD4VCJ7SO) with distance LOD in the mesh and in the composer
  - Pursuers reach a player by paths through 3D voxel space where steering alone stalls (around walls, up and down staircases of whole-block steps, up and down ladders, and up walls for a kind that climbs), each shown by a scenario test; with 256 actors pursuing eight players the server tick holds 8 ms CPU p99 on the reference machine, flow-field upkeep after edits included
  - Activity tiers keep 512 live actors within the server's 8 ms tick CPU p99 on the reference machine, and actors outside every player's volume live on as abstract regional hordes that keep moving while the server runs, with or without players; when a player's volume reaches one it unfolds with its count exact, each actor within 8 m of where its horde's motion puts it, on standable ground and out of every player's view, held by a scenario test
  - Per-entity snapshot priorities hold each client's steady downlink to 500 kbit/s with 256 actors in its interest, each told every tick within 16 m and at least every 0.5 s anywhere in the interest, judged by the measured world scenario on the reference machine; a decision records, from measurements under rtt-100, whether prediction widens to held items and to other actors
---

# milestone/horde

## Purpose
Reach the scale the game needs: hundreds of actors, some of them zombies, smooth on the reference machine in multiplayer.

## Scope
In:
- Replication at horde scale: the server tells each client a prioritised share of the actors in its interest across several datagrams a tick, under a per-client byte budget, with departures told explicitly; the client's remote table sized from the server's announced capacity and laid in the session block.
- Drawing at horde scale: distance LOD of actor meshes, per-actor culling, cheaper vertices, and composer LOD (far actors posed less often), measured on the client-only crowd bench and in the frame scenario.
- Activity tiers on the server (full, reduced and staggered, abstract regional hordes) and catch-up when a player's volume reaches an abstract horde, the hordes persisted in the save.
- Navigation (D-ZCXI4AUT53R6AEKI): local steering with separation, a walkability graph per chunk and body class, a flow field per pursued player; ladders as a climbable block and climbing as a body ability selected in content, with the movement mode it needs.
- Content that places hordes in a world (seeded regional hordes at world creation) and a demo horde for the owner's play.
- The downlink budget set from the owner's target connection (B-2A7BOWBMRMBGMAOP: 500 kbit/s) and held in the measured world scenario.
- The measured decision on widening prediction to held items and other actors (the owner's ruling of 2026-12-04 left only that to horde).

Out:
- Contact, attack, damage, death and bodies (survival-loop; B-W4TQ5CVEYA62KRNH).
- Bashing through blocks as a costed path edge, unless the owner moves it in (PLAN.md, owner calls); the walkability graph leaves room for the edge.
- Stair blocks of two quarter-metre steps (B-H2OKIPFGUELPROWL, the owner's future note): staircases here are whole-block steps.
- Smarter enemies (D-T5XZ24HUDQ6WR2KP), sound propagation over the region graph, night risers and spawn rules per player (survival-loop's dread).
- Implementing widened prediction: horde records the decision; building it, if decided, is a unit of its own.
- Harness, CI and devtools work beyond what a horde slice's own measurement needs (owner, 2026-12-15: game-facing work first; AGENTS.md's pull rule).

The slices, their order and the owner's calls are in PLAN.md; the shape of the work is in DESIGN.md.

## Context & constraints
- **Already true:** mobs are actors stepped by the same `movement::step` after the players, one hunting zombie kind perceives by sight and light and chases by steering (slice/zombie); the client draws actors one instanced draw per kind from a bone palette, composed by the core's composer held to skelly-assets' fixtures; the crowd bench and the `actors` trial measure a client-only crowd on the reference machine, where 128 actors is the working frame reference and the GPU share held 256 (D-NDLPFZEBKPAENHEZ). DESIGN.md lists what exists with its code.
- **What is not yet true, and binds the plan:** a client is told at most 31 actors a tick, the nearest, in one datagram whose actor record has no spare byte (L-LV4XWVD3MPHJB3NI); the shipped server holds 16 actors and the client 16 remotes; a mob outside the ground held around players freezes; nothing paths, nothing climbs.
- **Must stay true:** the cornerstones, above all per-build determinism (D-276Z5EFVMZJ73CIW: tiers, staggering and abstract hordes follow tick, id and position, never load timing), static allocation sized from declared capacities (D-PSG42SGCEEZ762OS), an authoritative server (D-B55FU43Y54ZJ5EEM) whose clients never write table actors (D-SMS3YQGY5HXLLELU), and mork as a platform (D-3POLEMZNRYHNLS6C): tiers, navigation and priorities are engine mechanisms, while counts, kinds, abilities and horde density are deadvox's content. The same rules for every actor (D-PEN2IMC2LDAPWBO2): a player climbs a ladder as a zombie does. Navigation data is derived, server-only, never sent or saved (D-ZCXI4AUT53R6AEKI).
- **Budgets** (D-CBCY4M2MH23FPM7A, on the reference machine, powersave): frame 60 fps at a 720p world, GPU p99 14 ms with actors 4 ms, main-thread p99 8 ms, no system over 3 ms in any frame; server tick 8 ms CPU p99 of its 33.3 ms; downlink 500 kbit/s steady per player (owner, 2026-12-13, link-1m; D-CBCY4M2MH23FPM7A is amended when slice 1 starts, as B-2A7BOWBMRMBGMAOP says), 64 kbit/s up, bursts 8 Mbit/s; eight players a server.
- **Measuring:** the reference machine through `mise run deploy`, the smallest existing measured run first (`scenario-world` before `scenarios`, AGENTS.md's Adding a test, item 6); its deploy lock is the scarce resource night's tracer named, so each slice states its runs up front.
- **Process:** frontier and depth slots (AGENTS.md's Drive); each frontier slice is a tracer of full quality, played on the demo servers once it changes what can be seen; the pull rule keeps harness work out unless a horde slice needs it.
- **Resources:** skelly-assets' pinned bestiary (`shambler` for zombie_1, more kinds for a mixed horde); the shared world scenario's hunt phase and the desk's `spawn_mob`; the `actors` trial's rungs up to 4096.

## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Plan drafted on plan/horde for the owner: the owner calls in PLAN.md first, then the gate to execute. Then slice 1 (told) opens as the frontier and slice 2 (crowd-draw) in the depth slot, once shared-world's zombie verdict and server-full-early free the slots.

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
