---
created: 2026-12-16
---

# B-BAED2ZQYR2MREZIS A gate run lost its harness binary; the cause is not yet diagnosed

## Why
The Tick+BBR merge gate (2026-12-16) failed before any test ran: the suite's 'build linux' step ran, then scripts/env.sh:121 reported "/scratch/…/cargo/debug/mork-harness: No such file or directory". The failure is real and it stopped a game merge's gate (impaired-own-feel, U-VIYWOGN7IFPCROXO). The cause is not known. The tick-and-BBR coder's unexplained 'task failed' the same day is not shown to be the same failure.

An earlier version of this item blamed worktrees of one checkout sharing a build folder. That is not the configuration: `MORK_BUILD` is shared, but `MORK_OUT` is keyed by the checkout path (scripts/env.sh) and `CARGO_TARGET_DIR` derives from it, and the suite exports the built harness's absolute path for later calls (scripts/test.sh). A missing binary does not show which process removed it, or that another worktree resolved the same path.

## Done-when
- The cause of the missing `mork-harness` is identified from evidence: both runs' checkout roots, resolved `MORK_OUT`, Cargo target dir, harness path and checkout record, and the process that wrote or removed the binary.
- The failure is reproduced beside a worktree build before any fix is chosen.
- A concurrent build cannot invalidate a gate run, by whatever fix the diagnosis shows is needed (no further per-worktree folder is presumed).

## Notes
Pull rule: this takes the harness slot only when it blocks a game merge again, or main's CI shows it.
