---
created: 2026-12-11
---

# B-XWANJNOWSNDY73G7 check: a unit document names no host path or host

## Why
Records name hosts only by role (the reference machine, the owner's desktop, the build host); what names a host lives in the host's untracked `CLAUDE.local.md` (AGENTS.md, Drive). Overarching reviews 37 (finding 8), 38 (finding 9) and 39 (finding 7) each found build-host paths or a host's name in unit documents, and three hand fixes did not hold, so a check should hold the rule instead of review.

## Notes
- Scope: `.work/` documents, open units' first; what counts as a host path or a host name comes from the host's own config, so that the check names no host either.
- Waits under the pull rule unless the lead counts it a defect on main.
- Review 40 found it again in a document written the same hour as review 39's fixes: count it a defect on main.
