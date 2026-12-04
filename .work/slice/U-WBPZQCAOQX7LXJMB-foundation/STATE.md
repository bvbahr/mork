---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - A Cargo workspace for core and server, the C client and the generated header, laid out as the stack decisions say, build from mise tasks on Linux and cross-build for Windows
  - mise tasks setup, build, run, test, check, shot and bench exist; a pre-commit check runs within a stated time budget; a scripted clean-clone run of the CI workflow's steps (the suite and the Windows cross-build) passes, standing in for CI until the repo runs on GitHub's runners
  - A server and a client connect over QUIC and exit cleanly, and the first headless scenario test drives a scripted client against a real server, also through the core transport's link conditioner (latency, loss)
  - Server tick and bandwidth counters and a client crash log exist and are used by the scenario test
  - Pillars are written for C and Rust, and the skelly-assets pin is verified by tag, manifest and pack digests
---

# slice/foundation

## Purpose
The repo the game grows in: the real core, server and client, with the tasks, checks, CI and test instruments every later slice relies on from its first test.

## Scope
In: plan item 1 in the milestone's PLAN.md: the workspace, mise tasks, pre-commit check, CI, pillars, the skelly-assets pin, the link conditioner, tick and bandwidth counters, the crash log, and the first headless scenario test.
Out: worldgen, streaming, gameplay; the composer (slice 3); budgets' values (task 2).

