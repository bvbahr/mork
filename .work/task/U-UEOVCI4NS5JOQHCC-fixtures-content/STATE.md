---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - fixtures.sh, run alone on a build folder with no compiled content, compiles it through content.sh and makes the fixtures (exit 0), where main stops on "no content set base"
  - fixtures.sh compiles content by one call, the same with and without --key
  - The suite compiles content once; test.sh has no content step of its own, and its first step (fixtures.sh) is the one compile
  - content.sh's list of who runs it first names fixtures.sh as it now is; D-4YGMDV6C6WHJW46H's list is updated to match (harvest)
  - CI (linux, windows) is green on the branch
---

# task/fixtures-content

## Purpose
fixtures.sh makes its own inputs as a build does: it compiles the content it reads, as it unpacks the assets, so it runs alone on a new build folder.

## Scope
In: scripts/fixtures.sh's compile, test.sh's content step, the comment lists of who runs content.sh first.
Out: content.sh's own cost on unchanged content (about 1.6-2 s, it reads each set back and keeps its folder); fixtures.sh's fetch race between worktrees (B-Y3PR7WZVAVYG7LW5).

## Context & constraints
- On main fixtures.sh compiled content only with --key; the suite ran content.sh, then assets_unpack, then fixtures.sh.
- content.sh is the one place content is compiled (D-4YGMDV6C6WHJW46H), and the suite and a deploy compile once.
- Lock rules (D-PWALBU6IOERJVPIA) are unchanged: fixtures.sh clears no build output and takes no build_lock; mork-content holds <content_root>.lock across its run, mork-assets <assets_dir>.lock.

### Origin
Promoted from backlog: B-6LPXADBCL3XNCFBZ fixtures.sh compiles the content it needs, as it unpacks the assets

### Why
fixtures.sh, run alone on a new build folder, stops on the uncompiled base set ("content.sh compiles it"); with --key it compiles the set itself, so a make could too, by the same rule a build makes its own inputs (D-6APLHSJFZUOZ2F3A).

### Notes
- From task/unpack-once.


## Next
Hand to the lead: review, then finalize (harvest into D-4YGMDV6C6WHJW46H).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Before (main 0ba61095, fresh build folder d18ef79dbd5c): fixtures.sh exits 1 with "no content set base in .../content: content.sh compiles it".
- After (rob1, same fresh folder, under flock -s rob1.lock): fixtures.sh exit 0 in 90 s, building mork-content and mork-assets: "compiled 15 content sets", "unpacked v0.16.0", "fixtures: 135 low-level, 220 orchestrated, 9 doll; skelly posedActor agrees within 8.88e-16". Again: "fixtures: keeping" in 1.5 s; --key prints the key (exit 0).
- One call: fixtures.sh runs "$here/scripts/content.sh" >&2 unconditionally; the --key-only branch is gone.
- Compile once: content.sh on unchanged content took 2017, 1904, 1602 ms on rob1, so test.sh drops its own content step; its first step, "content and actor fixtures", is the suite's one compile, before assets_unpack and every build.
- content.sh's header list now reads: fixtures.sh (and with it the suite, which runs that first), the build task (...), the bundle and the assets task; D-4YGM's matching list is in Harvest.
- CI 48268853482 (b1ab8fbd): linux and windows green. The suite compiled once: "--- content and actor fixtures", "compiled 15 content sets", "fixtures: keeping", ": 1 s", then "--- unpack assets: 2 s"; the other two compiles in the run are the fixtures-key step and the Pinned assets step (mise run assets), outside the suite, as on main. ddf4793e after it changes a comment only.
- CI 48271597548 (23dc7a18, origin/main merged in): windows green; linux every check and test green, failed on CI's counted budget only, "the suite but its drawn steps took 108 s of its 105 s budget" (rust tests 82 s, stamp enforcement 13 s; B-5LOS34HZJEYYLYY5), steps this branch does not touch; its prepare "content and actor fixtures: 0 s", "fixtures: keeping", "unpack assets: 2 s". Dispatched again on the same head.
- CI 48273069839 (23dc7a18, same head, origin/main merged in): linux and windows green; "content and actor fixtures: 1 s", "fixtures: keeping", "unpack assets: 1 s", counted "100 s of its 105 s budget". So the merge with main is proved by the branch's own CI.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: D-4YGMDV6C6WHJW46H, Consequences, replace "whatever reads a compiled set in a checkout runs it first: the suite, the build task (and with it run, frame, shot and bench), the bundle, the assets task and `fixtures.sh --key`." with "whatever reads a compiled set in a checkout runs it first: fixtures.sh, with `--key` or without (and with it the suite, which runs that first), the build task (and with it run, frame, shot and bench), the bundle and the assets task."
- [x] perf: the suite's prepare runs content.sh once, as before (about 1.6-2 s on rob1 with content unchanged), now inside fixtures.sh's step; no step is added. CI's linux job still compiles twice more outside the suite, in the fixtures-key step and in Pinned assets, as on main (about 2 s each on unchanged content); not taken up here.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 fixtures.sh compiles content on every run; the suite's own content step folded into it
- 2026-12-09 test.sh's unpack step comment says the tests read the release, not the fixtures' generator
- 2026-12-09 review's Shoulds and nits: D-6APL append folded into D-4YGM's amendment, ci.yml key comment, fixtures.sh header trimmed, perf line names both outside compiles; origin/main merged in
- 2026-12-09 harvested: D-4YGM's list of who compiles first amended. perf: the suite still compiles once (about 1.6-2 s on unchanged content), now inside fixtures.sh's step; CI's linux job compiles twice more outside the suite, as on main
- 2026-12-09 phase execute → finalize
