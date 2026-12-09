---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - the Luau analyzer's store key names the source folder it is built from (dep_dir luau's identity), so a change to the pin's paths alone does not reuse an earlier analyzer
  - one key rule across the third-party store's writers (vendor.sh, embed.sh, ui-analyze.sh)
  - CI green
---

# task/analyzer-key

## Purpose
The third-party store keys what is built from a pinned dependency by the same thing its sources' folder is keyed by, so a warm host and a cold one cannot disagree.

## Scope
In: scripts/env.sh (dep_identity), the analyzer's key in scripts/ui-analyze.sh, the pins build.sh hands vendor.sh, their comments.
Out: CI's outer cache key (it already hashes client/deps.pin); the store's layout.

## Context & constraints
The store's rule (scripts/env.sh): each folder is named by a key of everything it was made from, and is never changed. dep_dir names a dependency's folder by commit and, when the pin names paths, by their key (L-HSRKGEAM5EU2C7AR).

Findings:
- ui-analyze.sh keyed the analyzer on `dep_pin luau` alone: the gap.
- vendor.sh has no gap in effect: its key carries the sources' paths with the store spelled `<store>`, so `deps/<name>-<commit>-<paths key>/…` is in it. But build.sh's <pin> argument was the bare commit, so the key named the sources by the commit only through an incidental part (the source paths), and `vendor.sh font` (intel-one-mono, the one pin with paths) compiles a file of the embed store, whose key is the file's bytes.
- embed.sh keys on the file's name and bytes: content-keyed, nothing to change.
The one rule now: what is built from a dependency's sources names them in its key by `dep_identity <name>` (the folder's name in the store, checkout-independent), never by the commit alone; dep_dir is built on it.

### Origin
Promoted from backlog: B-BDVKRZ4LN3FNCF6B Key the Luau analyzer on its source folder's identity, not the commit alone

### Why
scripts/ui-analyze.sh builds the Luau analyzer from `dep_dir luau`, whose folder is keyed by the pin's commit and its selected paths (scripts/env.sh#dep_dir), but keys the analyzer's store folder on the commit alone (`dep_pin luau`) and takes a cache hit before it looks at the source. At one commit, a path selection that leaves out the analyzer's sources passes on a warm host and fails on a cold one: two keying rules for one input.

### Notes
- Overarching review 11, finding 1. Put the source folder's identity (the name `dep_dir luau` gives it, independent of the checkout) in the analyzer's description in place of the bare commit; check that changing only the pin's paths does not reuse the earlier analyzer. CI's outer cache key covers client/deps.pin, but the shared host store has no such guard.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
CI on task/analyzer-key, then the lead's review.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Analyzer key names the source folder: ui-analyze.sh's description carries `dep_identity luau` in place of `dep_pin luau`. A copy of env.sh and deps.pin with `VM/src` added to the luau pin gives `luau-3d91c9d…394` before and `luau-3d91c9d…394-4372c857994f1762` after, the same name dep_dir gives the folder, so the analyzer's key changes with the paths alone.
- One key rule: env.sh states it beside dep_identity; dep_dir is built on dep_identity; ui-analyze.sh and every vendor.sh pin in build.sh (luau, dcimgui, tlsf, intel-one-mono) pass dep_identity; embed.sh is keyed on the file's bytes. `rg dep_pin scripts` finds it only inside env.sh. shellcheck -x clean on env.sh, ui-analyze.sh, build.sh, vendor.sh.
- CI green: run 48231153963 on 4c83b888 (linux and windows jobs, check and test included).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning: an output of the third-party store built from a pinned dependency names its sources in its key by `dep_identity` (the folder's name in the store: commit plus the paths' key), never by the commit alone; a key that misses an input passes on a warm host and fails on a cold one (refs scripts/env.sh#dep_identity, scripts/ui-analyze.sh, scripts/build.sh)

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 phase execute → finalize
