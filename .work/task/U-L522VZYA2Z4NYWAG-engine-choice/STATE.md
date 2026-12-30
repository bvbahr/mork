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
- The founding decision names Rapier with 64-bit numbers (D-EXHBTKQYWWCHTYMC). The owner allows 32-bit ones only if they do no worse in any of the crashes, meetings and restarts, and Jolt only if Rapier misses a limit (2026-12-30; all six answers are in the milestone's STATE.md).
- Rapier allocates in every step: allowed only as a named and measured exception (D-PSG42SGCEEZ762OS, D-NQZOY45L24TQMRQ7).


## Next
The owner has answered (the milestone's STATE.md). The mended probe's costs are being measured three times on the reference machine; the shoves run again with the same build. Then the judgement page is corrected, astra verifies the fixes once, and a decision names engine and precision by the owner's two rules. Then building colliders off the tick, saving and loading, a car on wheels over the strikes' shapes, and the milestone's PLAN.md (draft `vehicles/milestone-PLAN.md` on the shelf).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The strikes (2026-12-30, `vehicles/strikes-judgement.md` on the shelf; probe on branch task/engine-choice, its last mend on task/engine-judge): 18,643 strikes in each precision. Rapier 0.36.1 as it comes has 899 wrong in f32 and 946 in f64, 123 and 121 of them bodies through thin panels. With hollow edges parted, contacts found anew and every step swept, 33 and 28, none through or sunk past the bound; the rest are brakes of a body that passes a rim by 1 cm, and two wheels slow to rest. f64 is the better: no hops at the foot of a slope, no dead stops far out (f32 has them from 8 km). Reviewed (`briefs/strikes-judgement-review-astra.md`); the verification left two findings open (`briefs/strikes-judgement-verify-astra.md`), mended after it, runs anew, no third review. Not shown: a car on wheels.
- Building a chunk's collider with parted edges, deb19, one thread: calm ground 0.27 ms at the median and 0.50 at most, town 0.81 and 2.9, high-rise 7.5 and 9.2, against a limit of 0.5 ms and 256 KB. Not in a tick, then, or in smaller parts.
- The loads, first judgement (`vehicles/loads-judgement.md` on the shelf) reviewed with "holds: no" (`briefs/engine-loads-review-astra.md`): the ground was left out of the checks by a rule that could miss a body coming in, laying the heap missed its limit, and rims, near-threshold speeds and an enforced cap were not asked. Mended on the branch since (5776526b8): a car's ground is left out only while nothing is within 5 cm of it, as the engine looks for contacts only at a step's start and 2 cm out. With it, 3 steps: 84 strikes of 18,643 wrong in f32 and 88 in f64, 4 steps 38 and 29; rims 0 of 3,072; near the sweep's threshold and with spinning or capped wheels nothing through; at 40 m/s a wheel in f32 goes through a trunk's corner in 5 of 268,580 dense places. Costs of the mended rule are being measured.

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
