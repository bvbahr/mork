### The counted suite run for review 41's range

`mise run suite-measure a2e5d67d` (main at review 41's range end), on the measuring host, 2026-12-11; exit 0 (the lock's path, the host's own, is shown by its variable):

```
the suite took 135 s of its 151 s budget
the run held <MORK_MEASURE_LOCK> exclusively
other processes used 3.0 % of the machine's CPU during the run; a run counts with at most 7 %
governor powersave
```

It counts, and it is within its budget by 16 s. The steps that run under the budget, beside task/review-40-fixes' counted run at ccf5885f (both devtools rides), review 40's at 4248e14e and review 39's at 1b5fd1c1:

| step | s | review-40-fixes | review 40 | review 39 |
|---|---|---|---|---|
| measurement glue | 6 | 8 | 8 | 8 |
| prune builds | 0 | 1 | 1 | 1 |
| wall check | 1 | 0 | 1 | 0 |
| server ledger | 0 | 0 | 0 | 1 |
| rust tests | 58 | 59 | 60 | 59 |
| rust doc tests | 1 | 1 | 1 | 1 |
| client linux | 7 | 7 | 7 | 6 |
| unit linux | 1 | 1 | 1 | 0 |
| ui analyze | 0 | 0 | 0 | 1 |
| ui linux | 1 | 1 | 1 | 1 |
| window without assets | 14 | 15 | 14 | 14 |
| window ui | 30 | 29 | 56 | 30 |
| window play | 5 | 5 | 4 | 5 |
| client asan | 6 | 7 | 7 | 6 |
| unit asan | 3 | 3 | 3 | 0 |
| ui asan | 2 | 2 | 2 | 3 |

The builds before the budget's start: content and actor fixtures 14 s, rust tests 33, linux 27, asan 10, the rest 0 to 1. Before the run, other processes used 1.8 % over the 10 s quiet wait, after it waited 10 s for a quiet host.
