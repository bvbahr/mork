---
phase: execute
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - 'One command, `mise run sizes`, records the bundle archive of the checkout''s commit as one JSON line in `sizes.jsonl` under `$(dert shelf)/sizes/`, holding the commit, its date, the host and the sizes: packed, unpacked and the unpacked parts (binaries, their debug info, assets, content, the rest); a results archive given to it (`mise run sizes results <archive>`) is recorded as a line keyed to its bundle''s commit, with its shots apart from the rest'
  - 'Recording again changes nothing: a second run for the same bundle commit, or the same results (commit, host and trials), adds no line, and says so; a tree with uncommitted changes, or a results archive with no bundle provenance, is refused, as its sizes are no commit''s'
  - One schema, written by one writer (the harness), tested in its module (the measuring, the line, the idempotence) and in the suite's glue (the script on a made-up archive against a temporary shelf), with no wall-time assertion
  - 'The lead''s merge practice records the sizes: the one-line change to AGENTS.md''s Drive / integrate is in this branch or handed to the lead, with the run''s cost after a merge measured and in Evidence; one demonstration line on the real shelf, reported'
  - '`env -u MORK_OUT mise run check` and `mise run test` pass on a clean tree at the reported commit; a pi review''s findings fixed'
---

# task/size-trend

## Purpose
Record the bundle archive's and the results archive's sizes for every merge to main as structured data on the dert shelf, so that a growth can be bisected and traced to its commit after the fact (D-KYQJMLQT7PWN4AUQ, the owner's answer on drive-calls/2026-12-11-bundle-cost).

## Scope
In: the script and its mise task; the harness subcommand that measures an unpacked archive and appends the line; tests; the merge practice's line in AGENTS.md; backfill of main's merges since the decision, if cheap.
Out: any budget or gate on a size (the owner's answer: none); shrinking the bundle (B-QC7NA3U4P2F2E7IH); how the archives travel (B-DESVNV74LLHNZ2MQ); a chart or report over the file.

## Context & constraints
- bundle-archive.sh builds (or reuses the build) and writes `$out/mork-bundle-<name>.tar.gz`, which unpacks to `mork-bundle-<name>/` with the build's identity first in its `provenance`; it removes its unpacked folder once packed. trial.sh writes `$out/trials-<host>-<name>.tar.gz`, holding `trials/` and, from a bundle, the bundle's `provenance`.
- task/bundle-cost measured (gpc21, indicative): the bundle 61.7 MB packed, 253 MB unpacked, 76 % of that the binaries' debug info; `mise run bundle` 72 s cold, about 8 s with the build made, 6 s of it the tar.
- The shelf is shared between users and is a git repository kept in sync with its origin; the scenarios store lives there too and is committed and pushed by scenarios-store.sh.
- Structured data is parsed and written by the harness, not shell (D-SW75FPCZYXXXX77O); the scripts follow D-BICKFKUA46XDTJ2L.
- The bundle stamps the checkout: nothing commits in it while `mise run bundle` runs (D-APOFYGVUKEGASUON).
- Design and its reasons: DESIGN.md.


## Next
Implement: harness `sizes record`, scripts/sizes.sh, the mise task, the tests; then measure the cost after a merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
