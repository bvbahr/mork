---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - The join's refusal is 'declined' everywhere (wire, connection state, stats, C API, UI stage, content file and its types; JoinRefusal, refusals.json, UI_STAGE_REFUSED follow); 'refusal' is a want the server will not answer; build::Denied stays; capi::Refusal (a C API call that did not succeed) takes a name that is neither
  - 'The player''s key folder is ''player'': --player, player_dir, NoPlayerKey and their kin; ''identity'' keeps only content and build identity'
  - '''view'' stays for the C API''s borrowed snapshot and the UI''s view model; the named camera ones are viewpoints; view.json and its types are the look; the chunk volume is the view distance (view_horizontal_m and kin)'
  - The memory block has one name, the process block (not core block or the client's block); the voxel's block keeps its name
  - The client's held volume is the held volume, not a window (replica and its docs)
  - 'bool no longer crosses the C API: trusted in mork_core_trust and opaque in MorkBlockTable are u8, checked like every other input; MORK_API_VERSION bumps'
  - Records and PILLARS use the new words; CI green
---

# task/naming-calls

## Purpose
Apply the owner's naming calls of 2026-12-08 (drive-calls/2026-12-08-overarching.ask.json; the review's part 3, N1-N4, N9) across code, comments, docs, content and records, one term for one thing. Starts once slice/fit and slice/content are on main (both rename and move much of the same code).

## Scope
In: the seven calls as the lead gave them (declined join, player folder, the words for view, process block, held volume, no bool across the C API, prose follows): code, comments, docs, content, scripts, test names, PILLARS.md. One commit per call.
Out: records (decisions, learnings, backlog, other units), which the lead edits on main from the list in the report; renames the calls do not cover (the generic verb "refuse" for rejecting a malformed or out-of-bounds input, `refused_seq`, `MorkTrustVerdict::Refused`, `build::Denied`).

## Context & constraints
A pure rename keeps the wire; `PROTOCOL_VERSION` moves only if a message's bytes change. `MORK_API_VERSION` goes from main's 17 to 18 once, for all the calls. Validation on GitHub Actions; locally only targeted check, clippy, tests and the C lint.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Call 3: the words for view (viewpoints, the look, the view distance); "look" for a kind's model becomes its model.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Call 1, the join is declined: `JoinRefusal` is `protocol::Decline` (beside the want's `Refusal`), `MorkRefusal` is `MorkDecline`, the view's `refusal` is `decline`, `refusals.json` is `declines.json` (`DeclineContent`), `UI_STAGE_DECLINED` with the stage name "declined", Luau `Decline`; the client logs `declined:`; the server's `Gate::refuse` is `Gate::decline`. `capi::state::Refusal` is `CallError`, and the C API's non-Ok result is "an error" in its `must_use` texts, PILLARS, `header.sh` and `lint-c.sh`. `MORK_API_VERSION` 18. Wire unchanged. Local: `mise run check` passes; core and capi decline, start failure, protocol and settings tests pass.

- Call 2, the key folder is the player's: `MorkConfig::player_dir`, the client's `--player` (and `default_player_dir`), `MorkResult::NoPlayerKey`, `state::player_key`; the scripts pass `--player`. The server's own key, also called identity, is `key` (`server_key` in its main, `Server::start(options, key)`), and the scenarios of keys and trust are `server/tests/scenarios/keys.rs`. Local: `mise run check` passes; the c_api init tests pass.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
