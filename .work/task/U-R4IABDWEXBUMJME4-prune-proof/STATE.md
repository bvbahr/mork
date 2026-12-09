---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - drive coder (agent)
created: 2026-12-09
success_criteria:
  - 'prune-builds.sh''s lookup stays the one judgement of absence and proves it positively: at the nearest ancestor that is a searchable folder, the next component toward the path is absent only when that folder''s listing (ls) can be read and does not name it; a listing that fails, or one that names an entry no lookup finds, is unknown'
  - 'task/prune-unknown''s cases hold: a relative path, a link leading nowhere and a folder that cannot be searched are unknown; a file in the way is absent; anything but there and absent is unknown to the callers'
  - 'names with spaces, a leading -, glob characters, and an environment''s QUOTING_STYLE are judged by their exact name'
  - 'prune-builds-test.sh has a gone checkout behind a folder that can be searched but not listed (mode 100): both runs list its output unknown and --remove keeps it; a live checkout beside it stays live and unlisted; the mode is restored by the trap, and where mode 100 does not stop a listing the case is left out with a stated reason; every earlier case still passes'
  - 'the new test fails against main''s prune-builds.sh (negative control) and passes against the new one'
  - 'shellcheck as check.sh runs it passes on both scripts, and ci.yml is green on task/prune-proof'
---

# task/prune-proof

## Purpose
prune-builds removes a build output only on proof that its checkout's path is absent (D-KMHXC6H3SEWTS7QP). sh's tests are false on any error, so an entry that cannot be read under a searchable folder reads as absent today; this unit makes absence a positive proof from the folder's listing.

## Scope
In: scripts/prune-builds.sh (lookup and the header's absence rule), scripts/prune-builds-test.sh (the mode-100 case).
Out: the unmounted-filesystem limit (stays stated); whether the drive runs --remove unattended (B-Z2G566HU4QPTEJET).

## Context & constraints
- D-KMHXC6H3SEWTS7QP, and task/prune-unknown (`git log --grep prune-unknown`): relative path, dangling link and unsearchable folder are unknown; fail closed; lookup is the one judgement, at listing and again before rm.
- The listing is `ls -a1 --quoting-style=literal --show-control-chars`, not a glob: a glob that cannot read its folder matches nothing, exactly as in an empty folder, so it cannot prove the listing was read; ls fails instead. Literal quoting and shown control characters make the output the names as they are, whatever QUOTING_STYLE says; -a lists . and .., which no listing can prove absent. The match is a quoted case pattern between newlines, so spaces, a leading - and glob characters are taken literally. GNU ls is already assumed (the script reads /proc, uses find -printf and numfmt).
- An entry the listing names but whose lookup fails needs a filesystem that returns errors (EIO, ESTALE: a faulty device, a dead NFS mount, FUSE); no portable way makes one in a test, so that branch is covered by reading, not by the test.
- Mode 100 does not stop root's listing; the test probes and leaves the case out with a note, as it does for mode 000.

### Origin
Promoted from backlog: B-OEN3T3IUT2PGAZC3 prune-builds takes a lookup that failed as proof its checkout is gone

### Why
D-KMHXC6H3SEWTS7QP keeps an output whenever the lookup itself fails, but `lookup` (scripts/prune-builds.sh) judges by `[ -e ]`, `[ -L ]` and `[ -d ]`, which are false on any error: an entry that cannot be read (an I/O error, a dead mount) under a searchable folder reads as absent, and `--remove` removes its output.

### Notes
- From overarching review 18. sh's test cannot tell why it failed, so prove absence positively: at the nearest ancestor that is a searchable folder, the next component is absent only when the folder's listing can be read and does not name it; a listing that fails, or names an entry that cannot be looked up, is unknown.
- prune-builds-test.sh: such a path is listed unknown and survives `--remove`.
- Land before any unattended `--remove` (B-Z2G566HU4QPTEJET).


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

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
