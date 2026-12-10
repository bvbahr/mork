---
created: 2026-12-10
---

# B-NCJNIN7BS6XSXR2M World tests asserting the sim waited for loads fail under a shared host's load

## Why
A local suite cannot pass while other coders run theirs: mork-server's world tests that assert "the sim waited for loads the threads had not finished", "the sim skipped ticks" or "the view distance did not open" fail 3 to 7 a run at load 11 to 34 on 8 cores, and pass alone. Every coder reruns them by hand.

## Notes
Seen by task/hud-look, task/action and task/locomotion on deb15 (2026-12-10); the eight-walking, join-among-seven and eight-opening tests most often; assertions in server/tests/support/mod.rs. Options: judge those tests' timing only on a measured run (as the suite's own time is), or wait for a quiet host as the measured gate does. CI's runners are quiet enough.
- 2026-12-10: main with task/action merged, load about 7: a_join_among_seven_idle_players_misses_no_tick aborted (the view distance did not open, 22.8 s in the suite), passed alone 3 of 3 in 9.4 s.
