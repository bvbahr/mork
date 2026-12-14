---
created: 2026-12-07
---

# B-CIRWSNYZCCMJIJB7 Commit a two-client scenario script

## Why
The owner's two-client check was run by hand; a script makes it repeatable on the reference machine.

## Notes
The check was two windowed clients on one server, each seeing the other's player walk. Add it to the harness's run table (tools/harness/src/runs.rs) beside frame.sh (D-ZPKOLVF6FK4D3ZIK): one server, two windowed clients on the real display, each client's log showing the other as a remote actor.
- The second note this item once had, scripted players a windowed watcher shoots, is delivered: scripts/pitch.sh (task/pitch) and scripts/walkers.sh (task/locomotion, merged b4b992f3, doll-close retired with it), both in CI's Scenarios step; their owner judgement is the locomotion unit's. Left of this item: only the two-windowed-client check above.
