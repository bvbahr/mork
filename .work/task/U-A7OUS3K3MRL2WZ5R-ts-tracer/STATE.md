---
phase: execute
parent: U-JR35TPL2BSYVAEPD
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - tools/content/evaluate.mjs evaluates the given sets, one Worker each, with DESIGN.md section 3's denials and refusals, text and JSON imports, JSON-unrepresentable values refused, the Node version check and test sets at their virtual location; tools/content/tests/purity.rs fails a set per denial and refusal in one run (PLAN.md Children 1)
  - mork-content is mork-content <out> with compile_sets and compile as DESIGN.md section 1 gives them; an evaluator failure places nothing, a set failing in its Worker is handled as a set failing validation, both tested in sets.rs; it still compiles the remaining .jsonnet sets and refuses a name in both languages
  - The test set, its six overlays and the libraries PLAN.md lists are TypeScript, and the seven compiled folders are byte-identical (diff -r) to the .jsonnet output at the branch's base
  - tools/content's tests run on TypeScript overlays; overlay.rs holds a case per rule of DESIGN.md section 2
  - mise.toml pins typescript; content/tsconfig.json, package.json and lib/text.d.ts are in place; mise run check runs the content typecheck, the negative check on tools/content/impure and the evaluator's JavaScript typecheck, within its budget
  - Evidence holds the evaluator's wall time (seven sets, 45 Workers), tools/content's test time and the host's load; mise run check, the suite and CI on linux and windows pass
---

# task/ts-tracer

## Purpose
The TypeScript content path end to end on the test set and its six overlays, reviewed and run in CI before task/ts-port builds on it; slice/ts-content PLAN.md, Children 1, holds the full criteria.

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
