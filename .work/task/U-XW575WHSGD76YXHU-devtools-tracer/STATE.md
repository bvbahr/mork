---
phase: execute
parent: U-EX6NCONVBB2LK22F
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - 'The shared core steps a `fly` mode: no gravity, the jump rises, a descend sinks, the walk''s keys move across at the kind''s flight speed, and the box still stops at floors, walls and ceilings and slides along walls (module tests in core/src/movement.rs)'
  - The mode is the actor's state and travels in the actors snapshot without growing the actor record (MAX_ACTORS unchanged); the input carries an optional mode and a descend flag, and a mode byte the wire does not name fails the input's decode, which ends the session (protocol module tests)
  - 'Content holds the values: a kind may fly only with a habitus `flight` part, whose speeds the load holds to the step''s held reach at the tick rate; the server''s `devtools.grant` (`everyone` or `nobody`) is `everyone` in the base content (content module tests)'
  - The server's welcome says, per mode, whether it admits it and why not; a granted player flies up, is stopped by a ceiling and lands again once it walks; a player the server does not grant flight is denied, counted, keeps walking and stays connected (phases of the shared walk scenarios)
  - '`env -u MORK_OUT mise run check` and `mise run test` pass on the branch tip'
---

# task/devtools-tracer

## Purpose
The first task of slice/devtools: F12 opens the devtools panel and flight works end to end. This run builds its server and core half, which rests on no question of the owner's sheet (DESIGN.md of the slice, "Flight and noclip under the server").

## Scope
In (the server and core half, PLAN.md of the slice, task 1):
- `fly` as a game-neutral movement mode of the shared core's step (`core/src/movement.rs`), the one collision step the server steps now and the client's prediction later;
- the mode as actor state, in the actors snapshot; the input's optional mode (D-TKTNTXRXZDPJEZTA) and its descend flag;
- content: the habitus's optional `flight` part with its bounded speeds, the server's `devtools.grant` in the base content granting everyone;
- the server's grant: the welcome's admission per mode with its reason, a mode not admitted denied and counted, the client kept;
- the C API carries what the server half adds (the mode and descend on an input, the mode on the view's player, the welcome's admissions in the view), so the client half only uses it;
- tests: the step's module tests in core, phases of the shared walk scenarios for grant and denial.

Out:
- the client half: the panel, F12, the tool list, the toggle node, keyboard navigation and the Luau UI wait for the owner's `panel-home` answer; the descend key (Left Shift) is the client half's, so the C client sends no descend and no mode yet;
- `fly_through` (noclip): task/devtools-noclip; the mode is a closed enum that takes it as a third value, which the actor record's mode bits already have room for;
- the playtest set and the `admins` grant: tasks 3 and 4 of the slice.

## Context & constraints
- The slice's DESIGN.md is the design; its Context names the records this is held to. D-3POLEMZNRYHNLS6C: game-neutral names (`fly`); D-276Z5EFVMZJ73CIW and D-EXHBTKQYWWCHTYMC: one step in the core; D-WBK5FRXWG7ZVCJJW: a mode not admitted is denied, a malformed input refused; D-6QHJOSKYWLWC7E27: a denial keeps the client; D-TKTNTXRXZDPJEZTA: a choice is an optional field of an input.
- L-LV4XWVD3MPHJB3NI: the actor record is at the datagram's limit, so the mode cannot be a byte of its own; it takes two bits of the flags byte, which leaves the incarnation five bits (32 incarnations of an id told apart instead of 128).
- A character keeps its position and facing between sessions, not its mode (`server/src/characters.rs`), so every join starts walking and a grant that changed between sessions is never outrun.
- AGENTS.md, Adding a test: the step's behaviour is tested in its module; grant and denial extend the walk scenarios' servers rather than start new ones.

