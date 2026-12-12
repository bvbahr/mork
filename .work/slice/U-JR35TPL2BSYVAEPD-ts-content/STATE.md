---
phase: execute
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
  - The evaluator and tools/fixtures' four .mjs files are typechecked (checkJs, strict) in mise run check
  - mise run check, the suite and branch CI pass on Linux and Windows, and a cold content compile is timed before and after
---

# slice/ts-content

## Purpose
Mork's content is designed and built in TypeScript and compiled to the same JSON the game reads, with Jsonnet gone (the owner, 2026-12-11; D-WCWESEXMPEBP7WGG), following skelly's move (its ADR 0011, roobie/skelly#2552).

## Scope
In:
- a Node evaluator (tools/content/evaluate.mjs, a Worker per set) that mork-content runs;
- the port of all 69 Jsonnet sources (43 sets and 26 libraries) to TypeScript, with output byte-identical to the Jsonnet build;
- the overlay and pack libraries in TypeScript;
- the content typecheck in `mise run check`, with typescript pinned in mise.toml;
- the JavaScript typecheck in `mise run check`, over the evaluator and tools/fixtures' four .mjs files, with @types/node pinned (the owner, 2026-12-12: all JavaScript in mork is TypeScript or type-checked JavaScript);
- the refusal of integers past 2^53 (B-KJRQ33AI66YYJGGH);
- the names of sets in scripts, tests and docs.

Out:
- TypeScript types generated from the core's Rust types (a backlog candidate);
- a formatter;
- the playtest set, which is slice/devtools' and written after the port;
- skelly's own Jsonnet, which tools/fixtures/reference.mjs runs in skelly's pinned checkout;
- mod authoring.

## Context & constraints
DESIGN.md and PLAN.md. What must stay true:
- peers read only compiled JSON;
- validation through the core's loads, and placing, stay in Rust;
- identities are hashed from typed values;
- scripts/content.sh is the one place content is compiled.

The cornerstones D-KLDRXVXUNT5YLWRL and D-EXHBTKQYWWCHTYMC are kept, and no evaluator runs in a peer. Durable records and other units are edited on main by the lead (AGENTS.md).

## Next
Before the slice merges: CI on linux and windows at the merge tip, then the finalize Harvest below, and the owner told of the check's budget (the failed CI check took 107 s of 60, 74 s of it C analysis, against 1 s of JavaScript typechecking and 0 s for both content checks; the 60 s budget is not raised implicitly, and is apart from the suite's 149 of 151 s).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 2, the comparison, recovered from the closed port task (U-PPZAK4ITNJNYNQYP, found by `dig`), all byte for byte with `diff -r`, markers included:
  - base 9d3e94b1 (the mixed-source commit: seven sets already TypeScript) against the port's tip: each commit's own `mork-content` compiled 43 sets into a scratch root, 43 folders and 688 files, and `diff -r` was empty (exit 0). The tracer had ported 7 sets before that base, so 1e56471e, the slice's last all-Jsonnet commit, was compiled the same way (`mork-content content/sets <root>`) and compared with the tip: empty too.
  - after merging main (b712a76b) into the slice: main's tip in a scratch worktree, compiled with its own Jsonnet `mork-content content/sets <root>`, against the slice tip's `cargo run -q -p mork-content -- <root>`: 43 sets each, `diff -r` empty.
  - rerun here at f6646e3b with the line-ending change below, after main's suite-headroom merge (5ad44193): main's parent of the merge compiled from Jsonnet (`cargo run -q -p mork-content -- content/sets <root>`, 43 sets, 27 s) against this tree's `cargo run -q -p mork-content -- <root>` (43 sets): `diff -r` empty, exit 0, 43 folders and 688 files. Build host load average about 16. The unsafe-integer refusal (below) leaves it unchanged, since no set carries such a number.
