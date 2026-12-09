---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - A set that fails to compile or validate leaves no folder content_dir answers, a set that answered before included, and no half-made folder (tools/content/tests/sets.rs), a test that fails on the pristine compile_sets
  - Two content runs at once into one output root both succeed and leave every set whole, with no half-made folder left (tools/content/tests/sets.rs), a test that fails on the pristine compile_sets
  - A run on unchanged sets keeps each set's folder where it is (the same folder, not a new one), and the prune rules of task/content-sets still hold (tools/content/tests/sets.rs)
  - mork-content and mork-assets put a folder in place one way, through one helper that names the lock and the half-made folder by the place's whole name; unpacking into a dotted folder (art.v2) locks art.v2.lock and leaves a sibling art.partial alone, a test that fails on the pristine unpack
  - build.sh says, once in env.sh, that two builds of one checkout do not run at once, and holds that by one lock; bundle.sh reads what the build made under the same lock
  - CI (linux, windows) is green on the branch
---

# task/place-validated

## Purpose
A content run puts a set in place only once it is validated, and two runs in one checkout wait for each other; mork-assets names its lock and half-made folder by the destination's whole name. Both from overarching review 17 (.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/review-overarching-2026-12-09l.md).

## Scope
In: tools/content (compile_sets placing each set beside its place, validated there, under an exclusive lock on `<out root>.lock`; keeping a folder that already holds exactly the set's files); tools/assets unpack naming its lock and half-made folder with the whole name; one helper both use; build.sh's answer to two builds of one checkout at once, said in env.sh; the docs and records' refs that describe these.
Out: other checkouts' builds (the third-party store already makes them safe, env.sh); readers that hold no lock (a reader of a set being replaced by a changed one can still find it gone for an instant, as with unpack).

## Context & constraints
This unit also does B-TT4PWU5KP6ALZKSO (mork-assets unpack names its lock and its half-made folder by the whole destination name), deleted in its first commit; its text is under Origin below.

Records read: D-6APLHSJFZUOZ2F3A (unpack's lock beside the folder, apart from rob1.lock), D-4YGMDV6C6WHJW46H (compile_sets leaves the root holding its sets alone), D-PWALBU6IOERJVPIA (the build clears its own folder; a bundle ships what a built checkout holds), D-ZPKOLVF6FK4D3ZIK, L-FXIA5XY2XRURSIEF (the new locks are only ever taken exclusively, so the starvation it names does not apply).

### Origin
Promoted from backlog: B-BHQ6BVU74DQABYTX A content run puts a set in place only once it is validated, and two runs in one checkout wait for each other

### Why
mork-content rewrites each set's folder in place and validates it after, so a set that fails validation stays, marked, and answers content_dir. A second run in the same checkout removes files under a reader: the first run's validation, bundle.sh's copy, or assets_unpack reading the base set. mork-assets unpack already holds a lock for two callers in one checkout (D-6APLHSJFZUOZ2F3A); content, called on the same lines just before it, has none.

### Notes
- From overarching review 17. Older than content-sets, whose prune only added the comment at tools/content/src/lib.rs (compile_sets) claiming a tolerance write lacks.
- Do it as unpack.rs does: make the set beside its place, validate it there, rename it in; hold an exclusive lock on <out>.lock across the run. Keeping a folder that already holds exactly these files spares readers on an unchanged checkout.
- Failures today are loud (validation, cp or load fails), and the reach is one checkout.
- scripts/build.sh clears its variant folder and identities the same way: decide here whether two builds of one checkout at once are supported, and say so in env.sh.
- Tests: a set that fails validation leaves no folder content_dir answers; two runs at once leave every set whole.

### Also: B-TT4PWU5KP6ALZKSO mork-assets unpack names its lock and its half-made folder by the whole destination name
tools/assets/src/unpack.rs derives the lock and the half-made folder with Path::with_extension, which replaces an extension: unpacking into art.v2 locks art.lock and removes a sibling art.partial, not art.v2.partial. Its doc, env.sh and D-6APLHSJFZUOZ2F3A say <dir>.lock.
- From overarching review 17. Latent: every caller passes $out/assets.
- Use Path::with_added_extension (toolchain 1.99.1) for both, and in the test.
- Test: unpacking into a dotted folder leaves a sibling <stem>.partial alone and locks <dir>.lock.

## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
CI on the branch; then the lead's review and merge. The unit stays in execute.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Local, targeted (`cargo test -p mork-content -p mork-assets` under `flock -s` of rob1.lock): every test passes but mork-assets' `the_pin_equals_what_content_names`, which needs a compiled base set this worktree's MORK_OUT lacks (it panics "is not compiled: scripts/content.sh compiles it"); CI runs it after content.sh.
- Negative controls, the new tests against the pristine code (origin/main's lib.rs and unpack.rs bodies): `a_set_that_fails_to_validate_or_to_compile_loses_its_folder_and_leaves_none_half_made` fails at its first `folders` check (the failed set's folder stays); `a_run_on_an_unchanged_set_keeps_its_folder_and_a_changed_one_replaces_it` fails (the folder is remade); `two_runs_at_once_both_succeed_and_leave_every_set_whole` fails 6 of 6 runs at eight runs at once (a run errs); `a_dotted_folder_is_locked_and_made_beside_by_its_whole_name` fails reading the sibling art.partial, which the pristine unpack removed. The content-sets prune test passes on both.
- CI 48259182412 on cf7af1e5: linux (check, the suite with content.sh, assets and every Rust test, the pin test included) and windows green.
- After the Fable review (its two Musts, every Should and Nit but the perf line, kept by the lead's word): placing moved to a tools crate, `tools/support` (mork-tool-support), so mork-core holds no build machinery; a failed set's error names its folder ("<out>/<set> is not put in place: …") and keeps its own words when the withdrawal fails too; a place with no name is refused; a set named `*.partial` is refused. New tests: `a_half_made_folder_a_stopped_run_left_is_removed`, `a_set_named_as_a_half_made_folder_is_refused`, and an assertion on the failed set's error. Local targeted tests pass but the pin test, as before. CI 48262015632 on 67bea13b (origin/main merged): linux and windows green.
- Build lock: two builds of one checkout are not supported at once (variants share the cargo release tree, the header, the server's and world-test's identities; build.sh clears its folder and identities as it starts), so they wait: env.sh says so once at build_lock and gives build_lock_take, which build.sh takes across a build and bundle.sh across its read. Shown with two holders in one MORK_OUT (scratchpad U-MK5IVQLPDFMHXXD7/lock-demo.sh): `first holds …108.16`, `second: waiting for another build of this checkout to finish`, `first lets go …110.16`, `second holds …110.16`. Not covered by a suite step. shellcheck as check.sh runs it is clean on the changed scripts.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: amend D-6APLHSJFZUOZ2F3A's second Decision bullet to: "mork-assets unpack holds an exclusive lock on <dir>.lock from its check to its rename, so a second unpack waits, then finds the folder made. It does so through mork_tool_support::placing, the build tools' one way of putting a folder in place, which names the lock and the half-made folder by the folder's whole name (<dir>.lock, <dir>.partial; never Path::with_extension, which replaces an extension) and removes a half-made folder its maker drops; mork-content holds <content_root>.lock across a run the same way." Add `tools/support/src/placing.rs` to its refs, and the read_if "you make a build tool put a folder in place".
- [x] decision: append to D-PWALBU6IOERJVPIA's third Decision bullet: "Two builds of one checkout never run at once, since each clears what the other reads: build.sh holds build_lock (env.sh) across a build and bundle.sh across its read of what the build made, so a second waits. A run that reads a build (the suite, play, the measured runs) holds nothing: a build of the same checkout under it clears what it reads, and a build between deploy's build and its bundle is refused by stamp.sh's `built`, not waited for. A set is put in the content root only once validated, so a set that fails ships no folder." Add `scripts/env.sh#build_lock_take` to its refs, and the read_if "you add a script that builds a checkout, or reads what a build made while another may run".
- [x] decision: amend D-4YGMDV6C6WHJW46H's Consequences: after "…as build.sh leaves its variant's folder holding that build's files alone." and before "So a deleted or renamed set", insert the sentence "A set is made beside its folder, validated there and renamed in; a folder already holding exactly its files is validated where it is and kept; a set that fails to compile or validate loses its folder (tools/content/src/lib.rs#place); and a run holds <out>.lock, so two runs in one checkout wait for each other." Then end the last sentence "…neither ships in a bundle nor answers content_dir, and neither does a set that failed." Add `tools/content/src/lib.rs#place` and `tools/support/src/placing.rs` to its refs.
- [x] perf: content.sh on an unchanged checkout now reads each compiled set back (about 632K in 137 files over every set on rob1) to keep its folder, on top of the compile and validation every run already did; not measured, expected to be noise beside the cargo run start. A build waiting on another build of the same checkout now waits rather than racing; a wait shows as `build: waiting for another build of this checkout to finish`.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 harvested: D-6APL, D-PWAL and D-4YGM amended, with refs and read_if. perf: content.sh on an unchanged checkout reads each compiled set back (about 632K in 137 files on rob1) to keep its folder; not measured, expected noise beside cargo's start; a second build of one checkout now waits
- 2026-12-09 phase execute → finalize
