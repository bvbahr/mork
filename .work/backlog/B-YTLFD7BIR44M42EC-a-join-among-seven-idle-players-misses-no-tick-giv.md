---
created: 2026-12-08
---

# B-YTLFD7BIR44M42EC a_join_among_seven_idle_players_misses_no_tick gives up at its 20 s step limit on a loaded host

## Why
Under a host load of 17 the test timed out at STEP_LIMIT (server/tests/support/mod.rs) and passed alone. A test that fails on load it does not own is noise that teaches people to rerun, and it can block a merge.

## Notes
Seen during slice/content's merge of main (2026-12-08), locally, debug build. Find whether the wait is the eight in-process clients' meshing starved of CPU (L-2F3F3OPZ7SQ2PKS6, L-EDBQ3FABVUVCSD5K) and bound the step by what the test owns, or move its timing to rob1; see B-LCRKFUSRH743OFQ5 for the same shape of problem.
