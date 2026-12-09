---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - drive coder (agent)
created: 2026-12-09
success_criteria:
  - 'prune-builds.sh judges a checkout path absent in one function, lookup, used both to classify a folder and to re-check it before rm: absent only when the nearest existing ancestor is a searchable folder or no folder, unknown otherwise'
  - 'prune-builds-test.sh, run as a non-root user, has a live checkout behind a mode-000 folder: both runs list its output unknown, --remove keeps it, and the mode is restored by a trap; as root the case is left out with a stated reason'
  - the new test fails against the old prune-builds.sh (negative control) and passes against the new one
  - shellcheck as check.sh runs it passes on both scripts, and the CI workflow (ci.yml) is green on task/prune-unknown
  - the header keeps the unmounted-filesystem limit as a stated limit and states the absence rule beside it
---

# task/prune-unknown

## Purpose
prune-builds removes a build output only on proof that its checkout's path is absent (D-KMHXC6H3SEWTS7QP). A path behind a folder that cannot be searched reads as absent today, so a live checkout's output could be removed; this unit makes such a path unknown.

## Scope
In: scripts/prune-builds.sh (the absence judgement, at classification and before rm, and its header), scripts/prune-builds-test.sh (the mode-000 case).
Out: the unmounted-filesystem limit (stays stated); whether the drive runs --remove unattended (B-Z2G566HU4QPTEJET, the owner's call).

## Context & constraints
- D-KMHXC6H3SEWTS7QP: removed only on proof; anything else unknown, listed with its size, kept.
- Root searches every folder, so mode 000 cannot make the case as root; CI's runners are not root.
- stop_on_exit (env.sh) owns the test's EXIT trap; the mode is restored by a trap of a subshell's own.

### Origin
Promoted from backlog: B-COWKOPXJINU4EH3R prune-builds keeps an output whose checkout's path cannot be looked up

### Why
D-KMHXC6H3SEWTS7QP removes a build output only on proof that its checkout's path is absent. `-e` and `-L` (scripts/prune-builds.sh) are also false when a parent cannot be searched, so such a live checkout's output reads as dead and `--remove` removes it.

### Notes
From overarching review 15.
- Absent means the nearest existing ancestor is a searchable directory, or is not a directory. Anything else is unknown, at classification and at the re-check before rm.
- prune-builds-test.sh gains the case of a parent with mode 000: listed unknown, kept under --remove.
- It cannot arise on rob1 today (every checkout is the same user's); it lands before any unattended --remove (B-Z2G566HU4QPTEJET).
- The header's limit on unmounted filesystems is the same class and stays a stated limit.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Push task/prune-unknown and run ci.yml on it.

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
