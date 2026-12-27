---
created: 2026-12-27
---

# B-XOUNJSQE4QOSYTFJ What integrate leaves undone is told once and not again

## Why
Small gaps that the change of U-AS4HAGDICHFKCKVN left on purpose, none of which can put unproved code on main:
- `integrate` logs before it prunes and records the size. A branch whose tip moves in between, or a size line that fails with another commit already on top, leaves the size line unwritten, and only that run says so. `mise run sizes` at the log's commit writes it by hand.
- `main-runs` and `integrate` say what github lacks and not how to mend it. The commands that were printed once pushed past the guard; one that is printed again has to begin with `mise run hooks --check pre-push &&`.
- The gate's notes in the clone's `mork-gate` folder are never pruned.
- The retry's subject with eight digits of the commit has no case in `integrate-test.sh`: it takes two commits that share them.

## Done-when
- A counted merge without its size line is told by a later run, or the owner's trend is known to bear the gap.
- The notes of commits that no branch holds are removed with the branch.

## Notes
TODO
