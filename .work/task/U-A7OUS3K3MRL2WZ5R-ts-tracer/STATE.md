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
In:
- `tools/content/evaluate.mjs`, a Worker per set, purity denials, import refusals, JSON-representability refusals, Node version check, virtual test-set location, Worker timeout, stdout/stderr forwarding;
- `mork-content <out>` with `compile_sets(&Sets, out)` and `compile(set)`, transitional `.jsonnet` support and dual-language refusal, and whole-evaluator vs per-set failure handling;
- TypeScript port of the test set, its six overlays (`window-colours`, `test-doll`, `test-nightfall`, `test-skewed`, `crosshair-off`, `crosshair-shape`) and the shared libraries listed in PLAN.md Children 1;
- `mise.toml` pins (`npm:typescript`, `npm:@types/node`), `content/tsconfig.json`, `content/package.json`, `content/lib/text.d.ts`, `tools/content/impure/`, `tools/content/tsconfig.json`, and `scripts/check.sh` typecheck steps;
- `tools/content` tests (`purity.rs`, `overlay.rs`, `sets.rs`, `rules.rs`, `identity.rs`, `new_block.rs`, `dolls.rs`, `actors.rs`) on TypeScript.

Out:
- Remaining 36 sets and Jsonnet removal (task/ts-port);
- Typechecking `tools/fixtures/*.mjs` (task/ts-port);
- Generated TypeScript content types and formatter (out of slice).

## Context & constraints
Branch `slice/ts-content` from `1e56471e`. Compiled base output captured at `/scratch/agent1/mork/U-A7OUS3K3MRL2WZ5R-base` (43 sets). Peers still read only JSON; Rust keeps printing, validation and placing unchanged.


## Next
Wire `mork-content` to the Node evaluator with transitional `.jsonnet` support, remove the 7 ported `.jsonnet` sets, verify byte-identical `diff -r`, and port `tools/content` tests to TypeScript.

## Evidence
- Base Jsonnet compile at `1e56471e`:
  `env -u MORK_OUT mise exec -- cargo run -p mork-content -- content/sets /scratch/agent1/mork/U-A7OUS3K3MRL2WZ5R-base`
  (`compiled 43 content sets into /scratch/agent1/mork/U-A7OUS3K3MRL2WZ5R-base`).
- `mise.toml` pins `"npm:typescript" = "7.0.2"` and `"npm:@types/node" = "26.6.12"`.
- Ported libraries (`content/lib/{overlay,pack}.ts`, `content/packs.ts`, `content/packs/mork.{test,body}.ts`, `content/sets/common.ts`, `content/local/*.ts`, `content/shared/assets.ts`) and 7 sets (`test`, `window-colours`, `test-doll`, `test-nightfall`, `test-skewed`, `crosshair-off`, `crosshair-shape`) pass `tsc -p content` (0 s) and evaluate cleanly in `evaluate.mjs` (15 files each).
- `env -u MORK_OUT mise run check` passed (59 s of 60 s budget).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: Node 26's built-in TypeScript stripper (`amaro`) lazily initializes using `FinalizationRegistry` on the first `.ts` module load in a Worker, so the evaluator warms it up via a virtual `.ts` import before installing its purity denials.

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 compiled base Jsonnet sets into `/scratch/agent1/mork/U-A7OUS3K3MRL2WZ5R-base`; added toolchain pins, tsconfigs, `tools/content/evaluate.mjs` and check steps
- 2026-12-12 ported the test set, its six overlays and the listed libraries to TypeScript; `tsc -p content` and `evaluate.mjs` pass
