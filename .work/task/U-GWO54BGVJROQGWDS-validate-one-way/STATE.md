---
phase: finalize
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
Content values say they are invalid in one shape, and "check" stays the pump's word: a content struct validates itself with `validate(&self) -> Result<(), String>`, a check against another value is `validate_against_<that>`, a bare value has a free `validate_<noun>`, and the caller adds where the value sits. One way of doing one thing is a pillar.

## Scope
In:
- `fault()` becomes `MorkBlockTable::validate`, `MorkShape::validate` (naming its own fields; callers add `shape.`) and `MorkWorldgen::validate_against_blocks`.
- `check_pump_limits` becomes `MorkPumpLimits::validate`.
- `check_remote_easing` becomes `MorkRemoteEasing::validate`. The two easing values are a data clump of the same standing as `MorkPumpLimits` and `MorkHabitus`, so they become one `repr(C)` record through `client.json` (`world.remote_easing`), `MorkSettings` and `MorkConfig`. The key moves once, to its final name: `blend_per_s`, as `stream_kbit_per_s` (B-FJ3OAWGDSWTJT5DB), and `carry_ms`.
- `check_player_text` becomes the free `validate_player_text`, as `validate_entry_key`; the texts stay `String`.
- `check_for_tick` becomes `validate_against_tick`; `entry_key` and `file_name` become `validate_entry_key` and `validate_file_name`; `ranged` folds into one generic `between`.
- `ExtentContent::check(name, least)` becomes `ExtentContent::validate`; `between` and `within` are public, so the C API uses them too.
- `check_kinds` becomes `DollsContent::validate_against_actors`, `UiContent::check_source` the free `validate_script_source`, `Doll::check_eye` `validate_eye_height` (keeping `LoadError`).
- The C API validates through `MorkConfig::validate`, thread ranges included, mapped once to `BadArgument`; the server validates in three `map_err(refused)?` lines.

Out:
- `capi/src/actors.rs#check_session`: it judges a session block's size against a spec, not a content value, and returns a `MorkResult`.
- `turn_rate_degrees_per_second` in `dolls.json`, which spells the second out where the other keys abbreviate it (B-FJ3OAWGDSWTJT5DB).
- Records and other units' docs whose refs name the old symbols: the lead edits them on main.

