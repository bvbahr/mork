---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - One shared stamp records the git commit, whether the checkout was clean (with a hash of the changes when not), the CPU model and cores, and the load around the run (load average and the busiest other processes, before and after)
  - The client logs its GL renderer, version and driver at start in every variant that opens a context, and the stamp carries the renderer that drew
  - bench.sh, the scenario timings, the shot and deploy's provenance all carry the stamp in their results; a measurement without one fails its check
  - A deploy shot on rob1 shows the Radeon (radeonsi) as the renderer, and the same run without DRI_PRIME shows the iGPU, from the stamp alone
---

# task/bench-stamp

## Purpose
Every measurement says which machine, GPU, load and code produced it, so numbers can be compared and trusted (D-RD4M4XKIL3AKTVZI)

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-IONVWBZVQJMDDAOV The client logs its GL renderer and driver at start

### Why
perf. A run's log should say which GPU drew it; on rob1 the display runs on the iGPU and only DRI_PRIME=1 puts the client on the Radeon (see the rob1 learning), and nothing records which one a measurement used.

### Notes
From deploy-rob1 (U-UWXOCE2NIZRQNM4X). Log GL_RENDERER, GL_VERSION and the driver once at start, in every client variant that opens a context; the deploy's console log then carries it.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Branch 0b2c47b, 88a4320 (coder report): scripts/stamp.sh writes commit, clean or changes hash, CPU and threads, load average and top three processes before and after, and the client's gpu line; bundle provenance takes its identity from it; bench, shot and client-test write stamps and report numbers only after a complete one; deploy verifies the stamps that come back. On rob1: shot stamped AMD VERDE (radeonsi) with DRI_PRIME, Intel HD 530 without; bench stamped gpu none (headless). check 4 s, test 15 s. Opus review pending.
- Fix round 29d9409, 86e4c0b (coder report): identity written by build.sh beside the binaries and read by begin, which records whether the checkout moved since; scripts/stamp-test.sh in the suite expects failure for each missing part, an empty CPU, no or unknown gpu on a drawing run, an empty or broken folder; profile part (debug, release, asan), Rust test step stamped; D3D11 adapter named through DXGI (built, not run); load over the run from /proc/stat; host part. On rob1 at 29d9409: shot radeonsi, profile release; bench gpu none. check 3 s, test 13 s. Opus re-review pending.
- Merged as 2fcd6e9 after three Opus rounds (final verdict: merge). Main: check 10 s, test 16 s, with stamp-test.sh proving each refusal; GitHub CI green. rob1 at decf39b: deploy shot names radeonsi, profile release, checkout clean, others 0.8 cpu-s over 12.6 s; earlier round showed Intel HD 530 without DRI_PRIME (criterion 4). bench and client-test deploys pass.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: D-APOFYGVUKEGASUON a measurement names the build that ran
- [x] learning: L-K3FEC5WH6R4XQPTT mise's env wins over the command line
- [x] backlog: B-SIW5V72F2LDQBZB5 prove the Windows GPU line
- [x] backlog: B-J4DBWMZU4UB7D243 client-test log race
- [x] perf: the stamp adds about 2 s of top sampling per measurement, outside the timed run, and 3 s to the suite (13-16 s of 120); accepted, since a measurement without a load record is not one (D-RD4M4XKIL3AKTVZI). Gaps: Windows GPU line unproven (backlog above); the Rust test stamp is debug and gives no release numbers, which the world slice's deploy bench covers; other-process CPU is a whole-machine /proc/stat delta, not per core, accepted as enough to flag a busy host.

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-04 Opus review: identity must name the build, not the checkout; enforcement untested; Rust measurements unstamped; Windows GPU unnamed; load sampled around, not over, the run. Sent back to the coder. Criterion 4 names the shot, since bench is headless.
- 2026-12-04 phase execute → finalize
