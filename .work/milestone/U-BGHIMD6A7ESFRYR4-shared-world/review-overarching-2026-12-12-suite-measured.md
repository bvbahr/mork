### The counted suite run for review 42's range

`mise run suite-measure 6b4de914` (main at review 42's range end), on the measuring host, 2026-12-12; exit 0 (the lock's path, the host's own, is shown by its variable):

```
the suite took 139 s of its 151 s budget
the run held <MORK_MEASURE_LOCK> exclusively
other processes used 2.7 % of the machine's CPU during the run; a run counts with at most 7 %
governor powersave
```

It counts, and it is within its budget by 12 s. Rust tests: 886 run, 9 skipped, all passed (3 slow). The steps that run under the budget, beside review 41's counted run at a2e5d67d, task/review-40-fixes' at ccf5885f and review 40's at 4248e14e:

| step | s | review 41 | review-40-fixes | review 40 |
|---|---|---|---|---|
| measurement glue | 8 | 6 | 8 | 8 |
| prune builds | 1 | 0 | 1 | 1 |
| wall check | 1 | 1 | 0 | 1 |
| server ledger | 0 | 0 | 0 | 0 |
| rust tests | 59 | 58 | 59 | 60 |
| rust doc tests | 1 | 1 | 1 | 1 |
| client linux | 6 | 7 | 7 | 7 |
| unit linux | 1 | 1 | 1 | 1 |
| ui analyze | 0 | 0 | 0 | 0 |
| ui linux | 1 | 1 | 1 | 1 |
| window without assets | 15 | 14 | 15 | 14 |
| window ui | 30 | 30 | 29 | 56 |
| window play | 5 | 5 | 5 | 4 |
| client asan | 6 | 6 | 7 | 7 |
| unit asan | 3 | 3 | 3 | 3 |
| ui asan | 2 | 2 | 2 | 2 |

The two tests held to a pinned target read, on the measuring host: crowd 27.2 s of its 42.0, viewer 16.2 of its 19.8 (its join 10.9, walk 5.0). The run compares them with nothing, as the measuring host keeps no main reports.

The builds before the budget's start: content and actor fixtures 23 s, rust tests 80, linux 29, asan 10, the rest 0 to 1. Before the run, other processes used 12.0 % over a first 10 s, then 2.7 % over the 10 s under the lock, after it waited 20 s for a quiet host.
