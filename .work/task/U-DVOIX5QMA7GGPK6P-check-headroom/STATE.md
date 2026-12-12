---
phase: finalize
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - check's shell analysis step lints the same files with the same rules and fails on the same faults, proven by a planted fault in a script and in a library
  - check's total on CI's linux runner leaves at least 10 s of headroom, shown on two runs
  - mise run test passes
---

# task/check-headroom

## Purpose
The pre-commit check runs at 45–62 s of its 60 s budget on CI's linux runner, on main and every branch alike, so it fails on noise; shell analysis is the largest step (26 s), one serial shellcheck over every script and library.

## Scope
In: scripts/lint-shell.sh linting its files side by side.
Out: the 60 s budget; the clippy and c analysis steps (gains named in Harvest).

## Context & constraints
Shell analysis must lint the same files with the same rules and fail on the same faults. `shellcheck -x` parses every
library a script sources again for each script, which is most of a file's time, so the files are linted one process each.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Measured on the build host (16 cores, load average 25-38): one shellcheck -x per file takes 0.9-1.2 s for a script
  (most of it re-parsing env.sh and budget.sh), 0.6 s for env.sh alone; the serial step took 44 s. Side by side, one
  per core, the step takes 11-15 s under the same load.
- Planted fault `echo $1` (SC2086) appended to scripts/action.sh (a script) and to scripts/budget.sh (a library): the
  step reported it with its file and line and exited 1 each time; both removed.
- The whole check on the build host: 58 s of 60 under load 30, with clippy at 17 s and 13 s there.
- CI's linux runner, two runs of 954f9e5a: the check took 31 s of 60 (run 48925225311) and 41 s of 60 (run
  48926598963), 29 s and 19 s of headroom, where main's ran at 45-62 s. Run 48925225311's suite passed on linux and
  windows (140 s of 151); run 48926598963's linux suite failed on the allocation hunt's miss, a test this change cannot
  reach (B-EF7R65X3PEWMLXYO), and its windows job passed.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] backlog: scripts/lint-c.sh compiles each client source under gcc -fanalyzer in a serial loop; side by side like
  lint-shell.sh it would shorten the 12 s step by an amount not measured, as the script also has serial work (the
  banned-function and header greps, header.sh, deps.sh) → B-LBW5FKFYWMGSNLTR
- [x] backlog: the two clippy steps run one after the other; they take the same cargo build lock, so the gain is
  small unless the second reuses the first's artifacts (not measured) → B-3OA7FRZQU4YB2RAN
- [x] perf (closing commit): shell analysis 44 s to 11-15 s under load; none left undone in it; the check's other steps are the gaps above

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 lint-shell.sh lints its files side by side; planted faults prove the strength kept
- 2026-12-12 two CI runs leave 29 s and 19 s of headroom; merging
- 2026-12-12 merged (e0dd6526), merge CI 48928789047; harvested
- 2026-12-12 phase execute → finalize
