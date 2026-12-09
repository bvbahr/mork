---
phase: finalize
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
Ready for review and integration (unit left in execute).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Change: the order is a property of the joint, `rig::Joint::pronates` (the doll's rig sets it from the bone, a mob's is always false); `DollRig::pronates` is gone, one place for it. `layers::joint_angles`, `joint_rotation` and `held` (now public, taking a `Joint`) read and build each joint in its own order as site/kinematics.mjs does; `apply_bend` turns the joint's flex angle and keeps its twist and abduct, so a twisted forearm bends at the elbow's hinge; `read_pitch` no longer refuses a pronating bone.
- Criterion 1 (local targeted run against dolls.json regenerated from the branch's dolls.mjs with the pinned reference cached on rob1): `doll_cases_match` passes with the new `joints` case, 50 bones of the player doll, 5 samples each (within the limits, past them, two fixed asks, one off-axis turn), both orders reached (forearm.L and forearm.R pronate). Max errors: joint rotation 3.3e-16, joint angles 4.3e-14, held 6.7e-16. Mutation: reading every joint in the ball joint's order fails `doll_cases_match`.
- Criterion 2: mob joints are resolved with `pronates` false (`rig::resolve_body`), and the ball joint's operations are the same as before; `low_level_cases_match` (head yaw: rotations 2.2e-16) and `orchestrated_humanoids_match` pass unchanged.
- Criterion 3: `a_bend_turns_the_flex_of_a_joint_in_its_own_order` (core/tests/doll_gaits.rs) bends forearm.L twisted 50 degrees and spine (ball joint) by +-0.3 and +-2.5 rad: flex moves by the bend or stops at its limit, twist and abduct kept within 1e-9. `the_pitch_bones_are_joints_their_limits_hold_and_take_their_shares` now loads forearm.L as an up and a down pitch bone (pronates true). The pitch test still passes on the base shares.
- Criterion 4: CI 48241876802 on b45d098 green, Linux (check, test, pinned assets, scenarios) and Windows; the generator's digest changed, so the fixtures, joints cases among them, were generated afresh from the pin there.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: a joint's turns compose in the joint's own order, as skelly-assets' site/kinematics.mjs composes them: a ball joint abducts, twists, then flexes (innermost); one that pronates flexes, abducts, then twists (innermost). The order is the joint's (`rig::Joint::pronates`, read from a doll's rig, false on every mob bone, so the mob convention is the ball joint's throughout). Limits hold the turns read in that order (`layers::held`), and a bend turns the joint's flex in it, keeping twist and abduct (`layers::apply_bend`), so a twist-last bone is held and bent as any other, and content may name one as a pitch bone (D-T4XN34WA533CVCBK; the load-time refusal of task/pitch is lifted). The fixtures hold both orders to the reference within 1e-11 (D-BRIC4XEFD4VCJ7SO). read_if: you add a layer that reads, clamps or turns a joint's angles; you move to a skelly-assets release that adds a joint order. refs: core/src/actors/rig.rs#Joint, core/src/actors/layers.rs#joint_angles, core/src/actors/layers.rs#joint_rotation, core/src/actors/layers.rs#held, core/src/actors/layers.rs#apply_bend, tools/fixtures/dolls.mjs#jointSamples
- [x] perf: no new timing taken. Per joint read one branch; a bend now reads and rebuilds the joint, 6 matrix products where building the bend, multiplying, reading and rebuilding took 11. Footprint: `Option<Joint>` keeps its 128 bytes (the bool takes the padding the tag had, and its niche carries the tag), the doll's per-bone `pronates` slice (50 bytes for the player) is gone; mobs unchanged. The conformance gains 250 joint samples, under a millisecond.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 harvested: decision D-GNKQZ3VRTUWMPDFC; perf: no new timing; a bend 6 matrix products where 11; Option<Joint> stays 128 bytes; the per-bone pronates slice (50 bytes for the player) gone; 250 conformance joint samples, under a millisecond
- 2026-12-09 phase execute → finalize
