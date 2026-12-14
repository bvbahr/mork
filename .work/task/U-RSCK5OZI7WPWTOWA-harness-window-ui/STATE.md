---
phase: finalize
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - tools/harness/src/main.rs's crate doc names the run table and the supervision modules (layout, process, server, run/).
  - tools/harness/src/sys.rs's module doc and adopt_orphans say they serve every supervised run.
  - the suite's 'window ui' drawn step is green with every shot it checks present, run by `harness run window-ui`; scripts/window-ui.sh is deleted
  - its guards come from run::guards per PLAN Q4, the changed server that serves three windowed clients in turn included
  - L-G43VZPUGZADF4NJD's and L-BYCWSZLDV5GKW3NJ's points hold, shown in Evidence
  - tools/harness/src/main.rs's crate doc names the run table and the supervision modules; sys.rs's module doc and adopt_orphans say they serve every supervised run
  - check, analysis, test and dev-proc check pass; the suite's 'window ui' step time is in Evidence
---

# task/harness-window-ui

## Purpose
harness-process S4: window-ui runs in the harness (S1's server start and end, S3's window), so every suite step reaps the servers it ends; and the crate's module docs name the run table and the supervisor (B-FTCFRFB27HLH6SND).

## Scope
In:
- Port `scripts/window-ui.sh` to `tools/harness/src/run/window_ui.rs` (`harness run window-ui`) on S1's `Server`, S2's `run::guards`, and S3's `WindowClient`.
- Repoint callers and content set headers (`scripts/test.sh`, `content/sets/{skewed,devtools-denied,short-view-distance}.content.ts`) and delete `scripts/window-ui.sh`.
- Folded-in B-FTCFRFB27HLH6SND: update `tools/harness/src/main.rs`'s crate doc to name the run table (`runs.rs`) and supervision modules (`layout.rs`, `process.rs`, `server.rs`, `window.rs`, `run/`), and `tools/harness/src/sys.rs`'s module doc and `adopt_orphans` to say they serve every supervised run.
- Add `sys::is_root()` (`libc::geteuid() == 0`) for the non-root read-only directory check in `window-ui`, and remove `#[allow(dead_code)]` on `window::Assets::Default`.

Out:
- Frame-judgement and remaining shell scripts (S5, S7, S8).
- Parallelizing `window-ui`'s serial visits (separate backlog candidate on the slice).
- Editing durable `.work/` records or other units' documents (listed in Harvest for the lead on main).

## Context & constraints
- Builds on S1 (`sys`, `process`, `server`, `layout`), S2 (`run::guards`), S3 (`window`, `run/window_smoke`, `run/window_play`), and S6 (`runs.rs`).
- Every guard is derived from compiled content plus `guards::GUARD_MARGIN` (PLAN.md Q4), with no literal guard.
- Closes B-T3TEPUFKCBJGZE7B by construction: `known-servers-unusable`'s server is stopped and reaped via `Server::stop` (`Process::drop`), and every supervised run adopts and reaps descendants under `Supervisor`.
- Preserves L-G43VZPUGZADF4NJD (separate `--ui-shots` folders for `unforgotten`, `forget`, and `cache-unusable`), L-BYCWSZLDV5GKW3NJ (`short-view-distance` for in-world `trusted` and `forget` visits), L-U66MKZ6KWRNXYS3O (devtools granted/denied ride `trusted` and `forget`), and L-YRNJK3TXR3K7JSKU (`--shot` on `trusted` and `forget`, `quit` click on all other visits).

### Origin
Promoted from backlog: B-FTCFRFB27HLH6SND The harness's module doc comments name the run table and the process supervisor

### Why
Since S6 and S1, the harness's crate-level doc still lists only the measurement modules. sys.rs still says its signals and orphan adoption serve a trial's rung run, but every supervised `harness run` now uses them. A reader who starts from those comments misses half the crate (overarching review 53, finding 4).

### Done-when
- tools/harness/src/main.rs's crate doc names the run table and the supervision modules (layout, process, server, run/).
- tools/harness/src/sys.rs's module doc and adopt_orphans say they serve every supervised run.

### Notes
Fold this into the next harness-process step that touches main.rs or sys.rs, after S3 merges, since S3 edits sys.rs.


## Next
Merged to main; finalize: harvest, then close.

## Evidence
- `tools/harness/src/main.rs` crate doc names the run table (`runs.rs`) and supervision modules (`layout.rs`, `process.rs`, `server.rs`, `window.rs`, `run/`); `USAGE` documents `run window-ui`.
- `tools/harness/src/sys.rs` module doc and `adopt_orphans` state they serve every supervised run (`process.rs`, `trial/rung.rs`).
- `tools/harness/src/run/window_ui.rs` replaces `scripts/window-ui.sh` (deleted); `scripts/test.sh` runs `drawn_step "window ui" harness run window-ui`.
- Guards derived in `window_ui::Guards::derive` from `ClientTiming`, `ServerTiming`, `VISIT_TICKS`, named per-scenario `--ui-clicks` constants (`visit_attempts`, counting initial join + each `retry` and `forget`), and `guards::GUARD_MARGIN` (zero literal guards, no `ViewTiming`), proved by `run::window_ui::tests::guards_derive_every_client_and_server_deadline_with_one_margin` (using distinct `tick_hz` for `base_server` and `denied_server`) and `cache_unusable_line_matcher_requires_folder_and_os_error` (both pass in 0.00 s):
  - `declined` client: `client_guard(2, base.visit_timeout, 0)`; server (`skewed`): `server_guard(&[declined_span], skewed.idle_timeout)`.
  - `trusted` client: `client_guard(2, svd.visit_timeout, ticks_span(VISIT_TICKS, base.tick_hz))`; server (`base`): `server_guard(&[trusted_span], base.idle_timeout)`.
  - `changed` client: `client_guard(1, base.visit_timeout, 0)`; `unforgotten` client: `client_guard(2, base.visit_timeout, 0)`; `forget` client: `client_guard(3, svd.visit_timeout, ticks_span(VISIT_TICKS, denied.tick_hz))`; `changed` server (`devtools-denied`): `server_guard(&[changed_span, unforgotten_span, forget_span], denied.idle_timeout)` (one `GUARD_MARGIN` across all three visits).
  - `known-servers-unusable` client: `client_guard(1, base.visit_timeout, 0)`; server (`base`): `server_guard(&[unusable_span], base.idle_timeout)` (stopped and reaped with `server.stop()`).
  - `key-unusable` and `cache-unusable` clients: `no_join_client_guard()`.
