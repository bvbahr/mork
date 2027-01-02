---
phase: execute
parent: U-PCVPSGR2BQ3ZLP6E
owner:
  - BR
  - claude
created: 2026-12-30
success_criteria:
  - 'milestone/vehicles has a PLAN.md: its slices in order, each with the run on the reference machine that judges it, reviewed'
  - 'A decision names the physics engine and its precision, after a probe on the new ground on the reference machine of what the spike left open: time, allocation and save, each against a limit written down first'
  - The calls that are the owner's are on one sheet, each with a recommendation
---

# task/engine-choice

## Purpose
Vehicles, loose bodies and wrecks need a physics engine that holds them on the new ground. This task finds out which, at which
precision and at what cost, and then plans the milestone's slices from what it found.

## Scope
In:
- whether stock Rapier keeps crates, a car's body and wheels out of walls, tunnel roofs and trunks: the first step, with its cases
  and rules in `vehicles/strikes.md` on the shelf
- after it, planned anew from what it finds: load, memory, saves and the whole tick, each against a limit written down first
- the owner's calls on one sheet, and the milestone's PLAN.md
Out:
- anything that goes to main: the probe is thrown away, its figures stay here
- vehicles as content, seats, prediction over the network: the slices after it

## Context & constraints
- The first plan had a ground of our own inside the engine's collision code. Its review and the check after it turned that down
  (`briefs/engine-choice-verify-astra.md` on the shelf), so the ground is now the drawn surface as Rapier's own triangle meshes.