## Next
The client half: the devtools panel as a Luau screen on the existing UI path (the owner, panel-home = luau-screen, drive-calls/2026-12-11-devtools), F12 opening it, flight and noclip toggled from the keyboard, the not-granted state shown; then the shots and the owner in play (slice/devtools' criteria). The Harvest stays for the task's finalize.

## Evidence
- Core step (criterion 1): a flier is never grounded, so the flag does not flicker as it rests on a floor; `core/src/movement.rs` module tests `a_flier_rises_hangs_and_sinks_at_its_climb_speed_and_keeps_its_mode`, `a_ceiling_stops_a_flier_rising`, `a_flier_moves_across_at_its_flight_speed_and_a_wall_stops_it_and_it_slides_along_it`, `a_flier_does_not_step_onto_a_ledge_and_a_walker_of_a_kind_with_no_flight_walks`, and the determinism test stepping a flier too.
- Wire (criterion 2): `core/src/protocol.rs` tests `an_input_s_mode_is_none_or_one_the_wire_names`, `an_actor_s_mode_is_told_beside_its_grounding_and_incarnation_and_an_unknown_one_is_refused`, `a_welcome_s_admission_the_wire_does_not_name_is_refused`; `ACTOR_BYTES` and `MAX_ACTORS` unchanged, the mode in two bits of the actor's flags byte; the wire pin moved. The C API checks a descend flag and a mode value from C (`capi/tests/c_api.rs`, `a_build_and_an_aim_are_checked_as_they_come_from_c`).
- Content (criterion 3): `a_kind_flies_only_by_a_flight_part_its_habitus_states` (`core/src/content/actors/tests.rs`), the habitus validation cases in `core/src/content/mod.rs`, `the_devtools_are_granted_to_everyone_or_nobody_and_the_base_grants_everyone` (`core/src/content/server.rs`); the grant's judgement in `server/src/devtools.rs`'s test.
- Server (criterion 4): `server/tests/scenarios/walk.rs`: the wall scenario's flight phase (the welcome admits both modes; the player rises until a placed ceiling stops it, hangs, flies back at that height and lands once it walks) and the determinism scenario under a server granting nobody (the welcome says NotGranted; each seat's ask is denied, counted once per seat, and every seat walks on to the same place). No new server: both phases extend existing scenarios. The pilot folds a mode as it folds a hand (`server/src/pilot.rs` test). The own actor's step lag takes a flight, and the coast of its landing, for no teleport (`capi/src/remotes/tests.rs`).
- Review: pi (claude-fable-5-2) on 6749a348 found no Must and five Should. Fixed: the step lag's bound (the kind's fastest, flight included) with its test; the unused `MorkMovementMode::name`; a flier's grounding; the evidence of criterion 5. Not taken: an `Unknown` zero admission for the view before a welcome, as the view's welcome fields are all meaningless before it (`player_actor` too) and its doc says so; the client half gates on the session's state. Its nits were taken but the protocol sources one (Harvest).
- Check and test (criterion 5): on 6749a348, `env -u MORK_OUT mise run check` passed and `mise run test` passed (841 Rust tests run, 841 passed, 7 skipped; the suite 94 s of its 151 s budget, unmeasured on the build host); again on 46a46230, after the review's fixes, both passed (841 run, 841 passed, 7 skipped; 90 s of 151 s, unmeasured); and on 5b8599fc, after the lead's review, both passed (841 run, 841 passed, 7 skipped; 104 s of 151 s, unmeasured).

## Harvest
- [x] decision (D-WVI7RZ4E2DOVIKAN): the movement mode rides in two bits of the actor's flags byte rather than a byte of its own, as the actor record is at the datagram's limit (L-LV4XWVD3MPHJB3NI); the incarnation narrows from seven bits to five, 32 incarnations of an id told apart instead of 128, which narrows further the wrap B-DB445PHF25GQVI2G is about
- [ ] decision: a flier stands on nothing (`grounded` is a walker's alone), so the flag never flickers with the descend key and the step lag and the pose read it one way
- [ ] backlog: `content/habitus.rs` holds part of a shared file's schema (the habitus, its flight among it), yet is no protocol source: the rule in `the_protocol_sources_are_the_layout_the_one_load_and_every_shared_files_schema` names only files that `impl Identified` or `Structural`, so a change to the habitus's schema moves no digest (predates this task; the movement values the wire carries are named by value in the protocol's tests)
- [ ] backlog: perf and feel: `approach` works per axis, so a walker or a flier turning sharply moves across up to about 8% past its top speed mid-turn, which the own step lag's bound (`fastest * seconds`) can then take for a teleport while a lag is live (predates this task)
- [ ] decision: flight is an optional habitus part, so a kind may fly only by stating it; the server judges its grant before the kind, so a server that grants nobody says NotGranted whatever the kind
- [ ] decision: a character re-enters walking at every join; the mode is not part of what a character keeps, so a grant withdrawn between sessions is never outrun
- [ ] backlog: the client half of task 1: the descend key (Left Shift), the panel, F12, the tool list and toggle, the Luau UI, the client asking for a mode, and the airborne doll pose for a flier (the remote step lag already carries a flier at its flight speed)
- [ ] backlog: the base flight speeds (player 10 m/s across, 6 m/s climb, 30 m/s² acceleration) are a first guess, the owner's to judge in play
- [ ] perf: done, nothing measured: an input grows by two bytes (descend and mode), the actor record not at all, and each actor's step takes one more branch; against the smallest measured figure on the path, the sim tick's busy p99 of 4.86 ms (D-6SOY4R5SXJMLFWWL), no measurable change is expected; not done, a measured run of a flier

## Log
- 2026-12-11 initialized
- 2026-12-11 purpose, scope and criteria of the server and core half written
- 2026-12-11 phase initialize → execute
- 2026-12-11 the server and core half built: the step, the content, the wire, the C API, the grant and the scenario phases
- 2026-12-11 pi review of 6749a348: 0 Must, 5 Should, 8 Nit; fixed but the view's default admission and the protocol sources gap
- 2026-12-11 the lead's review: MERGE; its S1 (admissions named by value in the wire test) and nits folded in; the mode-bits decision is the lead's to record at merge
- 2026-12-11 the server and core half merged to main as 6d0b76bf (branch CI 48806321132 on 64f517c2; check and the suite at the merge, 89 s of 151)
