---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - DESIGN.md holds the friction's evidence from this repo's history (git log, records, CI runs), its root cause, 2-4 options with their cost and what each removes, and one recommendation
  - a Fable review of DESIGN.md's findings and recommendation is answered in it
  - the owner's call is on a dert sheet and recorded; follow-up work is backlog items or units
  - "the glue's gates hold in check: every script bash with set -euo pipefail (and inherit_errexit), every file under scripts/, mise-tasks/ and .githooks/ a script, a library or the one data file by git's recorded mode, each linted on its own"
  - "step 1: tools/harness carries the measurement law (the stamp, the lock, the quiet wait, the verdicts), its shell deleted in the same change, stamp-test's law cases as unit tests, green on CI, and its cold and warm build within a ceiling stated here from its first measurement on rob1"
---

# task/harness-language

## Purpose
Stack retrospective, friction 3: about 2.9k lines of shell have grown into a test harness (scenarios, frames_run, server_start, ci-shots, the stamp, the quiet-host wait), and shell-shaped bugs followed (the stamp's racy index, a lost exec bit, a build that saw its checkout change). Judge whether, which part and into what (Rust in tools/, Janet via chirp, or staying shell with rules) the harness should move.

## Scope
In: every script under scripts/, mise-tasks/ and .githooks/, and ci.yml's calls into them; their history and the records about them; the recommendation and its migration order. After the owner's call (move=harness-only, when=after-merges): the glue's gates (one shell, the mode gate) and DESIGN.md's step 1, the measurement law in tools/harness.
Out: steps 2 and 3 (the process layer and bundle-run), each its own unit; the suite's lead time (task/suite-lead-time); the measurement rules themselves (D-4DCUEZRCVRYPM5K4, D-APOFYGVUKEGASUON), which any harness must keep.

## Context & constraints
The design was read-only: nothing built or run, as rob1 is loaded; evidence from git log, the records and the files. The build toolchain is D-25NNWIRHCCKJBMSL's (small scripts, no build system); the stamp's contract is D-APOFYGVUKEGASUON, D-RD4M4XKIL3AKTVZI and D-SD7M4DRPYS7VCG7N; the suite's judgement is D-4DCUEZRCVRYPM5K4 and D-SC4FSQVV67QKFLLA; tools build in dev and build.sh is the one release caller (D-RUITRHNFD63Y27BG). task/pitch, task/doll-proportions and suite-lead-time's O1 have merged, so step 1 is unblocked.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Now: step 1 is on task/harness-step1 with main merged (de54ae44, measure-gate's gate ported), awaiting its CI run; task/ci-headroom and task/renderer-check land on main first and are merged in here as they do, then the lead merges. Then the unit finalizes: steps 2 and 3 are backlog (Harvest).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1: DESIGN.md, read at e56d85e and the open branches (pitch, doll-proportions, keys-stop); no build or CI run, by the brief.
- Criterion 2: the Fable review's 4 high, 5 medium, 6 low findings and 7 corrections answered in DESIGN.md's Review, body amended to match.
- Criterion 3: the owner's three calls on sheet 2026-12-09-harness, recorded in the Log.
- Criterion 4: `check`'s "shell analysis" step is scripts/lint-shell.sh; every script is bash, `set -euo pipefail` and `shopt -s inherit_errexit` (bash's command substitution does not inherit -e, which dash's did); env.sh and budget.sh are now libraries (100644), frames.sh gained its directive and is linted on its own. Run locally: clean; with scripts/zig-ar.sh's recorded mode set to 100644 it fails, naming the file. Pipelines that pipefail would break were rewritten (client-test's `tr | grep -q`, env.sh's xset, xrandr and display line). bash runs the EXIT trap on a signal, which dash did not, so test.sh's HUP, INT and TERM traps drop the judgement first: a run a signal ends stays unjudged (D-4DCUEZRCVRYPM5K4).
- Criterion 5: tools/harness (mork-harness, libc its one dependency) carries the stamp (stamp.rs, identity.rs, machine.rs), the lock (lock.rs), the quiet wait (wait.rs) and the verdicts (verdict.rs: stamp-end, judge, budget, and the gate's run-verdict, run-tell and logs-hold); scripts/stamp.sh and budget.sh's law are deleted in the same commit, and every caller runs env.sh's `harness`. stamp-test.sh's law cases are the crate's 25 unit tests (`cargo test -p mork-harness`, 4.1 s locally, clippy pedantic clean); what stays shell is proved by scripts/measure-test.sh (bundle refusal, frames_judge, budget_run_measures, display_needed, the lock kept on the script's descriptor 9, budget_run_wait, the gate), run locally under `flock -s`: clean, 4.8 s with 0.05 s quiet-wait samples, ci-headroom's intent.
- Criterion 5, main's gate (measure-gate, merged at de54ae44): the judgement moved into the harness, `harness run-verdict <run> <stamp> <why> <render path> <measures|nothing>` (the compositor reason and "not judged, as it measures nothing" included), `harness run-tell` and `harness logs-hold` (the answer file's format has its one home in verdict.rs); budget.sh keeps the gate's shell side: budget_run_measures, which reads bundle-run.sh's lists, and budget_run_wait, budget_run_verdict and budget_run_tell, which hand its answer to the harness. stamp-test.sh's cases main added, and where each now is:
  - run_judged, the 6 cases renamed to world and the 8 new (bench busy; shot on a display, unknown power; software shot, unknown power; measured software shot, busy; measured shot composited, with its line; unmeasured shot composited; measured shot uncomposited; measured software shot composited, with its "not judged" line) → verdict.rs `the_gate_judges_a_run_that_measures_by_the_suites_rules_and_not_one_that_measures_nothing`, one judged call each, plus one for evidence giving its own reason; whether bench and shot measure on a display or in software is budget_run_measures', in measure-test.sh's `measures` (bench, shot :0, shot software) and `gated_verdict` (a shot on a display void, a software shot counted, end to end through budget_run_verdict).
  - gated_wait's 8 cases (doll-close, frame, frame software, bench, shot, shot software; doll-close and world given the lock) → measure-test.sh's `gated_wait`, the same 8, its lock check kept.
  - the reclassed stand-in (world out of the measurements: the wait given the lock starts; a loaded stamp not judged) → measure-test.sh's `gated_wait … "$reclassed"` and `gated_verdict … "$reclassed"`, the stand-in a bundle-run.sh alone, as the harness is this checkout's.
  - logs_held's 8 cases → verdict.rs `deploy_holds_a_runs_logs_by_the_answer_they_carry`, 7 of them (its two refused-stamp shot cases are one case there, as the answer is given); and measure-test.sh's `logs_held`, 4 end to end through budget_run_tell, whose answer the environment decides (shot on a display fails, software shot holds, client-test with no stamp holds, bench with no stamp fails).
  - run_waited's run renamed to world → measure-test.sh's `run_waited`, budget_run_wait world. CI: see the Log. Ceiling, stated from the first measurement (rob1, `flock -s` rob1.lock, a fresh target folder, three rounds, load 18.5-21.5 on 8 threads): dev cold 3.44/3.67/3.82 s, dev warm (stamp.rs touched) 0.47/0.49/0.59 s, no-op 0.07-0.14 s, release cold 4.74/4.87/5.30 s; `cargo run` costs 85 ms a call against 3 ms for the binary. The ceiling: dev cold 10 s, dev warm 2 s, release cold 15 s; met.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: harness code (supervising processes, parsing structured data, judging a result) lives in one Rust crate, tools/harness, that depends on nothing in the workspace, runs in a checkout as a dev tool through `cargo run -p` (env.sh's `harness`) and ships in bundles as a release binary build.sh builds; glue that runs tools in a line stays shell (owner, sheet 2026-12-09-harness)
- [ ] decision: one shell for the scripts: every script under scripts/, mise-tasks/ and .githooks/ is bash (`#!/usr/bin/env bash`), opening with `set -euo pipefail` and `shopt -s inherit_errexit`; a library is 100644 with `# shellcheck shell=bash` first, a script 100755; git's recorded mode decides which, and scripts/lint-shell.sh holds both in check (refs: scripts/lint-shell.sh, scripts/check.sh)
- [ ] learning: moving dash scripts to bash changes two things beside pipefail: bash's command substitution does not inherit `set -e` (inherit_errexit restores it), and bash runs the EXIT trap when a signal ends the script, which dash did not, so a trap that judges a run (test.sh's suite_judge) must be dropped by the signal traps to keep a signal-ended run unjudged
- [ ] decision edit (D-4DCUEZRCVRYPM5K4): "A run killed by a signal is not judged at all: the shell runs no exit handler for it" becomes "A run killed by a signal is not judged at all: test.sh's signal traps drop the judgement before they exit"
- [ ] backlog: DESIGN.md's steps 2 and 3, each its own unit, step 2 absorbing B-MAD5VM4UTP2MHXDP and B-AHDLGENGYCIIONZC
- [ ] backlog: the stamp as JSON rather than line-per-part text, after step 1
- [ ] decision: the gate's shell side asks budget_run_measures and hands the harness its answer as a word (`measures` or `nothing`), so bundle-run.sh's lists stay its one source until step 3 moves them, and the harness judges without reading them; the answer's file in a run's logs is written and read by the harness alone (`harness run-tell`, `harness logs-hold`) (refs: scripts/budget.sh#budget_answer, tools/harness/src/verdict.rs#Measures)
- [ ] decision: the budget arithmetic (took, over) moved into the harness with the verdicts (`harness budget`), not left in shell as DESIGN.md's step 1 had it, so the step runner and the judge hold one copy; budget.sh keeps the step runner, the fd 9 wrappers (budget_lock_shared, budget_lock_exclusive, budget_wait_quiet, budget_run_wait) and budget_run_measures, whose lists are bundle-run.sh's until step 3 (refs: tools/harness/src/verdict.rs, scripts/budget.sh)
- [ ] learning: a lock the harness takes with flock(2) on descriptor 9 it inherited from the script stays the script's after the harness exits, since flock belongs to the open file description, so budget_wait_quiet opens fd 9 in shell and the harness locks it; `harness lock-held` reads it back from /proc fdinfo's `lock:` lines, which name the file as major:minor:inode in hex (refs: tools/harness/src/lock.rs, scripts/measure-test.sh)
- [ ] decision edit (repoints, step 1): scripts/stamp.sh → tools/harness/src/stamp.rs (identity, unmoved, built: identity.rs; governor, power, load, others: machine.rs) in D-APOFYGVUKEGASUON, D-RD4M4XKIL3AKTVZI, D-SD7M4DRPYS7VCG7N, D-NBONQOCRU2UWE2FN, D-I3IQ65MTM54VNXKW, D-4DCUEZRCVRYPM5K4; budget.sh#budget_stamp_end and #budget_judge → tools/harness/src/verdict.rs (stamp_end, judge) in D-4DCUEZRCVRYPM5K4 and D-SC4FSQVV67QKFLLA; in D-I3IQ65MTM54VNXKW, budget.sh#budget_logs_hold → tools/harness/src/verdict.rs#logs_hold, and beside budget.sh#budget_run_verdict, which stays as the gate's shell side, its judgement tools/harness/src/verdict.rs#run_verdict; budget_wait_quiet and budget_run_wait (D-4DCUEZRCVRYPM5K4, D-I3IQ65MTM54VNXKW) stay as budget.sh's fd 9 wrappers onto tools/harness/src/wait.rs; budget_run_measures and budget_run_tell (D-ZPKOLVF6FK4D3ZIK) stay, budget_run_tell writing through tools/harness/src/verdict.rs#run_tell; stamp-test.sh, where a record names it as the gate's proof, → tools/harness's tests and scripts/measure-test.sh
- [ ] learning edit (repoints, step 1): scripts/stamp.sh → tools/harness/src/stamp.rs or machine.rs in L-AHDU7P6UGMQZ33RI, L-B4FDU6J4UGHQGRBS, L-HIBYQSNT77ESV437 (stamp half), L-KJ3JEKDUXOPNVGSC (#others → stamp.rs `others`); budget.sh#budget_lock_held → tools/harness/src/lock.rs `held` in L-5CWRKZQTHFB66LWP; budget.sh#budget_wait_lock → tools/harness/src/lock.rs `take` in L-FXIA5XY2XRURSIEF; scripts/stamp-test.sh → tools/harness's tests (stamp.rs) in L-EDMZOHMXVC3V3ADM
- [ ] backlog edit (repoints, step 1): stamp-test.sh → scripts/measure-test.sh (shell cases) or tools/harness's tests (law cases) in B-4CGACVPFSUQR2DTH, B-G6JAVPO2P37ETLD6, B-LUZWIX56M2TJTF5F, B-O3PMNQODPBSEHZOK; stamp.sh and budget_stamp_end → tools/harness in B-AHDLGENGYCIIONZC and B-G6JAVPO2P37ETLD6
- [ ] backlog: close B-IDEIVQTQMJ7AFTIP: the stamp requires the index copy since task/stamp-identity (fe6f7cdf), kept in identity.rs and its test (a missing index is refused, "cannot be copied")
- [ ] perf: mork-harness on rob1 (`flock -s`, load 18.5-21.5 on 8 threads, fresh target, 3 rounds): dev cold 3.4-3.8 s, warm 0.47-0.59 s, release cold 4.7-5.3 s, `cargo run` 85 ms a call vs 3 ms for the binary; ceiling dev cold 10 s, warm 2 s, release cold 15 s
- [ ] learning: most of the cited "shell bugs" were not the language's (the racy index is git's stat cache, the moved checkout was build.sh's check working, the twin helpers were two units editing an unowned file); the shell-shaped ones are process ownership, signals, pipelines, file modes and text-parsed records

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 DESIGN.md written: recommendation is the harness core to a Rust crate, glue stays shell, measurement law first
- 2026-12-09 Fable review answered in DESIGN.md's Review; three steps, one build site with suite-lead-time's O1, libc for signals, bash with pipefail and a mode gate for the glue; three owner calls written
- 2026-12-09 One build site aligned with suite-lead-time's amended O1 (256fb0c): the harness is dev through cargo run -p in a checkout, release from build.sh only for bundles
- 2026-12-09 owner (sheet 2026-12-09-harness): move=harness-only (the test harness moves to a Rust crate, the build glue stays shell); when=after-merges (the check.sh checks now; step 1 after pitch, doll-proportions and suite-lead-time's O1); ceiling=stated (cold and warm build-time ceiling set from step 1's first measurement, which step 1 must meet)
- 2026-12-09 design carried from origin/task/harness-language (179fdedd, 42fb44b3, d69232b9), which never merged; step 1 begins on task/harness-step1
- 2026-12-09 step 1: tools/harness carries the measurement law; stamp.sh and stamp-test.sh deleted, budget.sh slimmed to the step runner and the fd 9 glue, scripts/measure-test.sh proves the shell side; ceiling stated and met (Evidence); success_criteria quoted, as two held ": " and read as mappings
- 2026-12-09 step 1 CI green: run 48271162405 on a6870c67 (linux: check, test, scenarios; windows)
- 2026-12-09 merged origin/main (de54ae44: measure-gate, prune-proof, count-least): the gate's judgement ported into the harness (run-verdict with the answer and render path, run-tell, logs-hold), its shell side kept in budget.sh, stamp-test.sh's new cases mapped (Evidence); main's scripts that came back as dash got the gates' bash lines, budget.sh and env.sh their library mode again
- 2026-12-09 CI green after the main merge: run 48274728952 on 3e6b5d71 (linux 10m49s: check, test, scenarios; windows 2m36s)
