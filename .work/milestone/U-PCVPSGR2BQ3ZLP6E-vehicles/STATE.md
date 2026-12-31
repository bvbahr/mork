---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-15
success_criteria:
  - Natural ground is faceted, and drawing, movement, rays and sight meet it as one surface
  - A player drives a vehicle defined in content over natural ground, simulated by the server and seen by every client
  - A player can build a slope that a vehicle drives up
  - Bodies rest and tumble on the terrain, simulated by the server, by a physics engine a decision chooses before the bodies slice
  - A player goes prone and lies along the ground beneath them
  - Each slice names the measured run that judges it, and its figures are within the standing budgets or budgets the owner rules before the slice closes
---

# milestone/vehicles

## Purpose
Vehicles, bodies and a prone player meet the ground: they drive, rest and lie on it. Cars stop at a voxel step, in skelly's drive spike (its ADR 0013) and in mork's own, which is why ground without steps comes first (owner, 2026-12-15, ramps sheet).

## Scope
In:
- faceted ground (slice/faceted-ground), first, because every later slice stands on its surface
- vehicles built from content, driven over that ground
- a way for a player to build a slope a vehicle drives up, designed together with vehicles and judged by the owner then
- physics bodies on the terrain, by an engine a decision chooses first
- the prone stance
Out:
- pathing for actors (milestone/horde)
- manufactured blocks
- where roads run: designed (D-JAL54OMCQ5UU347O) and built with slice/faceted-ground's generator. The spike's car drove 51 of them at their speeds and kept to the tread (DESIGN-map.md there, "Driven by a car")

## Context & constraints
- The owner, 2026-12-23 (sheet rough-ground, ramps = stop): the ramps stop, and building slopes becomes a goal of this milestone. The first three criteria are the sheet's words. What a player builds stays cubes, and the spike's car got over a single block but almost never crossed ground made of half-metre steps. The new way to build a slope may not offer the settings the ramps' tool was to have
- Off the road, how well a car does depends on the place; roads are made to be pleasant to drive on (D-NX5OKNFBX6N4WQQT)
- The owner opened and started this milestone on 2026-12-15, on the ramps sheet (gpc21:/opt/coding/share/mork/ramps/ramps.ask.json), where ramps' scope was ruled "with vehicles"
- The engine is Jolt in 64 bits (the owner, 2026-12-31, sheet `vehicles/engine/engine.ask.json` on the shelf; D-SELCD3GEJU4FD2IF), with three faults accepted by name. It must pass the rest of A0's gate before anything is built on it. The shared-world review (review-whole-picture.md beside milestone/shared-world) keeps walkers on a kinematic box in the core, with a physics engine only once bodies need it
- The owner's answers of 2026-12-30 (sheet drive-calls/2026-12-30-vehicles-and-light on the shelf):
  - What the engine is tested with: four players driving, eight cars moving in all, 16 things tumbling, 64 lying about. The ground has to load fast enough for four drivers, which is work of its own (B-ME7A6CWAONRW7E73). When there are too many loose things, the one that has lain longest and that nobody sees vanishes, unless somebody owns it or it holds something; if none may go, a new one is refused and the player is told. Far from every player a car gets no physics.
  - That load is what the engine is tested with, not a promise. The 1.5 ms of the tick for cars and loose things is the lead's aim, which the sheet named and the owner was not asked to set. Where the worst siege and the most cars meet, and only there, 99 of 100 ticks may take 10 ms, if in a running server with eight players no tick is skipped, no ground comes late, and somebody who plays on the server's machine keeps a smooth picture. If one of the three fails, the 8 ms stay
  - 32-bit numbers only if they do no worse than 64-bit ones in any of the crashes, meetings and restarts, by bounds written down beforehand; else 64 stays. Settled on 2026-12-31: 64
  - Jolt only if Rapier misses a limit, and only if it passes the same tests and builds everywhere the server is needed. On 2026-12-31 the owner gave up the part about the tests, for the three faults they were told of; that it builds everywhere still holds
  - A slope for a car: heaped earth is looked at first, with a sheet of pictures before anything is built
  - The first version comes without the motorbike, which is a step of its own afterwards
