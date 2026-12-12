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
Run `mise run check` and the suite, take the timings, list main's content edits and the durable records.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Comparison (criterion 2). Base is 9d3e94b1, a worktree at `/scratch/agent1/mork/U-PPZAK4ITNJNYNQYP-wt-base`; its
  own `mork-content` (built with `cargo build -p mork-content` there) compiled every set:
  `mork-content /scratch/agent1/mork/U-PPZAK4ITNJNYNQYP-base` prints "compiled 43 content sets". The tip's
  `cargo run --quiet -p mork-content -- /scratch/agent1/mork/U-PPZAK4ITNJNYNQYP-tip` prints the same count.
  `diff -r /scratch/agent1/mork/U-PPZAK4ITNJNYNQYP-base /scratch/agent1/mork/U-PPZAK4ITNJNYNQYP-tip` is empty, exit 0
  (43 folders, 688 files, markers included). The tracer ported 7 sets before the base, so the same was run against
  1e56471e, the slice's last all-Jsonnet commit (`mork-content content/sets <root>` from its own worktree, 43
  sets): `diff -r` against the tip is empty too.
- Fixtures typecheck (criterion 4). `tools/fixtures/tsconfig.json` extends the content config and lists the four
  `.mjs` files; `scripts/check.sh#check_js` runs `tsc -p tools/fixtures` beside the evaluator's. The annotations change
  no behavior: `scripts/fixtures.sh` run at the base worktree and at the tip printed "183 low-level, 300
  orchestrated, 9 doll" both times, and `diff -r` of the two fixture folders is empty. The key hashes the `.mjs`
  bytes, so the CI fixture cache regenerates once (skelly-assets and skelly fetched at `reference.pin`, `npm ci`,
  about four minutes on a runner).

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
