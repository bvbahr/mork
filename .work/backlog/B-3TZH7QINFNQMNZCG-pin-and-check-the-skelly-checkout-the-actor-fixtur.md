---
created: 2026-12-04
---

# B-3TZH7QINFNQMNZCG Pin and check the skelly checkout the actor fixtures cross-check against

## Why
The fixture generator cross-checks against skelly's posedActor, but skelly's commit is not pinned and its preparation (submodule, npm ci) is not checked; on rob1 an unprepared skelly failed deep inside node.

## Notes
Pin skelly's commit beside skelly-assets' in the fixture pin, and fail early with the preparation steps, as for skelly-assets.
