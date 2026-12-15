---
status: accepted
date: 2026-12-15
read_if:
  - changing what happens when an actor leaves fly_through, or how the server holds an asked movement mode
  - lifting a player out of blocks
refs:
  - core/src/movement.rs#stepping_mode
  - server/src/pilot.rs#asked
  - server/src/pilot.rs#restart
---

# D-U27KAWA2SGFCIHHV A mode left inside blocks waits for a clear box, judged in the core, asked through the pilot

## Context
task/devtools-noclip (U-ORDM2HGJFZNFVCKL) added `fly_through`, a mode that tests no box. An actor turned back to walking or flying while its box is inside thick rock finds a solid face in every direction and is held fast for good, so the moment noclip ends is its danger.

## Decision
- An actor in `fly_through` that asks for another mode while its box overlaps a solid voxel stays in `fly_through`, hanging where nothing is asked of it, and takes the asked mode at the first tick its box is clear. Entering a mode, and leaving one outside blocks, take effect at once.
- The rule is the core's: one pure function of the movement module judges the mode an asking actor steps in, with the collider's own overlap test, so "clear" means what the walk's box test means.
- The ask is the server's to hold, in the seat's pilot; the pilot's restart sets it to the placed state's mode, so no seating, reset or relocation drops a player back into a mode it was taken out of, and the ask never outlives the session (D-O6BDOCIVQ4Z5N5CU).
- The snapshot tells the mode the actor stepped in, so a waiting leave is told as `fly_through`.

## Why
- In the core, a mob that phases, or the client once it predicts a mode change from its own ask, uses the same rule rather than a copy (D-276Z5EFVMZJ73CIW, D-EXHBTKQYWWCHTYMC).
- Not a field of the actor's state: that state is what the snapshot tells, and the flags byte has no room for a second mode (D-WVI7RZ4E2DOVIKAN), so the client's copy would be a guess. The ask is a wish, as the held keys are, which the server holds per seat and the snapshot does not tell.
- Over denying the leave: the player would have to find the moment they are clear themselves. Over lifting them to a place they can stand: it moves them where they did not ask to go, up a mountain from a cave or through a ceiling they were under; the owner judges this default in play.
- The player walks out of the wall; nothing moves them.

## Consequences
- The client's toggle reads the told mode, so a press of N during a waiting leave asks to walk again rather than cancelling it (B-SSH5KSN6OQL55IUE, not pursued).
- The client mispredicts at the switch, as it does at every mode change, until it predicts mode changes from its own ask.
