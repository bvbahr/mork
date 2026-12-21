---
phase: finalize
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-21
success_criteria:
  - integrate writes the dated record into the project unit's Log itself, and a run needs no second one
  - its test covers the write without a stubbed `dp`, and the cases that commit between the write and the check still fail the run
---

# task/integrate-record

## Purpose
`mise run integrate` ends a merge by itself again, its record written in the project's log.

## Scope
In: step 5 of `scripts/integrate.sh`; a harness subcommand that inserts the saved record, dated, at the end of the
project unit's `## Log` section; its unit tests; `scripts/integrate-test.sh` without its `dp` stand-in.
Out: moving the records out of the Log section, the forms of a record, and how merges are counted.

## Context & constraints
The Log section of the project's STATE.md is now this command's own ledger: dev-proc writes no log any more, and the
harness counts merges from it. `harness integrate log-commit` stays the proof that nothing but that one line, on the
gated merge itself, is pushed.

### Origin
Promoted from backlog: B-2UYDHPT4SHX4ZRAT Integrate writes its own merge record

### Why
dev-proc no longer has `note <unit> log`, so `mise run integrate` ends every merge with an error after the push, CI and pruning, and the lead must write the record by hand and run it again (seen on c65ec1eb, 2026-12-21). The count toward the overarching review reads those records, so a forgotten one blocks the next merge.

### Done-when
- integrate writes the dated record into the project unit's Log itself, and a run needs no second one
- its test covers the write without a stubbed `dp`, and the cases that commit between the write and the check still fail the run

### Notes
- scripts/integrate.sh, step 5; scripts/integrate-test.sh stubs `dp` and hangs its intruder cases on that stub; tools/harness/src/integrate has the record's format and its check.
- Unblocks every product merge.


## Next
Merged; the unit closes.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- 175a1966 on main (2026-12-22): the run that merged it wrote its own record, committed it as 9fc12ea9 and ended `integrate exit 0` with CI run 50922505770 green, the first run since c65ec1eb that needed no second one. `scripts/integrate-test.sh` covers the write without a `dp` stand-in, and its intruder cases still fail the run. The whole suite, check and analysis passed on the merged tree; astra's review is addressed.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
