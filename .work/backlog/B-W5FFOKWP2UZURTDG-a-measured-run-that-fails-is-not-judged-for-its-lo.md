---
created: 2026-12-08
---

# B-W5FFOKWP2UZURTDG A measured run that fails is not judged for its load

## Why
A measured rob1 run whose tests fail stops before its judgement, so a failure under heavy outside load reads as a plain fail, not as void: review 3's run under the exclusive lock exited 100 with others' load at 15 (B-LCRKFUSRH743OFQ5's note of 2026-12-08). Whoever reads the run takes it as evidence against the code, and the rule that the suite is judged on rob1 at each overarching review (PILLARS, D-4DCUEZRCVRYPM5K4) has now missed three reviews.

## Notes
From task/suite-stamp's Harvest, promoted at overarching review 3 (R3-D4). Judge the load on every measured run's exit, failure included (scripts/test.sh, scripts/budget.sh#budget_judge), and say that a failure under more than the limit is not evidence against the code. B-LCRKFUSRH743OFQ5 is the other half: the wall-time bounds that break under outside load.
- 2026-12-08 07:13, review 3's second rob1 run: started on a quiet host (load 0.66 after 71 min waiting), then skelly's jsonnet builds took it to load 24 mid-run; three wall-time tests failed (the roof's lossy-link test, the seven-player join, and the walk test's missed_ticks 1 at server/tests/world.rs:1171); exit 100. Waiting for quiet at the start does not keep it quiet: only an exclusion the other project honours does.
- Owner, overarching-2 sheet (quiet-rob1 = wait-quiet): a measured run waits until other load is under the limit before it starts, then judges as now; a run that other load spoils mid-run is still void, which this item's judgement on every exit makes visible. Both are task/suite-stamp's (U-2RO7LTGYAKJ2YYUK) remaining work.
