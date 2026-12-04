---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - mise run doctor lists every prerequisite with present/missing, why it is needed and how to get it, and exits nonzero if any is missing
  - mise run setup installs everything installable without root (mise tools, Rust targets), prints what needs the owner (system packages) and ends by running doctor
  - The prerequisites are one data file the tasks read, so adding one is a line, not code
---

# task/dev-env-doctor

## Purpose
Let any checkout tell what its machine lacks and install what can be installed without root, before the toolchains are final. Part of the repo foundation (B-2J4566HC3KNGT5M5).

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- `mise run doctor` on this machine lists 16 prerequisites with why and fix; 15 ok, clang MISSING (the mise shim exists but no clang is installed); exits 1.
- `mise run setup` runs `mise install`, prints `sudo apt install clang`, runs doctor, exits with its status; a second run gives the same output.
- Version checks verified by hand: `cbindgen==0.28.0` gives WRONG VERSION, `zig>=9.0` gives WRONG VERSION, `cbindgen==0.27.0` ok.
- shellcheck 0.11.0 reports nothing on the three scripts.
- Adding a prerequisite is one line of `mise-tasks/prerequisites.tsv`.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-04 root mise.toml pins Rust (with the windows-gnu target) and zig; doctor and setup tasks read mise-tasks/prerequisites.tsv
