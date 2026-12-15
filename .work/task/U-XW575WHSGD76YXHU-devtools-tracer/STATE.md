---
phase: execute
parent: U-EX6NCONVBB2LK22F
owner:
  - BR
  - claude
created: 2026-12-11
awaiting: owner
success_criteria:
  - 'The shared core steps a `fly` mode: no gravity, the jump rises, a descend sinks, the walk''s keys move across at the kind''s flight speed, and the box still stops at floors, walls and ceilings and slides along walls (module tests in core/src/movement.rs)'
  - The mode is the actor's state and travels in the actors snapshot without growing the actor record (MAX_ACTORS unchanged); the input carries an optional mode and a descend flag, and a mode byte the wire does not name fails the input's decode, which ends the session (protocol module tests)
  - 'Content holds the values: a kind may fly only with a habitus `flight` part, whose speeds the load holds to the step''s held reach at the tick rate; the server''s `devtools.grant` (`everyone` or `nobody`) is `everyone` in the base content (content module tests)'
  - The server's welcome says, per mode, whether it admits it and why not; a granted player flies up, is stopped by a ceiling and lands again once it walks; a player the server does not grant flight is denied, counted, keeps walking and stays connected (phases of the shared walk scenarios)
  - '`env -u MORK_OUT mise run check` and `mise run test` pass on the branch tip'
  - 'Content names the devtools key (`controls.devtools_key`, F12 in the base) and the tools (`devtools.enabled`, a bounded list of an id, words and a mechanism, checked at load), and the look colours the toggle and the keyboard cursor (core content tests, ui-test)'
  - 'In the windowed client joined to a server, the devtools key opens and closes the panel and Escape closes it; the panel lists content''s tools in content''s order and words, each a toggle reached and pressed from the keyboard alone, which asks the server for its mode; on a server that grants a tool to nobody the panel says so and keeps it off (window UI scenario phases and their shots, taken by key presses; ui-test)'
  - 'The client sends the mode a toggle asks for, the player flies where the server grants it and walks again when the toggle is pressed off (the window UI scenario''s log); C is held as the walk''s descend key, sent in the input''s descend flag (code, the server half''s tests of the flag)'
---

# task/devtools-tracer

## Purpose
The first task of slice/devtools: F12 opens the devtools panel and flight works end to end. Both halves are on main (server and core `6d0b76bf`, client `e3a5f371`; flight descend moved to C in `6b84889d`), built on the owner's answer, the panel a Luau screen on the UI path (drive-calls/2026-12-11-devtools).

## Scope
In, the client half (PLAN.md of the slice, task 1):
- content: `controls.devtools_key` (F12), `devtools.enabled` and its tools (id, words, mechanism `fly`), checked at load and handed to C; the look's toggle and keyboard cursor colours;
- the UI path: the view model's `devtools` while the panel is open; the `tool` intent with its tool, checked against the listed tools as the tree is built; the `toggle` node; keyboard navigation on every window;
- the client: the devtools key and Escape before the UI, the input and the pointer following the open panel, the mode a toggle asks for sent in the input, the held descend key (C);
- the panel in `content/ui/base.luau`; the README's controls;
- tests: ui-test (the toggle, the tool intent, the base panel, Down and Space), core content tests, and two phases of the window UI scenario, by key steps added to `--ui-clicks`.

Done, the server and core half (on main):
- `fly` as a game-neutral movement mode of the shared core's step (`core/src/movement.rs`), the one collision step the server steps now and the client's prediction later;
- the mode as actor state, in the actors snapshot; the input's optional mode (D-TKTNTXRXZDPJEZTA) and its descend flag;
- content: the habitus's optional `flight` part with its bounded speeds, the server's `devtools.grant` in the base content granting everyone;
- the server's grant: the welcome's admission per mode with its reason, a mode not admitted denied and counted, the client kept;
- the C API carries what the server half adds (the mode and descend on an input, the mode on the view's player, the welcome's admissions in the view), so the client half only uses it;
- tests: the step's module tests in core, phases of the shared walk scenarios for grant and denial.

