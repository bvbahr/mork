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
Measure `mise run sizes` cold, after a new commit and again; backfill main's merge since the decision; the AGENTS.md line; check, test, pi review.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The measuring against the known figures (gpc21, task/bundle-cost's archive mork-bundle-a66d82effe.tar.gz, into a scratch store): unpacked 253,206,647, task/bundle-cost's figure to the byte; debug 191,828,696, the same to the byte as readelf -SW's .debug*/.zdebug* PROGBITS sections summed over every ELF file; parts binaries 230,934,440, assets 20,843,333, content 1,101,109, other 327,765. Recorded twice: the second said 'is recorded … already, so nothing was added' and the file kept one line. The view trial's results archive (4335c5a0e5, named as trial.sh names it, trials-rob1-4335c5a0e5.tar.gz): packed 5,258,826, shots 49,784,364 of 49,940,251 unpacked; under its renamed copy trials-view.tar.gz it is refused, the name not giving its host.
- `mise run sizes` on gpc21 (the build host, indicative, load 2.4 to 5.5), into a scratch store: cold (this worktree's build folder empty) 78.2 s wall, 310 s CPU, recording 954452f3af: 61.8 MB packed, 253.5 MB unpacked; again at the same commit 9.8 s, adding nothing ('is recorded … already').
- After a new commit with the build of the one before made (b5de8a35, a commit of AGENTS.md alone): 47.5 s wall, 124 s CPU, the release crates rebuilt for the new build id (15 s and 19 s of cargo), then the bundle and its tar; the line recorded.
- The lead's case, the suite's build made at the merge commit (`scripts/build.sh linux` at 421b76d3, as test.sh builds it, then `mise run sizes`): 24.2 s wall, 63 s CPU, of it 14 s the release world-test the suite does not build. Logs (gpc21:/scratch/agent1/mork/U-XJF4IBSTD73GAFPH): sizes-cold.log, sizes-again.log, sizes-new-commit.log, sizes-after-test-build.log.
- The demonstration line, on the real shelf (sizes/sizes.jsonl, committed and pushed there as 5a4268b 'sizes: mork-bundle-dd73b059cf.tar.gz' by the script's shelf_keep): main's merge commit dd73b059, its bundle built cold in a scratch clone at that commit (88.7 s, gpc21) and recorded with `mise run sizes bundle <archive>`: 61,727,585 packed, 253,225,395 unpacked; binaries 230,943,944 (debug 191,828,272), assets 20,843,333, content 1,101,109, other 337,009. http://10.11.1.21:8765/_/s/krnhj3a4ln

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] - [ ] perf: measured what recording costs a merge on the build host (indicative): 24 s with the suite's build of the merge commit made, 48 s after a build of the commit before, 78 s cold, 10 s when already recorded; the measuring itself (unpack and walk) is a few seconds of it. Not done: a figure on a quiet host, as only the build host builds. Gaps: none; the size itself has no budget by the owner's answer (D-KYQJMLQT7PWN4AUQ).
- [ ] - [ ] decision: the size trend's form: one JSON-lines file on the shelf, sizes/sizes.jsonl, keyed (a bundle by commit, results by commit, host and trials), written only by `harness sizes record`, appended by `mise run sizes` at each merge commit before anything else is committed; packing kept over measuring the tree, as the build is the cost and the packed size the owner's figure (refs scripts/sizes.sh, tools/harness/src/sizes.rs)
- [ ] - [ ] backlog: the scenarios store is named by host config (MORK_SCENARIOS_STORE), the size trend's found through `dert shelf` (MORK_SIZES_STORE overriding): two ways to find a store on the shelf; one of them for both is the lead's or the owner's call

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 harness sizes record, scripts/sizes.sh (with shelf.sh, scenarios-store.sh's keep moved there), mise run sizes, tests in sizes.rs and measure-test.sh
