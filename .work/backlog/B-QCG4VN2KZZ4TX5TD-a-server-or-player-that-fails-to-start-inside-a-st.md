---
created: 2026-12-09
priority: '3'
---

# B-QCG4VN2KZZ4TX5TD A server or player that fails to start inside a stamped run is judged by the gate

## Why
D-I3IQ65MTM54VNXKW has a measured run's verdict come before its client's or server's failure, but env.sh's server_start and player_join exit 1 once the stamp has begun, so a startup timeout on a host that became busy is a plain failure with an unfinished stamp, never void. The same path runs through bench.sh, frames.sh (its sync-word check too), ui-screen.sh and play.sh's shot.

## Notes
- server_start and player_join return their failure instead of exiting (an unguarded call under set -e still ends the script). bench.sh, frames.sh, ui-screen.sh and play.sh's shot carry it as the run's status through server_end, `harness stamp-end` and budget_run_verdict. frames.sh's sync-word check moves before the stamp begins. Tests prove a quiet startup failure fails and a loaded one is void. Do it after task/harness-step1 merges, with B-MAD5 in mind.
- From overarching review 20.
