---
phase: finalize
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
- Origin: D-KYQJMLQT7PWN4AUQ (the owner, sheet bundle-cost): for each merge to main, both archives' sizes kept on the dert shelf as structured data. Related: B-QC7NA3U4P2F2E7IH, L-MNGZW3YWSG5JLMI5.
- bundle-archive.sh builds (or reuses the build) and writes `$out/mork-bundle-<name>.tar.gz`, which unpacks to `mork-bundle-<name>/` with the build's identity first in its `provenance`; it removes its unpacked folder once packed. trial.sh writes `$out/trials-<host>-<name>.tar.gz`, holding `trials/` and, from a bundle, the bundle's `provenance`.
- task/bundle-cost measured (the build host, indicative): the bundle 61.7 MB packed, 253 MB unpacked, 76 % of that the binaries' debug info; `mise run bundle` 72 s cold, about 8 s with the build made, 6 s of it the tar.
- The shelf is shared between users and is a git repository kept in sync with its origin; the scenarios store lives there too and is committed and pushed by scenarios-store.sh.
- Structured data is parsed and written by the harness, not shell (D-SW75FPCZYXXXX77O); the scripts follow D-BICKFKUA46XDTJ2L.
- The bundle stamps the checkout: nothing commits in it while `mise run bundle` runs (D-APOFYGVUKEGASUON).
- Design and its reasons: DESIGN.md.


