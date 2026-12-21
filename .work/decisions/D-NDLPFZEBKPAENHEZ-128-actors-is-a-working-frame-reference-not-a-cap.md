---
status: accepted
importance: structural
date: 2026-12-12
read_if:
  - sizing an actor crowd or revisiting the reference count
refs:
  - tools/harness/trials.json
  - tools/harness/src/trial/walk.rs#CONFIRMS
---

# D-NDLPFZEBKPAENHEZ 128 actors is a working frame reference, not a cap; the GPU share holds 256

## Context
The framed, single-kind crowd has two different bounds. A GPU pass does not imply the actor update fits every frame.

## Decision
The owner (2026-12-12, limits-set and actors-limit) kept 128 as a working reference, not a cap or a settled boundary, and recorded 256 for the actors' GPU share. Powersave and the 3 ms worst-frame rule stand (D-CBCY4M2MH23FPM7A).

## Why
At 8fc9e5ef97 only 128 held all five frame runs. Both 192 and 256 broke once on actors-pump, too few breaks to settle either pair. At 256 the GPU share held five times at 3.95 of 4 ms; the earlier trial broke at 384. Counts name rungs, not exact draws: the runs drew one extra actor.

## Consequences
Neither the mixed horde nor a hard engine limit follows from these counts. Since the distance levels and the held far poses, one run held the frame at 256 and two of three broke at 512, all on actors-pump (7124927f10, slice/crowd-draw); those figures are of other geometry and do not compare with the ones above (D-SMS3YQGY5HXLLELU). Moving the reference stays the owner's call.
