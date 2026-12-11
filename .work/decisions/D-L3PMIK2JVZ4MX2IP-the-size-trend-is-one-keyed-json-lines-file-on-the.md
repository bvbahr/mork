---
status: accepted
date: 2026-12-11
read_if:
  - reading or bisecting the bundle's or results archive's size
  - changing what mise run sizes records or where
refs:
  - scripts/sizes.sh
  - tools/harness/src/sizes.rs
  - AGENTS.md
---

# D-L3PMIK2JVZ4MX2IP The size trend is one keyed JSON-lines file on the shelf, one writer, a line per merge commit read by ancestry

## Context
The owner set no budget on the archives' sizes but asked for their trend per merge to main, as structured data on the shelf, so a growth can be bisected and traced after the fact (D-KYQJMLQT7PWN4AUQ).

## Decision
One JSON-lines file on the shelf, keyed: a bundle by commit, a results archive by commit, host and trials. Only the harness's Rust writer appends to it, under a lock (D-SW75FPCZYXXXX77O). The lead records each merge commit's bundle before anything else is committed. The packed archive is built and measured rather than the tree, as the build is the cost and the packed size the owner's figure; debug info is kept apart, being most of the bundle. A line names its commit, not its branch, and is not refused off main, since asking the recording clone's `main` is wrong in a worktree or an unfetched clone; a reader keeps main's lines by ancestry, and of two lines of one key (two clones merged by union) the first.

## Why
TODO: why this option beat the alternatives, naming the alternatives.

## Consequences
Bisecting a growth reads the file, not the builds. A commit off main can be recorded for a bisect's midpoint without polluting main's trend. A merge costs about 25 to 50 s more on the build host.
