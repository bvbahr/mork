# Plan

## Steps
- [x] The owner's sheet answered (drive-calls/2026-12-11-devtools); DESIGN.md and the criteria follow each ruling
- [x] Task 1, the tracer, merged: the server and core half (6d0b76bf), the client half (e3a5f371)
- [x] Tracer and per-tool keys delivered on the demo server (d5d52d5a, project Log). README covers the controls.
- [ ] The lead owes the tracer note and direction review (B-JDMRHNF6XDQ5YYTL).
- [x] The owner judges the panel, flight and revised keys in play: good (sheet 2026-12-15-owner-gates); task/devtools-tracer and task/devtools-keys closed.
- [x] Task 3, the playtest flavour, merged (12c924c7); task/devtools-playtest closed.
- [x] Task 2, noclip, merged (843cd0b7); task/devtools-noclip closed. Task 4 only when a server needs the admins grant: not opened, its work is the slice's admins backlog item (Harvest).
- [ ] Criterion 2's shots: the window UI scenario under a content set that drops or reorders a tool, beside the base set's.
- [ ] Noclip on the demo server, and the owner judges it in play: its feel, speeds 20/12/60 and key N, and whether leaving it inside a wall should lift the player (the default stays in noclip until the box is clear; a lift is a backlog item). Their word goes in Evidence. A character that rejoins inside blocks is settled: the owner ruled it (2026-12-15) and `rejoin_state` implements it (D-O6BDOCIVQ4Z5N5CU); only the feel of leaving noclip during play is pending.
- [ ] task/own-server-trust and task/view-once, opened under this slice from its backlog, closed.
- [ ] Finalize: the six criteria against the evidence, the harvest, the perf line with figures (the crowd run's margin among them)

## Children
Each a task under this slice, opened when it starts. Every one after the tracer depends on the tracer alone, so they can run in parallel with each other and with the other slices.

1. **task/devtools-tracer**: F12 opens the panel; flight works end to end. Built in two halves that review apart and meet in its last step:
   - server and core: `ActorState`'s mode (walk, fly), the habitus's optional `flight` part, the fly branch of `movement::step` with its module tests (rises, sinks, no gravity, stops at a wall, slides), the input's optional mode and its descend bit, the server's `devtools.grant` (`everyone`, `nobody`) with the denial counted, each mode's admission and its reason in `Welcome`, the mode in the snapshot, the flight speed bounded in content so a tick stays within the step's held reach; a phase of a shared server scenario: a granted player flies up and is stopped by a ceiling, an ungranted one keeps walking and keeps its connection.
   - client and UI: `controls.devtools_key` and `devtools.enabled` and the tool list in the client's content, checked at load; the view model's `devtools`; the `tool` intent with its argument, carried through the draw list and the rendered frame; a scripted run presses a tool by key; the `toggle` node and its colours and the navigation cursor's in the look; keyboard navigation on every window; the input following the open panel, and Escape closing it, in the client; the panel in `content/ui/base.luau`; the client sends the mode a toggle asks for and the held descend key; keys in the UI clicks option so a window UI scenario takes shots by key presses (F12, arrows, Space). The panel is a Luau screen (the owner, `panel-home`).
   - Done when: in the windowed client on the demo server, F12, Down, Space toggles flight and F12 closes the panel, and the player flies; the scenario phase and the window UI shots are the evidence. Then the demo server for the owner's play, with the client manual updated.
   - Follow-up **task/devtools-keys** (dd177677, reserved keys 3dfe6abc): the owner tried the tracer and wanted a key per tool while the panel is open. Arrow navigation alone was not enough.

2. **task/devtools-noclip**: the `fly_through` mode in the step, the base content's "Noclip" (no box test; the step bounds the world's heights itself, and its speed in content keeps a tick within the held reach), a mode left inside blocks staying fly-through until the box is clear, its entry in the tool list; a phase of the shared scenario passes a player through a wall and turns it off inside it. The owner judges in play whether leaving it should lift the player instead.
3. **task/devtools-playtest**: the playtest set, `content/sets/playtest.content.ts`, with the panel off and the grant `nobody`; the server prints its grant among its start lines and the client logs its devtools switch beside its build id; a bundle option that ships the playtest set as its content (a player-facing playtest package is out of this slice); a scenario phase where a client running the base content is denied flight by a playtest server. A flavour is a content set and debug mode covers the panel only (the owner, `playtest-flavour` and `debug-reach`).
4. **task/devtools-admins**: the `admins` grant: a list of player fingerprints in the server's data folder, read at start, and the panel's reason naming it when the player is not on it; a grant that changes while the server runs reaches the client past `Welcome`, which is sent once a join. The grant is the server's content policy (the owner, `grant`); pulled when a shared server outside our own needs it, or when survival-loop's single-player child server lands and its own player is to be granted.

Later tools are not planned here: each is a task under this slice while it is open, or a backlog item after, and costs an entry in the tool list and its mechanism. Candidates heard so far: the F3 debug text's levels and the F9 profile as panel entries (their keys working with the panel off too), time of day, a teleport.

## Verification
- Keyboard: the window UI scenario's shots of the panel closed, opened, with flight toggled, and closed again, taken from key presses; linked in Evidence through dert.
- Tools from content: the same scenario under the base set and a set that drops or reorders a tool, shots of both.
- Flight, fly-through, denial: phases of a shared server scenario (AGENTS.md, Adding a test: extend before adding), asserting the mode and the position against the blocks; the step's own tests in `core/src/movement.rs`.
- Flavour: the playtest phase's denial, and the start lines and log of a playtest run.
- Feel: the owner plays the tracer and then noclip on the demo server; their word goes in Evidence.
