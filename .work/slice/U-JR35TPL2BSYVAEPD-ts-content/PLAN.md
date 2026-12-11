# Plan

## Steps
- [x] Design (DESIGN.md), reviewed through pi.
- [ ] The owner's calls (DESIGN.md, Owner calls) on the lead's sheet. Calls 1 and 2 gate the tracer's start; the rest can be answered while it runs.
- [ ] task/ts-tracer, then task/ts-port, on one slice branch (Children). The tracer is reviewed and run in CI before the port builds on it, and the branch merges once, at the port's end.
- [ ] Finalize: the lead applies the record edits the port reports, records the decisions (DESIGN.md section 7) and closes the backlog items it settles.

## Children
1. **task/ts-tracer.** The path end to end on the test set: the evaluator, mork-content running it, the overlay and pack libraries, and the test set with every file it imports, in TypeScript.
   - Criteria:
     - `tools/content/evaluate.mjs` evaluates the `.content.ts` sets it is given in one Node process, with:
       - a module graph per set;
       - the purity denials and the import refusals of DESIGN.md section 3;
       - text imports of `content/ui/*.luau` and JSON imports;
       - the refusals of what JSON cannot hold, an integer past `Number.MAX_SAFE_INTEGER` included;
       - a set written outside the repository evaluated as a module of `content/sets`.

       Each refusal is held by a test in `tools/content/tests/purity.rs` that fails without it.
     - `mork-content` runs the evaluator once per run and keeps its parsing, printing, validation and placing as they are. While the tracer stands alone it also compiles the remaining `.jsonnet` sets, and refuses a set name given in both languages. That support goes in task/ts-port.
     - The test set and its closure are TypeScript. That is `content/lib/{overlay,pack}.ts`, `content/packs.ts`, `content/packs/mork.test.ts`, `content/sets/common.ts`, `content/local/*.ts` and `content/shared/assets.ts`. Its compiled folder is byte-identical (`diff -r`) to what `test.jsonnet` compiled to at the branch's base. The Jsonnet copies the other sets still import stay on this branch until the port, which deletes them; main never sees both.
     - tools/content's tests run on TypeScript overlays of the test set: overlay, rules, identity, new_block, sets, dolls and actors. `folders` is gone from `compile` and `compile_sets`, and a stray `added` is refused.
     - `mise.toml` pins `"npm:typescript" = "7.0.2"` (or the fallback DESIGN.md names, with the reason). `content/tsconfig.json`, `content/package.json` and `content/lib/text.d.ts` are in place. `mise run check` runs "content typecheck", stays within its budget, and fails on a module that reads `process`.
     - Whether the evaluator can freeze the intrinsics and globals, and the result, is in Evidence (DESIGN.md, Risks).
     - The evaluator's time for the test set, and tools/content's test time, are in Evidence.
     - `mise run check` and the suite pass, and the branch's CI passes on linux and windows.
2. **task/ts-port.** Every remaining source, with Jsonnet removed.
   - Criteria:
     - Every set is `content/sets/<name>.content.ts` and every library a `.ts`. No `.jsonnet` or `.libsonnet` file is tracked. `rsjsonnet-front` and `rsjsonnet-lang` are out of `tools/content/Cargo.toml` and `Cargo.lock`, and mork-content compiles only `.content.ts`.
     - The comparison: at the port's base (the last Jsonnet commit), every set is compiled into A; at the tip, into B. `diff -r A B` is empty, with the same set names and byte-identical files, and the command and its output are in Evidence.
     - The content edits of any branch merged into the slice branch before the port ends are carried, the playtest set excepted (DESIGN.md section 6).
     - Every name of a `.jsonnet` set or library outside `.work/` is updated:
       - the scripts' comments and `scripts/env.sh`;
       - `test-support/src/content.rs`;
       - the server and capi tests' comments;
       - `tools/harness/src/trial/plan.rs`'s rung test, which reads `trial-view-<m>.content.ts`;
       - `PILLARS.md` and `README.md`.

       The report lists every durable record whose refs or text name a Jsonnet path, with its new path, for the lead.
     - The cold content compile is timed on the measuring host at the base and at the tip, median of five, as DESIGN.md section 4 defines it, and so is the cold build of mork-content. Both are in Evidence.
     - `mise run check` and the suite pass, and the branch's CI passes on linux and windows.

## Verification
- **Criterion 1** (no Jsonnet, rsjsonnet out of Cargo.lock): `git ls-files '*.jsonnet' '*.libsonnet'` is empty, and `grep rsjsonnet Cargo.lock` finds nothing, at the port's tip.
- **Criterion 2** (outputs match): task/ts-port's `diff -r` of every set, at the last Jsonnet commit against the tip, byte for byte. The tracer's comparison of the test set comes first.
- **Criterion 3** (overlays): `tools/content/tests/overlay.rs`, ported:
  - a change of what the base has;
  - a change naming what it lacks, refused;
  - an addition marked `added`;
  - an addition of a key that is there, refused;
  - a stray `added`, refused.

  new_block and identity also run on overlays.
- **Criterion 4** (purity): `tools/content/tests/purity.rs`, a failing set per denial and refusal, and "content typecheck" in `mise run check`, failing on a module that names `process`.
- **Criterion 5** (check, suite, CI, timing): `mise run check`, the suite, the branch's CI run on linux and windows, and the timing figures of task/ts-port, all in Evidence.
