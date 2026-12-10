---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - prune-builds removes (with --remove) a build folder that has no checkout record when no path whose key is its name exists, and lists it as dead without --remove
  - A folder whose checkout exists, or whose origin cannot be proven absent, is kept, as now; a test in the suite covers dead, live and unknown keyless folders
  - mise run check and the suite's steps that cover prune-builds pass; CI green
---

# task/prune-keyless

## Purpose
prune-builds proves a build folder with no checkout record dead when its checkout is gone, so dead folders made by bare cargo runs are pruned

## Scope
In: prune-builds.sh judges a folder with no record by the checkout its build names (`built_from`); its test covers dead, live and unknown keyless folders; the comments, the mise task's description and AGENTS.md's setup line say so.
Out: writing the record from every way into MORK_BUILD (a mise env hook or a cargo wrapper); reading executables' debug information.

## Context & constraints
- D-KMHXC6H3SEWTS7QP: a folder is removed only when a path whose key is its name is proved absent by `lookup`; anything else is kept. The key, not where the path came from, is the proof, so a path read out of the build is judged exactly as a recorded one.
- A keyless folder is one cargo made bare under mise (`CARGO_TARGET_DIR` = `$MORK_OUT/cargo`), so its only contents are cargo's.
- Never `--remove` against the real share; dry runs only.

### Origin
Promoted from backlog: B-3K5I5CQLJCEBRXZW Build folders made without a script carry no checkout record, so prune-builds keeps them though their checkout is gone

### Why
prune-builds.sh removes a checkout's build folder only by its `checkout` record, which env.sh writes when a script runs. Five folders (7.6 GB, 2026-12-09) had none: their key was the sha of a worktree path that no longer existed, and their builds named that worktree, so they were dead but read as unknown and were kept. A worktree whose builds were all bare targeted `cargo test` runs into the shared target never runs a script, so it leaves no record.

### Notes
- Either every way into MORK_BUILD writes the record (a cargo config or wrapper the coders use), or prune-builds also proves a folder dead when the path whose key is its name is absent, which is the same proof of absence D-KMHX already makes for a recorded path.
- One unknown folder (6a06bd3cec67, 2.9 GB) names the main checkout inside it but is not its key; its origin is unknown and it is kept.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Review, then CI (linux and windows) on the branch tip; then the lead merges and amends D-KMHX (Harvest).

## Evidence
- How the key is matched: a keyless folder's candidates are the absolute paths its cargo dep-info (`*.d`) and library metadata (`*.rmeta`) name, and their ancestors; one that is absent or a checkout and whose `checkout_key` is the folder's name is its checkout, then judged by `lookup` as a record's path is. Worktree lists and past worktree paths were rejected as candidate sources: they cover one clone and miss removed worktrees, while the build names its own checkout. Cost on the build host: about 0.4 s per keyless folder (`LC_ALL=C` grep; existing non-checkout folders, the cargo home's thousands, are not keyed).
- Criterion 1 (dead keyless removed, listed in a dry run): the real share's twelve recorded folders, copied into a throwaway MORK_BUILD with only their `*.d` files and no record, and again with only their `libmork_*.rmeta`: each dry run lists the same 7 dead with the same paths as their records, and the 5 whose checkouts are there unlisted (live), 0 unknown. Bare cargo runs of a scratch workspace (`cargo test`, `cargo test -p a --lib` of a crate with a workspace dependency, `cargo check`), judged as keyless folders: unlisted with the workspace there, dead once it is moved away. Logs: /tmp/claude-1002/s/904752232464/scratchpad/U-Q4GLD5TD6B5DEI3W-evidence.out, /tmp/claude-1002/s/904752232464/scratchpad/U-Q4GLD5TD6B5DEI3W-cargo-judge.out.
- Criterion 2 (kept when not proven; test): prune-builds-test.sh adds keyless folders whose dep-info names a gone checkout (dead, removed), whose binary metadata names one (dead, removed), whose dep-info names a checkout that is there (live, kept), and whose dep-info names only a gone path of another key (unknown, kept), beside the existing keyless folder naming nothing (unknown, kept). Passes; with `built_from` disabled it fails ("a dry run named dead: …"). The stated limit, shown by the scratch workspace: `cargo test -p b --lib` of a crate with no workspace dependency, and a bin-only crate's tests, name the checkout only in executables' debug info and stay unknown; in mork that is `cargo test -p mork-harness` alone (or `--lib` of mork-test-support / mork-tool-support).
- Criterion 3: `mise run check` passed, 41 s of its 60 s; the suite's "prune builds" step (`scripts/prune-builds-test.sh` under mise) passes. CI pending.
- Real share, dry run with the change (2026-12-10): 7 dead folders, 50G; 0 unknown, as before the change: the five keyless folders of 2026-12-09 had already been removed by hand, so none remains to show.
- Merged to main as 8d107564 after main merged in (prune test and check 32 s); CI 48534583008 green on its rerun (74 of 105 s; the first try's linux job aborted on the join among seven, a known wall-clock flake, B-LCRKFUSRH743OFQ5). Lead's review of the script: the key match is the proof, unknown kept.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision (D-KMHXC6H3SEWTS7QP amended): amend D-KMHXC6H3SEWTS7QP: a folder with no record is judged by the path its build names (cargo dep-info or library metadata) whose key is the folder's name, by the same lookup; "no record" alone no longer makes a folder unknown, only no path of its key among those its build names
- [x] learning (L-F2KTXHF442YSOWH6): a bare `cargo test` names the workspace's path only in the metadata of the workspace libraries it compiles (`*.rmeta`) and in executables' debug info; its dep-info (`deps/*.d`) names workspace sources relative to the workspace root, and only a `cargo build`'s uplifted `<profile>/*.d` names them absolutely
- [x] backlog (B-U7SU63QMODFICWIE): a keyless folder built only by `cargo test -p mork-harness` (no workspace dependency) stays unknown; reading the test executables' DWARF comp_dir, or recording the checkout from mise's env, would close it if such folders turn up

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 prune-builds judges a keyless folder by the checkout its build names; test covers dead, live and unknown keyless folders
- 2026-12-10 phase execute → finalize
