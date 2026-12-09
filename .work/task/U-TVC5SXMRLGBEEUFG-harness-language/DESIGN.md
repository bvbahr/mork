# Design

Read at e56d85e (main), with the unmerged branches task/pitch, task/doll-proportions and task/keys-stop, and
task/suite-lead-time's design (origin/task/suite-lead-time). Nothing was built or run; every figure is from the
files and from `git log`. The Fable review of the first draft is answered under Review, and the body below is
the amended design.

## Problem

The friction as stated: about 2.9k lines of shell have grown into a test harness, and shell-shaped bugs
followed. Both halves hold, but not as stated, and the difference decides the answer.

### Inventory

3016 lines in 38 files under `scripts/`, 14 under `mise-tasks/` and `.githooks/pre-commit`, plus
`.github/workflows/ci.yml` (125). Commits are `git log --follow` per file; "fix" counts those whose message
says fix, bug, race, wrong, broke or stale (a wider search finds 7 for build.sh). Neither column is bug
evidence: they measure how much a file changed, not why, and the glue's fix rate is the higher one
(header.sh 5 of 9, fixtures.sh 5 of 6). The evidence is the next section's.

| Job | Files (lines, commits, fix) | What it actually does |
|---|---|---|
| Build | build.sh (185, 27, 6), zig-cc*.sh, zig-ar.sh, zig-dlltool.sh (41), header.sh (64, 9, 5), deps.sh (20), vendor.sh (24), glibc-floor.sh (23), content.sh (8), fixtures.sh (95, 6, 5) | Glue: compiler lines, a cache key, a header diff. Two harness pieces sit inside it: the check that the checkout did not change while it built (calls the stamp twice) and a `sed` over cargo's JSON messages to find the world-test binary. |
| Check | check.sh (16), lint-c.sh (59), ui-analyze.sh (32), mise-tasks/check, .githooks/pre-commit | Glue: run linters as timed steps under a budget (budget.sh's step runner). |
| Measurement law | stamp.sh (330, 16, 4), budget.sh (231, 8, 1), stamp-test.sh (324, 10, 3), test.sh's judgement (about 50 of its 102) | State and judgement: reads `/proc/stat`, `/proc/<pid>/stat`, `/proc/locks`, sysfs governors, `top`, a throwaway git index; writes a line-per-part record; parses it back with awk in three scripts; decides pass, fail or void; waits for a quiet host; walks the process tree to tell who holds a flock. |
| Suite and check step runner | test.sh (102, 19, 6), budget.sh's run_step, budget_hold, budget_finish | Glue: named steps, each timed, summed into two counters and held to a budget. |
| Process layer | env.sh (173, 22, 3): server_start, server_log_*, window_client (Xvfb), display_refresh_hz | Process supervision: start a server, poll its log for the port, own the EXIT trap, start, wait and reap Xvfb, time limits through `timeout`. Its other half (paths, variants, identities) is plain configuration. |
| Scenarios | client-test.sh (209, 28, 4), window-ui.sh (168, 14, 1), window-smoke.sh (37, 10, 2), ui-screen.sh (64, 7, 3), play.sh (36, 12, 3), bench.sh (25); in flight: window-play.sh (56, keys-stop), pitch.sh (46, pitch), doll-grounded.sh (11, doll-proportions) | Tests and runs of the C binaries against the real server process: start servers and clients, wait for lines, kill at a moment, assert on exit codes, crash logs and log lines, count sessions. |
| Frame runs | frames.sh (173, 11, 2), frame.sh, frame-unsynced.sh, crowd.sh, dig.sh, doll-close.sh (54 together) | Measurement: a supervised visit, then 27 required report lines, percentile bounds parsed from text with awk and compared in awk, a refresh rate parsed from xrandr. |
| Single-binary runs | world.sh (25), ui-test.sh (22) | Glue: one binary under a stamp or a timeout, its log shown. |
| Bundle and deploy | deploy.sh (107, 10, 1), bundle-run.sh (63, 15, 0), bundle.sh (40, 19, 1) | Mostly glue (ssh, tar, cp), with process-tree killing in bundle-run (`kill_tree`, because `timeout` moves its child to its own process group). |
| CI | ci-shots.sh (16), ci.yml | Glue. |
| Setup | mise-tasks/setup, doctor, prerequisites.sh, prerequisites.tsv (about 200) | Glue over a table; the two tasks are bash with pipefail, every script under scripts/ is sh. |

By weight: about 1.6k lines (the measurement law, the process layer, the scenarios, the frame runs and
bundle-run's supervision) are harness; the rest is glue.

### Evidence

Sorted by whether the language caused it. Much of the evidence the friction cites is not shell's.

**Not shell's (the same design in Rust has the same bug)**

- The racy index (5a2b285, 20be20c): the stamp copied the index without its time, so git's racy-entry check
  trusted a same-size edit. `std::fs::copy` drops the time too; the bug is git's stat-cache rule. Its sibling
  B-IDEIVQTQMJ7AFTIP (the empty-index fallback loses ignored tracked files) is the same kind.
- "A build that saw its checkout change" (suite-stamp's judged run 2): not a bug. build.sh refuses a checkout
  that changed while it built ("the checkout must not move while it builds"), and it did: the lead committed
  into the checkout during the run. D-APOFYGVUKEGASUON is the other half: a checkout that moved after the
  build is recorded in the stamp, not refused.
- B-UCR4M424T5FAWCH3 (the quiet wait holds the lock for 40 minutes): a design choice, in any language.
- Two branches growing the same helper (on 2026-12-09, task/pitch's c4b8323 and task/doll-proportions'
  2ad834e each added `stop_on_exit` and the same widening of server_start to env.sh): parallel units editing
  a shared file that no unit owns. A shared Rust module would collide the same way. What is shell's here is
  narrower and is listed below: the helper exists because the shell has one exit trap.

**Shell's, found and fixed, in the harness and in the glue alike**

- The lost exec bit (3b633af, doll-grounded.sh committed 100644). Worse than a script that would not run:
  check.sh's shellcheck step lints only files with `-perm -u+x`, so a script without the bit is also never
  linted. It fails silently, the kind L-MVCDRJGC2CP2SOMY warns of.
- A failing command at the head of a pipeline passes without pipefail: glibc-floor.sh, a glue script,
  passed on an unreadable binary (L-MVCDRJGC2CP2SOMY). The scripts are POSIX sh, which has no pipefail before
  POSIX 2024, while mise-tasks/setup and doctor are bash with `set -euo pipefail`: two shells, two rules.
- env.sh's path half finds the checkout from `$0`, which under `sh -c` is the shell, so it hashed another path
  and read another build folder (L-VZFRS2LFXK5QTIMU). Also glue.
- An unwaited Xvfb counted as another process's CPU in the stamp (9da745b): process ownership that `xvfb-run`
  got wrong, and that window_client now does by hand.
- `timeout` puts its child in a process group of its own, which a hangup misses, so bundle-run.sh grew
  `kill_tree` (9112d1f, L-DC3NCOM2VDYIVQR5), and client-test and window-play signal `timeout`'s children with
  `pkill -P`.
- A log read before the server created it (a781570, 11a5d3c: a stale log named an earlier run's address; the
  "cannot open" line now in B-MAD5VM4UTP2MHXDP). Readiness is by polling a file.

**Shell's, structural (the code is right, and keeping it right takes discipline)**

- One EXIT trap per shell. server_start sets it, and client-test.sh, window-ui.sh, ui-screen.sh and
  window-play.sh each set their own over it; stamp.sh sets two. A run that a signal ends runs no exit handler
  at all (D-4DCUEZRCVRYPM5K4 says so of the suite).
- Starting a server: four ways (B-MAD5VM4UTP2MHXDP: server_start, client-test's start_server, window-ui's
  serve, ui-screen inline), two session-count checks (client-test's stop_server, window-ui's ended), four
  fail-with-the-log helpers (window-ui's and ui-screen's `fail`, frames_fail, and window-play's on keys-stop),
  and six wait-for-a-line loops (server_log_address, the Xvfb display, client-test's doomed client, and on
  the open branches frames_watched_join, pitch_player and window-play's playable wait).
- Return values are globals (server_pid, address, render_path, frames_client_log, log), so every library
  prefixes its names (budget_*, frames_*, window_*) to keep from overwriting a caller's.
- Structured data read as text: cargo's JSON by `sed` (build.sh), content JSON by `sed` (window-play.sh reads
  `"ticks"` and `"tick_hz"`), the stamp's parts by awk and grep in stamp.sh, budget.sh and deploy.sh, the
  client's 27 report lines and its percentile buckets by awk in frames.sh, `/proc/locks` with hand-formatted
  device numbers (budget.sh, with a stated btrfs blind spot).
- 28 `shellcheck disable` lines, most of them SC2086 for word lists passed unquoted on purpose.
- The verdict logic is tested only end to end: stamp-test.sh runs 20 cases through the real stamp, each
  begin and end sampling the machine for a second, and costs 3 to 6 s of the suite's 120 s budget
  (suite-stamp's CI runs 48156282064 and 48159867905).

### Root cause

Shell is right for what it was first: linear glue that runs a compiler, a linter or ssh and stops at the first
failure. It is wrong for three things the harness grew into:

1. **Process supervision.** Several children with lifetimes, readiness by a log line, cleanup on every exit
   path a signal included, process groups. Shell has one trap per signal per shell and no ownership, so
   cleanup is a global that each script re-establishes.
2. **Structured data.** The stamp, cargo's and content's JSON and the client's report are records, and the
   harness reads them as text with three tools (sed, awk, grep) whose failure is usually an empty string.
3. **Judgement.** Pass, fail and void (budget_judge, stamp verify, frames' gates) is a small decision table.
   In shell it lives in exit codes and `|| die`, tested only by running the machine.

The glue has none of these, but it has shell's two traps that no type system is needed to close: a failing
pipeline head and a file whose mode decides whether it runs and is linted. Those want rules and a gate, not a
new language.

## Approach

**Recommendation: move the harness, not the glue, into one Rust crate, `tools/harness` (binary
`mork-harness`), in three steps, each step's shell deleted in the merge that replaces it. The glue stays
shell, under one shell and two gates, done first.**

### The crate

- **Dependencies.** Nothing in the workspace (not mork-core, not test-support), so it builds in seconds,
  never waits on the core, and an edit to the core never rebuilds it. External crates only from what
  Cargo.lock already holds, each with the features the workspace already builds it with, so cargo builds no
  second copy. As built in step 1 that is `libc` (0.2.191) alone, with `default` and `std` as the server's
  tree takes it, and `cargo tree --workspace -d` lists no second libc (STATE's Evidence); `serde_json` comes
  with the stamp as JSON, its own backlog item.
- **Signals and process groups.** std cannot signal a process group, catch HUP, INT or TERM, or ask the
  kernel to end a child when its parent dies, and a drop guard does not run when a signal ends the process.
  One module, `sys`, says at its top why it needs `unsafe` (the workspace denies it elsewhere) and holds
  exactly: `kill` of a process group, `sigaction` for HUP, INT and TERM that sets a flag the supervisor
  checks, and `prctl(PR_SET_PDEATHSIG)` in the child before exec. Starting a child in a group of its own is
  std's safe `CommandExt::process_group`. The supervisor's guard then kills and reaps its group on drop, on a
  panic, and on a caught signal, which also covers a run whose connection drops (L-DC3NCOM2VDYIVQR5).
  signal-hook was the alternative; it adds a crate for one of the three calls.
- **Shape.** One subcommand per job (`stamp`, `judge`, `wait-quiet`, the scenarios, `frames`,
  `bundle-run`). Pure logic (stamp parts, verdicts, report parsing, budget arithmetic) is unit-tested in
  process; only the readers of `/proc` and sysfs keep a test against the real machine. One supervisor type
  and one wait-for-line with a deadline that reports what the log said replace the EXIT traps, stop_on_exit,
  kill_tree, the `pkill -P` calls and the six poll loops.
- **Held together by tests.** The client's report lines (client/src/report.c) and the harness's parser are
  two sides of one format; a test runs the headless client's report through the parser, as header.sh holds
  the C header to the core.
- **Workspace lints, the same clippy step.**

### One build site

task/suite-lead-time's O1 (as amended by its review, 256fb0c) settles the two ways to run a Rust binary:
tools use the dev profile through `cargo run -p`, as content.sh runs mork-content and O1 makes the
mork-assets calls do, and shipped binaries are built by build.sh, the only release caller. Plain cargo does
not stamp (D-SD7M4DRPYS7VCG7N). The harness is both, and takes each way where it applies:

- **In a checkout it is a tool: dev, through `cargo run -p mork-harness`.** The order forces this. build.sh
  needs `stamp identity` and `stamp name` before its own cargo call (the build ID it compiles into the core
  comes from the stamp), and test.sh unpacks assets and builds the Rust tests before build.sh runs, so
  nothing the harness does in a checkout can come from a binary build.sh makes. Naming the build after
  build.sh is not possible either: the name is an input of that build. env.sh gets one function, `harness`,
  which every script calls; in a checkout it is `cargo run --quiet -p mork-harness --`. The crate depends on
  nothing in the workspace, so its dev build reads no `MORK_BUILD_ID`, compiles none of mork-core, and costs
  only itself and the lockfile's `libc` in dev, which nextest's dev build already holds.
- **In a bundle it is shipped: release, built by build.sh.** build.sh builds `mork-harness` in release only
  when its caller asks for the bundle, as O1 makes world-test, through the same zig linker, so it keeps the
  glibc floor and glibc-floor.sh checks it with the other binaries. bundle.sh ships it, and env.sh's
  `harness` function runs that binary when there is no checkout (bundle-run.sh already points MORK_OUT at the
  bundle's out/).

So in a checkout there is one harness, the dev one, and one way to reach it, env.sh's `harness`; the release
build exists only inside bundles. `build.sh windows` calls the stamp too, so CI's windows job gains the
harness's dev build, a host build of one small crate. cargo's freshness check runs on every call, which costs
a fraction of a second; a run that calls the stamp in a loop is a finding for step 1's measurement, not a
reason for a second way. O1 lands before step 1.

### Migration

Each step replaces its layer and deletes the shell in the same merge. Every script is in a step or stays.

1. **The measurement law.** stamp.sh, stamp-test.sh, and budget.sh's whole law: budget_lock_held,
   budget_measured, budget_quiet and budget_powersave (each the one place for its rule), budget_wait_quiet,
   budget_stamp_end, budget_judge, budget_void, and, as built, the budget arithmetic (budget_took,
   budget_over). test.sh keeps its step list and calls `harness
   wait-quiet` and `harness judge` with the time it spent (env.sh's function, One build site). stamp-test's 20 cases become unit tests, which
   gives back most of their 3 to 6 s. Callers switch from `stamp.sh`
   to `harness stamp` by one edit each: build.sh, bundle.sh (ships the release harness instead of stamp.sh),
   deploy.sh, test.sh, frames.sh, ui-screen.sh, bench.sh, play.sh, world.sh, and the comments in env.sh and
   bundle-run.sh. The stamp keeps its line-per-part format, to change one thing at a time; JSON is a separate
   backlog item. What stays in budget.sh is the step runner (run_step, step, drawn_step, prepare,
   budget_hold, budget_finish): timing named commands is glue, and check.sh and test.sh share it as today.
   As built, budget.sh also keeps the fd 9 wrappers (budget_lock_shared, budget_lock_exclusive,
   budget_wait_quiet, budget_run_wait), which open the lock's descriptor in the script so that the lock
   the harness takes on it stays the script's, and the gate's shell side (budget_run_measures,
   budget_answer, budget_run_verdict, budget_run_tell), which reads bundle-run.sh's lists until step 3
   and hands the harness its answer as a word; budget_wait_quiet's wait itself is the harness's.
   Holding a sum to a limit moved with the verdicts, though this design first left it in shell: `harness
   judge` needs took and over between its void and its fail verdicts, so the shell would have kept a second
   copy of the rule or called back into the harness for it; budget_hold is one call of `harness budget`, and
   check.sh's budget_finish now builds the harness, which costs it little beside its clippy.
2. **The process layer and everything that uses it.** env.sh's server_start, server_log_address,
   server_log_fresh, window_client and display_refresh_hz become the supervisor, and every script that uses
   them moves with them: client-test.sh, window-ui.sh, window-smoke.sh, ui-screen.sh, play.sh, bench.sh,
   frames.sh with frame.sh, frame-unsynced.sh, crowd.sh, dig.sh and doll-close.sh, and from the open branches
   window-play.sh, pitch.sh and doll-grounded.sh. B-MAD5VM4UTP2MHXDP is met by construction, and
   B-AHDLGENGYCIIONZC (judge every measurement's load) becomes one call to step 1's verdict. The scenarios are
   harness subcommands, not nextest tests (Review, M1).
3. **bundle-run**, whose job is supervising a process tree that must die with its connection.

What stays shell: build.sh, the zig wrappers, header.sh, deps.sh, vendor.sh, glibc-floor.sh, content.sh,
fixtures.sh, lint-c.sh, ui-analyze.sh, check.sh, test.sh's step list, budget.sh's step runner, world.sh,
ui-test.sh, deploy.sh, bundle.sh, ci-shots.sh, the mise tasks and env.sh's paths.

**The in-flight branches.** task/pitch and task/doll-proportions edit env.sh, frames.sh, build.sh, bundle.sh
and bundle-run.sh, and task/keys-stop adds window-play.sh and edits test.sh and play.sh. Step 1 edits most of
those files too, so it starts once all three have merged; step 2 after step 1.

### The glue's rules, first

- **One shell.** Every script under scripts/ and mise-tasks/ is bash, `set -euo pipefail`, as setup and
  doctor are already, so a failing pipeline head fails the script. Bash is on every host, runner and bundle
  target mork runs on. check refuses a script whose first lines say otherwise.
- **The mode gate, both sides defined.** check reads the mode git records (`git ls-files -s`), not the working
  tree's, and every file under scripts/, mise-tasks/ and .githooks/ is exactly one of:
  - a script: mode 100755, a `#!` first line;
  - a library: mode 100644, sourced, a `# shellcheck shell=bash` first line;
  - data: prerequisites.tsv, the one data file, named in check.
  shellcheck then lints every script and every library on its own. Today env.sh and budget.sh are sourced
  and 100755, and frames.sh is 100644 with no directive; the gate's change sets them right.
- **The rule for where a new script goes**, as a decision: a script that supervises more than one process,
  parses structured data or judges a result is harness code and goes in the crate; a script that runs tools
  in a line and stops at the first failure is glue and stays shell.

### Cost

About 1.6k lines of shell, of which 0.3k is stamp-test, become Rust; with the unit tests that replace
end-to-end checks and the supervisor's own tests, 2.5 to 3.5k lines over three units. The crate's build is
not measured. Step 1's exit criterion is a measured cold and warm build of the crate as the checkout builds
it, the dev profile through `cargo run -p` after O1, with the per-call cost of `harness` (cargo's
freshness check) beside it, on rob1, the build host (measurement moves to britkab2.lan under
task/reference-machine; builds stay on rob1), against a ceiling stated in that unit, cold and warm, and
reported beside the suite's lead time. The release build for bundles is reported with it. Builds stay outside
the suite's 120 s (D-SC4FSQVV67QKFLLA). No new toolchain on CI or for Windows.

### Records the lead edits, per step

None is superseded; each is repointed from the script to the crate, in the merge that moves its code.

- **Gates (first):** PILLARS.md's static-analysis paragraph (what shell is held to), and L-MVCDRJGC2CP2SOMY
  (the pipefail half becomes a rule).
- **Step 1:** D-4DCUEZRCVRYPM5K4 (refs; "the shell runs no exit handler" becomes the harness's caught
  signal, and a signal-ended run's verdict is then a decision for the owner, not an accident of the shell),
  D-APOFYGVUKEGASUON, D-RD4M4XKIL3AKTVZI, D-SD7M4DRPYS7VCG7N, D-SC4FSQVV67QKFLLA (budget.sh's refs narrow to
  the step runner), D-NBONQOCRU2UWE2FN (its stamp half), L-B4FDU6J4UGHQGRBS, L-KJ3JEKDUXOPNVGSC,
  L-HIBYQSNT77ESV437 (stamp half), L-VQGD6IHT2TCLBW5R, PILLARS.md (`scripts/budget.sh#budget_judge`),
  AGENTS.md (exit 3 from `scripts/test.sh`).
- **Step 2:** D-NBONQOCRU2UWE2FN (frame half), D-CBCY4M2MH23FPM7A, D-ZPKOLVF6FK4D3ZIK (play.sh),
  L-QJRSJPSAI3AV32QW, L-CXZSX7O7KT4JLZLZ, L-QVANECC5AZS4TZCJ, L-YRNJK3TXR3K7JSKU, L-G43VZPUGZADF4NJD,
  L-S4C73MZL6PXGSMAZ, L-5VA4VG3NYQBTN3RW, L-HIBYQSNT77ESV437 (env half), L-MVCDRJGC2CP2SOMY (client-test
  half), server/tests/support/mod.rs's comment on the crash scenario, ci.yml's Scenarios step.
- **Step 3:** D-ZPKOLVF6FK4D3ZIK (bundle-run), L-DC3NCOM2VDYIVQR5.
- **Unchanged, checked:** D-LBWFFPODJ6TRMWGB and .config/nextest.toml name test.sh, which stays;
  L-EDBQ3FABVUVCSD5K and server/tests/support/mod.rs name world.sh, which stays; L-VZFRS2LFXK5QTIMU names
  env.sh's paths, which stay.

## Alternatives considered

**A. Stay in shell with stronger rules.** One helper library (one server start, one stop_on_exit, one
wait-for-line), shellspec or bats tests for the libraries, the gates above. Cost: small, a few hundred lines
moved, one test tool pinned in mise. Removes: the duplication and the lost exec bit. Leaves: the one-trap
model and a signal that skips it, globals as returns, records read as text, verdicts tested only end to end.
Its gates are taken by the recommendation for the glue that stays; the library alone treats symptoms.

**B. Janet via chirp.** chirp is a single-maintainer, pre-1.0 Janet distribution (0.13.2) with signed
releases for Linux and Windows, which mise could pin through its GitHub backend, so CI is not the obstacle.
Janet has structured data, PEGs and `os/spawn`, so it would remove the text parsing. It gives no types, so
the verdict table and the stamp's record stay checked only by tests. The bundle's target has no toolchain, so
the interpreter would ship in every bundle. It is a seventh language beside C, Rust, Luau, Jsonnet,
JavaScript (the fixtures) and shell, and mork already retired a Janet host partly for its fluency among
modders and LLMs (D-XWZZ4ZLC54CTEBWR). Rejected: a less familiar language that buys less than Rust does.

**C. All of it in Rust, glue included.** Rejected because the glue has nothing to gain: its bugs are the
pipeline and the mode, which the shell rule and the gate close, and its work is running tools in a line,
which shell does best. D-25NNWIRHCCKJBMSL's "The build is driven by mise tasks and small scripts. No CMake or
Meson until a real need shows." agrees.

**D. Scenarios as nextest tests.** Rejected. server/tests/scenarios/ already holds the in-process Rust
scenarios through test-support. The shell scenarios exist to test the C binaries and the real server
process: exit codes, the crash log, UTF-8 arguments, wine, ASan, a windowed client. Those binaries are built
outside cargo, per variant, and the bundle's runs have no cargo at all; world-test shows what shipping a
cargo test binary costs (a third release compile of mork-core, task/suite-lead-time's R2). A plain binary
with a stable path is the shape that fits.

## Risks & open questions

- **Bootstrap.** The checkout's harness runs before build.sh has built anything, in dev through `cargo run
  -p`, so it must depend on nothing that reads the build ID it names; its Cargo.toml says so, and a
  workspace dependency added to it is a review finding.
- **Feature unification.** If the harness takes `libc` or `serde_json` with other features than the
  workspace's other users, cargo builds them twice; step 1 checked it with `cargo tree` (The crate).
- **Windows.** The harness is Linux-only where it reads `/proc`, sysfs and `/proc/locks`, starts Xvfb or
  signals process groups. B-62X67LUUJ2HQHUJN (real Windows in CI) would need the scenarios on Windows; the
  supervisor and the scenarios can be ported there, the measurement law cannot as written. It is not the
  recommendation's reason.
- **Signals.** A run ended by a signal is not judged today because the shell runs no exit handler. The
  harness catches HUP, INT and TERM, so it could judge one; whether it should is the owner's, through
  D-4DCUEZRCVRYPM5K4, and until then the harness keeps today's verdict: not judged.

## Review

The Fable review of the first draft (2026-12-09), each finding with its disposition.

**High**

- **H1, the supervisor's signals: accepted.** Named: `libc` from the lockfile, one `sys` module with its
  `unsafe` reason at its top for group kill, sigaction and the parent-death signal; std's safe
  `process_group` for starting the group (The crate).
- **H2, steps 3 and 4 as one: accepted.** The process layer and every script that uses it are step 2; every
  script is in a step or listed as staying (Migration).
- **H3, the quiet and governor rules: accepted, amended.** The quiet wait and both rules move in step 1 with
  the judgement. check.sh keeps its step timing and budget from budget.sh's step runner, which stays shell for
  check and the suite alike, so step timing still has one implementation; the separate suite-runner step is
  gone.
- **H4, the in-flight files: accepted.** Step 1 waits for task/pitch, task/doll-proportions and
  task/keys-stop to merge (Migration).

**Medium**

- **M1, reject option D now: accepted.** Reasons as given (Alternatives, D).
- **M2, the glue's shell bugs: accepted, amended.** Evidence says glibc-floor.sh and env.sh's path half are
  glue. The pipeline rule is one shell, bash with pipefail, which setup and doctor already use, rather than a
  per-pipeline rule a reviewer would have to hold.
- **M3, one build site: accepted.** As settled by task/suite-lead-time's amended O1 (256fb0c): tools use the
  dev profile through `cargo run -p`, and shipped binaries are built by build.sh, the only release caller. In
  a checkout the harness is a tool, reached through env.sh's `harness` function, because build.sh and
  test.sh's preparation need the stamp before build.sh builds anything; build.sh builds a release harness only
  for the bundle (One build site). The first draft's shared release environment is gone with O1's.
- **M4, records per step: accepted.** Listed per step; none superseded. Three named records are checked and
  stay (Records).
- **M5, build time as a gate: accepted.** Step 1's exit criterion; O1 lands first, so the crate is measured
  as the checkout builds it, dev through `cargo run -p`, on rob1. suite-lead-time's R3 (third-party code not cached) does not touch the
  crate, whose only dependencies are Rust crates rust-cache already keeps.

**Low**

- **Stamp format: accepted.** "Old stamps verify" dropped (mork owes no backwards compatibility); the reason
  is one change at a time, and JSON gets a backlog item.
- **The mode gate: accepted.** Both sides and the data file defined; it reads git's recorded mode.
- **Windows: accepted.** Overstatement removed; the windows job gains a host build of the harness.
- **Option C and Janet: accepted.** C is rejected on the glue having nothing to gain; Janet's interpreter
  would ship in every bundle.
- **Size: accepted.** 2.5 to 3.5k lines.
- **The report format: accepted.** A test holds report.c's lines and the parser together.

**Corrections, all applied:** B-J4DBWMZU4UB7D243 is folded into B-MAD5VM4UTP2MHXDP; frames_reported is 27
lines; build.sh's fix count depends on the words searched (6 or 7) and the column is not evidence; churn is
not bug evidence; D-25NNWIRHCCKJBMSL quoted exactly; D-APOFYGVUKEGASUON records a moved checkout and the
refusal is build.sh's own during-build check; the parallel helpers are moved out of the root cause to
"not shell's". The build ceiling is worded for the build host, rob1, while measurement moves to
britkab2.lan.

### Calls for the owner

1. **Move the harness to a Rust crate?**
   - **Recommended: yes, the harness only, as amended here.** The bugs and the duplication are in process
     supervision, records read as text and verdicts tested end to end, which a typed crate removes and rules
     only police; the glue stays shell with one shell and the mode gate.
   - Shell plus a helper library and the gates: cheaper now, leaves the one-trap model and text parsing.
   - Only the gates plus B-MAD5VM4UTP2MHXDP, revisited at the milestone: cheapest, defers the call.
2. **When to start?**
   - **Recommended: the gates now; step 1 right after task/pitch, task/doll-proportions and task/keys-stop
     merge and suite-lead-time's O1 lands.** Step 1 edits their files, and its build is measured as O1
     leaves the tools, dev through `cargo run -p`; nothing else blocks it.
   - After the milestone: no conflict with milestone work, and the harness keeps growing in shell meanwhile.
   - One step every three merges: paced with the overarching reviews, but stretches the time two layers live
     in two languages.
3. **A build ceiling for the crate?**
   - **Recommended: a stated ceiling, cold and warm, set from step 1's first measurement on rob1 and held as
     step 1's exit criterion.** Build time is a design constraint (D-4DCUEZRCVRYPM5K4), and a stated number
     is what a later dependency must justify crossing.
   - Measured and reported only: visible, but nothing stops drift.
   - Counted inside the suite's 120 s: contradicts D-SC4FSQVV67QKFLLA, which keeps builds out of the budget.
