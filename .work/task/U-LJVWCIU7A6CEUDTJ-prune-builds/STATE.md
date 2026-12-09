---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - agent
created: 2026-12-09
success_criteria:
  - '`mise run prune-builds` lists, without removing anything, every hash-named folder under MORK_BUILD that no worktree of any clone building there names, with its size and the checkout it recorded; `--remove` removes exactly those'
  - The clones are found from what the checkouts record under MORK_BUILD as they run, never from paths written in a file of the repo
  - A folder whose name is not a checkout key (third-party, reference, cargo and the like) and a folder a running process uses are never listed or removed
  - The rule naming a checkout's folder is one function of env.sh, which the build and the prune both call, and a test pins mise.toml's MORK_OUT to it
  - A test in the suite proves each of the above on a throwaway MORK_BUILD with fake clones, and CI passes on the branch
  - A dry run against the real MORK_BUILD on the build host is recorded as evidence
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
- Several clones share MORK_BUILD (mork and mork2 on rob1); a clone is known only by a checkout of it having recorded
  itself, so no host path is written in the repo.
- A folder is a checkout's when its name is twelve hex digits (env.sh's checkout key); every other folder is
  someone else's and stays.
- Default dry run; a folder in use by a process (cwd, executable, open file or mapping) is kept whatever the lists say.

### Origin
Promoted from backlog: B-DFUUNZESXUD6OKLB Build outputs of removed checkouts are pruned, not left to fill the build host

### Why
Each checkout builds into its own folder under MORK_BUILD, named by a hash of its path (scripts/env.sh), 0.5 to 6 GB each. Removing a worktree leaves that folder, and on 2026-12-09 87 GB of them filled rob1's root: commits and merges failed with "out of diskspace" until the lead removed the outputs of deleted checkouts by hand (24 GB).

### Notes
- A checkout's output is dead when no clone's `git worktree list` names its path and the folder is not one a caller named (deploy's reference, third-party). A mise task (e.g. `mise run prune-builds`) could list and remove those; the drive's census would run it.
- Several clones share MORK_BUILD (mork and mork2), so the check must read every clone's worktree list, not one.


## Next
Lead's review. Before the first --remove on rob1, mork2 must have run a script with this change, or its main checkout's output (6a06bd3cec67) reads as dead

## Evidence
- Criterion 1 (lists, --remove removes exactly those): `scripts/prune-builds.sh`, `mise-tasks/prune-builds`;
  prune-builds-test.sh's dry run names exactly the outputs of a removed worktree, a prunable one and an unrecorded gone
  checkout and changes nothing in MORK_BUILD; its `--remove` run removes those three and every other folder stays.
- Criterion 2 (clones from records): env.sh writes `checkout` in a checkout's own folder (renamed into place, never into a
  folder a run was pointed at); the prune reads this checkout's clone and every recorded checkout's. The test finds clone b
  only through its worktree's record, and checks the record is written in the checkout's folder, not made, and not
  written into a folder given as MORK_OUT. No path is named in the repo.
- Criterion 3 (never listed or removed): the test keeps third-party/deps, reference, cargo, U-HHY4JEQIQJ7DFSUV, an
  11-hex folder, a key-named symbolic link (and its target), and a dead folder a `sleep` works in (`in use …, kept`).
- Criterion 4 (one key rule): env.sh's `checkout_key` and `is_checkout_key`; `out` and the prune call them; the test fails
  when mise.toml's MORK_OUT is not `$MORK_BUILD/$(checkout_key "$here")`.
- Criterion 5: local targeted run of prune-builds-test.sh passes in 1.4 s; negative controls, each mutation caught: no
  in-use check, prunable worktrees counted live, no symlinked-record match, no key-name filter, symbolic links followed,
  records ignored, removal on a dry run; in env.sh: record without the own-folder guard, record not put in place, an
  11-digit key. CI: below.
- Criterion 6, dry run on rob1 (`mise run prune-builds`, 0.8 s): clone /home/agent1/devel/mork/.git, 21 worktrees; 14
  dead folders, 37G: 0380d116c6f9 753M, 08f5d263aaef 3.8G, 09e40fc5f7d5 1004M, 10c22c30a3a6 616K, 1976abacfb39 4.0G,
  37d96fe78e18 1.9G, 489aca8e6e07 4.7G, 6a06bd3cec67 2.9G, b9dd48c38e3f 3.5G, c5168826dc2c 6.4G, d805a1077c51 559M,
  db4833954864 4.8G, e4be0750d665 337M, ee1da845650c 2.6G, all without a record. Checked by hand against mork2's
  worktree metadata: 13 are worktrees whose folders are gone (prunable in mork2, so dead either way); 6a06bd3cec67 is
  mork2's main checkout, live, read as dead only because no mork2 checkout has recorded itself yet.
- CI run 48240515435 on 65c479c1: green (linux check and test, windows)

## Harvest
- [ ] backlog: B-TTBUOXWQ435L7A4S (Prune MORK_BUILD) overlaps this unit: its "folders of checkouts that are gone" part is done here; narrow it to the third-party store's unnamed keys, killed builds' `<key>.XXXXXX` folders and the folders O2 orphaned
- [ ] backlog: the drive's census runs `mise run prune-builds` (dry) and removes with `--remove` once every clone building in MORK_BUILD is read
- [ ] learning: a clone's worktrees whose folders were deleted without `git worktree remove` stay in its list as prunable until `git worktree prune`; mork2 holds 19 such entries, which a reader of `git worktree list` must skip
- [ ] perf: the prune's dry run takes 0.8 s over 37 GB on rob1 (du over cached metadata); the suite gains the prune-builds step, 1.4 s locally, within its budget; no gap left

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
