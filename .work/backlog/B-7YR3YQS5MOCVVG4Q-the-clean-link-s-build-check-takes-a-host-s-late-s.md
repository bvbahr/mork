---
created: 2026-12-24
priority: '1'
---

# B-7YR3YQS5MOCVVG4Q The clean link's build check counts on a whole told window at every build

## Why
On a loaded host `clients_agree_on_every_chunk_after_edits_on_a_clean_link` fails now and then, and each time costs a suite run before a merge. It asks that a clean link judge every build. One of four went unjudged as `unjudged_full_frame`: the client did not yet hold every part of what the server last told it as the build was sent. Nothing was lost, and all four landed.

## Done-when
- The check fails on a build left unjudged with a whole told window, and does not hang on when a loaded host hands a client its parts.

## Notes
- `server/tests/world.rs`, "clean link must judge every non-crowded build". `send_build` in `server/tests/scenarios/walk.rs` already asks it that way for the lossy link: unjudged exactly when the told set was incomplete at the send.
- Seen 2026-12-24 on task/straight-walk 052b0b73 at a load of 50 to 60, and passed alone. That late parts are the cause is read from the counter's meaning, not shown. The log: gpc21:/scratch/agent1/mork-lead-1/straight/test-second.log, line 62.
- Seen again 2026-12-25 on task/bash-swings-main 8e9ebc653 at a load of about 45; the next suite passed. The second suite run it has cost. The log: gpc21:/scratch/agent1/mork-lead-1/bash/gate3-test-first.log, line 69.
