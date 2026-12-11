### The counted suite run for review 40's range

`mise run suite-measure 4248e14e` (main at review 40's range end), on the measuring host, 2026-12-11; exit 1 (the lock's path, the host's own, is shown by its variable):

```
the suite took 166 s of its 151 s budget
the run held <MORK_MEASURE_LOCK> exclusively
other processes used 2.5 % of the machine's CPU during the run; a run counts with at most 7 %
governor powersave
```

It counts, and it is over its budget by 15 s (review 40's finding 1). Review 39's counted run at 1b5fd1c1 took 136 s. The steps that run under the budget, beside review 39's:

| step | s | review 39 | change |
|---|---|---|---|
| measurement glue | 8 | 8 | 0 |
| prune builds | 1 | 1 | 0 |
| wall check | 1 | 0 | +1 |
| server ledger | 0 | 1 | -1 |
| rust tests | 60 | 59 | +1 |
| rust doc tests | 1 | 1 | 0 |
| client linux | 7 | 6 | +1 |
| unit linux | 1 | 0 | +1 |
| ui analyze | 0 | 1 | -1 |
| ui linux | 1 | 1 | 0 |
| window without assets | 14 | 14 | 0 |
| window ui | 56 | 30 | +26 |
| window play | 4 | 5 | -1 |
| client asan | 7 | 6 | +1 |
| unit asan | 3 | 0 | +3 |
| ui asan | 2 | 3 | -1 |

The builds before the budget's start: content and actor fixtures 18 s, rust tests 65, linux 29, asan 9. Before the run, other processes used 2.1 % over the 10 s quiet wait.