- Criterion 6, timings recovered from task U-PPZAK4ITNJNYNQYP: build host load average 40 to 43 throughout, five runs each at 9d3e94b1, the mixed-source commit (the tracer's seven sets were already TypeScript there, the other 36 Jsonnet), so the medians measure the remaining port, not all 43 sets, and the port's tip. Cold build is `cargo clean -p mork-content` then `cargo build -p mork-content` (dependencies stay built); cold compile is the built binary into an empty root. Build, seconds: base 2.75 3.08 2.38 2.18 2.03, median 2.38; tip 2.28 1.58 1.91 1.91 1.85, median 1.91. Compile, seconds: base 1.77 1.85 1.53 1.55 1.65, median 1.65; tip 1.40 1.39 1.40 1.57 1.63, median 1.40. A cold build of mork-content with its dependencies took 59 s at base on that load, the Jsonnet crates among them. The strip-once change below was made after these figures; the one-run figure below is its own.
- Criterion 6, the counted suite run (`mise run suite-measure` on the measuring host at f6646e3b; its log is U-JR35TPL2BSYVAEPD-suite-measure-f6646e3b.log on the build host): other processes used 2.3 % of the machine's CPU over the 10 s before the run (a run counts with at most 7 %) and 2.4 % during it; the suite took 149 s of its 151 s budget. Step lines: content and actor fixtures 4 s, unpack assets 1 s, build harness 0 s, build rust tests 14 s, build linux 25 s, build asan 10 s, build ui analyzer 0 s, measurement glue 10 s, prune builds 1 s, wall check 0 s, server ledger 1 s, rust tests 66 s (925 tests, 255.2 test-seconds), rust doc tests 2 s, client linux 6 s, unit linux 1 s, ui analyze 0 s, ui linux 1 s, window without assets 14 s, window ui 30 s, window play 5 s, client asan 6 s, unit asan 4 s, ui asan 2 s. Against the earlier counted runs of 152 to 155 s and 267.5 test-seconds, this fits.
- Line endings and the unsafe-integer refusal: `a_ui_script_with_crlf_line_endings_compiles_to_the_bytes_of_one_with_lf` in `tools/content/tests/purity.rs` passes (DESIGN.md section 5); the refusal of an integer past 2^53 is `json_unsafe_int` and `json_large_float_int` in `purity_denials_import_refusals_and_json_refusals_all_hold_in_one_run`, from the evaluator's `exceeds Number.MAX_SAFE_INTEGER`.
- The suite's growth on the measuring host (153 s and 152 s against a 151 s budget; rust tests 71 s against main's 68 s) was CPU, not the long server tests: their times in the slowest-tests tables match main's (crowd 29.0 s, allocation 27.0 s against 26.7 s, night 17.9 s). What grew is what four-core runs of mork-content's 28 tests take beside them. Each Worker started Node's type stripper (amaro) for itself, about 35 ms of CPU a Worker, and the crate starts about 150 Workers (a purity run's 54, an identity run's 24, the two-runs test's 24, ...). The build host's relative figures, `cargo nextest run -p mork-content` user plus system CPU seconds, loaded: 20.8 before, 16.0 after (wall 7.7 to 5.4 s); one evaluator run of the 43 real sets: 3.9 CPU seconds before, 2.1 after, byte-identical output.
- Change: the evaluator strips the types of every module under `content/` once, in the main thread, and hands the Workers the JavaScript, so no Worker loads the stripper. A module whose types cannot be stripped fails the sets that import it, as before, with a case in `purity.rs`; the isolation, the import rules and the denials are untouched. Cost: a run of one set pays stripping of all 70 modules, about 40 ms. `overlay.rs`'s tests with several cases evaluate them in one run, as `identity.rs` already did: every case and assertion is kept, 6 Node starts fewer. A Worker cap was tried and dropped: it moved system time to user time and saved no CPU.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: content is compiled from TypeScript by a Node evaluator mork-content runs; peers read only compiled JSON (supersedes D-4YGMDV6C6WHJW46H; DESIGN.md section 7)
- [ ] decision: the content module rules: purity, a module graph per set, the import roots, the refusals (local; tools/content/evaluate.mjs, content/tsconfig.json)
- [ ] decision: all JavaScript in mork is TypeScript or type-checked JavaScript, the owner's standing preference (2026-12-12, ts-content sheet); goes in the content-compile decision above, with PILLARS' static analysis
- [x] backlog: TypeScript types for content generated from the core's Rust types (PILLARS, typed moddability) → recorded 2026-12-12 after the owner's call
- [ ] backlog: close B-KJRQ33AI66YYJGGH: the evaluator refuses an integer past 2^53, tested by `json_unsafe_int` and `json_large_float_int` (tools/content/tests/purity.rs)
- [ ] backlog: narrow and retitle B-TGJ3WLXDKC3CF33B: the Jsonnet-style complaint is obsolete; what stays is `content/packs/mork.test.ts` emitting compiled file keys rather than the ordinary pack shape (content/packs/mork.test.ts), and tests that distinguish the decline messages rather than accepting their common suffix
- [ ] backlog: refresh B-B5CAF5MOADMQS6X2: `overlay.change`'s `base` argument still names any overlaid set (content/lib/overlay.ts), the pack list content/packs/mork.deadvox.ts is still in packs/, and the test helper is `test_shared`, whose words say "the test content pack's shared content" (core/src/content/mod.rs#tests_support)
- [ ] decision: supersede D-4YGMDV6C6WHJW46H (structural, not a cornerstone, so the lead can do it) with the structural compile decision and the local module-rules decision above; preserve its validation, placement, overlay and data-only peer contracts (DESIGN.md section 7)
- [ ] perf: the compile's cost was measured and fixed: cold compile median 1.65 s to 1.40 s and cold build of mork-content 2.38 s to 1.91 s at load 40 or more, strip-once cutting an evaluator run of the 43 sets from 3.9 to 2.1 CPU seconds and the crate's tests from 20.8 to 16.0; the counted suite fits, 149 of 151 s, 255.2 test-seconds. Not done: a compile cache or import closures (the owner, as-designed), a cap on Workers (tried, saved no CPU). Gaps: the suite's headroom is 2 s, which task/suite-headroom's further cuts widen (recorded there, not here); the check's 60 s budget overran on CI for C analysis (74 s of 107 s), not for content, and is the owner's to judge at the merge

