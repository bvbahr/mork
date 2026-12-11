### The counted suite run of both rides

`mise run suite-measure ccf5885f` (the granted phase riding `trusted`'s visit, the denied phase `forget`'s), on the measuring host, 2026-12-11; exit 0:

```
the suite took 139 s of its 151 s budget
the run held <MORK_MEASURE_LOCK> exclusively
other processes used 2.9 % of the machine's CPU during the run; a run counts with at most 7 %
governor powersave
```

It counts, and it is within its budget by 12 s. The steps that run under the budget, beside the first ride's run below, review 40's and review 39's:

| step | s | first ride | review 40 | review 39 |
|---|---|---|---|---|
| measurement glue | 8 | 9 | 8 | 8 |
| prune builds | 1 | 1 | 1 | 1 |
| wall check | 0 | 1 | 1 | 0 |
| server ledger | 0 | 0 | 0 | 1 |
| rust tests | 59 | 60 | 60 | 59 |
| rust doc tests | 1 | 1 | 1 | 1 |
| client linux | 7 | 7 | 7 | 6 |
| unit linux | 1 | 1 | 1 | 0 |
| ui analyze | 0 | 0 | 0 | 1 |
| ui linux | 1 | 1 | 1 | 1 |
| window without assets | 15 | 14 | 14 | 14 |
| window ui | 29 | 43 | 56 | 30 |
| window play | 5 | 5 | 4 | 5 |
| client asan | 7 | 6 | 7 | 6 |
| unit asan | 3 | 3 | 3 | 0 |
| ui asan | 2 | 2 | 2 | 3 |

The builds before the budget's start: build linux 23 s, build asan 9, the rest 0 to 1. Before the run, other processes used 2.6 % over the 10 s quiet wait. Window ui is back at review 39's 30 s with both devtools phases in it; the 3 s over review 39's total is unit asan's `terrain_cull_test.c` and a second here and there.

### The counted suite run of the granted phase's ride alone

`mise run suite-measure cefe2d48` (the granted devtools phase riding `trusted`'s visit), on the measuring host, 2026-12-11; exit 1 (the lock's path, the host's own, is shown by its variable):

```
the suite took 154 s of its 151 s budget
the run held <MORK_MEASURE_LOCK> exclusively
other processes used 2.1 % of the machine's CPU during the run; a run counts with at most 7 %
governor powersave
```

It counts, and it is over its budget by 3 s. The steps that run under the budget, beside review 40's counted run at 4248e14e and review 39's at 1b5fd1c1:

| step | s | review 40 | review 39 | change from review 40 |
|---|---|---|---|---|
| measurement glue | 9 | 8 | 8 | +1 |
| prune builds | 1 | 1 | 1 | 0 |
| wall check | 1 | 1 | 0 | 0 |
| server ledger | 0 | 0 | 1 | 0 |
| rust tests | 60 | 60 | 59 | 0 |
| rust doc tests | 1 | 1 | 1 | 0 |
| client linux | 7 | 7 | 6 | 0 |
| unit linux | 1 | 1 | 0 | 0 |
| ui analyze | 0 | 0 | 1 | 0 |
| ui linux | 1 | 1 | 1 | 0 |
| window without assets | 14 | 14 | 14 | 0 |
| window ui | 43 | 56 | 30 | -13 |
| window play | 5 | 4 | 5 | +1 |
| client asan | 6 | 7 | 6 | -1 |
| unit asan | 3 | 3 | 0 | 0 |
| ui asan | 2 | 2 | 3 | 0 |

The builds before the budget's start: content and actor fixtures 1 s, unpack assets 1, build linux 23, build asan 10, the rest 0 to 1. Before the run, other processes used 1.7 % over the 10 s quiet wait.

Riding `trusted` took the granted phase's 13 s out of window ui. The denied phase's own server and client still cost about 13 s there, which is window ui's 43 s against review 39's 30.
