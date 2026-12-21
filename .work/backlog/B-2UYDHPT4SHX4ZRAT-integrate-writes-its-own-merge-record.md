---
created: 2026-12-21
priority: '1'
---

# B-2UYDHPT4SHX4ZRAT Integrate writes its own merge record

## Why
dev-proc no longer has `note <unit> log`, so `mise run integrate` ends every merge with an error after the push, CI and pruning, and the lead must write the record by hand and run it again (seen on c65ec1eb, 2026-12-21). The count toward the overarching review reads those records, so a forgotten one blocks the next merge.

## Done-when
- integrate writes the dated record into the project unit's Log itself, and a run needs no second one
- its test covers the write without a stubbed `dp`, and the cases that commit between the write and the check still fail the run

## Notes
- scripts/integrate.sh, step 5; scripts/integrate-test.sh stubs `dp` and hangs its intruder cases on that stub; tools/harness/src/integrate has the record's format and its check.
- Unblocks every product merge.