## Log
- 2026-12-11 initialized
- 2026-12-11 design and plan written. A probe in the worker's scratchpad confirmed, on Node 26.12.1:
  - a module graph per set, through a URL query;
  - `.luau` imported as text through a load hook;
  - a set from outside the repository evaluated at a virtual location in content/sets;
  - TypeScript 7.0.2's typecheck refusing process, console and fetch, in about 55 ms.
- 2026-12-11 pi (claude-fable-5-2) reviewed the design: approve with changes, with 5 majors, 9 minors and 4 nits, every one addressed:
  - the tracer takes the test set's six overlays too;
  - the four overlay rules, with the TypeScript cases;
  - mork-content's interface and the failure of the evaluator as a whole;
  - timing on the build host, with the real commands;
  - isolation by a Worker per set, which a probe showed costs about 0.67 s for 45 sets on the loaded host;
  - the further denials, a standing negative typecheck, and two owner calls (the cornerstones' wording, the departures from skelly).
- 2026-12-11 pi verified the fixes: 15 fixed and 3 partly fixed, and "ready for the owner's sheet". The two new minors (Workers' stdout, a failing set's effect on the others) and the nits are now fixed:
  - Workers are created with their own stdout and stderr;
  - a set's failure ends the run as today;
  - a Worker time limit;
  - `import.meta` listed beside `Error().stack`;
  - the impure fixture's `files`;
  - the test seam;
  - two more overlay cases.
- 2026-12-12 owner (2026-12-12, ts-content sheet): shape = all-at-once: all 69 sources move on one slice branch that merges once, tracer first on the same branch and not merged alone; no paired libraries
- 2026-12-12 owner (2026-12-12, ts-content sheet): timing = start-now: the port starts now; branches merging after it translate their own edits; the playtest set is written in TypeScript after the port
- 2026-12-12 owner (2026-12-12, ts-content sheet): types = backlog: TypeScript types generated from the core's Rust types stay out of this slice, filed as a backlog item
- 2026-12-12 owner (2026-12-12, ts-content sheet): formatter = none-now: no formatter; style held by review, a backlog item if drift shows
- 2026-12-12 owner (2026-12-12, ts-content sheet): cornerstone-words = reword: D-KLDRXVXUNT5YLWRL and D-EXHBTKQYWWCHTYMC edited in place, words only, ids and ranks kept; done on main
- 2026-12-12 owner (2026-12-12, ts-content sheet): skelly-departures = as-designed: purity by typecheck and evaluator without a Biome profile, a Worker per set, Rust's printer, no import closures or compile cache; the module rules stay skelly's
- 2026-12-12 owner (2026-12-12, ts-content sheet): evaluator-checked = typecheck-all, with the comment "yes, using types is preferrable in all javascript (typescript)": the evaluator and tools/fixtures' four .mjs files are typechecked in this slice with @types/node pinned; standing preference: all JavaScript in mork is TypeScript or type-checked JavaScript
- 2026-12-12 phase initialize → execute
- 2026-12-12 execute; task/ts-tracer (U-A7OUS3K3MRL2WZ5R) opened on branch slice/ts-content
- 2026-12-12 counted suite runs on the measuring host: 152, 153, 155 s of 151 (Rust tests 71 s, 267.5 test-seconds against main's 68 s, 257.5); the strip-once change cut CPU, not test-seconds; merges after task/suite-headroom (U-IXPNAXXWYP56L62F) and a counted run that fits
