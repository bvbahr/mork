---
status: accepted
importance: structural
date: 2026-12-11
read_if:
  - reading or bisecting the bundle's or results archive's size
  - changing what mise run sizes records or where
refs:
  - scripts/sizes.sh
  - tools/harness/src/sizes.rs
  - AGENTS.md
---

# D-L3PMIK2JVZ4MX2IP The size trend is one keyed JSON-lines file on the shelf, one writer, a line per code merge commit read by ancestry

## Context
The owner set no budget on the archives' sizes but asked for their trend per merge to main, as structured data on the shelf, so a growth can be bisected and traced after the fact (D-KYQJMLQT7PWN4AUQ).

## Decision
One JSON-lines file on the shelf, keyed: a bundle by commit, a results archive by commit, host and trials. Only the harness's Rust writer appends to it, under a lock (D-SW75FPCZYXXXX77O). `integrate` records each code merge's bundle (not a records-only `.work/` merge's) at the commit of its log line, whose code is the merge's: the line's builds take minutes, and the other leads wait for the log. The packed archive is built and measured, with debug info kept apart. A line names its commit, not its branch, and is not refused off main; a reader keeps main's lines by ancestry, and of two lines of one key (two clones merged by union) the first.

## Why
- One appended file over a file per commit or a database: one read answers a bisect, git on the shelf keeps its history, and a line per key keeps a rerun from adding noise.
- Packing the real archive over summing the tree: the build is most of the cost anyway, and the packed size is the figure the owner asked about; debug info is about three quarters of the bundle, so a growth is traced only if it stands apart.
- Recording off main allowed, read by ancestry, over refusing a commit not on main: whether a commit is main's is asked of the recording clone's `main`, which is wrong in a worktree or an unfetched clone, while the history answers it any time later.

## Consequences
Bisecting a growth reads the file, not the builds. A commit off main can be recorded for a bisect's midpoint without polluting main's trend. A code merge costs about 25 to 50 s more on the build host.
