### The counted suite run for review 39's range

`mise run suite-measure 1b5fd1c1` (main at review 39's range end), on the measuring host, 2026-12-11; exit 0:

```
the suite took 136 s of its 151 s budget
the run held /home/agent1/scratch/mork/measure.lock exclusively
other processes used 3.5 % of the machine's CPU during the run; a run counts with at most 7 %
governor powersave
```

It counts. Review 38's counted run at 3a8cfb16 took 130 s and review 37's at 33816538 132 s; the 6 s rise is read in review 39's check 5. The steps that run under the budget, as this run gave them:

| step | s |
|---|---|
| measurement glue | 8 |
| prune builds | 1 |
| wall check | 0 |
| server ledger | 1 |
| rust tests | 59 |
| rust doc tests | 1 |
| client linux | 6 |
| unit linux | 0 |
| ui analyze | 1 |
| ui linux | 1 |
| window without assets | 14 |
| window ui | 30 |
| window play | 5 |
| client asan | 6 |
| unit asan | 0 |
| ui asan | 3 |
