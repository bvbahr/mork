---
phase: finalize
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - 'Measured and in Evidence, each with the host it was taken on and whether that host''s timing counts: the bundle archive''s bytes, `mise run bundle`''s wall time cold and with the build already made, and trial.sh''s results archive step (bytes and time) after a full view trial'
  - Each of those figures has a call, with its reasons, on whether it needs a standing figure or a bound; one that does is added to the line its script already prints, not to a parallel report
  - 'Every budget among them is the owner''s: asked on a sheet whose recommendation pi has checked, the unit held awaiting the owner'
---

# task/bundle-cost

## Purpose
Know what packaging a trial costs before the owner's machine pays it: the bundle archive the owner downloads and unpacks, the time `mise run bundle` takes here, and the results archive trial.sh writes there after every trial.

## Scope
In: measuring the three; a call per figure on a standing figure or a bound; any standing figure added to the line bundle-archive.sh or trial.sh already prints; the owner's sheet for any budget.
Out: shrinking the bundle (B-QC7NA3U4P2F2E7IH); how the archives travel (B-DESVNV74LLHNZ2MQ); setting a budget, which is the owner's.

## Context & constraints
- bundle-archive.sh already prints the archive's size (`bundle: <path> (<du -h>)`) and deploy.sh the bundle folder's; trial.sh prints only the results archive's path.
- Timings on the build host (gpc21, always loaded) are indicative only; the reference machine's run the results archive step as the owner's machine would. The reference machine builds nothing, so `mise run bundle` is timed on the build host alone, where it runs.
- The owner's bundle at 85ccf750cb (served at files.lan) is not touched.

### Origin
Promoted from backlog: B-EUUGFBCFZL2CCRLN perf: measure the bundle archive's size and the packaging's time

### Why
perf (task/trial-driver). Nothing measures the bundle archive's size, nor the time `mise run bundle` (scripts/bundle-archive.sh) and trial.sh's results archive (`trials-<host>-<name>.tar.gz`, rewritten after every trial) take, so the packaging's cost is unknown before the owner's machine runs it.

### Notes
Measure both on the build host and the reference machine and record them: the archive's bytes, `mise run bundle`'s wall time cold and with the build already made, and trial.sh's archive step after a full view trial. Related: B-QC7NA3U4P2F2E7IH (shrink the deploy bundle).


