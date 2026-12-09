---
created: 2026-12-09
---

# B-Y3PR7WZVAVYG7LW5 fixtures.sh's fetch races between worktrees

## Why
Two worktrees fetching fixtures at once share a fixed .partial name, rm -rf each other's work and mv onto an existing folder, so one run can fail or keep a half-fetched set.

## Notes
Fix: mktemp -d beside the target and mv -T onto it (scripts/fixtures.sh). Found by suite-lead-time.
