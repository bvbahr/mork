---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - drive coder (agent)
created: 2026-12-09
success_criteria:
  - 'prune-builds.sh''s lookup stays the one judgement of absence and proves it positively: at the nearest ancestor a lookup finds that is a folder, the next component toward the path is absent only when that folder''s listing (ls) can be read and does not name it, whether or not the folder can be searched; a listing that fails, or one that names an entry no lookup finds, is unknown; an ancestor in the way is proof only when it is a regular file (-f), and anything else there is unknown'
  - 'task/prune-unknown''s cases hold: a relative path, a link leading nowhere and a folder that can be neither searched nor listed are unknown; a regular file in the way is absent; anything but there and absent is unknown to the callers. One is changed on purpose: a folder that cannot be searched but lists without the name now proves it absent (the Fable review''s S1)'
  - names with spaces, a leading -, glob characters, and an environment's QUOTING_STYLE are judged by their exact name
  - 'prune-builds-test.sh has a gone checkout behind a folder that can be searched but not listed (mode 100), and a live checkout named with a space behind one that can be listed but not searched (mode 400), whose name the listing has: both runs, under QUOTING_STYLE=shell-always, list both outputs unknown and --remove keeps them; a live checkout beside the mode-100 one stays live and unlisted; a record under a fifo is unknown; the modes are restored by the trap, and where a mode does not stop this user the case is left out with a stated reason; every earlier case still passes'
  - the new test fails against main's prune-builds.sh (negative control), and against the new one without --quoting-style=literal, and passes against the new one
  - shellcheck as check.sh runs it passes on both scripts, and ci.yml is green on task/prune-proof
---

# task/prune-proof

## Purpose
prune-builds removes a build output only on proof that its checkout's path is absent (D-KMHXC6H3SEWTS7QP). sh's tests are false on any error, so an entry that cannot be read under a searchable folder reads as absent today; this unit makes absence a positive proof from the folder's listing.

## Scope
In: scripts/prune-builds.sh (lookup and the header's absence rule), scripts/prune-builds-test.sh (the mode-100, mode-400 and fifo cases).
Out: the unmounted-filesystem limit (stays stated); whether the drive runs --remove unattended (B-Z2G566HU4QPTEJET).

## Context & constraints
- D-KMHXC6H3SEWTS7QP, and task/prune-unknown (`git log --grep prune-unknown`): relative path, dangling link and unsearchable folder are unknown; fail closed; lookup is the one judgement, at listing and again before rm. The unsearchable folder is narrowed here, on the lead's call: a listing that can be read and lacks the name proves it absent whether or not the folder can be searched, so only a folder that cannot be listed hides what is in it.
- The listing is `ls -a1 --quoting-style=literal --show-control-chars`, not a glob: a glob that cannot read its folder matches nothing, exactly as in an empty folder, so it cannot prove the listing was read; ls fails instead. Literal quoting and shown control characters make the output the names as they are, whatever QUOTING_STYLE says; -a lists . and .., which no listing can prove absent. The match is a quoted case pattern between newlines, so spaces, a leading - and glob characters are taken literally. GNU ls is already assumed (the script reads /proc, uses find -printf and numfmt).
- An entry the listing names but no lookup finds is made portably by a folder that can be listed but not searched (mode 400): ls names the entry while `-e` and `-L` on it fail. An I/O error or a dead mount is the same branch in the field.
- Root searches and lists every folder; the test probes each closed folder and leaves the case out with a note.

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
Done in execute: the lead merges and harvests.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Positive proof (bc81abe6, then the review round): lookup walks up as before; at the nearest ancestor that passes -d it answers absent only when `ls -a1 --quoting-style=literal --show-control-chars` lists it and the next component is not among the names, with no -x gate; a failing ls, or a name that is listed, is unknown. An ancestor that is not a folder is absent only by -f; anything else there (-e or -L) is unknown. Still the one function, called at listing and before rm.
- Earlier cases: the local run (`mise x -- scripts/prune-builds-test.sh`, exit 0) keeps rel, dangling link (link/checkout) and mode-000 (locked/live) unknown and the regular file in the way (file/checkout) dead.
- Odd names, by an ad-hoc harness of the extracted lookup under `QUOTING_STYLE=shell-always`: `d/-n a b/x` absent, `d/-n a c/x` absent, `d/-n a b` there, `d/*` and `d/-n a*/x` absent (glob characters literal), `rel/x` unknown; with d at mode 100, `d/zz` unknown and `d/-n a b/x` absent (its own folder lists).
- Mode 100: the local run's dry run lists `unknown a8bdffbaa910 … unlisted/gone cannot be looked up` and does not list unlisted/live; --remove keeps the folder.
- Mode 400 and the fifo, under QUOTING_STYLE=shell-always: the dry run lists `unknown 63b9a3d04162 … unsearched/live it cannot be looked up` and `unknown 0eb6fb885a29 … fifo/checkout cannot be looked up`; --remove keeps both. reopen opens all three closed folders, at the test's start and as the subshell's EXIT trap.
- Negative controls: main's prune-builds.sh under the new test exits 1: `dead a8bdffbaa910 … unlisted/gone` and `dead 0eb6fb885a29 … fifo/checkout`, both removed (main keeps the mode-400 case, by its -x gate). The new script without `--quoting-style=literal` exits 1: `dead 63b9a3d04162 … unsearched/live it`, removed.
- shellcheck -x --source-path=SCRIPTDIR on both scripts: clean.
- CI: ci.yml run 48265752171 on bc81abe6 green (linux: check with shellcheck, and test with its "prune builds" step; windows); the step printed no "left out" line, so the mode-000 and mode-100 cases both ran.
- CI after the review round: ci.yml run 48268972422 on 0fb125db (origin/main merged) green, linux and windows; the prune builds step printed no "left out" line, so the mode-000, mode-100 and mode-400 cases all ran.
- The named-but-unreadable branch is tested by the mode-400 case; an I/O error or a dead mount reaches the same branch.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: amend D-KMHXC6H3SEWTS7QP's Decision, first bullet, to: "A build output is removed only when its own record proves its checkout gone: the record's path keys the folder, and that path is absent. Absent is proved, never inferred from a test that failed: the nearest ancestor of the path that a lookup finds is a regular file, or a folder whose listing can be read and does not name the next component toward the path. Behind a folder that cannot be listed or a link that leads nowhere, under a name a listing has but no lookup finds, for a path that is not absolute, and whenever the lookup itself fails, the path is unknown. The judgement is made in one place, prune-builds.sh's lookup, when the folder is listed and again before it is removed." Add to its Consequences: "A listing on a filesystem that folds case or normalizes names may spell a name otherwise than the record, which then reads as absent: a stated limit, as the build host has none."
- [x] perf: lookup now forks basename and ls besides dirname: 100 calls on a gone worktree's path took 0.34 to 0.38 s on rob1 (load about 10), against 0.13 s for main's; at most two calls per recorded folder, negligible beside du measuring each listed one.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 harvested: D-KMHX's first bullet amended and a case-folding limit added to its Consequences. perf: lookup forks basename and ls besides dirname, 0.34 to 0.38 s per 100 calls on rob1 against 0.13 s, at most two calls per recorded folder
- 2026-12-09 phase execute → finalize
