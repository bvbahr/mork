---
phase: execute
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
D-EXHBTKQYWWCHTYMC names clang-tidy for the client, and the sim's determinism (D-276Z5EFVMZJ73CIW) has no check that keeps wall-clock time and unseeded RNG out of it.

### Notes
clang-tidy in mise-tasks/check within its budget; a crate-level clippy disallowed-methods list for the sim crate when it exists.


## Next
Finish the suite, recheck the additional entropy paths and mode admission coverage, and collect the branch workflow result.

## Evidence
- The workspace leaves the two Clippy lints off outside explicitly guarded modules in core/src/lib.rs and server/src/lib.rs. Temporary negative probes rejected core clock and CPU reads, SystemTime, Tokio Instant, HashSet, RandomState, ring SystemRandom and rand 0.10's rng and random. The initial server run also rejected Instant and HashMap; local exceptions cover pacing, synthetic deadlines, worker telemetry and a test oracle only.
- clang-tidy --verify-config passed. scripts/lint-c.sh shares C23 flags between analyzers and only selects client/src translation units; generated and third-party includes are system headers for tidy. Fixed PNG dimension handling, explicit UI null guards (including a case timing out before its first poll), integer sweep counters and an unused assignment. Kept bitwise camera comparisons and the name-guarded enum cast with local reasons. Layout advice and the unavailable Annex K API policy are excluded in .clang-tidy.

- gpc21: mise run check passed warm in 41/60 s (18 s C analysis). Under parallel host load the uncached baseline already exceeded the budget at 75 s, and the first combined run took 90 s (49 s in Rust format and Clippy alone). No budget or target changed.

## Harvest
- perf: no game hot-path changes. Run independent C translation units in parallel to pay for both analyzers; the check's existing budget is the gate. No change to suite steps or targets.

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 scoped the sim guard and exercised it with negative probes (6cad671c).
- 2026-12-12 pinned clang-tidy via mise, addressed client findings, and parallelized both C analyzers. The combined check passed warm; launched the suite after it ended.
