---
created: 2026-12-22
---

# B-Y6HVTY7KHMN6UZE2 integrate and its rules: three small gaps the next change there closes

## Why
Each costs the lead a stop or a wrong step at a merge, none a wrong merge:
- A project log whose last line lacks its newline is refused only when the record is written, after the push, the sizes and the CI wait.
- AGENTS.md (`cadence`) gives the form of a performed review's record but not who writes it: dev-proc writes no log any more, so the lead adds the dated line under `## Log` by hand, and a missing one blocks the next counted merge.
- AGENTS.md (`ci` and `integrate`) still has the lead push to `github` apart from origin, and names an item for integrate to do it, B-GB2O6YBM23AX3HYL, since dropped: this host's origin has both addresses to push to, so one push reaches both and fails if either does.

## Done-when
- integrate refuses such a log before it pushes anything, held by a case of `scripts/integrate-test.sh`
- AGENTS.md says who writes a review's record, and no longer asks for a second push

## Notes
- Takes a support slot only with other work on integrate. AGENTS.md is not `.work/`, so a commit to it alone counts as a code commit.
