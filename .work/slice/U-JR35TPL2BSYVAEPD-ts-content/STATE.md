---
phase: initialize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - No Jsonnet source or library is left in the repository and no Jsonnet evaluator in any build (rsjsonnet out of Cargo.lock)
  - Every content set compiles from TypeScript to JSON whose values match what the Jsonnet sources compiled to before the move, set by set (a comparison run at the last Jsonnet commit)
  - An overlay still states only what it changes, and is refused when it names a key the set it overlays lacks or adds one that set has (tests)
  - Content modules are pure, per skelly's ADR 0011 rules (no clock, environment, file system or network; erasable syntax only; one typecheck over all of them), enforced by the compile and a typecheck in mise run check
  - mise run check, the suite and branch CI pass on Linux and Windows, and a cold content compile is timed before and after
---

# slice/ts-content

## Purpose
Mork's content is designed and built in TypeScript and compiled to the same JSON the game reads, with Jsonnet gone (the owner, 2026-12-11; D-WCWESEXMPEBP7WGG), following skelly's move (its ADR 0011, roobie/skelly#2552).

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
Design first, by a worker: how skelly compiles TypeScript content (its tools/content/evaluate.mjs, canonical.mjs, the lint profile and the library pairs; ADR 0011 and PR 2552) maps onto mork's Rust content tool (tools/content, rsjsonnet today; it validates through the core's types and places sets), the overlay rules of D-4YGMDV6C6WHJW46H in TypeScript, and whether to port all 67 sources at once or in steps. The design supersedes D-4YGMDV6C6WHJW46H. Starts at the next free worker slot.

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
- 2026-12-11 initialized
