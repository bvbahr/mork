### The counted suite run for review 43's range

`mise run suite-measure add377e9` (main at review 43's range end), on the measuring host, 2026-12-12; exit 0. Its step lines and verdict:

```
--- content and actor fixtures: 17 s
--- unpack assets: 1 s
--- build harness: 0 s
--- build rust tests: 67 s
--- build linux: 25 s
--- build asan: 9 s
--- build ui analyzer: 0 s
other processes used 2.1 % of the machine's CPU over the 10 s under <MORK_MEASURE_LOCK> before the run started, after it waited 10 s for a quiet host; a run counts with at most 7 %
--- measurement glue: 10 s
--- prune builds: 1 s
--- wall check: 0 s
--- server ledger: 0 s
--- rust tests: 68 s
--- rust doc tests: 1 s
--- client linux: 7 s
--- unit linux: 1 s
--- ui analyze: 0 s
--- ui linux: 1 s
--- window without assets: 15 s
--- window ui: 29 s
--- window play: 5 s
--- client asan: 7 s
--- unit asan: 3 s
--- ui asan: 2 s
the suite took 150 s of its 151 s budget
the run held <MORK_MEASURE_LOCK> exclusively
other processes used 2.3 % of the machine's CPU during the run; a run counts with at most 7 %
governor powersave
suite-measure: the run of add377e982620e87b30d9ecf9851db8e8e1d47be on agent1@deb19.lan exited 0
```

Review 42's counted run at 6b4de914 took 139 s of 151 (its file is in review-43-standing.md). The client asan step's 'Aborted' line is its crash-log case, which aborts on purpose.