## Next
Finalize: the decision (no size budgets; sizes recorded per merge to main as structured data on the shelf) and the trend recording as task/size-trend.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Bundle archive (`mise run bundle` at a66d82ef on gpc21): 61,727,282 bytes (59 MiB, the line says 59M), 253,206,647 unpacked; the unpacked mass is the linux binaries, 202 MB (client-window 49 MB, ui-test 43, world-test 41, client and client-other-digest 29 each, harness 11), the server 29 MB, assets 21 MB, compiled content 1 MB, scripts 0.3 MB. The binaries, the server among them, carry their debug info: `strip --strip-debug` on each leaves 60,541,687 bytes unpacked and 17,779,078 packed, so the debug info is 193 MB of the 253 (76 %) and 44 MB of the 62 packed (71 %). Logs, the four `mise run bundle` runs and the reference machine's timings, on the sheet's shelf folder: http://10.11.1.21:8765/_/s/ekmir2babf
- `mise run bundle`'s wall time on gpc21, indicative only (the build host, load 4 to 11 throughout): cold (this checkout's build folder empty; zig's shared cache as it stood) 72.0 s, 299 s of CPU; with the build made 9.95, 8.32 and 8.43 s, of which the archive's tar is about 6.0 s (timed apart on the same folder). The reference machine builds nothing, so this has no figure there.
- The reference machine's two timings below are indicative, not measured runs: hand-timed with bash's `time` over ssh under its measurement lock held exclusively (powersave, load 0.02 to 0.18), not through `mise run deploy`, so no stamp and no void verdict; deploy offers only bundle-run's runs, and a run of its own for a one-off timing would be the parallel path. They are enough for the calls, which rest on their order (about a second against minutes of trial), not on their digits; five runs each spread under 4 %. Log, copied from the session's output: http://10.11.1.21:8765/_/s/fqk5yv7zic
- The bundle's unpacking, the owner's first step, on the reference machine: `tar -xzf mork-bundle-a66d82effe.tar.gz` (main's code at cd11ae18, built at a66d82ef) 1.62 to 1.68 s over five runs.
- Results archive after a full view trial (task/poll-subtree's deploy at 4335c5a0e5: 9 rung runs, about 5 min of trial, 49,939,002 bytes of results), re-archived with trial.sh's own tar line on the reference machine: 5,254,612 bytes, 0.929 to 0.955 s over five runs (0.3 % of the trial). Its mass is each drawn rung run's two shots, 1280x720 PNGs stored almost uncompressed (2.77 MB each); gzipped one by one, the 18 shots come to 5,194,545 bytes, 0.29 MB a shot on average (0.03 to 0.38), about 0.58 MB a drawn rung run. The archive holds each trial's latest run (`harness trial run` empties the trial's folder first, tools/harness/src/trial/mod.rs#run), so it does not grow with reruns; the rung runs a trial makes are bounded by its rungs (trials.json) and the walk (three runs of each boundary rung a limit, a void rerun up to three in a row, walk.rs). Estimated, not measured: the actors trial's 13 rungs and two limits reach about 20 drawn rung runs, about 12 MB, so all three trials about 15 to 20 MB (the players trial draws none).
- The calls, a figure each:
  - The bundle archive's bytes: its standing figure exists, the `bundle:` line of bundle-archive.sh (and deploy.sh's line for the folder it ships). A bound would be a budget: the owner's, asked on the sheet (Next), recommending none.
  - `mise run bundle`'s time: neither. It is paid on the build host, which the owner never runs it on; the cold time is the build's, and builds are kept out of every time budget here, as a cold cache makes them slow (mise.toml); the made-build remainder is a 6 s tar, once a bundle.
  - The results archive's bytes: a standing figure, added: trial.sh's `trial: results archive` line now gives the size, as bundle-archive.sh's line does (the same `du -h` on the archive; deploy.sh's is `du -sh` on the folder it ships). It is what the owner sends back, and its size moves with the rung runs each trial made. Its bound would be a budget: the owner's, on the sheet, recommending none, as the rungs and the walk bound it already.
  - The results archive's time and the unpacking's: neither. About 1 s and 1.6 s against minutes of trial.
- The sheet, its recommendations checked by pi (anthropic/claude-fable-5-2; both held, with facts corrected: the debug share now measured, the archive's contents, the bound on the rung runs, the all-trials estimate): http://10.11.1.21:8765/_/s/4gvcswbn5k; the check's findings: http://10.11.1.21:8765/_/s/acelmbkrnk
- measure-test.sh holds the size on the line (the trial-from-a-bundle case); `mise x -- scripts/measure-test.sh` passes.
- At 2197ef79 on gpc21: env -u MORK_OUT mise run check exit 0 (21 s of 60); mise run test exit 0 (83 s of 151, unmeasured, the build host)
- CI 48787745429 passed on the branch tip 597b4e79, linux and windows.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] perf: measured the bundle archive (61.7 MB; 76 % of it unpacked, 71 % packed, is the binaries' debug info), `mise run bundle` (gpc21, indicative: 72 s cold, 8.3 to 10 s with the build made), the unpacking (1.6 s) and the results archive (5.25 MB, 0.94 s after a full view trial) on the reference machine; the results archive's size now on trial.sh's line. Not done: `mise run bundle` on a quiet host (none builds it but the build host) and a results archive after all three trials (estimated from 0.58 MB a drawn rung run; the players trial draws none). Gaps: the bundle's size, B-QC7NA3U4P2F2E7IH; its bound, the owner's sheet.
- [x] decision (D-KYQJMLQT7PWN4AUQ, with the owner's answer: no budgets, sizes recorded per merge): the packaging's figures: the archives' sizes are standing figures on the lines their scripts print (bundle-archive.sh, trial.sh), the packaging's times have none (the build's, or about a second); whether a size is bounded is the owner's answer on 2026-12-11-bundle-cost (refs scripts/trial.sh, scripts/bundle-archive.sh)
- [x] backlog (noted): note on B-QC7NA3U4P2F2E7IH the measured split: `strip --strip-debug` on every binary, the server's included, takes the bundle from 253 to 61 MB unpacked and 61.7 to 17.8 MB packed
- [x] learning (L-MNGZW3YWSG5JLMI5): a rung run's shots are stored almost uncompressed (2.77 MB a 1280x720 PNG, 0.29 MB gzipped on average), so they are the results archive's whole mass and gzip shrinks it about tenfold; a smaller archive starts at the PNG writer's compression (refs scripts/trial.sh)
- [x] process (closing commit): a commit in the checkout while `mise run bundle` runs fails the bundle at `harness stamp unmoved` after the whole build (D-APOFYGVUKEGASUON); the rule says it of deploy (L-7AXGZLQWRJYLKZRV), and holds for the bundle too

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 measured the packaging; the results archive's size on trial.sh's line; the budgets' sheet, drive-calls/2026-12-11-bundle-cost, prepared and checked by pi; held awaiting the owner
- 2026-12-11 review (pi, FIX FIRST, records only): the per-shot figure, the reference machine's timings called indicative with their log, evidence through dert, the scripts' comments
- 2026-12-11 owner (sheet bundle-cost): bundle-bound none, results-bound none, each with: no budget or gate, but the trend must be recorded: for each merge to main the sizes recorded on the dert shelf as structured data, so they can be bisected and traced after the fact
- 2026-12-11 phase execute → finalize