- What the earlier spike measured is in the milestone's Evidence.
- The founding decision named Rapier with 64-bit numbers until the owner chose Jolt (D-SELCD3GEJU4FD2IF, 2026-12-31). For that choice the owner allowed 32-bit ones only if they do no worse in any of the crashes, meetings and restarts, and Jolt only if Rapier missed a limit (2026-12-30; all six answers are in the milestone's STATE.md).
- An engine that allocates while it steps is allowed only as a named and measured exception (D-PSG42SGCEEZ762OS, D-NQZOY45L24TQMRQ7).


## Next
Stopped in Rust: the owner lets only the new ground be finished there (2027-01-02, `blood/port-start/port-start.ask.json` on the shelf), and milestone/blood tries Box3D first, by this same gate. What follows is where Jolt stands, for when Box3D misses a bound.

The rest of A0's gate in the milestone's PLAN.md, on Jolt in 64 bits, from task/engine-jolt. Its bounds are written and reviewed twice (`vehicles/jolt-gate.md` on the shelf, third version); they don't move after a run. Part 0 is done: the server is built for any 64-bit x86. Part 1, two cars that meet, is passed. Next are parts 2 and 3 together, restarts from a save and the same inputs giving the same world (`briefs/engine-jolt-restart.md`): begun in `c890fd709`, which is marked unfinished and whose new code hasn't been run once; the crash kind and all of part 3 aren't written. The lead reads their judge before the full runs. Then the ground built beside the tick, memory, and a server for every platform. The three accepted faults aren't looked into again. A bound that is missed goes back to the owner.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The strikes (2026-12-30, `vehicles/strikes-judgement.md` on the shelf; probe on branch task/engine-choice, its last mend on task/engine-judge): 18,643 strikes in each precision. Rapier 0.36.1 as it comes has 899 wrong in f32 and 946 in f64, 123 and 121 of them bodies through thin panels. With hollow edges parted, contacts found anew and every step swept, 33 and 28, none through or sunk past the bound; the rest are brakes of a body that passes a rim by 1 cm, and two wheels slow to rest. f64 is the better: no hops at the foot of a slope, no dead stops far out (f32 has them from 8 km). Reviewed (`briefs/strikes-judgement-review-astra.md`); the verification left two findings open (`briefs/strikes-judgement-verify-astra.md`), mended after it, runs anew, no third review. Not shown: a car on wheels.
- Building a chunk's collider with parted edges, deb19, one thread: calm ground 0.27 ms at the median and 0.50 at most, town 0.81 and 2.9, high-rise 7.5 and 9.2, against a limit of 0.5 ms and 256 KB. Not in a tick, then, or in smaller parts.
- The loads, first judgement (`vehicles/loads-judgement.md` on the shelf) reviewed with "holds: no" (`briefs/engine-loads-review-astra.md`): the ground was left out of the checks by a rule that could miss a body coming in, laying the heap missed its limit, and rims, near-threshold speeds and an enforced cap were not asked. Mended on the branch since (5776526b8): a car's ground is left out only while nothing is within 5 cm of it, as the engine looks for contacts only at a step's start and 2 cm out. With it, 3 steps: 84 strikes of 18,643 wrong in f32 and 88 in f64, 4 steps 38 and 29; rims 0 of 3,072; near the sweep's threshold and with spinning or capped wheels nothing through; at 40 m/s a wheel in f32 goes through a trunk's corner in 5 of 268,580 dense places. Shoves by another car (8,064 a precision, 7,263 reach the obstacle): none through; a planted fault shows.
- What the mended probe costs (5776526b8, reference machine, 3 steps, the worst of three runs; `vehicles/loads-judgement.md`, corrected, logs in `vehicles/loads-tables/mended/`): Rapier misses in both precisions. f32: driving's median 0.827 of 0.8 ms, 64 crates laid at once 3.37 of 3. f64: 0.869, 6.37 (4.45 in the other runs), a car into the crates 8.08 (3.58), the village's longest tick 3.55 (1.30); the largest of these came in one run each, from the machine, as the probe's work is the same in every run. The rest holds. f32 does worse than f64 in three kinds of strike, so by the owner's rule f64 stays unless that is solved.
- The milestone's PLAN.md is on main: its slices in order, each with the run that judges it and what that run must be able to fail on. Reviewed by astra (`briefs/milestone-vehicles-plan-review-astra.md` on the shelf), rewritten, and verified once (`…-plan-verify-astra.md`), which left three gaps: collisions at the full load, lost updates when a sleeping body wakes, and drivers asking for their real view. They were written in after it, with no third review.
- Rapier's time is spread evenly (2026-12-30, deb19, `perf` over the mended loads: driving in both precisions and all crates waking at once): no function takes over some 11 % of it, the largest being the support points of triangles (8 to 11), the friction solver where all wakes (11) and the sweep's distance (6). So there is no one thing to mend, and no more saving is tried: Rapier misses by little, and Jolt goes through the same tests.
- The one verification of the loads' mends (2026-12-30, `briefs/engine-loads-verify-astra.md` on the shelf) says "holds: no" of the page: the cost table, the sleeping bound and the speeds round the sweep's bound are mended, and seven sentences said more than was shown. They are corrected on the page, with no third review. Not shown for Rapier: a car shoved into a round trunk with the ground left out, or put back by hand (the probe can keep the old place's answer for two steps); a wheel that is knocked past the cap; a car's box over a floor's rim, asked whether it goes through; ground in pieces against ground in one at 3 steps. No choice rests on these yet.
- Jolt 5.7.0, first round (2026-12-31, branch task/engine-jolt at d80e2bcbf, logs in the coder's scratch): it keeps every limit of the loads in both precisions at its best setting, the worst of three runs on the reference machine (driving's median 0.48 of 0.8 ms, pile-up p99 1.39 of 2, 64 crates woken 2.60 of 3), at about half of Rapier's time. Strikes at that setting, 4 steps: 196 wrong in f32 and 201 in f64, against Rapier's 38 and 29. 326 of these 397 are at the border between two chunks, and that is the probe's fault: it makes every chunk a body, and Jolt smooths shared edges only within one body, as its manual says. So this is no answer yet. A crate at 40 m/s goes through a lone thin panel from above (315 of 75,824 dense places), at 30 m/s nothing does. Two strikes can't be judged for it: the judge finds them right with the panel taken out. It builds and links for Windows with the repo's zig.
- Jolt with the ground as one body (2026-12-31, branch task/engine-jolt at 43a16d926; the mark was written before, `briefs/engine-jolt-one-body.md` on the shelf): **it misses the mark, at 4 steps and at 3.** Counted anew by the lead from the logs. At 4 steps 47 strikes wrong in f32 and 54 in f64, where 38 and 29 are allowed, and 64 crates woken take 4.20 and 3.05 of 3 ms. At 3 steps it keeps every limit of the loads (driving's median 0.39 and 0.38 of 0.8 ms, longest tick of all 2.19 and 2.04 of 3) and is within the count (63 and 64 wrong, 84 and 88 allowed), but 5 in each are in case 4, where none may be: a loose wheel at 10 m/s leaves its line by more than the 5 mm allowed, up to 19 mm (measured afterwards; 8 mm, as first written here, was where the judge stopped). The coder reproduced that on flat floors with no border in them, so it isn't the port. Rapier at 3 steps has none wrong in cases 3 and 4 and misses the loads (driving's median 0.83 and 0.87; longest 3.37 and 8.08). At 3 steps Jolt's bodies also sink deeper into the ground in a pile-up: over 5 cm in 500 and 427 body ticks, Rapier 13 and 15. So neither engine passes all that was asked.
- Jolt's missing tests at 3 steps (2026-12-31, task/engine-jolt at e17e95878, counted anew by the lead; both engines beside each other in `vehicles/two-engines.md` on the shelf): **a second miss, in f64 only: at 30 m/s a crate goes through a lone panel in 95 of 256 tries**, where the mark allows none; f32 and Rapier have none. Rims, spin and all speeds up to 40 m/s from 128 places: nothing through. Strikes wrong f32/f64 at 8.9 m/s 10/10 (Rapier 64/61), at 12 m/s 6/6 (27/25), at 30 m/s 11/27 (17/12). By single strikes f32 is worse than f64 in some rows for both engines, so by the owner's rule either would be f64.
- Rapier's cost over all six runs at its setting (2026-12-31; three of them were left out before, a review found them): in f64 driving's median misses in six of six (0.87 of 0.8 ms in the usual run), a car into 64 crates in six of six (longest 3.9 of 3, at worst 8.1), the pile-up's longest tick in three (at worst 5.1), driving's p99 in two (1.63 of 1.5). Jolt misses no load in three runs. `vehicles/two-engines.md` on the shelf has both, with the reviews in `vehicles/engine/`.
- The owner chose Jolt in 64 bits, faults and all, on 2026-12-31 (sheet `vehicles/engine/engine.ask.json` on the shelf). D-SELCD3GEJU4FD2IF has it, with the three faults they accepted by name; the founding decision's line about Rapier is changed with it, as the option said.
- Jolt on older processors (2026-12-31, task/engine-jolt at 906a5ed8a, `vehicles/jolt-gate.md` part 0 on the shelf): built for plain x86-64, SSE4.2 and AVX2 the bodies' ways are the same bit for bit and the strikes the same. In the first three runs plain and SSE4.2 missed the longest tick (3.19 and 5.47, 3.009 of 3 ms) by single ticks. Ten runs each, each tick's cost kept: those ticks cost 0.88 to 1.74 ms, the longest of all is 2.44 for plain, and a loop without the engine has such ticks too, in one run of ten. So plain keeps the limits, at 16 to 22 % more time than AVX2, and no processor is ruled out. Not shown: what put the time on those ticks.
- Two cars that meet, part 1 of Jolt's gate (2027-01-01, task/engine-jolt at 0e14e6d9e, `vehicles/jolt-gate.md` on the shelf): **passed**, counted anew by the lead from the rows. 5,376 meetings in each precision, none missing or invalid, no rule broken that counts, and none in the first full run of the same seeds on smaller ground (46b48efd3). Deepest 22.1 cm of 25. The judge was reviewed once and checked once by astra, both with a no; its last mends were held against the check's cases by the lead, with no third review. The engine's recording patch and the two hosts change nothing, by hashes of every step. Not shown: how a push of up to 9 cm in one step looks drawn.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: Rapier keeps the last step's contacts while a pair has moved little, so a body that a sweep stopped just before a thin panel can go through it; contacts found anew (normalized_contact_recycle_distance = 0) and a sweep in every step stop that, at a price
- [ ] learning: Rapier's fix for inner edges pushes the wrong way where two faces of a mesh meet in a hollow; a mesh that shares no corner across a hollow edge has no such false stops
- [ ] backlog: for the owner to file upstream, if they like: the fix for inner edges at hollow edges; contacts kept after a sweep has stopped a body; a cylinder's thickness taken as its radius when it is swept; a sweep that hangs in f32 far from the origin
- [ ] learning: Rapier looks for contacts once, at a step's start, within 2 cm; its sweep only shortens the motion. So what may be left out of a step can be decided exactly at its start, and a rule that decides once a tick can miss a shove
- [ ] learning: Rapier's query tree holds no colliders before the first step, so a question asked before it finds nothing; changing a body's collision groups wakes it, and a body put to sleep by hand can fall through the ground
- [ ] learning: a bound at which bodies begin to be swept must be judged with speeds just under and just over it, and sixteen places a strike miss a fault that shows in 2 % of the tries
- [ ] learning: a ray that runs exactly along a parted hollow edge can pass through the slit
- [ ] backlog: contacts found anew ask for hundreds of KB in every tick, against the rule of no allocation in play: the named exception, or an allocator of the engine's own
- [ ] learning: Jolt smooths the edges between pieces of ground only within one body, so ground in chunks has to be the parts of one compound body, or cars are thrown at every border
- [ ] learning: a longest tick over a few runs on the reference machine can be the machine's own: where the work is the same in every run, keep each tick's cost over ten runs and set the same tick's costs side by side
- [ ] learning: two builds of one C++ library for two processor levels in one program share weak symbols and run their static constructors at start, so the older processor reaches the newer code unless both are kept apart
