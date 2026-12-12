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
Before the slice merges: a counted suite run on the measuring host (CI's suite read 164 s against main's 134 s, 922 tests; AGENTS.md's rule for a unit that lengthens a non-Rust step), the slice's own review, then the finalize notes: B-TGJ3 and B-B5CA may be moot, D-4YGMDV6C6WHJW46H to supersede, the owner told of the check's budget.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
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
- [ ] backlog: close B-KJRQ33AI66YYJGGH once the evaluator refuses unsafe integers; retitle B-TGJ3WLXDKC3CF33B's "Jsonnet style" to TypeScript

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
