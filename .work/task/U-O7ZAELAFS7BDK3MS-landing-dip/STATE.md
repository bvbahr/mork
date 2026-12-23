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
---

# task/landing-dip

## Purpose
A zombie that drops off a ledge is drawn dipping under the ground and coming back up before it walks on. The owner saw it on the far crowd's demo (2026-12-23), their only fault with it.

## Scope
In: how the client carries a falling actor on between the server's words.
Out: what the server tells and how often; predicting other actors (D-RCY6ZJRXVPRCO5TQ); the easing itself.

## Context & constraints
- The server's falls end on the ground. The client carries an actor on at its last told velocity for up to `carry_ms` with no look at the ground (`capi/src/remotes.rs#goal`), so a word told just above the ground takes the body below it until the next word.
- It is on main already, for any actor told in turn. task/tiers-walk, whose far mobs walk off edges, makes it common.
- The held world may be asked: a client may use what it is told and the blocks it holds.
- What the client does not hold reads as solid, so a fall there waits where it was last told until the next word. Accepted: that ground is not drawn either.

## Next
In its one fix round on task/landing-dip, with a new design: each frame the drawn box of an actor told falling is moved with the collider against the ground held then, and nobody else's is. Then the verification, the merge, and the owner's second look on the demo.

## Evidence
- 6e24ad96: the fault has two causes. The client carries the actor on at its last speed, and the actor table's pump goes on adding that speed after the easing, without end. Three tests fail before the change. Its review (briefs/landing-dip-review-result.md on the shelf) said OPEN 3: a limit kept for each axis alone lets a body just short of clearing a ledge be drawn in its corner (high, the case the owner saw), and a block placed under a falling body is not heeded. Dropped by the lead: a body that rises again after a frame of 250 ms, which main does too.

## Harvest
