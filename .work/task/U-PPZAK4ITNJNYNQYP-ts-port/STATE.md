---
phase: finalize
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
Handed back to the lead: CI on linux and windows, and a check on a quiet host (the 60 s budget overran under load).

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
- Final comparison at the last commit: `cargo run -q -p mork-content -- /scratch/agent1/mork/U-PPZAK4ITNJNYNQYP-tip2`
  compiled 43 sets; `diff -r` against the base root is empty.
- Timings (criterion 6), host load average 40 to 43 throughout (the build host is always loaded), five runs each,
  script `/scratch/agent1/mork/U-PPZAK4ITNJNYNQYP-timings.sh`. Cold build is `cargo clean -p mork-content` then
  `cargo build -p mork-content` (dependencies stay built); cold compile is the built binary into an empty root.
  Build, seconds: base 2.75 3.08 2.38 2.18 2.03, median 2.38; tip 2.28 1.58 1.91 1.91 1.85, median 1.91.
  Compile, seconds: base 1.77 1.85 1.53 1.55 1.65, median 1.65; tip 1.40 1.39 1.40 1.57 1.63, median 1.40.
  A cold build of mork-content with its dependencies took 59 s at base on this load, the Jsonnet crates among them.
- `env -u MORK_OUT mise run check`: every step passed; the run overran its 60 s budget (97 s) at load 40 or more.
  Steps: rust format 2 s, clippy 8 s, clippy for the client's library 14 s, c analysis 20 s, shell analysis 49 s,
  actionlint 0 s, wall check 2 s, content typecheck 0 s, impure content refused 0 s, javascript typecheck 2 s.
- `mise run test`: the second run failed one test, the roof flake under load (898 run, 897 passed:
  `mork-server::world roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again`,
  "the client fetched 20 columns again" and "applied 6350 deltas for 8193 edits"); the next run passed, 898 of 898.
  The first run died in measurement glue ("another build ran since; build again"), a stale build stamp from the
  concurrent runs, and passed after a rerun.
- Review fixes (review 6). Trial overlays are `Changes<typeof base>`: a planted `actorz` field failed `tsc -p
  content` with TS2353, then was reverted. The fixtures' imports of skelly are cast to JSDoc API typedefs
  (`ComposeApi`, `GaitApi`, `PoseApi`, `JointsApi`, `MathApi`, `ClipFramesApi`, `JsonnetApi`, `KinematicsApi`,
  `DollRigApi`, `SkellyApi`): a planted string for `groundOffset`'s smoothing failed `tsc -p tools/fixtures` with
  TS2345, then was reverted. Typing them found two unchecked indexes, now guarded. The unused `sampleOverlay` and
  `slerp` re-exports are dropped. Fixture output after the typing: `diff -r` against the base's fixture folder is
  empty except `manifest.json`'s `generator` hash, which is the hash of the changed `.mjs` bytes.
- The guards in `gen.mjs`, `cases.mjs`, `dolls.mjs` and `reference.mjs` (`mobNamed`, `nth`, `transformOf`, a missing
  clip, a missing `walkOnce`, an empty compile result) are runtime diagnostics, not annotations: they throw where
  the reference would have returned undefined and failed later. The output for valid input is unchanged, per the
  fixture comparison above.
- Main's content edits carried (criterion 3). `git merge main` (d5d52d5a) conflicted in `glow-cave-day.content.ts`,
  `test-nightfall.content.ts`, `README.md` and `content/local/client.libsonnet`; the last was deleted and its change
  (the flight tool's `key: 'F'`, 8c584a0c) ported into `content/local/client.ts`. Main's changes to the two sets
  (8f68c81e, 5b0d8bea) are ported by hand. The luau files merged cleanly. Proof: main's tip in a scratch worktree
  (`/scratch/agent1/mork/U-PPZAK4ITNJNYNQYP-wt-main`, removed after) with its own `mork-content content/sets
  /scratch/agent1/mork/U-PPZAK4ITNJNYNQYP-main-out` compiled 43 sets; the slice tip's `cargo run -q -p mork-content --
  /scratch/agent1/mork/U-PPZAK4ITNJNYNQYP-tip3` compiled 43; `diff -r` of the two is empty, exit 0.
- After the merge: `env -u MORK_OUT mise run check` passed every step and took 95 s against the 60 s budget at load
  30 or more (rust format 2 s, clippy 12 s, clippy for the client's library 8 s, c analysis 22 s, shell analysis
  47 s, wall check 2 s, javascript typecheck 2 s), so it is over budget, not failed. `mise run test`: 922 run, 922
  passed, exit 0.
- Fixtures typecheck (criterion 4). `tools/fixtures/tsconfig.json` extends the content config and lists the four
  `.mjs` files; `scripts/check.sh#check_js` runs `tsc -p tools/fixtures` beside the evaluator's. Valid output is
  unchanged (the guards listed above only add diagnostics): `scripts/fixtures.sh` at the base and at the tip printed
  "183 low-level, 300 orchestrated, 9 doll" both times, and `diff -r` of the two fixture folders differs only in
  `manifest.json`'s `generator` hash, which hashes the `.mjs` bytes. That hash is why the CI fixture cache
  regenerates once (skelly-assets and skelly fetched at `reference.pin`, `npm ci`, about four minutes on a runner).
- Re-review fixes: `clipEntries` is typed `Iterator<[string[], Clip], undefined>`, so `rolePath`'s result is
  checked; `nodeAt` returns a `ClipNode` (a `Clip` or a `ClipGroup`), and `clipAt` narrows it to a clip, throwing
  for a group. The fixtures regenerated after it differ from the base's only in `manifest.json`'s `generator` hash.
- CI 48930608354 on 5bca51f9 (main b712a76b merged in) passed on linux and windows; its linux check took 53 s of 60, and its suite 164 s against the 151 s the measuring host holds it to (not judged on CI; main's last merge CI read 134 s), 922 tests.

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
- 2026-12-12 review 6 answered: typed trial overlays and the fixtures' skelly imports, main merged and its content carried
- 2026-12-12 CI passed (48930608354, after an apt 403 rerun); finalize
- 2026-12-12 phase execute → finalize
