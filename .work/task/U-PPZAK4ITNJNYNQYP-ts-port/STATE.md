---
phase: execute
parent: U-JR35TPL2BSYVAEPD
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - every set is content/sets/<name>.content.ts and every library a .ts; git ls-files '*.jsonnet' '*.libsonnet' is empty; rsjsonnet-front and rsjsonnet-lang are out of tools/content/Cargo.toml and Cargo.lock; mork-content compiles only .content.ts sets
  - 'DESIGN.md section 4''s comparison: every set compiled at the port''s base and tip in two worktrees into scratch roots, diff -r empty with the same set names, the commands in Evidence'
  - content edits of any branch merged into the slice branch before the port ends are carried (the playtest set excepted)
  - the four tools/fixtures/*.mjs files are typechecked in mise run check beside the evaluator, annotated where they call skelly untyped; the CI fixture cache is regenerated once
  - every place DESIGN.md section 5 lists is updated; the report lists every durable record naming a Jsonnet path, with its new path
  - the cold compile and cold build of mork-content timed at base and tip, median of five, load noted, in Evidence
  - mise run check and the suite pass, and the branch's CI passes on linux and windows
---

# task/ts-port

## Purpose
Port every remaining Jsonnet source to TypeScript and remove Jsonnet (slice PLAN.md Children 2)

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

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
