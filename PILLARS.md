---
read_if:
  - you are adding or changing a value, a mechanism or a content file, in C or in Rust
  - you are writing or reviewing a doc, a comment or a commit and need the reason behind zero drift
  - you are changing a lint, a check, a CI step or a time budget
  - you are changing how skelly-assets reaches the repository
  - you are changing the core's C API, its header or the way the client calls it
---

# Pillars

Rules every change is held to, whichever language it is in. Each states its reason and names the
file that enforces it, because a rule without a reason is followed until it is inconvenient, and a
fact copied out of its enforcing file is wrong the day that file changes.

## Content holds the values; code holds the mechanisms

A number a designer or a modder might want different is content; the code that uses it is a
mechanism. Then a new entry that selects an existing mechanism needs no code edit, and changing a
value needs no rebuild. The content types and their bounds are in `core/src/content/`; the files
are TypeScript under `content/`, or in a private game's folder outside this repository, evaluated and
compiled to the JSON both peers read (`tools/content`).

Code owns what content cannot be allowed to say: what makes the state impossible, the wire format,
memory safety. It states those bounds and checks content against them at load. Content that is
missing, unknown or out of bounds is an error at load, never a silent default at run time: a
fallback hides a content mistake as a bug somewhere else, and agents copy the fallbacks they find.

A literal in code is acceptable when it is an impossibility, a unit conversion or a limit of the
mechanism itself, and carries a named constant that says which. Anything else is content.

## Typed moddability

A mod changes content, never the engine's code, and every change is typed, checked at load and
attributed; a UI mod is client-side Luau the player installs (D-KLDRXVXUNT5YLWRL). The
types live in one place per language, and the C client's are generated from the Rust source so the
two cannot disagree (`scripts/header.sh`). A mod states only what it changes; restating content to
change part of it freezes the base as of that writing and is a defect in the mechanism, not in the mod.

The C client never parses content itself. It asks the core, which validates it once, in Rust.

## Zero drift

A sentence a code change can make false, without anyone touching it, will eventually be false, and
readers act on it. So code, tests and types hold what and how, and prose holds only why and when.

- Cue code by path and symbol, not by copying it into a doc. Counts, lists, flags and durations
  belong to the file that enforces them.