Out:
- the airborne doll pose for a flier (Harvest);
- `fly_through` (noclip): task/devtools-noclip; the mode is a closed enum that takes it as a third value, which the actor record's mode bits already have room for;
- the playtest set and the `admins` grant: tasks 3 and 4 of the slice;
- the demo server for the owner's play: the lead's, once the branch is merged.

## Context & constraints
- The slice's DESIGN.md is the design; its Context names the records this is held to. D-3POLEMZNRYHNLS6C: game-neutral names (`fly`); D-276Z5EFVMZJ73CIW and D-EXHBTKQYWWCHTYMC: one step in the core; D-WBK5FRXWG7ZVCJJW: a mode not admitted is denied, a malformed input refused; D-6QHJOSKYWLWC7E27: a denial keeps the client; D-TKTNTXRXZDPJEZTA: a choice is an optional field of an input.
- L-LV4XWVD3MPHJB3NI: the actor record is at the datagram's limit, so the mode cannot be a byte of its own; it takes two bits of the flags byte, which leaves the incarnation five bits (32 incarnations of an id told apart instead of 128).
- A character keeps its position and facing between sessions, not its mode (`server/src/characters.rs`), so every join starts walking and a grant that changed between sessions is never outrun.
- AGENTS.md, Adding a test: the step's behaviour is tested in its module; grant and denial extend the walk scenarios' servers rather than start new ones.

## Next
Awaiting the owner: judge the panel's position, words, keyboard cursor, return to mouse look and flight speeds in play. The owner tried the tracer and asked for per-tool keys. Those shipped with the demo at d5d52d5a (project Log); task/devtools-keys tracks their feel. The tracer note and direction review are the lead's (B-JDMRHNF6XDQ5YYTL).

