---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - agent
created: 2026-12-09
success_criteria:
  - '`mise run prune-builds` lists, without removing anything, every hash-named folder under MORK_BUILD whose record names a checkout path that is gone, with its size and that path, and lists as unknown, with its size, every one whose record does not prove that; `--remove` removes exactly the dead ones and never an unknown one'
  - 'A folder is judged by its own record alone: no clone, worktree list or host path is read, and none is written in the repo'
  - A folder whose name is not a checkout key (third-party, reference, cargo and the like) and a folder a running process uses are never listed or removed
  - The rule naming a checkout's folder is one function of env.sh, which the build and the prune both call, and a test pins mise.toml's MORK_OUT to it
  - A test in the suite proves each of the above on a throwaway MORK_BUILD with made-up checkouts, and CI passes on the branch
  - A dry run (never --remove) against the real MORK_BUILD on the build host is recorded as evidence
---

# task/prune-builds

## Purpose
Removing a worktree leaves its build output behind under MORK_BUILD; nothing pruned them, and on 2026-12-09 they filled
the build host. One task lists those outputs and, asked to, removes them.

## Scope
In: a mise task and its script; each checkout recording its path in its own folder; env.sh's checkout key as one
function; a script test in the suite.
Out: pruning inside the third-party store (B-TTBUOXWQ435L7A4S's other parts); running the prune on a schedule.

## Context & constraints
- Several clones share MORK_BUILD (mork and mork2 on rob1) and cannot all be known, so no worktree list proves a folder
  dead: each folder is judged by the record its checkout writes in it, and no host path is written in the repo.
- A folder is a checkout's when its name is twelve hex digits (env.sh's checkout key); every other folder is
  someone else's and stays.
- Default dry run; a folder in use by a process (cwd, executable, open file or mapping) is kept whatever its record says.

### Origin
Promoted from backlog: B-DFUUNZESXUD6OKLB Build outputs of removed checkouts are pruned, not left to fill the build host

### Why
Each checkout builds into its own folder under MORK_BUILD, named by a hash of its path (scripts/env.sh), 0.5 to 6 GB each. Removing a worktree leaves that folder, and on 2026-12-09 87 GB of them filled rob1's root: commits and merges failed with "out of diskspace" until the lead removed the outputs of deleted checkouts by hand (24 GB).

### Notes
- A checkout's output is dead when no clone's `git worktree list` names its path and the folder is not one a caller named (deploy's reference, third-party). A mise task (e.g. `mise run prune-builds`) could list and remove those; the drive's census would run it.
- Several clones share MORK_BUILD (mork and mork2), so the check must read every clone's worktree list, not one.


## Next
Lead's review of the reworked rule (Fable review M1-M3, S1-S4, N1-N2); CI below.

## Evidence
- Criterion 1 (dead listed and removed, unknown listed and kept): `scripts/prune-builds.sh`, `mise-tasks/prune-builds`.
  prune-builds-test.sh's dry run names dead exactly the recorded output whose path is gone, with that path; names
  unknown exactly the unrecorded one, the one whose record names another gone path (key mismatch) and the one whose
  recorded path is there but is no checkout; leaves the live recorded one unlisted; prints nothing else, sums
  `1 dead folders, …; 3 unknown, …, kept`, and changes nothing in MORK_BUILD. Its `--remove` run removes the dead one
  alone; the unknown, live and other folders all stay. The path is tested again just before `rm -rf`.
- Criterion 2 (own record alone): no git, clone or worktree list is read by the prune or its test. env.sh writes
  `checkout` in a checkout's own folder, renamed into place, rewrites one naming another path, and never makes the folder
  or writes into one given as MORK_OUT; the test checks all four.
- Criterion 3 (never listed or removed): the test keeps third-party/deps, reference, cargo, U-HHY4JEQIQJ7DFSUV, an
  11-hex folder, a key-named symbolic link (and its target), and a dead folder a `sleep` works in (`in use …, kept`).
- Criterion 4 (one key rule): env.sh's `checkout_key` and `is_checkout_key`; `out`, the record and the prune call them;
  the test fails when mise.toml's MORK_OUT is not `$build_root/$(checkout_key "$here")`; mise.toml's comment names it.
- Criterion 5: local targeted run of prune-builds-test.sh passes in 0.7 s. Negative controls, each caught: no in-use
  check, no key-mismatch check, a path without a checkout taken as live, an unrecorded folder taken as dead, no key-name
  filter, symbolic links followed, removal on a dry run, unknown folders removed; in env.sh: record without the
  own-folder guard, record not put in place, a wrong record not rewritten, an 11-digit key. CI: below.
- Criterion 6, dry run only on rob1 after the rework (`mise run prune-builds`, 1.7 s): `0 dead folders, 0; 11 unknown,
  27G, kept`: 110e7de7b286 14G, 15a0f2ac7d50 1.5G, 24eaee0a6630 1.7G, 25fbce09715c 956M, 634d91c2419d 2.6G,
  6a06bd3cec67 2.9G, c74bac6cbfa4 1.6G, d49b0b961c65 89M, f27bccfe22bd 846M, f54591c7b5d2 294M, f5811d36124d 846M, all
  without a record yet. 11, not the 14 or more expected: the 14 folders the first dry run listed had been removed from
  MORK_BUILD in between (not by this unit). This worktree's own folder, recorded, is live and unlisted.
- Superseded: the first rule (dead when no known clone's worktree list names it), CI run 48240515435 on 65c479c1, green.
- CI run 48242878309 on f38095b3 (the reworked rule, origin/main merged): green (linux check and test, windows)

## Harvest
- [x] backlog: B-TTBUOXWQ435L7A4S's Notes: Remove store keys no pin names, <key>.XXXXXX folders a killed build left in the store, and, in the checkouts' folders that remain, the deps, <variant>/vendor and luau-analyze folders that O2 orphaned. Folders of checkouts that are gone are prune-builds' (scripts/prune-builds.sh).
- [x] backlog: AGENTS.md's Drive gains a line: the drive runs mise run prune-builds after each merge's worktree removal and reports the unknown folders with their sizes; whether it passes --remove itself is the owner's call
- [x] decision: a build output is removed only when its own record proves its checkout gone (the record's path keys the folder and is absent); the clones sharing MORK_BUILD cannot be enumerated, so no worktree list proves a folder dead; anything else is listed as unknown and kept. read_if: you change what prune-builds removes, or what env.sh records. refs: scripts/prune-builds.sh, scripts/env.sh#checkout_key
- [x] perf: the prune's dry run takes 1.7 s over 27 GB in 11 folders on rob1 (du over each listed folder); the suite gains the prune-builds step, 0.7 s locally, within its budget; no gap left

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 harvested: B-TTBU note; decision D-KMHXC6H3SEWTS7QP; backlog B-Z2G566HU4QPTEJET (needs owner: drive-calls/2026-12-09-prune-builds); perf: dry run 1.7 s over 27 GB in 11 folders on rob1; the suite's prune-builds step 0.7 s
- 2026-12-09 phase execute → finalize