## Context & constraints
A refactor: behaviour stays, and every message keeps its words but for the easing's key (`world.remote_easing.blend_per_s`, `world.remote_easing.carry_ms`). The C ABI changes (`MorkConfig`, `MorkSettings`), so `MORK_API_VERSION` moves; the branch carries 22, and the lead assigns the number at merge.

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
The lead's steps: the Harvest record edits in the merge to main, MORK_API_VERSION, finalize.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- One shape: `rg '\.check\(|\bfault\(|check_pump_limits|check_remote_easing|check_player_text|check_for_tick|\branged\b|\bentry_key\b|\bfile_name\(|check_kinds|check_source|check_eye|remote_blend|blend_per_second'` over the code (not `.work`) finds only: std's `file_name()` (`core/tests/doll.rs`, `core/src/net/trust.rs`); a local closure `fault` in `core/src/actors/doll.rs`; `Worst::check` in `core/tests/actor_conformance.rs`, a test's tolerance comparison, not a validator; and `capi/src/remotes.rs#Easing`'s runtime `blend_per_second: f32`, beside its `carry_seconds`, the converted form, not content. `check_session` stays, as Scope says. `ExtentContent::validate` holds each way to 0..=WORLD_HEIGHT_METRES; the sim reach's floor of 1 is two `between` lines in `ServerContent::validate` ahead of it, so every message keeps its words.
- The C API: `MorkConfig::validate` (`capi/src/state.rs`), thread ranges through the now public `within`, called once in `footprint` with one `map_err`; `server/src/server.rs#start` three `map_err(refused)?` lines; `core/src/session.rs` reads `validate().is_ok()` and `validate_against_blocks(table).is_ok()`.
- Messages: the pump's, the easing's and the shape's methods name their own fields and the callers add `pump.`, `world.remote_easing.`, `shape.`, so the pump's and the shape's read as before; the player texts', the keys', the file names', the UI script's, the doll kinds' and the eye height's are unchanged.
- CI on a5fb8b4 (the re-check's fixes, merged with origin/main at e56d85e): https://github.com/roobie/mork/actions/runs/48188875129 green, linux 9m44s, windows 2m46s. Before: CI on 9ee0338 (the review's fixes, merged with origin/main at a334563): https://github.com/roobie/mork/actions/runs/48186670688 green, linux 9m36s, windows 2m30s. Earlier: https://github.com/roobie/mork/actions/runs/48182619282 green (linux, windows) before the review's fixes.
- Merged to main: merge/validate-one-way CI 48191291404 green (linux, windows); MORK_API_VERSION 22.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision (D-P47MGYQK4IQPVQZO): one way to say a content value is invalid. (1) A content struct checks itself with `validate(&self) -> Result<(), String>`, no arguments; its message names only its own fields and the caller adds the prefix. (2) A check that needs another value is `validate_against_<that>(&self, that)`. (3) A bare value (a key, a file name, a text, bytes) has a free `validate_<noun>(what, value)` returning the whole message; numbers use `between` or `within`. (4) A typed bare value validates on construction through `serde(try_from)` and has no validate. (5) "check" is the pump's word and names no validation. (6) Loaders outside content keep their own error type under the same names (`Doll::validate_eye_height` returns `LoadError`). (7) C API entry points map any Err to `MorkResult::BadArgument`. Not a content value, so outside the rule: `capi/src/actors.rs#check_session`, which judges a session block's size. Why: one way of doing one thing (PILLARS); a data clump such as the easing pair takes a record of its own, as `MorkPumpLimits` and `MorkHabitus` do. refs: `core/src/content/mod.rs#Content`, `#between`, `#validate_entry_key`, `core/src/content/habitus.rs#validate_against_tick`
- [x] backlog (records, lead on main at merge): D-4SQBHPR4NLSROU5T line 12 `core/src/world/block.rs#fault` → `#validate`, line 25 `MorkBlockTable::fault` → `MorkBlockTable::validate`; D-H5IHV2IDAGC7ZF3S delete line 9 (`#check_pump_limits`; line 8 already names `MorkPumpLimits`); D-KXNRJ3JUHPPXMNEZ line 11 → `#validate_entry_key`; D-2A5WZM4ZFZPHHUAU line 10 `doll.rs#check_eye` → `#validate_eye_height`; B-BCBM5NPZW5TPH7GH line 14 `mod.rs#entry_key` → `#validate_entry_key`; B-I7UWNYQ6KRCGTOBA lines 8 and 12 `check_for_tick` → `validate_against_tick`; B-FJ3OAWGDSWTJT5DB lines 8 and 11: `remote_blend_per_second` is now `world.remote_easing.blend_per_s`, so drop it from the list, and add `turn_rate_degrees_per_second` (`dolls.json`), which spells out the second; B-GE4IO7DBECSNTNTK line 14 `check_kinds` → `validate_against_actors`; task/doll-mesh STATE line 23 `Doll::check_eye` → `Doll::validate_eye_height`
- [x] perf: none: a refactor of load- and start-time checks; no path a frame or a tick runs changed
- [x] process (dropped: a harness guard, not this repo's process): the worktree guard refuses a Bash call that chains `cd` with git or a heredoc script; plain separate calls work

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 coded; merged origin/main at 1725724; MORK_API_VERSION 22 pending the lead's number
- 2026-12-09 CI run 48178368854 failed to compile: generic between moved its bounds; T is Copy now. Targeted cargo test -p mork-core --lib content:: passes (32)
- 2026-12-09 CI run 48182619282 green: linux 9m55s, windows 2m36s
- 2026-12-09 the Fable review's fixes: merged origin/main (a334563), PlayerText dropped, check_kinds/check_source/check_eye renamed, validate_against_blocks, MorkConfig::validate, blend_per_s
- 2026-12-09 CI run 48186670688 green on 9ee0338: linux 9m36s, windows 2m30s
- 2026-12-09 the Fable re-check's fixes: ExtentContent::validate, between and within public for MorkConfig::validate
- 2026-12-09 CI run 48188875129 green on a5fb8b4: linux 9m44s, windows 2m46s
- 2026-12-09 phase execute → finalize
