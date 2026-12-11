---
created: 2026-12-11
---

# B-PVB2PFGYLB4736JK process: the merge line in AGENTS.md's cadence bullet names its CI run id

## Why
Counted merges keep reaching the project Log with no CI run id or "main green at" line: overarching reviews 34 (finding 3), 35 (finding 6) and 36 (finding 3) each found it, after two fixes. AGENTS.md's Drive cadence bullet gives the merge line no place for the run, so a line without one does not look incomplete. Name the CI run id in the merge line's form, so its absence shows at a glance.

## Notes
- Review 37 (finding 2): the merge count lapsed too: ten unit merges after review 36 logged no 'merge n of 3' line, and seven named no CI run. The line's form should carry both the count and the run id, so a line missing either reads as incomplete.
