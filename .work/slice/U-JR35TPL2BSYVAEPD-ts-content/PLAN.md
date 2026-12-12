# Plan

## Steps
- [x] Design (DESIGN.md), reviewed through pi.
- [x] The owner's calls (DESIGN.md, Owner calls) on the lead's sheet, all answered on 2026-12-12: start now, the port in one branch, the cornerstones' words already reworded on main.
- [ ] task/ts-tracer, then task/ts-port, on one slice branch (Children). The tracer is reviewed and run in CI before the port builds on it, and the branch merges once, at the port's end.
- [ ] Finalize: the lead applies the record edits the port reports, records the decisions (DESIGN.md section 7) and closes or retitles the backlog items it settles.

## Children
1. **task/ts-tracer.** The path end to end on the test set and the six sets that overlay it (`window-colours`, `test-doll`, `test-nightfall`, `test-skewed`, `crosshair-off`, `crosshair-shape`). So nothing in Jsonnet imports the test set, and the tracer proves real overlays, an `added` and a computed key among them.
   - Criteria:
     - `tools/content/evaluate.mjs` evaluates the sets given on stdin, each in a Worker of its own, and prints a line per set. It has:
       - the denials and import refusals of DESIGN.md section 3;
       - text imports of `content/ui/*.luau` and JSON imports;
       - the refusals of what JSON cannot hold, `-0` and an integer past `Number.MAX_SAFE_INTEGER` included;
       - the Node version check;
       - test sets evaluated at their virtual location in `content/sets`, their errors named `(given)`.

       `tools/content/tests/purity.rs` holds every denial and refusal as a failing set, all in one evaluator run, and each assertion fails without its denial.
     - mork-content is `mork-content <out>`, with `compile_sets(&Sets, out)` and `compile(set)` as DESIGN.md section 1 gives them, and `folders` gone. Its parsing, printing, validation and placing are unchanged.
       - A failure of the evaluator as a whole fails the run and places, withdraws and prunes nothing. A set that fails in its Worker, a time-out included, is handled exactly as a set failing validation is today. `sets.rs` tests both through the seam DESIGN.md section 1 names. Workers' stdout and stderr go to the evaluator's stderr.
       - While the tracer stands alone, mork-content also compiles the remaining `.jsonnet` sets and refuses a set name given in both languages. That support goes in task/ts-port.
     - The following are TypeScript:
       - the test set and the six overlays;
       - `content/lib/{overlay,pack}.ts`, `content/packs.ts`, `content/packs/mork.test.ts`, `content/packs/mork.body.ts` (which `test-doll` imports);
       - `content/sets/common.ts`, `content/local/*.ts`, `content/shared/assets.ts`.

       The Jsonnet copies of those libraries stay, as libraries of `base.jsonnet` and the sets over it, until the port deletes them; main never sees both. The seven compiled folders are byte-identical (`diff -r`, DESIGN.md section 4) to what their `.jsonnet` sets compiled to at the branch's base.
     - tools/content's tests run on TypeScript overlays of the test set: overlay, rules, identity, new_block, sets, dolls and actors. `overlay.rs` holds a case for each rule and TypeScript addition of DESIGN.md section 2.
     - `mise.toml` pins `"npm:typescript" = "7.0.2"`, or the 6.x fallback with the reason. `content/tsconfig.json` (the options of DESIGN.md section 3), `content/package.json` and `content/lib/text.d.ts` are in place. `mise run check` runs "content typecheck" and the standing negative check on `tools/content/impure`, and, as owner call 7 rules, the JavaScript typecheck of the evaluator (DESIGN.md section 3), and stays within its budget.
     - Evidence holds:
       - the evaluator's wall time for the seven sets and for 45 Workers;
       - tools/content's test time;
       - the build host's load at the time.
     - `mise run check` and the suite pass, and the branch's CI passes on linux and windows.
2. **task/ts-port.** Every remaining source, with Jsonnet removed.
   - Criteria:
     - Every set is `content/sets/<name>.content.ts` and every library a `.ts`. `git ls-files '*.jsonnet' '*.libsonnet'` is empty. `rsjsonnet-front` and `rsjsonnet-lang` are out of `tools/content/Cargo.toml` and `Cargo.lock`, and mork-content compiles only `.content.ts`.
     - The comparison of DESIGN.md section 4: every set compiled at the port's base (the last Jsonnet commit) and at the tip, in two worktrees, into scratch roots. `diff -r` is empty, with the same set names and byte-identical files, and the commands and their output are in Evidence. A difference of one unit in the last place goes to the lead (DESIGN.md, Risks), not into a waiver.
     - The content edits of any branch merged into the slice branch before the port ends are carried, the playtest set excepted, which is written after the port (the owner, 2026-12-11).
     - The four `tools/fixtures/*.mjs` files are typechecked in `mise run check` beside the evaluator (owner call 7, typecheck-all), annotated where they call skelly's code untyped, and the CI fixture cache is regenerated once.
     - Every place DESIGN.md section 5, "Names to update", lists is updated. The report lists every durable record whose refs or text name a Jsonnet path, with its new path, for the lead.
     - The cold compile and the cold build of mork-content are timed on the build host at the base and the tip, median of five, the host's load noted, as DESIGN.md section 4 defines them. Both are in Evidence.
     - `mise run check` and the suite pass, and the branch's CI passes on linux and windows.

## Verification
- **Criterion 1** (no Jsonnet, rsjsonnet out of Cargo.lock): at the port's tip, `git ls-files '*.jsonnet' '*.libsonnet'` is empty and `grep rsjsonnet Cargo.lock` finds nothing. `tools/fixtures/reference.mjs` runs skelly's Jsonnet in skelly's pinned checkout: skelly's content and evaluator, not mork's build, and out of this criterion (STATE.md, Scope).
- **Criterion 2** (outputs match): task/ts-port's `diff -r` of every set, at the last Jsonnet commit against the tip, byte for byte. The tracer's comparison of its seven sets comes first.
- **Criterion 3** (overlays): `tools/content/tests/overlay.rs`, a case per rule of DESIGN.md section 2:
  - a change of what the base has;
  - a missing key, refused;
  - an `added` at a new key;
  - an `added` at a taken key, refused;
  - an object over a non-object, refused;
  - an array and `null` replacing;
  - the base unchanged after a `change`;
  - an inherited key, refused;
  - `undefined`, refused;
  - a stray `added`, refused.

  new_block and identity also run on overlays.
- **Criterion 4** (purity): `tools/content/tests/purity.rs`, a failing set per denial and refusal. In `mise run check`, "content typecheck" plus the standing negative check, which fails if `types` or `lib` let `process` or `fetch` through.
- **Criterion 5** (JavaScript typechecked): `mise run check` runs the JavaScript typecheck over the evaluator and `tools/fixtures/*.mjs`.
- **Criterion 6** (check, suite, CI, timing): `mise run check`, the suite, the branch's CI run on linux and windows, and the timing figures of task/ts-port, all in Evidence.