- Review 1 (`U-RSCK5OZI7WPWTOWA-review1.md`, commit `0811ef5a`) addressed:
  - Must 1: confirmed `guards_derive_every_client_and_server_deadline_with_one_margin` failed on the `forget` attempt undercount (`left: 60s, right: 90s` on `unforgotten_client`) before fixing; named each joining scenario's `--ui-clicks` constant once and derived attempt counts via `visit_attempts` so clicks and guards cannot disagree.
  - Should 2: replaced `ViewTiming::viewpoint_span` with `guards::ticks_span(VISIT_TICKS, <server>.tick_hz)` for `trusted` and `forget`, dropped `ViewTiming` from `window_ui.rs`, and gave `base_server` (20 Hz) and `denied_server` (50 Hz) distinct tick rates in the unit test.
  - Nit 3: formatted `VISIT_TICKS` once on `Context::visit_ticks_arg` for all six `--ticks` arguments.
  - Nit 4: narrowed the two `#[allow(dead_code)]` reasons in `tools/harness/src/window.rs` to `S7/S8` and corrected the checked shot count below to 18.
- L-G43VZPUGZADF4NJD held: `unforgotten`, `forget`, and `cache-unusable` write `--ui-shots` into separate subdirectories under `window-ui-shots/`, preserving `changed.png` and `not-started.png`; all 18 checked PNG shots verified present and non-empty.
- L-BYCWSZLDV5GKW3NJ held: `trusted` and `forget` (in-world visits) run on `short-view-distance`; `window ui` step took 3 s (down from 4 s).
- Before/after on build host (unmeasured, post-review-1 fixes):
  - `mise run check`: 25 s → 4 s (budget 60 s), PASS.
  - `mise run analysis`: 12 s → 11 s (budget 60 s), PASS.
  - `mise run test`: 93 s → 91 s (budget 151 s), PASS; `window ui` step: 4 s → 3 s.
- `rg "window-ui\.sh" --glob '!.work/**'`: zero matches outside `.work/`.
- `dev-proc check`: only the 4 expected durable-learning `refs: scripts/window-ui.sh` errors (to be repointed on main by the lead); zero errors on `U-RSCK5OZI7WPWTOWA`.
- Lead: carbon review 1 (fix first: 1 Must, 1 Should, 2 Nit) fixed in 737af81e and checked by the lead; records repointed on the branch (d553827a): the four window-ui learnings now cite tools/harness/src/run/window_ui.rs, test-shape DESIGN's guard row drops window-ui.sh, B-T3TEPUFKCBJGZE7B stays open with a note (frames.sh, ui-screen, window-smoke still kill servers unreaped until S7/S8). CI 49354464080 on d6cb2cd6: check 21 s, analysis 20 s, suite 99 s. Counted measured run of d6cb2cd6 on the measuring host: 117 s of 151, others 3.9 %, powersave.

## Harvest
- [x] perf: no performance work beyond keeping L-BYCWSZLDV5GKW3NJ (`short-view-distance`) and L-U66MKZ6KWRNXYS3O (devtools riding `trusted`/`forget`); `window ui` step dropped from 4 s to 3 s locally (unmeasured), `check` 7 s / 60 s, `analysis` 11 s / 60 s, `test` 91 s / 151 s. Parallelizing independent `window-ui` visits remains a separate backlog candidate on the parent slice.
- [x] records (lead on main; done in d553827a, B-T3TEPUFKCBJGZE7B kept open with a note; the devtools units' mentions are evidence of their time and stay): repoint `scripts/window-ui.sh` to `tools/harness/src/run/window_ui.rs` (`harness run window-ui`) in `L-G43VZPUGZADF4NJD`, `L-BYCWSZLDV5GKW3NJ`, `L-U66MKZ6KWRNXYS3O`, and `L-YRNJK3TXR3K7JSKU` (window-ui half); close `B-T3TEPUFKCBJGZE7B` (met by construction); note open units naming `window-ui.sh` (`slice/test-shape/DESIGN.md`, `task/devtools-keys/STATE.md`, `task/devtools-tracer/STATE.md`).

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
- 2026-12-14 ported window-ui to `harness run window-ui`, updated crate/sys docs (B-FTCFRFB27HLH6SND), deleted `scripts/window-ui.sh`, verified check/analysis/test green
- 2026-12-14 addressed review 1 findings (derived visit attempts from named `--ui-clicks` constants including `forget`, switched `trusted`/`forget` stay to `ticks_span` and dropped `ViewTiming`, shared `VISIT_TICKS` with `--ticks`, narrowed `window.rs` allow comments and fixed shot count to 18); re-verified check/analysis/test/dev-proc check
- 2026-12-14 phase execute → finalize