- Replace superseded text; do not append amendments to it.
- Generated artifacts are never committed, so they cannot be stale.
- Where two files must agree, a test says so. Add the pair and its check to [Agreements](#agreements).
- A branch keeps its own unit's documents current in the same commits as its change, and the lead
  keeps the records and the rest of `.work/` on main (`AGENTS.md`); a unit's documents are deleted
  when it finishes, and what lasts is a decision or a learning.

### Agreements

These are the boundaries where a change on one side could still compile on the other. Prefer
one source to two; for generated or shared definitions the check exercises the consumer.

| Files or sets | Check |
| --- | --- |
| `capi/src/` constants ↔ `core/src/` bounds | `const` assertions in `capi/src/{actors,lights,settings,state}.rs` |
| `capi/{src/ffi.rs,cbindgen.toml,build.rs}` ↔ generated `mork_core.h` ↔ `client/src/` | `scripts/{header,lint-c}.sh`; `harness run client-test` other-digest client |
| `content/sets/` and its TypeScript imports ↔ `tools/content/evaluate.mjs` ↔ `core/src/content/` | `scripts/check.sh` typechecks; `scripts/content.sh` compiles every set through `local.rs#validate_folder`; `tools/content/tests/{overlay,rules,sets}.rs` |
| `content/sets/horde-near.ts` (where a told horde stands, `WALK_REACH_M`) ↔ `capi/src/crowd.rs#framed_at`, `core/src/content/crowd.rs#CROWD_WALK_REACH_M` | `capi/src/crowd/tests.rs#the_told_horde_stands_where_the_framed_crowd_does` |
| a private game's `{packs,sets,lib}` ↔ the public `content/` it imports ↔ `tools/content/{evaluate.mjs,src/lib.rs}` | `scripts/private-content-test.sh` and `tools/content/tests/{purity,sets}.rs`, with made-up games; `mise run private-content check <game>` for a real one |
| `core/src/content/{shared,local}.rs` ↔ content schemas and `core/src/identity.rs` | `content/mod.rs` doc tests, `content/shared/tests.rs`, `identity/tests.rs` structural sources, `tools/content/tests/identity.rs` |
| `tools/plants/gen.mjs` ↔ `client/src/plants_scene.{h,c}` (the plants' mesh bundle) ↔ `MORK_PLANT_SHAPES`, `MORK_CRACK_STAGES`, `MORK_PLANT_SIDES` | `plants_mesh_table_read` refuses another version, other counts or a range that does not fit; `client/src/plants_scene_test.c` reads the embedded bundle |
| `core/src/protocol.rs` ↔ `world/{codec,hash,sky,voxel}.rs`, `identity.rs`, shared schemas ↔ both peers | `protocol.rs` source, message and ALPN pins; `harness run client-test` joins and content fetch |
| `assets/skelly-release.json` and `assets/figures.json` ↔ `content/shared/assets.ts` | `tools/assets/tests/pin.rs` |
| `assets/skelly-release.json` ↔ `tools/fixtures/reference.pin` and the release's tag | `tools/assets/tests/pin.rs`; CI `assets -- --remote` |
| `art/`, `tools/figures/` and `assets/ual.json` ↔ `assets/figures.json` | `tools/figures/bake.mjs`, run by `mise run assets`, refuses a bake whose bytes differ from the pin |
| Asset packs and stamp ↔ `tools/harness/src/layout.rs` and `core/src/actors/` ↔ `tools/fixtures/` | `actors/stamp.rs` stamp-name test; `core/tests/{manifest,actor_conformance}.rs` |
| `content/ui/types.luau` ↔ `client/src/ui_*.c` and scripts | `tools/harness/tests/checkout/view.rs`; `ui_test_main.c#test_types`; `scripts/ui-analyze.sh` |
| `content/ui/base.luau` and `content/local/{declines,start_failures,client}.ts` ↔ `content/local/en.ts` | `core/src/content/player_text.rs` (`every_player_text_in_base_is_an_id_in_the_base_language`, `the_shipped_script_keeps_the_display_type_boundary`); `core/src/content/player_text/script.rs`; `client/tests/ui-rejects/*.luau` via `scripts/ui-analyze.sh` |
| `core/src/content/keys.rs` ↔ `client/src/walk.c` ↔ `client/src/window_main.c` ↔ sokol | `every_key_the_client_holds_is_listed_once`, `walk_test.c`'s row coverage of the held keys, and `static_assert`s (`walk.c`'s count, `window_main.c`'s sokol codes) |
| `core/src/world/cone.rs` ↔ `capi/src/beams.rs` ↔ `client/src/beams.h` | `const` assertions in `beams.rs`; `the_shader_finds_each_voxel_and_block_in_the_published_words` |
| `core/src/world/mesh.rs` ↔ `client/src/{terrain,actors_render,carried,sky}.{c,h}` | `a_quad_keeps_what_it_was_made_of`, `the_copies_stand_for_the_shaders_as_they_are_written` |
| `core/src/session.rs` (`page_header`) and `core/src/world/slope.rs` (`RISE_ONE`) ↔ `client/src/{terrain,terrain_cull}.c` | `a_page_s_count_reads_back_from_one_quad_to_the_most`; `the_culler_s_floor_slope_has_the_header_its_page_would`; `client/src/terrain_cull_test.c#a_floor_slope_is_seen_at_a_frustum_s_and_a_sector_s_edge` |
| `client/src/actors_cull.c` ↔ `client/src/actors_render.c` (the actor vertex stage's arithmetic) | `client/src/actors_cull_test.c#every_vertex_drawn_lies_in_its_box`; `the_actor_vertex_stage_places_a_vertex_as_the_cull_reckons_it` |
| `client/src/{terrain,actors_render,block_mark,block_mark_render}.{c,h}` ↔ `{sky,carried,beams}.h` (C, sokol and GLSL) | `tools/harness/tests/checkout/uniforms.rs` |
| `mise.toml` ↔ `mise-tasks/prerequisites.tsv`, `scripts/{build,env}.sh` | `tools/harness/tests/checkout.rs` setup test; `scripts/prune-builds-test.sh` checkout key |
| `.github/workflows/ci.yml` ↔ `mise-tasks/`, `.config/nextest.toml`, `scripts/{test,ci-shots,suite-times}.sh` | `tools/harness/tests/checkout.rs` CI tests (including check → analysis → test order); `windows-run` checks the staged binaries and test names |
| `client/deps.pin` ↔ vendor sources; `client/*.txt` ↔ client includes and calls | `scripts/{deps,build,lint-c}.sh` |
| `.config/{nextest.toml,test-targets.txt}` ↔ `server/tests/servers.txt` and server tests (including `world.rs`) | `tools/harness/src/suite_times.rs` world group test; `scripts/test.sh` ledger and CI suite-targets; `server/tests/support/ledger.rs` |
| `.config/wall-windows.txt` ↔ tests | `scripts/{wall-check,wall-check-test}.sh` |
| `tools/harness/trials.json` ↔ `content/sets/`, `scripts/scenarios.sh`, `server/tests/support/mod.rs` | `tools/harness/src/trial/plan.rs` checkout and view-rung tests; `harness scenarios judge` |
| `capi/src/{timings,profile}.rs` ↔ `tools/harness/src/{timing,profile}.rs` | `harness run window-play` reads the played client's profile |
| `client/src/{report,measure,display,display_line,actors_scene,window_main,visit,beam_exposure}.*` ↔ `tools/harness/src/{report,timing,frames}.rs` | `harness run window-smoke` (no assets: it draws no actor) and `harness run window-ui`'s trusted visit (assets: it holds the actors table, which its log must say, `memory session actors:`) read the real client log through `ClientReport::read`; `tools/harness/src/{report,timing,frames}.rs` tests |
| `client/src/png.c` ↔ `tools/harness/src/picture.rs` (the form of a saved picture) | `harness run window-ui`, which reads its shots for the aimed block's mark; `picture.rs` tests |
| `capi/src/walk_report.rs` ↔ `tools/harness/src/report.rs` (`walk moving:` / `walk stationary:`, and the `settling` forms, `refetches:`, `settled:` and `builds:` lines of `client/src/{window_main,visit}.c`) and `tools/harness/src/frame_gates.rs#walk` | `capi/src/walk_report.rs#builds_report_line_matches_frames_judge` and `walk_report_text_satisfies_the_walk_gate` |
| `core/src/predict/builds.rs#BuildReportLine` ↔ `tools/harness/src/report.rs#parse_builds_predicted` and `tools/harness/src/frame_gates.rs#build` (`builds predicted:`) | `capi/src/walk_report.rs#builds_report_line_matches_frames_judge` and `builds_report_line_satisfies_the_build_gate` |
| `scripts/{test,budget,bundle,bundle-run,deploy}.sh` ↔ `tools/harness/src/{identity,runs,stamp,verdict,wait}.rs` | `scripts/measure-test.sh`; `bundle_run_handles_every_run_in_the_harness_table`; `a_client_and_a_server_built_from_different_code_name_nothing` |
| `test-support/src/wall.rs#figure_line` (the `figure` lines tests print) ↔ `tools/harness/src/figures.rs#world_figures` | `test-support/src/wall.rs#a_figure_line_is_read_by_the_measured_runs_reader` |
| `tools/harness/src/layout.rs` ↔ `scripts/{env,deploy,trial}.sh` | `tools/harness/tests/checkout.rs` (`the_harness_layout_agrees_with_env_deploy_and_trial`, which covers the shipped and the measured content tree) |
| `scripts/{env,test,deploy,bundle,bundle-archive,bundle-run}.sh` ↔ `test-support/src/content.rs#root`, `tools/content` (the measured view's tree) | `tools/content/tests/measured.rs`; `scripts/measure-test.sh` (a deploy's bundle is of the measured tree, an archive's of the shipped one, and a measuring run from a shipped one under a deploy is refused); `mork-server::world viewer` (the suite runs the measured view) |

## The core's C API is a contract

The C API is the only thing the C client and the Rust core agree on, and C cannot see Rust's
types, so what Rust's compiler would guard on one side the API guards itself (`capi/src/ffi.rs`).
An error is a result the C compiler makes the caller look at, because an error nobody reads
turns into a crash somewhere else (`capi/cbindgen.toml`, checked by `scripts/header.sh` and
`scripts/lint-c.sh`). Output is written only when a call succeeds, so a caller can never act on
half a result; the exceptions are `why`, the reason a call gives, which every return writes, and the
content calls' `decline`, whether their failure declines the join at hand, which each of their returns writes
once the call reaches the core its handle names: a call refused before then writes `why` but not `decline`,
because the decline is that core's to decide.
Everything from C is checked before Rust believes it: a value Rust's types forbid is undefined
behaviour, not an error, so a flag crosses as a byte, 0 or 1, never as a `bool`.

The client asks and the core answers. The core never calls back, lends the client nothing but
views into the blocks the client lent it, and aborts on a panic, because a core whose state is
broken cannot be trusted with memory it shares with its own threads (D-WAITJHUJJGGWCIPM).
Single player goes through the same API and the same server as multiplayer, since a second path
is where the two would part (D-B55FU43Y54ZJ5EEM).

The header is generated by every build, which stamps it and the core beside it with the header's
own checksum, `MORK_API_DIGEST`. The client has the core check it before any call that passes a
struct the header lays out, which the core refuses until the check agreed, and stops on a core whose
digest differs; committing the header, or any number standing for it, would only add a copy that
can go stale.

## Static analysis

Each defect a tool can find is found before a test or a player finds it, so the check runs before
each commit in a clone that enables the hook (`.githooks/pre-commit`, whose header says how) and in
CI (`mise-tasks/check`, `.github/workflows/ci.yml`), and the whole-tree analysis runs in CI between
the check and the tests (`mise-tasks/analysis`, available locally on demand). Both have time
budgets (`CHECK_BUDGET_SECONDS`, `ANALYSIS_BUDGET_SECONDS`), enforced where they run: a slow check
gets skipped, and the analysis's budget keeps the cycle lean so times stay visible and never rise by
drift.

What each language is held to is configured, not described: Rust in `Cargo.toml` and
`clippy.toml`, TypeScript content in `content/tsconfig.json` and the JavaScript that remains (the
evaluator, `tools/fixtures`) type-checked in `scripts/check.sh`, so that no JavaScript goes unchecked, C in `.clang-tidy`, `scripts/lint-c.sh` and the lists under `client/`, shell in
`scripts/lint-shell.sh` (one shell, bash, failing on a failed pipeline head; git's recorded mode
tells a script from a library, so a lost exec bit fails the check rather than skip the lint; its
rules run in check and shellcheck in analysis), CI by the tools `mise-tasks/check`
and `mise-tasks/analysis` run. Memory safety is the reason `unsafe` and the C banned-function list exist:
Rust denies `unsafe` except in modules that say why at their top, and C has no type system to stop a
bad call, so a list does. Third-party C is compiled apart and is not held to these.

A lint is turned off at the narrowest place that needs it, with the reason beside it. A whole
workspace opts out only of a lint whose findings are noise everywhere, and says why where it does.

## Pinned assets

mork is to build its own models in this repository (D-CY5FH4CY3BX7P2ZV). What it still takes from
outside, today a skelly-assets release, is named by content and pinned by `assets/skelly-release.json`
so that a moved tag, a changed download or a content edit that outruns the pin is an error, not a
surprise in play; a moved tag is caught by `fetch --remote`, which CI runs. Downloads are cached by
digest (`tools/assets`), so a hit needs no network and one release never overwrites another's files.

The figures mork makes itself are baked from `art/` and named by content in the same way.
`assets/figures.json` pins what the bake gives, and `assets/ual.json` the two source files it takes its
skeleton and clips from. These are held by their bytes alone: `fetch --remote` checks the tag of the
skelly-assets release and not that of these sources.

## One reference machine

A number means something only beside the machine it ran on, so every performance budget of the
game is judged on one machine, the reference machine, and a measurement taken anywhere else is a
data point, not a judgement; the suite's time is the cycle's, judged on the measuring host
(below). A present claim in records, docs and code calls it by that term and never by its name,
which only `AGENTS.md`'s Drive and the machine's decision give, so that moving it is an edit there
and a new decision, not a sweep. A dated measurement may keep the name of the machine it ran on,
since that is history a later move must not rewrite. A measurement runs there from a bundle built on the build host
(`scripts/deploy.sh`), under the machine's measurement lock, and its stamp says what the machine
was doing (`tools/harness/src/stamp.rs`).

## The cycle stays lean

A suite that is long is run less, so the suite has a budget that counts the tests and not the builds
before them. A time means something only beside the load it ran under, so the whole suite is judged
on a quiet measuring host, not on the build host, whose load would void it, at each overarching
review and each milestone measure.
Only a measured run's time is judged. It waits for a quiet host before it starts, and one whose
conditions make its time or its failure mean nothing is void and run again. A shared runner's
speed swings the steps too much for CI to hold a budget, so CI holds none and a slow runner does
not block a merge. The rule is D-4DCUEZRCVRYPM5K4's; the judgement is
`tools/harness/src/verdict.rs#judge`, the budgets are in `mise.toml`. A budget is raised on purpose, in
review, with the reason, never by drift.