## Evidence
- Core step (criterion 1): a flier is never grounded, so the flag does not flicker as it rests on a floor; `core/src/movement.rs` module tests `a_flier_rises_hangs_and_sinks_at_its_climb_speed_and_keeps_its_mode`, `a_ceiling_stops_a_flier_rising`, `a_flier_moves_across_at_its_flight_speed_and_a_wall_stops_it_and_it_slides_along_it`, `a_flier_does_not_step_onto_a_ledge_and_a_walker_of_a_kind_with_no_flight_walks`, and the determinism test stepping a flier too.
- Wire (criterion 2): `core/src/protocol.rs` tests `an_input_s_mode_is_none_or_one_the_wire_names`, `an_actor_s_mode_is_told_beside_its_grounding_and_incarnation_and_an_unknown_one_is_refused`, `a_welcome_s_admission_the_wire_does_not_name_is_refused`; `ACTOR_BYTES` and `MAX_ACTORS` unchanged, the mode in two bits of the actor's flags byte; the wire pin moved. The C API checks a descend flag and a mode value from C (`capi/tests/c_api.rs`, `a_build_and_an_aim_are_checked_as_they_come_from_c`).
- Content (criterion 3): `a_kind_flies_only_by_a_flight_part_its_habitus_states` (`core/src/content/actors/tests.rs`), the habitus validation cases in `core/src/content/mod.rs`, `the_devtools_are_granted_to_everyone_or_nobody_and_the_base_grants_everyone` (`core/src/content/server.rs`); the grant's judgement in `server/src/devtools.rs`'s test.
- Server (criterion 4): `server/tests/scenarios/walk.rs`: the wall scenario's flight phase (the welcome admits both modes; the player rises until a placed ceiling stops it, hangs, flies back at that height and lands once it walks) and the determinism scenario under a server granting nobody (the welcome says NotGranted; each seat's ask is denied, counted once per seat, and every seat walks on to the same place). No new server: both phases extend existing scenarios. The pilot folds a mode as it folds a hand (`server/src/pilot.rs` test). The own actor's step lag takes a flight, and the coast of its landing, for no teleport (`capi/src/remotes/tests.rs`).
- Review: pi (claude-fable-5-2) on 6749a348 found no Must and five Should. Fixed: the step lag's bound (the kind's fastest, flight included) with its test; the unused `MorkMovementMode::name`; a flier's grounding; the evidence of criterion 5. Not taken: an `Unknown` zero admission for the view before a welcome, as the view's welcome fields are all meaningless before it (`player_actor` too) and its doc says so; the client half gates on the session's state. Its nits were taken but the protocol sources one (Harvest).
- Check and test (criterion 5): on 6749a348, `env -u MORK_OUT mise run check` passed and `mise run test` passed (841 Rust tests run, 841 passed, 7 skipped; the suite 94 s of its 151 s budget, unmeasured on the build host); again on 46a46230, after the review's fixes, both passed (841 run, 841 passed, 7 skipped; 90 s of 151 s, unmeasured); and on 5b8599fc, after the lead's review, both passed (841 run, 841 passed, 7 skipped; 104 s of 151 s, unmeasured). The client half, after its review's fixes: check passed (27 s of its 60 s) and the suite passed (851 Rust tests run, 851 passed, 7 skipped; unit-test 80 checks, ui-test 600, 0 failed; 101 s of 151 s, unmeasured on the build host). On task/descend-c (flight descend moved from Left Shift to C): check passed (49 s of its 60 s) and the suite passed (970 Rust tests, 9 doc tests, unit-test 1508 checks, ui-test 628 Linux / 631 ASan checks, 0 failed; 105 s of 151 s, unmeasured on the build host).
- Client content (criterion 6): `core/src/content/client.rs` tests `the_devtools_key_is_a_key_no_other_control_has` and `the_devtools_are_a_bounded_list_of_tools_each_named_once_in_words_a_player_reads`; the C API holds its devtools bounds to the core's by const asserts (`capi/src/settings.rs`); ui-test's window colours test finds the toggle's and the keyboard cursor's colours in their style slots, and its types check holds types.luau's tags, verbs and denials to the client's.
- The panel (criterion 7): ui-test's `test_toggle` (a toggle's on, tool and disabled; a tool intent naming no listed tool is a bad node), `test_base_devtools` (content's tools in order and words, on, denied pressed off with its words) and `test_devtools_keys` (the panel takes the input, Down and Space ask for the first tool); ui-test 597 checks, 0 failed. The window UI scenario's devtools phases (`scripts/window-ui.sh`), every step a key press, the visit staying in the world until the steps are taken: on the base server, devtools key, Down, Space, Space, devtools key, the log saying the panel opened, flight asked and granted, walk asked and granted, in that order, and the panel closed; on a server granting nobody (`content/sets/devtools-denied.content.ts`), the panel says so, Space asks nothing, the player never flies, Escape closes it. Shots, named by step, each the screen its key is pressed on, through dert: `/_/s/k77tczlrlu` (both phases, and the world after each), the granted phase `/_/s/csfstloqmx` (playing-4-space Flight off with the keyboard cursor on it, playing-5-space on, playing-6-devtools off), the denied phase `/_/s/qnbmiilu4b` (playing-4-space: Flight greyed, "This server does not grant it to you."). Those shots are from the phases' own runs; since task/review-40-fixes the phases ride `trusted`'s and `forget`'s visits, and their key steps are numbered 5 to 8 and 8 to 10.
- Flight in the client (criterion 8): `devtools: flight asks for mode fly`, `movement: mode fly`, `devtools: flight asks for mode walk`, `movement: mode walk` in the granted phase's client log, asserted in order; C is the walk's descend key (`MorkHeldKey_C`, `HELD_KEYS` of 11), sent in the input's descend flag (`client/src/walk.c`), whose effect the server half's tests hold; no client run holds it yet (Harvest).
- Review of the client half: pi (claude-fable-5-2) on 109c0b18 found no Must, eight Should and six Nit, all taken: the panel opens only with the player in the world (the frame hands the window the view only then) and a mode asked outside it is dropped with the build (S1); the visit stays while scripted steps remain, so the phases need no tick margin (S2, `--ticks 10`); a step is shown on a list past the model it was pressed on, and the settle frames hold only after a step that asked nothing, so the step after Space waits for the grant (S3, S4); a panel the screen shows no window for, or a stopped script, closes it (S5); closing it hands the pointer back to the world when the world held it (S6); flight off and its grant are asserted (S8); `MORK_MODE_ADMISSIONS` from the C API (N1), no scripted click on a tool's button (N2), Ctrl+Tab's window list off (N5), comments (N3, N4, N6). The review also found the press frame's shot showed the checkbox's own flip; a key now goes down after its frame is laid out. S7: the granted phase keeps its own run rather than riding `trusted`, its assertions read one client's log, and with `--ticks 10` it costs a server start and a short visit. That cost was 13 s on the measuring host (overarching review 40, finding 1), so the granted phase now rides `trusted`'s visit and the denied phase `forget`'s, on the `changed` server run with the `devtools-denied` set (task/review-40-fixes).

## Harvest
- [x] decision (D-WVI7RZ4E2DOVIKAN): the movement mode rides in two bits of the actor's flags byte rather than a byte of its own, as the actor record is at the datagram's limit (L-LV4XWVD3MPHJB3NI); the incarnation narrows from seven bits to five, 32 incarnations of an id told apart instead of 128, which narrows further the wrap B-DB445PHF25GQVI2G is about
- [ ] decision: a flier stands on nothing (`grounded` is a walker's alone), so the flag never flickers with the descend key and the step lag and the pose read it one way
- [ ] backlog: `content/habitus.rs` holds part of a shared file's schema (the habitus, its flight among it), yet is no protocol source: the rule in `the_protocol_sources_are_the_layout_the_one_load_and_every_shared_files_schema` names only files that `impl Identified` or `Structural`, so a change to the habitus's schema moves no digest (predates this task; the movement values the wire carries are named by value in the protocol's tests)
- [ ] backlog: perf and feel: `approach` works per axis, so a walker or a flier turning sharply moves across up to about 8% past its top speed mid-turn, which the own step lag's bound (`fastest * seconds`) can then take for a teleport while a lag is live (predates this task)
- [ ] decision: flight is an optional habitus part, so a kind may fly only by stating it; the server judges its grant before the kind, so a server that grants nobody says NotGranted whatever the kind
- [ ] decision: a character re-enters walking at every join; the mode is not part of what a character keeps, so a grant withdrawn between sessions is never outrun
- [ ] backlog: the airborne doll pose for a flier (the remote step lag already carries a flier at its flight speed)
- [ ] backlog: no client run holds the descend key while flying; a windowed run for play with `--hold descend` after a scripted flight would show the sink end to end
- [ ] backlog: the base flight speeds (player 10 m/s across, 6 m/s climb, 30 m/s² acceleration) are a first guess, the owner's to judge in play
- [ ] decision: a toggle is pressed by key in a scripted run, not by click: the scripted clicks name a button by its verb alone, and the tools' toggles share the verb `tool`, so `pressable`/`at` leave a tool's controls out and `--ui-clicks` refuses `tool`, where the slice's DESIGN.md had them carry the argument; keys (`key:devtools`, `key:down`, …) are the steps the panel needs, and are what keyboard-first means
- [ ] decision: the panel's state is the client's (`client/src/devtools_keys.c`, `UiInput.devtools.open`), not the script's: `window_main.c` takes F3 and F9 first and hands the rest to `ui_window_event`, where `devtools_keys.c` takes the devtools key, Escape while open and per-tool keys before Dear ImGui and the walk, and the view model shows the tools only while the panel is open, so a tool's intent names no tool, and builds as a bad node, while it is closed
- [ ] learning: a scripted step waits for a list past the model it was pressed on, recorded at the press, as a key such as the devtools key changes the model at once; a step that asked the client for nothing (Down onto the first tool) may change nothing visible, so its successor waits a few frames at most (`KEY_SETTLE_FRAMES`), and a step that asked waits for the answer
- [ ] learning: Dear ImGui acts on a navigation key in the frame it is given, so a shot of that frame shows a checkbox already flipped before the client answers; a scripted key goes down after its frame is laid out, so the shot shows the screen it is pressed on; write it against L-NAOHFXKG7EB6FDVD's "lands three frames later" and `client/src/ui_window.c`'s "a few frames after", saying which holds for a key (overarching review 40, finding 7)
- [ ] learning: a windowed client given `--ticks` and no `--shot` never quits by itself once its visit is done; a scenario ends it with a quit click or a `--shot`
- [ ] process: `mise run check`'s 60 s wall budget failed at 64 s on the loaded build host while a review ran beside it; every step passed
- [ ] backlog: the panel shows over the HUD's own text only where they overlap; the C-drawn debug text down the left and a script's windows have no shared layout yet (D-E3M5JKX5GOP42VBN's move of the HUD to Luau)
- [ ] backlog: Dear ImGui shows its keyboard cursor only once a navigation key is pressed, so the panel opens with nothing marked; `ConfigNavCursorVisibleAlways` would mark the first tool at once, on every screen, the owner's call
- [ ] process: `mise run build` stamps the checkout, so an edit to any tracked file while it builds (STATE.md included) fails it with "build again"
- [ ] perf: done, nothing measured: the panel adds one small window to the UI's draw list while it is open, and nothing while it is closed; the view model's devtools are compared each frame (16 tools at most); no measurable change is expected against the UI's budgets; not done, a measured run with the panel open
- [ ] perf: done, nothing measured: an input grows by two bytes (descend and mode), the actor record not at all, and each actor's step takes one more branch; against the smallest measured figure on the path, the sim tick's busy p99 of 4.86 ms (D-6SOY4R5SXJMLFWWL), no measurable change is expected; not done, a measured run of a flier

## Log
- 2026-12-11 initialized
- 2026-12-11 purpose, scope and criteria of the server and core half written
- 2026-12-11 phase initialize → execute
- 2026-12-11 the server and core half built: the step, the content, the wire, the C API, the grant and the scenario phases
- 2026-12-11 pi review of 6749a348: 0 Must, 5 Should, 8 Nit; fixed but the view's default admission and the protocol sources gap
- 2026-12-11 the lead's review: MERGE; its S1 (admissions named by value in the wire test) and nits folded in; the mode-bits decision is the lead's to record at merge
- 2026-12-11 the server and core half merged to main as 6d0b76bf (branch CI 48806321132 on 64f517c2; check and the suite at the merge, 89 s of 151)
- 2026-12-11 the client half built: client content, the toggle and tool intent, keyboard navigation, the devtools key and Escape, the panel in base.luau, the mode and descend sent, key steps in --ui-clicks, the window UI phases
- 2026-12-11 pi review of 109c0b18: 0 Must, 8 Should, 6 Nit; all taken (S7 answered), and the press frame's shot fixed
- 2026-12-11 client half merged to main (branch CI 48821444785; check and the suite at the merge, 103 s of 151); awaiting the owner's look and feel
- 2026-12-12 owner (2026-12-12, chat): tried the devtools; they work, but must be fully keyboard driven, each tool with its own key while the panel is open: task/devtools-keys (U-NXHPJVAQTWXE5BMW)
- 2026-12-13 owner: flight descends on C, not Left Shift; Shift is for sprint (D-Q444HUINPIEZKE4O); branch task/descend-c
- 2026-12-13 flight descend moved from Left Shift to C across held keys, windowed client, tests, README and unit docs; check and suite passed
- 2026-12-13 flight descends on C merged at 6b84889d (CI 49128416419; merged check 36 s, suite 118 s)
- 2026-12-15 owner's play verdict asked on sheet /opt/coding/share/mork/drive-calls/2026-12-15-owner-gates.ask.json, question devtools-tracer-feel
