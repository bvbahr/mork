---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - 'Content values say they are invalid in one shape: every fault() and free check_* becomes a validate method returning Result, check_for_tick takes the same shape naming what it checks against, entry_key and file_name read as verbs, ranged and between are one name'
  - capi/src/state.rs checks content in that one shape; no behaviour or message a test pins changes except by name
  - CI (linux, windows) is green
---

# task/validate-one-way

## Purpose
Content values say they are invalid in one shape: a `validate` method returning `Result<(), String>`, composed with `?`, the caller adding where the value sits. One way of doing one thing is a pillar.

## Scope
In: `fault()` on `MorkBlockTable`, `MorkShape` and `MorkWorldgen` becomes `validate`; `check_pump_limits` becomes `MorkPumpLimits::validate`; `check_remote_easing` becomes `MorkRemoteEasing::validate`, which needs the two easing values as one `repr(C)` struct (`world.remote_easing` in `client.json`, `MorkSettings::remote_easing`, `MorkConfig::remote_easing`); `check_player_text` becomes `PlayerText::validate` on a newtype the decline and start-failure texts hold; `check_for_tick` becomes `validate_against_tick`; `entry_key` and `file_name` become `validate_entry_key` and `validate_file_name`; `ranged` folds into a generic `between`; `capi/src/state.rs` and `server/src/server.rs` chain the checks with `and_then`.
Out: other `check_*` methods of the same kind (Harvest); records whose refs name the old symbols, which the lead edits on main.

## Context & constraints
A refactor: behaviour and error messages stay, but for the names that change (`world.remote_easing.blend_per_second`, `world.remote_easing.carry_ms`). The C ABI changes (`MorkConfig`, `MorkSettings`), so `MORK_API_VERSION` moves; the lead assigns the number (22 tentatively, as task/naming-calls-2 takes 21).

### Origin
Promoted from backlog: B-62M65JDQVDYBTNON One way for content values to say they are invalid

### Why
Content values say whether they are valid in several shapes: validate() returning Result across content, fault() returning Option on MorkBlockTable (core/src/world/block.rs) and twice in core/src/world/worldgen.rs, free check_* functions, a check_for_tick method, and entry_key and file_name validating under a noun. capi/src/state.rs mixes validate and fault in one condition. One way of doing one thing is a pillar; validate wins by count and composes with ?.

### Notes
From the overarching reviews of 2026-12-08 (part 3; the second's P10 widened it).
- Every fault() becomes validate().
- The free functions on a repr(C) content struct (check_pump_limits, check_remote_easing in core/src/content/client.rs; check_player_text) take the shape MorkHabitus::validate has, a method, or the reverse, one way for structs of equal standing; check_for_tick (core/src/content/habitus.rs, core/src/content/actors.rs) says what it checks against in the same shape.
- entry_key (core/src/content/mod.rs) and file_name (core/src/content/actors.rs) validate and read as nouns.
- ranged (habitus.rs) is between (mod.rs) for f32, with the same message under another name: one name.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
CI on task/validate-one-way; then the lead fixes the record refs (Harvest), assigns MORK_API_VERSION, and finalizes.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- One shape: `rg '\bfault\(|check_pump_limits|check_remote_easing|check_player_text|check_for_tick|\branged\b|\bentry_key\b'` over the code finds none (the one `fault(` left is a local closure in `core/src/actors/doll.rs`). `MorkBlockTable::validate`, `MorkShape::validate`, `MorkWorldgen::validate`, `MorkPumpLimits::validate`, `MorkRemoteEasing::validate`, `PlayerText::validate`, `MorkHabitus::validate_against_tick`, `HabitusTable::validate_against_tick`, `validate_entry_key`, `validate_file_name`, and one generic `between` in `core/src/content/mod.rs`.
- `capi/src/state.rs#footprint` and `server/src/server.rs#start` chain the checks with `and_then` into one `map_err`; `core/src/session.rs` reads `validate().is_ok()`.
- CI: https://github.com/roobie/mork/actions/runs/48182619282 green (linux, windows) on the branch merged with origin/main at 1725724.
- Messages: every one is kept word for word (the pump's and the easing's now say their field and the caller adds `pump.` and `world.remote_easing.`; the player texts' caller adds `the text for {what:?} is`), except the easing's, whose key moved to `world.remote_easing.{blend_per_second,carry_ms}`.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] backlog: more checks of the same kind under `check_*`: `FiguresContent::check_kinds` (`core/src/content/figures.rs`, dolls after naming-calls-2), `UiContent::check_source` (`core/src/content/ui.rs`), `Doll::check_eye` (`core/src/actors/doll.rs`, returns `LoadError`); `capi/src/actors.rs#check_session` returns a `MorkResult` and may rightly differ
- [ ] decision: a content value validates itself with a `validate` method returning `Result<(), String>` that names its own fields, the caller adding where it sits; a bare value (a key, a file name, a number) has a free `validate_*` or `between`/`within` helper; a value with context names it in the method (`validate_against_tick`)
- [ ] backlog (records, lead on main): refs to fix: D-4SQBHPR4NLSROU5T `core/src/world/block.rs#fault` → `#validate` and its text `MorkBlockTable::fault` → `MorkBlockTable::validate`; D-H5IHV2IDAGC7ZF3S `core/src/content/client.rs#check_pump_limits` → `#MorkPumpLimits`; D-KXNRJ3JUHPPXMNEZ `core/src/content/mod.rs#entry_key` → `#validate_entry_key`
- [ ] perf: none: a refactor of load- and start-time checks; no path a frame or a tick runs changed
- [ ] process: the worktree guard refuses a Bash call that chains `cd` with git or a heredoc script; plain separate calls work

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 coded; merged origin/main at 1725724; MORK_API_VERSION 22 pending the lead's number
- 2026-12-09 CI run 48178368854 failed to compile: generic between moved its bounds; T is Copy now. Targeted cargo test -p mork-core --lib content:: passes (32)
- 2026-12-09 CI run 48182619282 green: linux 9m55s, windows 2m36s
