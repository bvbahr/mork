---
phase: execute
parent: U-MTZREF7D7WPMUOWO
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - 'Code: the fail-first tests of DESIGN.md §5.1 (mid-walk WalkReport::clear, predict live() agrees with record, mork_core_prediction_counts_clear, settle_test.c) were each seen to fail before their fix and pass after; the walk/builds report tests of §5.2 and S5''s harness tests pass'
  - The release build succeeds with no test-only gate on the clear path, header.sh emits MORK_NODISCARD for the new call, lint-c is clean and harness run client-test passes
  - check and analysis each within 60 s, timeout 10m mise run test within 151 s, C unit step grows by milliseconds only
  - 'A local software-rendered frame-players.sh build shows connect-to-settled and settled: in client and seats 5-7 logs, exactly one builds predicted: line and passing gates; frame-players.sh eyes prints no settled line'
  - A valid deploy frame-build run at rtt-100 from the merge commit (not void, gates pass, mark connect-to-settled, seats 5-7 settle no later than the window client, settled sent >= 30), with scenario-world passing from the same commit; the result is read against DESIGN.md §5.7/§5.8 and recorded either way
---

# task/frame-build-settled

## Purpose
frame-build's builders build only once the view has settled (coarse view meshed, near meshed latched, replay live), and the run counts from then, so a valid reference-machine run at rtt-100 shows whether af39b39c's 20/45 unjudged builds and 2.25 s shown-slot waits came from the join. predict-build PLAN step 4.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
neon codes DESIGN.md on task/frame-build-settled; carbon reviews; then the lead deploys frame-build and scenario-world from the merge commit.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
- [ ] perf: frame-build reads builds, waits and frame time over a settled window (see DESIGN.md §7 for the line to fill with the measured run's figures against af39b39c's whole visit).
- [ ] backlog: frame-eyes, frame-walk and the beam runs still read whole visits that include the join (L-IB7KYENKBAM3YMSW); moving them to `--settle` changes their scenarios baselines, so it is a separate step, linked to B-DA4DK4U6PXFMSSZW.
- [ ] learning: playable and near-meshed are not a settled view: coarse meshing drains for 2-3 s after both, and a build made then is judged against a worker queue seconds deep. Amend L-IB7KYENKBAM3YMSW's refs to the settled leg.

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
