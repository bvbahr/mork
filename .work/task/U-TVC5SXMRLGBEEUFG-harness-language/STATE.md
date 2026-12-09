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
Now: the script-mode and one-shell checks in check.sh, then step 1 of the crate on task/harness-step1.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1: DESIGN.md, read at e56d85e and the open branches (pitch, doll-proportions, keys-stop); no build or CI run, by the brief.
- Criterion 2: the Fable review's 4 high, 5 medium, 6 low findings and 7 corrections answered in DESIGN.md's Review, body amended to match.
- Criterion 3: the owner's three calls on sheet 2026-12-09-harness, recorded in the Log.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: harness code (supervising processes, parsing structured data, judging a result) lives in one Rust crate, tools/harness, that depends on nothing in the workspace, runs in a checkout as a dev tool through `cargo run -p` (env.sh's `harness`) and ships in bundles as a release binary build.sh builds; glue that runs tools in a line stays shell (owner, sheet 2026-12-09-harness)
- [ ] decision: one shell for the scripts, bash with `set -euo pipefail`
- [ ] backlog: DESIGN.md's steps 2 and 3, each its own unit, step 2 absorbing B-MAD5VM4UTP2MHXDP and B-AHDLGENGYCIIONZC
- [ ] backlog: the stamp as JSON rather than line-per-part text, after step 1
- [ ] learning: most of the cited "shell bugs" were not the language's (the racy index is git's stat cache, the moved checkout was build.sh's check working, the twin helpers were two units editing an unowned file); the shell-shaped ones are process ownership, signals, pipelines, file modes and text-parsed records

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 DESIGN.md written: recommendation is the harness core to a Rust crate, glue stays shell, measurement law first
- 2026-12-09 Fable review answered in DESIGN.md's Review; three steps, one build site with suite-lead-time's O1, libc for signals, bash with pipefail and a mode gate for the glue; three owner calls written
- 2026-12-09 One build site aligned with suite-lead-time's amended O1 (256fb0c): the harness is dev through cargo run -p in a checkout, release from build.sh only for bundles
- 2026-12-09 owner (sheet 2026-12-09-harness): move=harness-only (the test harness moves to a Rust crate, the build glue stays shell); when=after-merges (the check.sh checks now; step 1 after pitch, doll-proportions and suite-lead-time's O1); ceiling=stated (cold and warm build-time ceiling set from step 1's first measurement, which step 1 must meet)
- 2026-12-09 design carried from origin/task/harness-language (179fdedd, 42fb44b3, d69232b9), which never merged; step 1 begins on task/harness-step1
