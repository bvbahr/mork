---
created: 2026-12-07
---

# B-CIRWSNYZCCMJIJB7 Commit a two-client scenario script

## Why
The owner's two-client check was run by hand; a script makes it repeatable on the reference machine.

## Notes
The check was two windowed clients on one server, each seeing the other's player walk. Add it to bundle-run.sh's list beside frame.sh (D-ZPKOLVF6FK4D3ZIK): one server, two windowed clients on the real display, each client's log showing the other as a remote actor.
- Also the scripted-walker and windowed-watcher shot for avatar steps 3 and 7 (task/locomotion's Harvest, overarching review 4): a scripted walker drives a player while a windowed client watches and shoots viewpoints; software-drawn in CI's Scenarios step, its shots kept as the run's artifact (scripts/ci-shots.sh).
- task/pitch's scripts/pitch.sh (headless lookers and a windowed watcher shooting viewpoints, in CI's Scenarios step) and task/doll-mesh's scripts/doll-grounded.sh (frames.sh's `frames_watched=1`: a headless player joins first, idle) meet the watcher half of the second bullet; left of it then: a scripted walker that moves (task/locomotion's Next). Once the scripted walker gives grounded gait evidence, scripts/doll-close.sh and its set retire: the crowd's floating doll is assembly evidence only.
- task/pitch's scripts/pitch.sh delivers most of the second note: scripted players a windowed client watches and shoots, in CI's Scenarios step and on rob1. Left: the two-windowed-client check.
- task/locomotion's scripts/walkers.sh (merged b4b992f3) delivers the walking players a windowed watcher shoots, in CI's Scenarios step, and doll-close retired with it; the owner's judgement of those shots is the locomotion unit's (sheet drive-calls/2026-12-10-locomotion). Left of this item: only the two-windowed-client check of its first note.
