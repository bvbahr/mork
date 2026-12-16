---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - In a client whose devtools are on, joined to a server, the devtools key (F12 in the base content) opens and closes the devtools panel, and every tool in it is reached and toggled from the keyboard alone (a window UI scenario's shots, taken by key presses, not clicks)
  - The panel lists the tools the content names, in its order and words; a content set that drops or reorders a tool changes the panel with no code change (shots of the base set and of that set)
  - Flight, toggled in the panel on a server that grants it, lifts the player off gravity, moves them up, down and across, and still stops them at solid blocks (a shared server scenario's phase, and the owner in play)
  - Noclip, a tool apart from flight, moves the player through solid blocks, and leaving it inside blocks never leaves the player stuck in them (a shared server scenario's phase, and the owner in play)
  - A server that does not grant a movement mode denies it and keeps the player and their connection; they keep walking, the panel still holds the keyboard, and it shows the tool as not granted on that server (a shared server scenario's phase, and a shot)
  - The base content has the devtools on and the movement modes granted, and the playtest flavour has them off; a run says which it is where it says what it is (the server's start lines, the client's log), and a playtest server grants no movement mode to any client, whichever content that client runs (a server scenario's phase)
---

# slice/devtools

## Purpose
Developers and modders get their debug tools inside the game, before there is an inventory or any other UI to hang them on: one keyboard-driven menu that hosts every tool, grown a tool at a time alongside the other work (the owner, 2026-12-11).

## Scope
In (the owner's proposal, 2026-12-11):
- a devtools panel, designed mainly for keyboard use, opened with F12, an ImGui panel hosting the debug and developer tools;
- the first tools: flight and noclip, two separate things (flight still collides; noclip does not), granted and enforced by the server;
- debug mode on by default until the project reaches BETA, except in a playtest flavour made for normal playtest sessions, which has it off;
- the mechanisms every later tool uses: a tool is a content entry naming a mechanism, the panel lists what content names, the server says which mechanisms it admits for a player.

Out:
- tools past flight and noclip: each is a task or a backlog item of its own when someone needs it (the panel is built so that adding one is an entry and a mechanism, PLAN.md);
- free flight without a body, for a server's admin (B-5WCZVCAMZCNGNNJI, which absorbed B-POK4PYL5G3AJ7QF2), and a third-person or chase camera (B-VQSGKBTRW4UB5PSD): flight and noclip move the player's own body and keep its first-person eye;
- prediction of the own player's walk (slice 8, in progress): this slice does not own prediction, though predicted walking (94509a84) now steps the player client-side too;
- single-player's own server (survival-loop builds it, D-B55FU43Y54ZJ5EEM): the grant to the player who owns the server waits for it (PLAN.md, the admins task);
- a player-facing playtest package (Windows included): the playtest flavour here is a content set a server runs and a bundle can ship;
- moving the walking keys into content (B-VXMLRC5DXCKQLQL7): the descend key this slice adds is held as the walking keys are, and moves with them;
- stacking several UI mods (milestone/moddable): a modder changes the panel today as they change any base screen, by their own copy of the base script or by content overlays of the tool list.

## Context & constraints
The owner's words: "a menu (mainly designed for keyboard use) that contains all the debug tools"; "flight and noclip mode (separate things -> flight still collides)"; "debug mode is on by default until we've hit BETA except for if we build a specific playtest build for normal playtest operations"; "F12 as the devtools accelerator which opens a imgui panel hosting the debug/devtools"; worked "iteratively and parallel".

Records it is held to (DESIGN.md weighs each):
- D-KLDRXVXUNT5YLWRL (cornerstone): UI, base game included, is player-installable Luau; servers never push code. D-XWZZ4ZLC54CTEBWR: Luau trees, lowered by C into a bounded draw list that only reaches Dear ImGui; intents are the only way a UI acts. D-3UEHKHOBQGEXZVHF: the windows' look is content.
- D-B55FU43Y54ZJ5EEM (cornerstone): one authoritative server; every player action is an intent the server admits or refuses. D-276Z5EFVMZJ73CIW (cornerstone): the step is deterministic per build. D-PSG42SGCEEZ762OS (cornerstone): tables sized from declared capacities.
- D-TKTNTXRXZDPJEZTA: a choice travels as an optional field of an input; D-6QHJOSKYWLWC7E27: a refusal keeps the client and says why. D-PGXHPDFUMPM7NPDX: a player is their key's fingerprint, which a grant to named players keys on.
- D-UHPSJ722ZYLIDYK3: keys are content, checked against each other at load; The base binds `controls.devtools_key` to F12; the other global bindings are checked at load.
- D-SD7M4DRPYS7VCG7N: a build id is told, never judged.
- D-3POLEMZNRYHNLS6C (cornerstone): mork is a platform for more than one game, so flight and noclip are general movement mechanisms with game-neutral names (`fly`, `fly_through`), a second game would use them (a terrarioid's spectator, a flying or ghostly mob), and which kinds may use them is content (a habitus's `flight` part); "noclip" is the base content's word for the tool, not the engine's.
- D-276Z5EFVMZJ73CIW and D-EXHBTKQYWWCHTYMC (cornerstones): movement and collision live once, in the shared core (`core/src/movement.rs`), for the server now and the client's prediction later, so a movement mode is core code both peers step, never client code.
- D-PSG42SGCEEZ762OS (cornerstone): the panel's memory comes from the client's frozen blocks: the view model holds a fixed tool array bounded by `MORK_MAX_DEVTOOLS`; content supplies the entries and their order, and the array lives in the UI's block beside the view model; Dear ImGui already allocates from that block's pool.
- D-3HPAQES75JLJC2T7: the default client stays lean, carrying what play and measurement need. The panel is a screen and three openings the inventory needs too; tools that would want a richer client (plots, inspectors) are weighed against this when one is asked for.
- D-WBK5FRXWG7ZVCJJW: one word for one thing. A mode the server does not admit is denied, as a build the rules do not admit is (`build::Denied`); "refused" stays for a malformed input. The server's list of trusted players is its admins, as "operator" names its own desk (`capacity.operator_requests`).
- PILLARS.md, content holds the values: "debug on by default" is a content value (the client's `devtools.enabled`, the server's `devtools.grant`), not a build flavour; the playtest flavour is a content set over the base (DESIGN.md), and BETA flips the base content's values.
- Pull rule (AGENTS.md): the owner asked for this slice, so it runs beside the frontier as its own work, tracer first.

## Next
No child is open; task 4 (admins) waits for a server that needs it. To finalize the slice:
1. Criterion 2's shots: the window UI scenario under a content set that drops or reorders a tool, beside the base set's (a task, or the lead's own small change).
2. Noclip on the demo server for the owner's play: its feel, speeds 20/12/60 and key N, and lift or stay when it is left inside a wall (default stay; a lift is a backlog item). Their word goes in Evidence. A character that rejoins inside blocks is settled: the owner ruled it (2026-12-15) and `rejoin_state` implements it (D-O6BDOCIVQ4Z5N5CU); only the feel of leaving noclip during play is pending.
3. The tracer note and direction review the lead owes (B-JDMRHNF6XDQ5YYTL).
4. Then verify the six criteria, harvest (the perf line with figures, the crowd run's margin among them), and close.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criteria 1, 3 and 5, and 2 for the base set: task/devtools-tracer (server and core 6d0b76bf, client e3a5f371, descend on C 6b84889d) and task/devtools-keys (dd177677, reserved keys 3dfe6abc), both closed; their evidence is in their last STATE.md (`dig U-XW575WHSGD76YXHU`, `dig U-NXHPJVAQTWXE5BMW`). The owner judged the panel, the keyboard cursor, the return to mouse look, the flight speeds and the per-tool keys good in play (sheet 2026-12-15-owner-gates, devtools-tracer-feel and devtools-keys-feel = good).
- Criterion 6: task/devtools-playtest (U-XYCPBHP74G5BBS6C, merged 12c924c7), closed; its evidence is in its last STATE.md (`dig U-XYCPBHP74G5BBS6C`). The playtest set is the base with the panel off and the grant `nobody`; the server says `devtools grant <word>` among its start lines and the client `client: build <id>, devtools <on|off>`; window-ui's changed-key phase serves the playtest set and a client running the base content with its panel on is denied flight there; `mise run bundle --content playtest` ships it.
- Criterion 4, the scenario half: task/devtools-noclip (U-ORDM2HGJFZNFVCKL, merged 843cd0b7), closed; its evidence is in its last STATE.md (`dig U-ORDM2HGJFZNFVCKL`). The walk scenario's phase `fly_through_the_wall_and_leave_inside_it` passes a granted player through the way's wall, asks to walk inside it, holds it in `fly_through` until its box is clear, then walks it out onto the floor (82 ticks); the window UI scenario toggles Noclip with N and its shots list Flight and Noclip; the pin's `through` trajectory holds the step across hosts (D-U27KAWA2SGFCIHHV).
- Open: criterion 2's shots of a set that drops or reorders a tool; criterion 4's owner half, noclip played on the demo server.

## Harvest
- [ ] decision: the devtools panel is a Luau screen on the existing UI path, with the mechanisms in the host (the owner, panel-home = luau-screen), against D-KLDRXVXUNT5YLWRL
- [ ] decision: a movement mode is actor state the server grants per player and the shared step honours; denied, it keeps the client (DESIGN.md)
- [ ] decision: names for D-WBK5FRXWG7ZVCJJW: a movement mode not admitted is denied; `fly` and `fly_through` the mechanisms; admins the server's trusted players
- [ ] decision: a playtest flavour is a content set over the base (panel off, server grants nothing), same binaries, and a run says which it is (the owner, playtest-flavour = content-set); debug mode covers only the devtools panel and its tools, F3 and F9 staying in every flavour (debug-reach = panel-only); before BETA the base content grants the movement modes to everyone, playtest to nobody, named admins later (grant = policy-everyone)
- [ ] decision: tools are content entries naming engine mechanisms; the panel draws what content lists
- [ ] backlog: grant the movement modes to a server's named admins by fingerprint, and to single-player's own player once survival-loop builds the child server
- [ ] process: the pi check of the sheet's recommendations found six design claims the code contradicted (input follows a pressable button, Escape, the look, the intent's reach, the C-drawn HUD, the decode path); checking the design itself against the code before the sheet is drafted would catch them a step earlier
- [ ] perf: the panel is a Luau screen drawn only while open; the step's mode branch and the input's one byte are its whole cost while closed; to be stated with figures at finalize. Noclip's share: the fly-through step tests no box; the replay checks the box's chunks are resident after every step; `highest_speed` doubles (10 to 20 m/s) for base players, widening the client's crowd margin for predicted builds, not yet read in a crowd run; the suite's counted measure was 116 s against main's 119 s

## Log
- 2026-12-11 initialized, from the owner's proposal
- 2026-12-11 scope, criteria, design and plan written; the owner's calls put on one sheet
- 2026-12-11 pi (claude-fable-5-2) checked the sheet's recommendations: panel-home and grant hold with changes, playtest-flavour and debug-reach hold; the design, plan, criteria and sheet carry its changes
- 2026-12-11 overarching review 38, finding 5: the records binding the slice that its context missed (D-3POLEMZNRYHNLS6C, D-276Z5EFVMZJ73CIW with D-EXHBTKQYWWCHTYMC, D-PSG42SGCEEZ762OS, D-3HPAQES75JLJC2T7, D-WBK5FRXWG7ZVCJJW, content holds the values) named in Context and weighed in the design: game-neutral mechanisms `fly` and `fly_through`, a mode not admitted is denied, debug on by default is a content value
- 2026-12-11 phase initialize → execute
- 2026-12-11 the owner answered drive-calls/2026-12-11-devtools, each the recommended option: panel-home luau-screen, playtest-flavour content-set, grant policy-everyone, debug-reach panel-only. The playtest set is authored in TypeScript once content moves off Jsonnet (the owner, 2026-12-11)
- 2026-12-12 task/devtools-keys opened on the owner's ask: a key per tool, live only while the panel is open
- 2026-12-15 devtools-keys (U-NXHPJVAQTWXE5BMW) closed: a key per tool while the panel is open, judged good by the owner (sheet 2026-12-15-owner-gates); D-VZPQDJVWHHPG62Y5, B-SSH5KSN6OQL55IUE
- 2026-12-15 devtools-tracer (U-XW575WHSGD76YXHU) closed: the panel and flight end to end, judged good by the owner (sheet 2026-12-15-owner-gates); D-LXITY4FRZ3FZWPD2, D-TCYKJKATCXJSE3NR, D-O6BDOCIVQ4Z5N5CU, D-BO76MB5FWQ7BZIEV, L-ZOUWXX64CTXKEWKL and five backlog items; noclip and the playtest flavour next
- 2026-12-15 devtools-playtest (U-XYCPBHP74G5BBS6C) closed, merged 12c924c7: the playtest set, the start lines naming the grant and the client's build, `mise run bundle --content`; D-3FEZPBQONTSKVVGR, D-CW545YD5RRQXZVC7, L-5IBUCLRMEBEAQX35, D-SD7M4DRPYS7VCG7N's refs amended. The owner may still overturn F12's silence with the panel off
- 2026-12-15 devtools-noclip (U-ORDM2HGJFZNFVCKL) closed, merged 843cd0b7: the `fly_through` mode, Noclip on N, a leave inside blocks waiting for a clear box; D-U27KAWA2SGFCIHHV, D-TCYKJKATCXJSE3NR amended, B-W362CNPYXLJNOCTV (needs owner), B-VKPMZH3YWCLRP3RH. No child open; the owner's play of noclip and criterion 2's shots remain
