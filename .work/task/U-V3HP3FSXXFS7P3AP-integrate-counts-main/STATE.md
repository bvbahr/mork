---
phase: finalize
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-17
success_criteria:
  - 'integrate takes the count from main''s history: every code commit after the last review''s reset commit has a log record, and the command refuses while one lacks it, naming it and the record to write, so a crash or a failed sizes after the push is caught by the next run (tested: scripts/integrate-test.sh "crashed", log.rs unit tests)'
  - 'a review-fix exemption is held to the review''s finding count, read from the reset record''s "<n> must, <m> should": a finding past it is refused (tested: 64:999 refused on the project log, log.rs and mod.rs unit tests, integrate-test.sh), and the reader still accepts the project log'
---

# task/integrate-counts-main

## Purpose
Review 64 finding 2 stopped a fix round on verification: a run that stopped after its push left no counted record and the next run's own checkpoint accepted the unlogged revision as an ancestor, and an exemption checked that its review exists, not its finding.

## Scope
In: `scripts/integrate.sh`, `tools/harness/src/integrate` (the one history in `cadence`, the reset record's finding count), their tests, AGENTS.md's integrate wording.
Out: the project log's existing records (the reader accepts them as they are); writing the missing record of a commit the log lacks today.

## Context & constraints
Builds on the earlier attempt's two commits (red integrations count; an exemption names its finding). A direct code commit on main that no run integrated (for example one that edits only AGENTS.md) is code by the harness's judgement and is refused until the lead logs it.

## Next
Review, then merge.

## Evidence
- `cargo test -p mork-harness integrate`: 38 passed, including the project's own log read and `64:8` accepted, `64:999` refused.
- `scripts/integrate-test.sh`: ok, with the crash-after-push case ("crashed") and the findings past the count.
- Merged d3d2f70f, CI 50114742812 green; integrate-test ok; against main's log the cadence read review 65 as 6 findings, 0 counted since 3b4d9ee0, no missing records; 65:6 accepted and 65:7 refused

## Harvest
- [x] process: main holds one unlogged code commit after review 64's reset, 5cae33fb (AGENTS.md only); the lead logs it before the next integrate

## Log
- 2026-12-17 initialized
- 2026-12-17 review round: a failed historical diff refuses; only a counted or a valid review-fix record answers for code, wherever in the log; the reset commit must lie on main's first-parent chain; the refusal's recovery sequence (set the merge aside, record below, merge again) is printed and run by the test
- 2026-12-17 the count read from main's history (`harness integrate unlogged`) and the exemption held to the reset record's finding count; tests and AGENTS.md updated
- 2026-12-17 one git-authoritative history in `cadence` (the latest reset by text, the reviewed commit's first-parent code commits, each answered by a counted or valid review-fix record, duplicates and out-of-range records counting nothing, no positional reading); `unlogged` removed; a supplied exemption held to its review in every mode and retry; a missing record named before the limit is enforced
- 2026-12-17 phase execute → finalize
