---
phase: execute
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
Implement the placing helper, compile_sets on it, unpack on it, and the build lock.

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
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
