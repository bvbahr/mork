---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - 'The sim''s determinism has a check: clippy disallowed-methods/types keep wall-clock time, unseeded RNG and other nondeterministic sources out of the sim code (D-276Z5EFVMZJ73CIW), with any allowed use named and justified'
  - clang-tidy runs on the client C in mise run check with a curated check set, and check stays within its 60 s budget on gpc21; if it cannot fit, it runs as a separate task the owner is told of
  - Existing findings are fixed or each suppression is justified; mise run check, the suite and CI pass
---

# task/static-analysis

## Purpose
Catch nondeterministic sim inputs and C defects at check time, before either reaches a player.

## Scope
In: shared rules and server tick systems, client-owned C, tool setup and findings.
Out: changing simulation semantics, linting third-party code, changing budgets or targets.

## Context & constraints
Core mixes rules with transport and client services; the server mixes tick work with pacing. A crate-wide ban would catch the wrong code. The C check already generates the API and resolves the build's dependencies.

### Origin
Promoted from backlog: B-6XWLL7VQ4ZOYB7SF Static analysis the foundation left out

### Why
D-EXHBTKQYWWCHTYMC calls for clang-tidy on the client; D-276Z5EFVMZJ73CIW requires reproducible simulation, so time and unseeded randomness must stay outside the rules.

## Next
Lead verification of the review fixes and their CI evidence before integration.

## Evidence
- The workspace leaves the two Clippy lints off outside explicitly guarded modules and functions in core and server. Temporary negative probes rejected core clock and CPU reads, SystemTime, Tokio Instant, HashSet, RandomState, ring SystemRandom and rand 0.10's rng and random. The initial server run also rejected Instant and HashMap; local exceptions cover pacing, synthetic deadlines, worker telemetry and a test oracle only.
- Review probes: `cargo clippy -p mork-core --lib` rejected all nine temporary calls as disallowed methods. `var` and `var_os` failed in `to_offset_steps` and `offset_of_steps` respectively, `vars` in `MorkHabitus::flight`, `vars_os` in `WieldedLights::of`, and `Thread::id` in `told_position`, both sight and hunt lookups, `Arena::used` and `MorkPosition::voxel`. Removed the probes; `mise run check` passed in 34/60 s (C analysis 11 s).
- clang-tidy --verify-config passed. scripts/lint-c.sh shares C23 flags between analyzers and only selects client/src translation units; generated and third-party includes are system headers for tidy. Fixed PNG dimension handling, explicit UI null guards (including a case timing out before its first poll), integer sweep counters and an unused assignment. Kept bitwise camera comparisons and the name-guarded enum cast with local reasons. Layout advice and the unavailable Annex K API policy are excluded in .clang-tidy.

- gpc21: mise run check passed warm in 41/60 s (18 s C analysis); after the suite, rechecked the final entropy paths and mode admission coverage in 36/60 s (13 s C analysis). Under parallel host load the uncached baseline already exceeded the budget at 75 s, and the first combined run took 90 s (49 s in Rust format and Clippy alone). No budget or target changed.

- mise run test passed after check: 941 Rust tests passed, 10 skipped; Linux, window and ASan steps passed. The 167 s suite was unmeasured on the build host, not a budget judgement.
- [CI 49014237427](https://github.com/bvbahr/mork/actions/runs/49014237427) on fa86c3b9 passed linux (check 46/60 s, C 17 s, suite excluding drawn steps 87/105 s, scenarios passed), windows and windows-run. The known main failure did not recur: mork-server::world viewer took 18.1 s against 19.8 s.

- After the review fixes, `mise run test` passed (941 Rust tests passed, 10 skipped; Linux, window and ASan passed; 101 s unmeasured). [CI 49016230992](https://github.com/bvbahr/mork/actions/runs/49016230992) on 1ebca928 passed linux including check, test and scenarios, windows and windows-run.

## Harvest
- perf: no game hot-path changes. Run independent C translation units in parallel to pay for both analyzers; the check's existing budget is the gate. No change to suite steps or targets.

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 scoped the sim guard and exercised it with negative probes (6cad671c).
- 2026-12-12 pinned clang-tidy via mise, addressed client findings, and parallelized both C analyzers. The combined check passed warm; launched the suite after it ended.
- 2026-12-12 pushed fa86c3b9, dispatched CI 49014237427 once, and verified the suite and final check locally. All three CI jobs passed.
- 2026-12-12 addressed review: banned runtime environment reads and thread IDs, guarded build-position quantization and tick-facing content, and narrowed the actor guard to arena and position. No rule logic changed. Started the suite after check passed.
- 2026-12-12 pushed 1ebca928 and dispatched CI 49016230992 once. The local suite and all three CI jobs passed.
- 2026-12-12 reviewed (astra: fix first, fixed; re-review merge)
- 2026-12-12 phase execute → finalize
