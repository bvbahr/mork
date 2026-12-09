---
phase: execute
parent: U-LZQRHTQUBT7L3MAF
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - 'A doll''s joint reads and builds its turns in its own order: a pronating bone''s (the forearms'') flex, abduct, twist innermost, every other bone''s abduct, twist, flex innermost; core/tests/actor_conformance.rs holds layers'' joint_rotation, joint_angles and held to skelly-assets'' jointRotation, jointAngles and clampJointAngles (site/kinematics.mjs at the pin) within 1e-11 over every bone of the player doll, cases of both orders reached'
  - 'The mob convention is unchanged: a mob''s joints all take the ball joint''s order, and the mob conformance cases (head yaw among them) pass as before'
  - A bend turns the joint's flex in its own order, keeping its twist and abduct, held to its limits; with that, the doll's loading no longer refuses a pronating pitch bone, and a test bends a twisted forearm and a ball joint and reads the flex moved, the twist and abduct kept
  - The suite passes on CI (ci.yml, Linux and Windows)
---

# task/twist-order

## Purpose
Honor the doll's twist-last joints before its limits are applied: the shared joint helpers read and build every joint in the ball joint's order, which poses a pronating forearm wrongly once a layer holds it to its limits.

## Scope
In: the joint order as a property of a rig's joint (`rig::Joint::pronates`, read from the doll's rig; a mob's never set); `layers::joint_angles`, `joint_rotation` and `held` in each joint's order; `apply_bend` turning the flex in its joint's order; lifting the doll's refusal to bend a pronating bone; reference-derived joint cases in the doll fixtures (tools/fixtures/dolls.mjs) and their check.
Out: the action layer (avatar step 5) itself; any change to how the base content bends (its pitch bones are spine, neck and head, none pronating); the mob convention.

## Context & constraints
- skelly-assets v0.16.0 (the pin, tools/fixtures/reference.pin), site/kinematics.mjs: `localRotation` composes rotZ(abduct)·rotY(twist)·rotX(flex) for a ball joint and rotX(flex)·rotZ(abduct)·rotY(twist) for a bone that `pronates`; `localAngles` reads each back in its own order; `held` is jointRotation(clampJointAngles(jointAngles(r))). The player rig pronates its forearms only (models/dolls/player/rig.libsonnet).
- Mobgen's bones never pronate, so the mob convention is the ball joint's on every bone (D-BRIC4XEFD4VCJ7SO's fixtures hold it).
- D-T4XN34WA533CVCBK: a pitch bends bones by content shares, each held to its rig limits; task/pitch refused a pronating pitch bone at load until this.
- Cornerstones: D-276Z5EFVMZJ73CIW (determinism per build: the joint maths is plain f64, no new state) and D-PSG42SGCEEZ762OS (static allocation: no new allocation; the flag rides in the joint the arena already holds).
- L-IQJ62FOFGMFMDSI4: the reference's operation order, so the conformance holds within 1e-11.

### Origin
Promoted from backlog: B-EPYUG7LLOO2XZHAF Honor the doll's twist-last joints before applying its pose limits

### Why
Doll forearms twist last in skelly-assets, whereas the shared layer helpers assume flex-twist-abduct for every joint. Applying doll limits through that order would pose the arm incorrectly; storing the pronates flag without consuming it is not sufficient. Fix before a doll layer starts enforcing those limits.

### Notes
From task/doll-load U-M3P4GC6S3AP4HBLA. Inspect core/src/actors/layers.rs#joint_angles and #joint_rotation against DollRig::pronates and the reference localRotation. Cover both orders with reference-derived tests; do not alter the mob convention. Avatar pitch/action layers must account for this prerequisite.
- task/pitch sidesteps it: the doll's loading refuses to bend a pronating bone; the order in joint_angles and joint_rotation is unchanged. Due before avatar step 5, the action layer (.work/slice/U-LZQRHTQUBT7L3MAF-avatar/PLAN.md), the first likely to clamp the arms.


## Next
Move the pronates flag into rig::Joint, make the joint helpers order-aware, add the reference's joint cases, lift the refusal; push and run CI.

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
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
