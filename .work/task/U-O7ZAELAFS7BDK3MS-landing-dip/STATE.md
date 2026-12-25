---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - 'An actor whose last word was told in the air is never drawn below the ground the client holds under it: a test in capi''s remotes tells a fall, then nothing until the landing, and fails without the fix'
  - What is drawn of an actor told standing, climbing or flying is as before
awaiting: owner
awaiting_since: 2026-12-25
---

# task/landing-dip

## Purpose
A zombie that drops off a ledge is drawn dipping under the ground and coming back up before it walks on. The owner saw it on the far crowd's demo (2026-12-23), their only fault with it.

## Scope
In: how the client carries a falling actor on between the server's words.
Out: what the server tells and how often; predicting other actors (D-RCY6ZJRXVPRCO5TQ); the easing itself.

## Context & constraints
- The cause, before c4b67715: the server's falls end on the ground, but the client carried an actor on at its last told velocity for up to `carry_ms` with no look at the ground, so a word told just above the ground took the body below it until the next word. Any actor told in turn had it; far mobs, which walk off edges, made it common.
- "Under it" in the first criterion is under the actor, at the place carried on from the server's word, not under the drawn body. The body lags behind, so its height may take it through a platform its actor has passed, or down inside a wall its actor fell beside. Two tests hold it to that on purpose: a body held by the ground it meets itself was tried twice and stopped on ground the actor never touched.
- The held world may be asked: a client may use what it is told and the blocks it holds.
- What the client does not hold reads as solid, so a fall there waits where it was last told until the next word. Accepted: that ground is not drawn either.

## Next
Hold: The owner looks at zombies dropping off a ledge, on the demo at :7777 of the build host: `ledge-drop`, drive-calls/2026-12-25-horde-open/horde-open.ask.json on the shelf.

Merged on main. The owner looks at a ledge drop again, on the demo rebuilt from main; then this closes.

## Evidence
- 6e24ad96: the fault has two causes. The client carries the actor on at its last speed, and the actor table's pump goes on adding that speed after the easing, without end. Three tests fail before the change. Its review (briefs/landing-dip-review-result.md on the shelf) said OPEN 3: a limit kept for each axis alone lets a body just short of clearing a ledge be drawn in its corner (high, the case the owner saw), and a block placed under a falling body is not heeded. Dropped by the lead: a body that rises again after a frame of 250 ms, which main does too.
- 598fdad5 moved the drawn body with the collider each frame. Its verification (briefs/landing-dip-verify-result.md) said OPEN 2: a place carried over a chunk's border was not rounded as the server rounds it (high), and a jumping body was held sideways by a block its actor had cleared (medium). The lead stopped it there and scoped it again.
- Two more designs failed a look before any code (designs 3 and 4 with their results in briefs/): both asked the ground about the drawn body, which lags behind the actor and so meets floors, platforms and walls the actor never touched. Design 5 asks it about the actor alone, from where it was told. Its look found two limits, accepted there: a body within a tick's travel of a step may rest on the wrong one of the two floors until its next word, and after a silence it may be eased where today it is put at once.
- 577cfa0b builds design 5 (briefs/landing-dip-design5.md on the shelf): the place an actor was told in the air falls on by itself against the ground held then, and only its height is drawn; x and z are main's to the bit. 12 of its 41 tests fail on main's code, a fall just above a floor in the first frame. Its review (landing-dip-code-result.md) said OPEN 2. High, a body drawn below its word, a jumper on its way down, was still taken through a flat floor, to 13 cm: mended in 32b9ed91, where such a body waits for the fall to reach it, with a test that fails before it. Medium, a word told standing after a fall is eased from another place than on main: that place is the ground instead of 1.6 m under it, so the lead took it as what the fix is for, and the second criterion is held in that sense: the rule by which such a word is drawn is as before. The verification (landing-dip-code-verify-result.md) says MERGE. check, analysis and the suite (2219) pass on the branch, and again on main's code of 83b004d9 with it (2248).

## Harvest
- [ ] learning: ask the ground about an actor from the place it was told, never about the drawn body, which lags and meets ground the actor never touched