- Skelly is the reference: its ramps (ADR 0013), its drive spike's vehicle models and its groundLie prone fit, at https://github.com/roobie/skelly


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
The probe of Rapier the owner planned on 2026-12-17, as far as task/look-ground's car spike went (ba7b8dfd, `core/examples/look_drive`, Rapier 0.36.1, four steps a tick, never merged). It is not the engine decision.

- **Time**, the whole tick on deb15 under its lock, median / p99 in ms, cars all moving, on the calm field: 1 car 0.40 / 1.8, 4 cars 1.7 / 4.7, 16 cars 8.8 / 12.1. In f64 0.49 / 3.5, 2.1 / 9.0 and 14.0 / 21.8. On the trial's rough facets 16 cars take 11.7 / 16.8. The limit said before (16 cars in 3 ms) is missed. The hull's three boxes are half of Rapier's step on the calm field without touching anything, and each car makes 16 sweeps and 16 rays a tick. Nothing was made faster, and nothing ran on the reference machine.
- **Colliders**, one for each column of 8 m: 86 us in the middle, about 10 ms at p99. The slow ones are high-rises of 96 to 113 m with 16,000 to 40,000 triangles.
- **Allocation**: Rapier allocates in every step, 8 times for one car and 101 for 16 in the middle, 1 and 3 in our own half. Changing columns allocates too. D-PSG42SGCEEZ762OS lets a third party do so as a named and measured exception; the sim thread's own rule (D-NQZOY45L24TQMRQ7: only tokio's and quinn's heap) would have to change with the engine decision.
- **Precision**: f32 and f64 end 1.5 mm apart at 5 m/s and 3 mm at 10 (median) on the calm field, and end every line alike. On the rough facets 13 of 71 lines end otherwise: the ground is chaotic there. With f32 places 8 km from the origin the calm lines end 45 mm off, at 64 km 0.3 m.
- **Seams**: a border between two colliders moves the seat by at most 0.0023 g, no more than the same line without one.
- **Replay and save**: the same input gives the same bits on 71 of 71 lines, and so does the whole physics saved (about 340 kB) and taken up again. The car alone (196 bytes) gives them on 71 and 67 of 71 lines on the calm field at 5 and 10 m/s, else at most 9 cm off, and on 30 on the rough facets at 5.
- **Edits**: a block dug under a wheel lets the car down 1.4 cm; one placed into a wheel throws it 1.4 m up.
- **Not tested**: another engine, cars that touch each other or people, trailers, prediction over the network, the same bits on another platform, mud and water, a human at the wheel.

What the ground's roughness does to driving is slice/faceted-ground's evidence (U-4BNMJ2AID7YTGCND).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-15 initialized
- 2026-12-15 phase initialize → execute
- 2026-12-17 darg-meta-lead-1's vehicles brief (Rapier, cast wheels, predicting nearby cars, a two-car impaired-link test) reviewed by astra: Rapier as first candidate probed before the engine decision, cast wheels as the first model, remote easing kept pending a separate decision, the two-car test accepted; owner's calls on drive-calls/2026-12-17-vehicles-brief
- 2026-12-17 owner (drive-calls/2026-12-17-vehicles-brief): the amended plan after ramps — probe Rapier 0.36.0 as first candidate (precision in a local physics frame, seams, save and replay, allocation) and record the engine decision before bodies; authoritative bodies, then one content-defined car with cast wheels as the first model; a two-car test comparing easing with experimental prediction over the impaired link before settling wheels or prediction. Rapier's standard rapier3d crate is f32 and rapier3d-f64 is the separate f64 build (skelly pins both at 0.36.0), so the probe compares the two. Remote prediction: keep easing, decide after the two-car test, as a netcode decision of its own. Sim-thread allocation: decided with the engine decision, on the probe's figures.
- 2026-12-23 owner (sheet look-ground): "but we should spike vehicles on the ground. Can we use rapier?" The spike ran the same day on task/look-ground, with f32 and f64 at 0.36.1; its figures are under Evidence. The engine decision is still to be made
