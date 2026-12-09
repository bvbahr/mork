---
created: 2026-12-09
priority: '2'
---

# B-R4W7IBJCD3XA3DDJ Deploy fails when the logs come back incomplete

## Why
deploy.sh's header says logs that did not come back fail the deploy, but its fetch pipes the remote tar into a local tar with || true under sh, so both failures are discarded and only run/ and the stamp are checked: a cut stream can lose the shots, the provenance or later files of run/ while the deploy exits 0.

## Notes
- deploy.sh keeps the status of the fetch (the remote tar and the local extraction, under pipefail once the script is bash) instead of || true, and requires provenance beside run/. A failed or partial fetch keeps what arrived for diagnosis and fails the deploy when the run itself passed.
- From overarching review 20.
