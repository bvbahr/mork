---
created: 2026-12-23
---

# B-UMC6LTCSED6GMUKX The spread horde's check fails falsely if a hunter walks into a cave below the clients' interest

## Why
The world scenario fails if a client is not told of every hunter of its spread horde. A hunter that leaves a client's interest is rightly not told. Its place is turned down where the topmost ground about it lies too low, but a cave under that ground can lead lower still, and one that has lost its target strolls about a new place. Then a judged run fails without a fault and is taken again; it cannot pass with one.

## Done-when
- A hunter that has left a client's interest does not fail the check, and one within it that a client is not told of does.

## Notes
- Found by the verification of task/tiers-walk's fix (2026-12-23, briefs/tiers-walk-fall-verify.md on the shelf), left out of that merge: the terrain and the crowd's place are the same in every run, and none of the runs with the fix met it. It would take a fall of most of the interest's 48 m.
- `ground_stays_within` in server/tests/support/world.rs reads the generated ground, so it does not see what earlier phases dug or built either.
- The scenario cannot ask the server where a mob stands (`Server::mob_idle` tells its waits alone). A client knows the place it was last told of.
