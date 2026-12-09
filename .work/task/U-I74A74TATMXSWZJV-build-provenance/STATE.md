---
phase: finalize
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - 'a build announces the identity it recorded: build.sh samples the identity once, and no reader of the identity turns its failure into success'
  - stamp.sh reads the checkout's own index, with git's variables unset as deps.sh does
  - a bundle refuses when the checkout's identity differs from the build's recorded one, checked before and after collecting content and run scripts
  - 'stamp-test.sh covers each: a failed identity through every command, an inherited GIT_INDEX_FILE, an edit between build and bundle'
  - CI green
---

# task/build-provenance

## Purpose
A build and its bundle name the code they were made from, and nothing else: the build announces the identity it recorded, the identity reads the checkout's own index, and a bundle refuses a checkout that moved since the build.

## Scope
In: scripts/build.sh (MORK_BUILD_ID from the one identity it samples), scripts/stamp.sh (identity under git's variables unset; no reader that turns a failed identity into success), core/build.rs's comment, scripts/bundle.sh (refuses a checkout whose identity differs from the recorded one, before and after collecting), scripts/stamp-test.sh, D-APOFYGVUKEGASUON's harvest sentence.
Out: the shared-lock helper around scripts/deploy.sh's locking lines, budget.sh and test.sh (task/quiet-before-lock).

Folded in from B-IOGYWWEW6LCSOPLY (A bundle's scripts and content come from the tree its provenance names):
- Why: scripts/bundle.sh checks only that the three binaries' identities agree, then compiles content and copies run scripts from the checkout as it is when bundling, checked against nothing. An edit between build and bundle runs under the old name, though bundle.sh and deploy.sh say the bundle names the code the build recorded, and D-RD4M4XKIL3AKTVZI makes a result without the code it measured not a measurement. A bundle's stamp says `checkout none`, so a moved checkout is neither recorded nor refused (D-APOFYGVUKEGASUON covers runs in a checkout only).
- Notes: Overarching review 12, finding 3 (Fable-verified). bundle.sh refuses when `stamp.sh identity` differs from the recorded identity, checked before and after collecting; deploy.sh bundles straight after building, so it costs nothing there. D-APOF gains a sentence when it lands. Test: editing a run script or the content set after the build stops the bundle.

## Context & constraints
Records: D-APOFYGVUKEGASUON (a moved checkout is recorded, not refused, for runs in a checkout), D-RD4M4XKIL3AKTVZI, D-SD7M4DRPYS7VCG7N (the build id is worked out in one place, the stamp). Another coder (task/quiet-before-lock) is changing deploy.sh's locking lines: keep away from them.

### Origin
Promoted from backlog: B-VM2A6U3LG2G2JISN The build announces the identity it recorded, and the stamp reads the checkout's own index

### Why
scripts/build.sh samples the stamp's identity twice (once for the identity files, once for the announced name), and `stamp.sh name` pipes `identity` through awk with no pipefail, so a failed identity exits 0 with nothing and core/build.rs announces `dev`: a build can announce a name its identity files do not carry. stamp.sh also reads the index through `rev-parse --git-path index`, which honours an inherited GIT_INDEX_FILE, where scripts/deps.sh unsets git's variables for the same hazard: "the real index" is whichever index the caller exported.

### Notes
- Overarching review 12, findings 1 and 2 (Fable-verified).
- build.sh takes MORK_BUILD_ID from the identity it recorded (`$built_from`, the awk deploy.sh uses); `stamp.sh name` then has no caller in build.sh: remove it (core/build.rs:2, stamp.sh:9-10 follow) or make it fail with identity.
- stamp.sh reads the checkout's own index with the git variables unset, as deps.sh does; test both through stamp-test.sh.
- `assume-unchanged` entries are a git edge nothing in the repo sets; at most a note.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
- Criterion 1 (the build announces the identity it recorded): scripts/build.sh samples `stamp.sh identity` once into `built_from`, takes MORK_BUILD_ID from its `name` through `stamp.sh part - name`, which fails when there is none, and checks at its end with `stamp.sh unmoved "$built_from"`. `stamp.sh name`, the awk pipe that turned a failed identity into an empty name and `dev`, is gone; core/build.rs's comment follows. Readers of the identity: `identity` now dies outside a checkout of its own (it read an enclosing repository's), samples `HEAD^{tree}` into a variable rather than inside an `if` test, where its failure was ignored; `begin` and `unmoved` take it through `$(identity)` under set -e. One reader of a part: `stamp.sh part` (now also on stdin as `-`) serves build.sh, deploy.sh's bundle name and unmoved's message; no `awk '$1 == "name"'` copy is left.
- Criterion 2 (the checkout's own index): stamp.sh unsets `$(git rev-parse --local-env-vars)`, git's own list, as deps.sh now does too (no hand list); fixtures.sh, which inits, fetches and checks out reference repositories with the same hook hazard, does the same. assume-unchanged and skip-worktree get a one-line note in identity's comment.
- Criterion 3 (a bundle refuses a moved checkout): scripts/bundle.sh runs `stamp.sh unmoved "$identity"` after `built` and before taking anything, and again after the content and run scripts are taken, before provenance is written; an EXIT trap (deps.sh's shape) removes a refused or unfinished bundle folder. A real bundle on the merged result (1cc2880e): `mise run deploy build-provenance shot`, run bare, built, made the bundle (149M), kept it, shipped it named 1cc2880e2b (from `stamp.sh part`), and the run drew its shot on britkab2's display, exit 0; provenance reads `commit 1cc2880e… changes clean name 1cc2880e2b`. An earlier `client-test` deploy also made, kept and ran the bundle, but the run failed: the bundle does not ship client-other-digest (see Harvest).
- Criterion 4 (stamp-test.sh): new cases, all passing in a local targeted run of scripts/stamp-test.sh (exit 0, shellcheck -x clean): a failed identity (no index) through `begin` without and with identity files and through `unmoved`; `identity` and `unmoved` from a copy inside another repository; an inherited GIT_INDEX_FILE naming an empty index leaves the clean checkout clean; `unmoved` passes unmoved, fails on an edit and on a new file, passes once the edit is undone; the real bundle.sh, on identity files naming other code, refuses with the unmoved message and leaves no bundle folder. Negative controls run locally: without the unset, "the identity read the index a caller's GIT_INDEX_FILE named"; without bundle.sh's first check, the bundle went on to fail on missing binaries and the case reported it; without identity's checkout guard, both outside-a-checkout cases were accepted.
- Criterion 5 (CI green): run 48234136144 on 45bf6a3c, linux (check, test, scenarios) and windows jobs green; after the Fable review's fixes and the merge of origin/main, run 48236452091 on 1cc2880e green (linux and windows).

## Harvest
- [x] decision: D-APOFYGVUKEGASUON: in Decision, "A checkout that moved since the build is recorded in the stamp, not refused." becomes "For a run in a checkout, one that moved since the build is recorded in the stamp, not refused.", followed by "A bundle is refused when the checkout it takes its run scripts and content from is not the code the build recorded, checked before and after it takes them: a bundle carries no checkout, so a moved one could be neither recorded nor told by its runs."; the Why's last sentence starts "Refusing a run for a moved checkout…"; scripts/bundle.sh joins its refs.
- [x] decision: D-SD7M4DRPYS7VCG7N: the Decision's first sentence becomes "A build id names the checkout a stamped build came from, marked when the tree differs from its commit: it is the name in the identity the build records beside its binaries (D-APOFYGVUKEGASUON), worked out in one place, the stamp."; scripts/build.sh joins its refs.
- [x] backlog: bundle-run.sh offers `client-test`, but bundle.sh does not ship `client-other-digest`, which client-test.sh runs: the run fails on the target with status 127 (deploy build-provenance client-test, 1cc2880e). Ship the binary or drop the run from the bundle's list.
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 build announces its recorded identity; stamp reads its own index; bundle refuses a moved checkout; stamp-test covers each
- 2026-12-09 phase execute → finalize