## Next
Ready for the lead's review and merge. One call for the owner, from the review: the scenarios store is named by host config (MORK_SCENARIOS_STORE, nothing kept when unset), the size trend's found through `dert shelf` as the brief asked (MORK_SIZES_STORE overriding, failing when neither names one). One way for both: (a) both through `dert shelf`, each in its folder, the variable only an override (recommended: no host config to keep in step with where dert puts the shelf), or (b) both named by host config, failing when unset.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The measuring against the known figures (the build host, task/bundle-cost's archive mork-bundle-a66d82effe.tar.gz, into a scratch store): unpacked 253,206,647, task/bundle-cost's figure to the byte; debug 191,828,696, the same to the byte as readelf -SW's .debug*/.zdebug* PROGBITS sections summed over every ELF file; parts binaries 230,934,440, assets 20,843,333, content 1,101,109, other 327,765. Recorded twice: the second said 'is recorded … already, so nothing was added' and the file kept one line. The view trial's results archive (4335c5a0e5, named as trial.sh names it, trials-<the reference machine>-4335c5a0e5.tar.gz): packed 5,258,826, shots 49,784,364 of 49,940,251 unpacked; under its renamed copy trials-view.tar.gz it is refused, the name not giving its host.
- `mise run sizes` on the build host (indicative, load 2.4 to 5.5), into a scratch store: cold (this worktree's build folder empty) 78.2 s wall, 310 s CPU, recording 954452f3af: 61.8 MB packed, 253.5 MB unpacked; again at the same commit 9.8 s, adding nothing ('is recorded … already').
- After a new commit with the build of the one before made (b5de8a35, a commit of AGENTS.md alone): 47.5 s wall, 124 s CPU, the release crates rebuilt for the new build id (15 s and 19 s of cargo), then the bundle and its tar; the line recorded.
- The lead's case, the suite's build made at the merge commit (`scripts/build.sh linux` at 421b76d3, as test.sh builds it, then `mise run sizes`): 24.2 s wall, 63 s CPU, of it 14 s the release world-test the suite does not build. The logs, with check's, the suite's and the review's findings: http://10.11.1.21:8765/_/s/3qg2in5cgi
- The demonstration line, on the real shelf (sizes/sizes.jsonl, committed and pushed there as 5a4268b 'sizes: mork-bundle-dd73b059cf.tar.gz' by the script's shelf_keep): main's merge commit dd73b059, its bundle built cold in a scratch clone at that commit (88.7 s, the build host) and recorded with `mise run sizes bundle <archive>`: 61,727,585 packed, 253,225,395 unpacked; binaries 230,943,944 (debug 191,828,272), assets 20,843,333, content 1,101,109, other 337,009. http://10.11.1.21:8765/_/s/krnhj3a4ln
- At 17d2393d (the lead's review's fixes in), clean tree, on the build host: `env -u MORK_OUT mise run check` exit 0 (31 s of 60); `mise run test` exit 0 (87 s of 151, unmeasured), its measurement glue step, which holds sizes.sh and shelf_keep's tests, 2 s. Before, at c62427a7 (22 s, 81 s) and 1374d781, both passed. Branch CI 48799478631 ran on the tip the lead pushed before the lead's review's fixes, and 48801461236 on 3c965035; the lead dispatches a fresh run on the tip after the verify pass's fixes. One suite run at 69683c47, at load 17, failed in measure-test's bundle-wait case, which predates this unit (bundle.sh had not reached its wait within the case's 10 s poll; the log has no 'waiting' line); the run after passed, unchanged in that code (test-fail-69683c47.log in the folder below).
- Review (pi, anthropic/claude-fable-5-2, findings on the shelf folder above): not mergeable; Must: the glue test's store sat inside the checkout where MORK_BUILD is (CI), so shelf_keep would `git add` into mork itself, and the check and test were not in Evidence. Fixed: shelf_keep commits only in a repository of the store's own, not the checkout's, and says when it commits nothing; the glue test's shelf is a git repository of its own, so the test now proves shelf_keep's commit per line, none for a line already there, and the failed push said. Should: no host named in code or here (fixed), the usage line's lost space (fixed), a renamed bundle archive refused for the right reason (fixed, the match two arms), the doubled Harvest checkboxes (fixed), the two ways to find a store on the shelf (put to the owner, not deferred: see Next). Consider: an ELF with no name table counts no debug info, and its name table's size is held to the file's length; the provenance's commit must be 40 hex and is looked up as `<hash>^{commit}`, its missing parts said as sizes'; a file whose last line has no newline is refused; DESIGN says the bundle's host is the recording host and how a reader takes the results lines. Not taken: a pre-check that skips the build when the commit is recorded (10 s, a rerun only) and a test of the bare form's refusal of a checkout with changes (the suite runs in a checkout it cannot dirty). A verify pass (pi, the same model, verify-findings.md there) found 1 to 14 fixed, put to the owner, or not taken for reasons that hold; of what it found new, the check and test at the tip are the bullet above, the name-mismatch refusal now has a test, and shelf.sh and scenarios-store.sh say what a store outside a repository of its own gets.
- The lead's review (pi, lead-review.md in the shelf folder above): M1, the D-KYQJMLQT7PWN4AUQ edit kept as the lead asked, its Consequences and refs citing AGENTS.md's integrate bullet, scripts/sizes.sh and tools/harness/src/sizes.rs. S1, shelf_keep fails with git's words on a repository git refuses, which the glue test proves on a .git that names none, and stays a said no-op for no repository. S2, the bare form removes the archive it made (remove_on_exit). S3, the second option: a refusal at record time would ask the recording clone's `main`, which a worktree or an unfetched clone gets wrong, while ancestry is a fact a reader can always ask later; the rule (main's lines by ancestry, the first line of a key) is in AGENTS.md's integrate bullet, sizes.rs's module doc and the Harvest decision. S4, the trend file is given its group's write back on each recording, an open that fails names its uid and mode, and the store's .gitattributes (sizes.jsonl merge=union) is committed with the line, proven by the glue test's check-attr. S5, the checkout's own repository is known by its common git dir, the caveat gone. N1 to N8 done: remove_on_exit, the archive's name tied to bundle-archive.sh's, error paths, TREND, describe's Line, lower-case hashes refused otherwise under test, AGENTS.md rewrapped, MORK_SIZES_STORE exported for the test's block. N9 stays in Next for the owner's sheet.
- Verify pass of the lead's review's fixes (pi, verify.out): MERGE once D1 to D5 are in. D1, shelf_keep takes git's 'not a git repository (or any' in both its forms (a mount point's too) as no repository. D2, the reader's rule and the true reason for not refusing off main are in AGENTS.md's integrate bullet, sizes.rs's module doc and the Harvest decision. D3, the stale CI sentence gone. D4, a reader takes the first line of a key, said with the rule. D5, sizes.sh's header says an archive of that name already there goes too. D6 to D8 left: $here is always a checkout, the closure is reused, and .gitattributes is written once.
- At 5ac195c1, clean tree, on the build host: `env -u MORK_OUT mise run check` exit 0 (22 s of 60); `mise run test` exit 0 (90 s of 151, unmeasured).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] perf (in the closing commit): measured what recording costs a merge on the build host (indicative): 24 s with the suite's build of the merge commit made, 48 s after a build of the commit before, 78 s cold, 10 s when already recorded; the measuring itself (unpack and walk) is a few seconds of it. Not done: a figure on a quiet host, as only the build host builds. Gaps: none; the size itself has no budget by the owner's answer (D-KYQJMLQT7PWN4AUQ).
- [x] decision (D-L3PMIK2JVZ4MX2IP): the size trend's form: one JSON-lines file on the shelf, sizes/sizes.jsonl, keyed (a bundle by commit, results by commit, host and trials), written only by `harness sizes record`, appended by `mise run sizes` at each merge commit before anything else is committed; packing kept over measuring the tree, as the build is the cost and the packed size the owner's figure; a line names its commit, not its branch, and is not refused off main, as that would ask the recording clone's `main`, which a worktree or an unfetched clone gets wrong, so a reader takes main's lines by ancestry and, of two lines of one key (clones merged by merge=union), the first (refs scripts/sizes.sh, tools/harness/src/sizes.rs, AGENTS.md)
- [x] backlog (B-3ODHKTMTDUC3GSKY): measure-test's bundle-wait case polls 10 s for bundle.sh to reach its wait, and failed once at load 17 before bundle.sh got there; it should wait on the wait line through waitfor, with no fixed window
- [x] backlog (B-O7CSWEY2JLO2SPXX, with the merges since): main's merges 4921649f (queue-counters) and dc20836f (gate-startup), since the decision, have no line; filled by DESIGN's Backfill when a bisect needs them, or by the lead at once (about 90 s each, cold)
- [x] decision, held for the owner as B-MXZFW26YZ7RGIIEP (needs: owner, for the next sheet): how a store on the shelf is found, the scenarios store's and the size trend's alike

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 harness sizes record, scripts/sizes.sh (with shelf.sh, scenarios-store.sh's keep moved there), mise run sizes, tests in sizes.rs and measure-test.sh
- 2026-12-11 review (pi): its Must and Should findings fixed, its Considers taken but two; the store's location put to the owner
- 2026-12-11 the lead's review (pi): its Must, Should and Nit findings fixed; N9 to the owner's sheet
- 2026-12-11 verify pass of the lead's review's fixes: D1 to D5 folded in
- 2026-12-11 branch CI 48802450305 passed (linux, windows) on 88378448; merged as f6a99a69, whose sizes are the first a merge recorded (shelf ecc9322)
- 2026-12-11 phase execute → finalize