## Context & constraints
The stack is settled by D-EXHBTKQYWWCHTYMC, D-25NNWIRHCCKJBMSL and D-2ALCNHCOIESHETD5; `spike/stack` shows a working build to start from, as reference, not source. The suite stays under 120 s (D-LLHSP6UXEYNJMLBR). Build output goes under `MORK_BUILD`, set by each host; no repo file names a host path (the backlog note's scratch path is superseded by that).

### Origin
Promoted from backlog: B-2J4566HC3KNGT5M5 Repo foundation: pillars, agent rules, mise tasks, CI, scratch build dirs

### Why
TODO: the need or problem, and who has it.

### Notes
Opens shared-world, after founding-spikes settles the toolchains. Port skelly's PILLARS in spirit, rewriting the static-analysis pillar for C and Rust. Add AGENTS.md, mise tasks (setup, build, run, test, shot, bench, check), a pre-commit check with a time budget, a CI run bound of about twice the measured time, and build output under /scratch/$USER/mork per checkout. Pin skelly-assets the ahg3/rog1 way: tag plus manifest sha plus per-pack sha, a cache keyed by digest, and a test that the pin equals what content names.


## Next
Opus review of the FFI round runs; then one coder round: its fixes plus C23 (-std=c23, [[nodiscard]] behind __has_c_attribute, fixed-width MorkResult enum); then merge. At finalize record the C API conventions decision (adjudication, Power of 10 mapping, lockstep rules restated).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Branch worktree-agent-a924e5d90f4c5a1fa (7aeb2de..0c9de62): workspace core/server/tools-assets, C client, mise tasks, pre-commit hook, CI workflow, PILLARS.md, skelly-assets pin. Lead run on the tip: check + test pass, suite 10 s of 120 s warm (46 s on a clean clone per the coder). Three scenario tests (clean join, 25 ms / 20 % loss, quit while connected) read tick and bandwidth counters; crash log checked by a SIGABRT scenario; Windows client passes under wine. CI verified locally only. Full-branch Opus review running.
- Full-branch Opus review: merge after fixes. Blockers: rustfmt/clippy missing from the pinned toolchain (CI would fail), CI never run. Should-fix: budget counts cold builds, worktrees share one MORK_BUILD (header and run-folder races), shutdown during Closing drops the goodbye, double init is UB, join-tick race hidden by +2, counters cannot give p99 tick or per-player kbit/s, Debian-only paths and no glibc floor check, content loading and the C-API crate split, PILLARS.md copies drifting facts, values in code. Sent back to the coder; branch to be pushed for a real CI run before merge.
- Fix round bc8e193, 67713c6 (all 13 findings). Lead run on the tip: check + test pass, suite 7 s of 120 s; coder's clean clone 93 s total cold. Pushed as origin slice/foundation. origin is Gitea (gitea.lan.bjro.dev), not GitHub: Actions enabled but no run has ever happened on mork or the sibling repos, so no runner; criterion 2's CI run needs the owner. Opus verification of the fix round running.
- Opus verification of the fix round: merge; all 13 hold (histogram math, live flag, per-checkout key, capi split, PILLARS pointers checked; scenarios run 6 times without a flake). Last small fixes sent back: glibc-floor passes unreadable binaries, hollow crash-log assertion, ticker kept on a failed welcome, env.sh key mismatch, mise-action token on Gitea.
- Last fixes 3792781 (glibc check fails on unreadable binaries, failed welcome closes the session, one build-key hash, hollow crash-log assertion dropped, mise-action given no token for Gitea). Lead run: check + test pass, suite 7 s. Pushed slice/foundation at 3792781; ready to merge once CI is settled.
- Opus adjudication of the owner's FFI conventions: adopted as checks (nodiscard via cbindgen must_use, out written only on Ok, one entry helper refusing null/stale/post-shutdown handles and the wrong thread, appended codes with VersionMismatch and WrongThread, no callbacks in the header, panic hook before load_settings, UTF-8-safe truncation, PILLARS section). Departures, following accepted decisions: abort on panic, header generated not committed, per-call error buffer, slots and views over two-call, Power of 10 as a mapping decision, lockstep rules restated, C17. Departures put to the owner on /opt/coding/share/mork/drive-calls/2026-12-04-ffi-conventions.ask.json; the coder round integrates the recommendations plus an abrupt-abort and SIGKILL scenario meanwhile.
- FFI conventions round cd21214, 8ec1898, f14eedf: nodiscard on every fallible call (header.sh and a lint-c.sh negative control prove it bites), one entry helper refusing null/stale/post-shutdown handles and other threads, out written only on Ok, VersionMismatch and WrongThread appended, footprint/pump/shutdown return results, panic hook before load_settings, UTF-8-safe why, PILLARS section on the C API. Abrupt ends: one server serves a client that aborts mid-visit, one SIGKILLed after joining, then a clean visit, and exits 0 with started 3 clean 1 lost 2. check 2 s; suite 66 s of 120, the lost sessions waiting out quinn's 30 s idle timeout; sent back to make the timeout content so the suite returns near 7 s.
- b7503c2: session idle timeout is server content (idle_timeout_ms, 1..600000, shipped 10000); the abrupt-end scenario loads scripts/test-content/server.json (2000) through --content. Suite back to 11 s of 120, check 4 s. Opus review of the round (cd21214..b7503c2) running.
- Owner's FFI sheet (2026-12-04): abort on panic (debug builds must capture as much clear diagnostics as possible; release trade-off open, recorded as B-OYVBBPOAE3MX4GN2), header generated, error detail later, footprint/slots/views, Power of 10 as a decision mapping rules to checks, lockstep rules restated, C23 for the client. C23 goes in after the running review, with its fixes.
- Opus review of cd21214..b7503c2: merge after one fix. The WrongThread check reads the owner from the block before knowing the caller owns it (use-after-free on a racing shutdown, a race in init, aliasing). Nodiscard checks proven to bite by breaking them; abrupt-end scenario 15/15 plain and 5/5 ASan, not timing-dependent; 10 s idle timeout judged safe. Lows: lint control can pass for the wrong reason, header.sh checks only MorkResult prototypes, the killed client unbounded, host_close frees after a refused shutdown, 1 ms timeout accepted, copied server.json (B-CSKQYWQYZW6VO6XB, with a drift test now). Sent back with the owner's C23 switch.
- Last round a548de9, e2d7c65, 01dcaa9, f9ed84e: ownership a thread-local flag checked before any read, nodiscard on every returning mork_ declaration with a control that requires the unused-result diagnostic, the killed client bounded and trapped, a refused shutdown leaks rather than frees, idle timeout at least 2000 ms, a drift test for the copied server.json, the client's C in C23 ([[nodiscard]] behind __has_c_attribute; cbindgen's typed enum on clang only), gcc 14 and pkill named. Merged to main as 90e781f; on main: setup, check and test pass, suite 11 s of 120. Windowed shot on main: visit complete, 20 ticks, 0 dropped. Criteria: 1 workspace and Windows cross-build hold; 2 tasks, pre-commit budget and the scripted clean-clone run (owner's stand-in for CI) hold; 3 QUIC connect, clean exit and the scenario through the link conditioner hold; 4 tick and bandwidth counters and the crash log, used by the scenarios, hold; 5 pillars for C and Rust (owner approved with the FFI changes, now integrated) and the verified skelly-assets pin hold.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: the core's C API conventions, adjudicating the owner's FFI document → D-4SQBHPR4NLSROU5T
- [x] decision: the suite budget times the tests; a scripted clean-clone run stands in for CI → D-SBD2YLMUDS6ZXK2L
- [x] learning: the host's mise config decides the build folder → L-VZFRS2LFXK5QTIMU
- [x] learning: nodiscard and C23 toolchain facts → L-RDP6KWSAT7XHW3CX
- [x] learning: checks that fail silently or are proven only from outside → L-MVCDRJGC2CP2SOMY
- [x] backlog (perf): the tick sends under the ticker lock → B-YXHSNPXZ2VLA4RNC
- [x] backlog: a stack overflow off the main thread leaves no crash report → note on B-OYVBBPOAE3MX4GN2
- [x] backlog: release builds carry test switches and a linker warning → B-Z5FCBVQGAJHCDH3T
- [x] backlog: asset cache consumers use the verified bytes → B-MJXYMMPZ5WW6ZBPA
- [x] backlog: test limits restate content → B-2PRVVZVPUYUSL6TN
- [x] backlog (perf): measurement precision → B-QOFKQFYNQF2MXYAF
- [x] backlog: C API follow-ups → B-CIGVZOGUCJ4RVU6V
- [x] backlog: static analysis left out → B-6XWLL7VQ4ZOYB7SF
- [x] backlog: two PILLARS promises without a mechanism → B-73CXCEED3A3KJ7MM
- [x] process: the coder used sed -i twice and reverted; the rule exists, nothing to change (dropped)
- [x] perf: done: tick lateness and busy-time percentiles from fixed lock-free histograms, per-connection bytes with a time base, scenario assertions of busy p99, lateness p50 and kbit/s; the C API's checks cost a pointer compare and a thread-local read per call, off any hot path; the suite back to 11 s after the idle timeout became content. Not done: rob1 measurements, many-session load. Gaps: the tick sends under the ticker lock (B-YXHSNPXZ2VLA4RNC), measurement precision (B-QOFKQFYNQF2MXYAF); relaxed-atomic histogram snapshots accepted, since counts drift only by in-flight ticks.

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-04 phase execute → finalize
