---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - drive coder (agent)
created: 2026-12-09
success_criteria:
  - 'prune-builds.sh judges a checkout path absent in one function, lookup, used both to classify a folder and to re-check it before rm: absent only when the nearest existing ancestor is a searchable folder or a file; behind an unsearchable folder or a link that leads nowhere, for a path that is not absolute, and when the lookup fails, unknown; its callers take anything but there and absent as unknown'
  - 'prune-builds-test.sh has a live checkout behind a mode-000 folder: both runs list its output unknown, --remove keeps it, and the mode is restored by a trap, on a signal too; where mode 000 does not stop the search the case is left out with a stated reason. It also holds a record under a file (dead, removed) and one under a link that leads nowhere (unknown, kept)'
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
- Root, or a user with a capability to override it, searches every folder, so mode 000 cannot make the case there; the test probes that and leaves the case out with a note. The proof of the mode-000 case rests on CI's runners not being such a user, and nothing holds that but this note: a runner turned root would drop the case with a green run.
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
Done in execute: the lead merges and harvests.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- One judgement (7d3d7d39): `lookup` in scripts/prune-builds.sh prints there, absent or unknown; the classification and the re-check before rm both call it, and nothing else tests a checkout path. Hand check on rob1: a path under a searchable folder, under a missing folder and under a file reads absent; under a mode-000 folder, directly or two levels down, unknown; `/` there.
- Mode-000 case (7d3d7d39): `mise x -- scripts/prune-builds-test.sh` on rob1 (agent1, not root) exits 0; the locked checkout's output is among the four unknown in both runs and still there after --remove; the folder reads mode 700 after the run (the trap restored it).
- Negative control: the new test against origin/main's prune-builds.sh exits 1, listing the locked live checkout's output `dead`, "2 dead folders; 3 unknown" in both runs, and "a removing run removed …/build/e998595ff7a9", the live checkout's output; against 7d3d7d39's it exits 0.
- Review fixes (M1, M2, S1–S5, N2, N3, widths): the round-2 test on rob1 exits 0, listing under-file dead and removed, under-link and locked unknown and kept, "2 dead folders; 5 unknown"; the locked folder reads 700 after. Negative controls with the round-2 test: origin/main's script exits 1 (under-link and locked listed dead and removed); 7d3d7d39's exits 1 (under-link listed dead and removed: M2). Hand checks of lookup: a relative path reads unknown; with dirname made to fail under set -e, unknown (M1). shellcheck with check.sh's flags exits 0; no added line reaches 100 columns.
- CI, round 2: ci.yml run 48258826595 on 0b18b5f0 (8821823a merged with origin/main), green; its "prune builds" step ran the mode-000 case (no "left out" note in the log).
- shellcheck: `shellcheck -x --source-path=SCRIPTDIR` (check.sh's flags) on both scripts exits 0.
- CI: ci.yml run 48256598310 on 7d3d7d39, green (linux check and test, windows); its "prune builds" step ran the mode-000 case (no root note in the log).
- Header: the unmounted-filesystem case stays a stated limit, with the absence rule stated beside it.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: amend D-KMHXC6H3SEWTS7QP's Decision, first bullet, to: "A build output is removed only when its own record proves its checkout gone: the record's path keys the folder, and that path is absent. Absent means the nearest existing ancestor of the path is a folder that can be searched, or a file; behind a folder that cannot be searched or a link that leads nowhere, for a path that is not absolute, and whenever the lookup itself fails, the path is unknown. The judgement is made in one place, prune-builds.sh's lookup, when the folder is listed and again before it is removed." Add to its Consequences: "A checkout on a filesystem that is not mounted still reads as gone: a stated limit, as nothing tells it from a removed one; the build host mounts none." Add ref scripts/prune-builds.sh#lookup.
- [x] perf: lookup costs about 2 ms a call on rob1 (a subshell per call and a forked dirname per ancestor step: 100 calls on a gone worktree's path took 0.21 s, against 2 ms for the old `-e`/`-L` test); at most two calls per recorded folder, negligible beside du measuring each listed one.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 harvested: D-KMHX amended (absence rule, the unmounted limit, ref lookup); the prune-builds owner sheet's context now names one exception. perf: lookup about 2 ms a call, at most two per folder, negligible beside du
- 2026-12-09 phase execute → finalize
