---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - coder agent (drive)
created: 2026-12-09
success_criteria:
  - 'A run of mork-content removes from its output root every folder carrying the compiled-set marker whose set it did not compile, and leaves a folder without the marker untouched: a Rust test in tools/content compiles two sets, deletes one, compiles again and finds its folder gone while an unmarked folder stays'
  - scripts/content.sh run in a checkout whose output root holds a marked folder of a set not in content/sets leaves that root holding exactly the sets in content/sets
  - 'Every caller of the compiler is accounted for: no invocation compiles a named subset of a sets folder, so a run is always all sets and always prunes; the per-set `write` a test uses prunes nothing'
  - CI (ci.yml) is green on task/content-sets
---

# task/content-sets

## Purpose
Make mork-content's output root hold exactly the sets it compiled, so a deleted or renamed set no longer ships in a bundle under the build's identity or answers `content_dir`.

## Scope
In: tools/content (the pruning, its test, its docs), the comments of scripts/content.sh and scripts/env.sh that say what the root holds.
Out: scripts/bundle.sh (task/unpack-once edits it; a staging folder there would leave the checkout case open), build.sh's own variant rule.

## Context & constraints
- mork-content owns its output root; `write` replaces only a folder carrying the marker `.mork-content`, and the same guard bounds the pruning: a folder without it is never touched.
- It is build.sh's rule for its variant folder (task/bundle-runs): the output holds this run's files alone.
- The only invocation of the binary is scripts/content.sh, `mork-content content/sets <root>`, which compiles every set in the folder. Tests call the library's `write` per folder (tests/support), which neither compiles a run nor prunes.

### Origin
Promoted from backlog: B-EPGFUEZJCQ5XPF3N The content compiler leaves only the sets it compiled

### Why
mork-content compiles only the sets present today and clears only each compiled set's own folder, so the folders of deleted or renamed sets stay in MORK_OUT/content. They ship in every bundle under the build's identity (scripts/bundle.sh copies the whole content root; D-APOFYGVUKEGASUON, D-PWALBU6IOERJVPIA), and `content_dir` (scripts/env.sh) answers for a set that is gone. On rob1, main's output holds small-view and far-view, neither in content/sets.

### Notes
From overarching review 15.
- Fix it in mork-content, which owns its output root (tools/content/src/lib.rs#write): after compiling, remove every folder there that carries the marker and was not compiled this run, under the same marker guard as write. It is build.sh's rule for the variant folder (task/bundle-runs); a staging folder in bundle.sh alone would leave the checkout case open.
- Test: compile, delete a set, compile again, and the folder is gone; a folder without the marker is left alone.
- It touches the same bundle.sh lines as B-2WDRF7ZP3EXZWRI7.


## Next
The lead's review and merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Pruning: `mork_content::compile_sets` (tools/content/src/lib.rs) compiles every set, then `prune` removes each folder in the root carrying `.mork-content` whose set was not compiled; an unmarked folder or a file is skipped. tools/content/tests/sets.rs compiles `kept` and `gone` beside an unmarked folder, deletes `gone.jsonnet`, compiles again: the root holds `kept` and `unmarked`, the unmarked file intact. Local `cargo test -p mork-content` (under rob1.lock): every test passes, sets.rs's 1 included.
- content.sh: in this worktree a marked `small-view` folder was planted in the root (/home/agent1/scratch/mork/build/f6facded7d64/content), then `scripts/content.sh` ran ("compiled 14 content sets", 0.4 s): the root's 14 folders equal content/sets' 14 `.jsonnet` names (sorted diff empty), `small-view` gone.
- Callers: rg for mork-content/mork_content finds one invocation of the binary, scripts/content.sh (`content/sets <root>`), whose argument is a whole sets folder; the binary takes no set names, so every run is all sets and prunes. The library's per-set `write`, which tests/support uses for a test's overlay, is unchanged and prunes nothing. `compile` (no search path) lost its last caller and is removed; `compile_searching` takes its name, the one compile (review Should 3).
- CI: run 48249822335 on 14df9e79 green, linux (check, test, pinned assets, scenarios) and windows.
- Review fixes (Fable, accepted after small fixes): content.sh's comment names the content folder (content_root), not the out folder; an unreadable entry of the sets folder fails the run rather than being skipped and pruned; `compile_searching` renamed `compile`; a stale folder another run removed first (NotFound) counts as removed. After the merge of origin/main (batch29, batch30): `cargo test -p mork-content` passes locally; content.sh again leaves the root holding exactly content/sets' 14 sets; CI run 48252153529 on ec78c5bf green, linux and windows.
- content_dir: unchanged code; it already refuses a set whose folder is absent, which it now is for a deleted set (comment says so).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: amend D-4YGMDV6C6WHJW46H's Consequences with: "A run of mork-content compiles every set in content/sets, never some, and leaves its output root holding, of its own folders, those sets alone: it removes each folder there carrying its marker whose set it did not compile, and never touches a folder without the marker (tools/content/src/lib.rs#compile_sets), as build.sh leaves its variant's folder holding that build's files alone. So a deleted or renamed set neither ships in a bundle nor answers content_dir." Add tools/content/src/lib.rs#compile_sets to its refs.
- [x] perf: no runtime surface; the pruning is one read_dir of the content root a content.sh run, which compiled and validated 14 sets in 0.4 s warm on rob1. Nothing that runs on the reference machine changed, so no deploy measurement. Nothing is left undone and no gaps remain.
- [x] decision: amend D-PWALBU6IOERJVPIA's Decision, third point, with: "The content root, which a bundle also ships whole, is held to the same rule by mork-content: a run leaves it holding the sets it compiled (D-4YGMDV6C6WHJW46H); a folder there without its marker is not its own and ships as it is." Add scripts/content.sh to its refs.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 harvested: D-4YGM and D-PWAL amended. perf: no runtime surface; the pruning is one read_dir of the content root a content.sh run, which compiled and validated 14 sets in 0.4 s warm on rob1. Nothing that runs on the reference machine changed, so no deploy measurement. Nothing is left undone and no gaps remain.
- 2026-12-09 phase execute → finalize
