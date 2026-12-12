---
phase: finalize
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
Ready for unit review and CI dispatch (linux and windows) before `task/ts-port` builds on this branch.

## Evidence
- Base Jsonnet compile at `1e56471e`:
  `env -u MORK_OUT mise exec -- cargo run -p mork-content -- content/sets /scratch/agent1/mork/U-A7OUS3K3MRL2WZ5R-base`
  (`compiled 43 content sets into /scratch/agent1/mork/U-A7OUS3K3MRL2WZ5R-base`).
- Tip compile after porting the test set, its six overlays and the listed libraries:
  `env -u MORK_OUT mise exec -- cargo run -p mork-content -- /scratch/agent1/mork/U-A7OUS3K3MRL2WZ5R-ts`
  (`compiled 43 content sets into /scratch/agent1/mork/U-A7OUS3K3MRL2WZ5R-ts`).
- Byte-identical comparison:
  `diff -r /scratch/agent1/mork/U-A7OUS3K3MRL2WZ5R-base /scratch/agent1/mork/U-A7OUS3K3MRL2WZ5R-ts` → empty, exit 0.
- `mise.toml` pins `"npm:typescript" = "7.0.2"` and `"npm:@types/node" = "26.6.12"`.
- Evaluator wall time on build host (load average `14.29 17.37 13.77` before, `19.71 18.44 14.13` after):
  - 7 sets (3 runs): 251 ms, 286 ms, 250 ms (median 251 ms).
  - 45 Workers (3 runs): 809 ms, 941 ms, 595 ms (median 809 ms).
- `tools/content` test time (`cargo nextest run -p mork-content`): 24 tests across 10 binaries passed in 3.255 s (4.075 s at loadavg `34.88 25.53 17.82` after batching `identity.rs` and `rules.rs`). `purity.rs` covers all 51 failing denials/refusals plus console forwarding, Worker isolation and the validated-snapshot proxy case in one evaluator run, and a separate test, under the hang guard, that an evaluator whose set leaves a timer running still exits; `overlay.rs` covers all 10 cases of DESIGN.md section 2; `sets.rs` covers Worker failure, timeout and whole-evaluator failure.
- `env -u MORK_OUT mise run check`: passed in 36 s of 60 s on the verify-round tree (rust format 1 s, clippy 0 s, clippy of the client's library 0 s, c analysis 10 s, shell analysis 24 s, actionlint 0 s, wall check 1 s, content typecheck 0 s, impure content refused 0 s, javascript typecheck 0 s), on the build host at a calmer load. On the final tree every step passes but the total overran again, 74 s (format 2 s, clippy 1 s, c analysis 19 s, shell analysis 49 s, wall check 2 s, the typechecks 0-1 s); earlier overruns were 78 s and 105 s under loadavg 24-33. Almost all of the overrun is shell analysis, which this slice does not change; the judged run is the measuring host's.
- CI (linux, windows): pending.
- Final tree, fresh roots: `diff -r /scratch/agent1/mork/U-A7OUS3K3MRL2WZ5R-fix-base /scratch/agent1/mork/U-A7OUS3K3MRL2WZ5R-fix-ts` is empty, 43 sets each, the base compiled from `1e56471e`.
- Verify-round fixes: an explicit `null` document now reaches `value_to_files` and fails as its own set (`sets.rs` null regression); the lingering-timer case is its own test under `HANG_GUARD` that kills the evaluator when it fires; the stdin-write stderr test has the child exit 0 without reading; `purity.rs` holds a proxy case showing the output is the validated snapshot. `cargo nextest run -p mork-content`: 28 of 28 passed.
- `env -u MORK_OUT timeout 10m mise run test` before the verify-round fixes: passed (896/896 Rust tests in 39.650 s, client linux/asan, unit asan 1461 checks, ui asan 600 checks, window steps; 162 s total, unmeasured on the loaded build host).
- CI 48924269856 at a57e802c: linux and windows pass; check 46 s of 60, suite 144 s of 151 on the linux runner.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- perf: evaluator measured on build host at 251 ms median (7 sets) and 809 ms median (45 Workers) under loadavg 14–20; `identity.rs` and `rules.rs` batched into one Node start per test via `overlaid_batch`, dropping `mork-content::identity` from 11.8 s to under 5 s; cold compile and cold mork-content build before/after comparison deferred to `task/ts-port` per PLAN.md.
- [x] learning: a Worker with a live timer keeps Node alive after its result is posted, so `evaluate.mjs` terminates each Worker once it has its result; the earlier evidence's "44" failing cases was really 43, and `purity.rs` now holds 51.
- [x] learning: Node 26's built-in TypeScript stripper (`amaro`) lazily initializes using `FinalizationRegistry` on the first `.ts` module load in a Worker, so `evaluate.mjs` warms it up via a virtual `.ts` import before installing its purity denials.
- [x] learning: `mise where npm:@types/node` places `@types/node` under `node_modules/@types` (when installed via mise's aube backend), which `tsc -p tools/content --typeRoots "$types_root"` reads cleanly with TypeScript 7.0.2 and `checkJs: true`.

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 compiled base Jsonnet sets into `/scratch/agent1/mork/U-A7OUS3K3MRL2WZ5R-base`; added toolchain pins, tsconfigs, `tools/content/evaluate.mjs` and check steps
- 2026-12-12 ported the test set, its six overlays and the listed libraries to TypeScript; `tsc -p content` and `evaluate.mjs` pass
- 2026-12-12 wired `mork-content` to `evaluate.mjs` (keeping transitional `.jsonnet` support), removed the 7 ported `.jsonnet` sets, confirmed empty `diff -r` against base, and updated `tools/content` tests to TypeScript
- 2026-12-12 added `tools/content/tests/purity.rs`, batched `identity.rs` and `rules.rs` via `overlaid_batch`, timed evaluator (7 sets / 45 Workers) and `tools/content` tests, and passed the full suite (894/894 Rust tests + all C/UI/window/ASan steps)
- 2026-12-12 review fixes (part 1): terminate Workers after collecting results, single-pass own-data-descriptor JSON snapshot, refuse lone UTF-16 surrogates inside Worker, prefix all per-set errors with display name, preserve undefined in `pack.keyed`, isolate/complete locale denial tests in `purity.rs`
- 2026-12-12 verify-2 fixes: the hang test keeps its `Child`, polls `try_wait` under `HangGuard`, kills and reaps it with `Child::kill` and `wait` on a hang, and drains both pipes on their own threads; check recorded at 36 s
- 2026-12-12 verify-round fixes: null document is a set's own failure, hang guard on Worker shutdown, isolated stdin-write test, snapshot proxy case
- 2026-12-12 review fixes (part 2): one typed `EvalRequest` and one evaluation path for `compile`, `compile_sets` and the test seams (feature `test-hooks`, not default API); stderr kept on every whole-evaluator failure; `sets.rs` seeds a stale folder and changed later content; `overlay.rs` asserts the overlay's own undefined diagnostics; `check.sh` demands exactly the two missing-name diagnostics
- 2026-12-12 phase execute → finalize
