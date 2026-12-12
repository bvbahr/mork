---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - Every pair of files that must agree is listed, each pointing at the test that says so; a pair with no test gets one
  - PILLARS.md's promise points at the list; attribution stays with the moddable milestone, recorded there
  - mise run check and the suite pass
---

# task/agree-tests

## Purpose
Make the zero-drift promise reviewable: name the checks and close the gaps where an edit on one side could silently pass.

## Scope
In: Cross-file agreements in the checkout, including the build, harness, UI, content and peer boundaries.
Out: Ordinary compiler-checked references and implementing attribution (milestone/moddable).

## Context & constraints
Prefer a shared source or the check exercising the actual consumer. Keep new checkout tests in the Rust suite and run check and test serially (L-BZNCOJTZ6AWDXIY5).

### Origin
Promoted from backlog: B-73CXCEED3A3KJ7MM Give two PILLARS promises a mechanism

### Why
PILLARS.md says "where two files must agree, a test says so" and that mod changes are attributed, but no test enforces the first in general and nothing attributes a change yet.

### Notes
Attribution belongs to the moddable milestone with content overlays (D-AMIDXHPWYNKEHYTE). For the first, list the pairs that must agree and point each at its test.


## Next
Watch branch CI and hand back for independent verification.
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
- `mise run doctor` passed including cargo-nextest, tsc and the Node types, previously absent. The three targeted nextest tests in `tools/harness/tests/checkout.rs` and `suite_times.rs` passed (mise pins and target, CI tasks, world selectors).
- milestone/moddable Scope names attribution and D-AMIDXHPWYNKEHYTE (2713826d).
- `PILLARS.md` Zero drift links to Agreements. In addition to the checkout checks above, the suite now holds the CI report names to their consumers, the scenarios script's order to the judged parts, the packed quad to the terrain shader, and the C uniforms to the sokol descriptors and GLSL. The TypeScript sets are inferred, not a second schema; the compiler's validation reads every set through the actual Rust loads. Both peers use one protocol module.
- Before review, `mise run check` passed in 16 s of 60; then `mise run test` passed, 946 Rust tests passed, 10 skipped, doc, Linux, window and ASan steps passed (106 s, unmeasured). `dp check` passed.
- Review probes (undone): swapping the two Linux upload names failed `ci_keeps_the_reports_the_scripts_ask_for` with the PNG glob in place of JUnit; changing only `scripts/test.sh` to `other.xml` also failed it. Commenting out viewer's `threads-required` failed the world-group test; restoring it with reversed selector order passed. Both tests passed on restored files, as did harness clippy.
- Beam probes: exchanging y and z within a block in `beams.h` failed the shader walk check; doing it in `cone.rs` alone failed the independent word read at voxel [37, 0, 1].
- View probes: changing Luau `revision` to `string` failed the `ViewModel` comparison against C's `number`; renaming C's `usable` to `useable` failed the nested `Tool` comparison.
- Uniform probes: swapping terrain descriptors 3 and 4 failed on the missing slot 4 upload of `seen`; renaming only the actor sampler descriptor to `palette_changed` failed against GLSL. All probes undone; six checkout tests and the core beam test passed.
- After review, `mise run check` passed in 50 s of 60; then `mise run test` passed (110 s, unmeasured): 949 Rust tests passed, 10 skipped; doc, Linux, UI, window and ASan steps passed. `dp check` passed.
- Re-review probes (undone): adding `set_boolean(L, "open", devtools->open);` immediately after outer table creation failed on the extra `Devtools.open`. Moving `uses` first, indenting JUnit inputs further and inserting a blank line between name and path passed; swapping the two upload names then failed on the PNG glob in place of JUnit.
- Re-review verification: `mise run check` exceeded its time budget (83 s) then passed unchanged (49 s of 60). `mise run test` passed (151 s, unmeasured): 949 Rust tests passed, 10 skipped; doc, Linux, UI, window and ASan steps passed.
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- CI 49024935198 on the main-merged tip passed all three jobs (crowd 31.1/42.0 s, viewer 8.0/19.8 s).

## Harvest
- [x] perf: No shipped runtime change. Checks are Rust tests only, with no new server or non-Rust suite step. No measured claim or outstanding performance gap.
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 Traced generated and shared sources; tied setup, CI and nextest to their consumers and recorded attribution with overlays.
- 2026-12-12 Indexed the agreements and covered renderer layouts and scenario order. An edit during the first suite build tripped the checkout stamp; reran check then test on the unchanged sources, both passed.
- 2026-12-12 Review: checked upload inputs step by step and the report producer; read nextest with a test-only TOML reader and checked world membership and viewer's reserved threads.
- 2026-12-12 Review: indexed beam packing and the script view; tied uniforms to uploads and the palette sampler to its bindings.
- 2026-12-12 Re-review: walk the Devtools table from creation, retaining both sides of the tools loop. No YAML parser in workspace manifests or lockfile; read upload blocks by relative indentation, ignoring comments and blank lines.
- 2026-12-12 reviewed (astra: fix first twice, fixed; final two findings read by the lead in 29fc2614)
- 2026-12-12 phase execute → finalize
