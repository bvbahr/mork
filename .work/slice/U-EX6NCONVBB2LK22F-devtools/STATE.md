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
  - A server that does not grant a movement mode refuses it and keeps the player and their connection; they keep walking, and the panel shows the tool as not granted on that server (a shared server scenario's phase, and a shot)
  - The base content has the devtools on and the movement modes granted, and the playtest flavour has them off; a run says which it is where it says what it is (the server's start lines, the client's log), and a playtest server grants no tool to any client, whichever content that client runs (a server scenario's phase)
---

# slice/devtools

## Purpose
Developers and modders get their debug tools inside the game, before there is an inventory or any other UI to hang them on: one keyboard-driven menu that hosts every tool, grown a tool at a time alongside the other work (the owner, 2026-12-11).

## Scope
In (the owner's proposal, 2026-12-11):
- a devtools panel, designed mainly for keyboard use, opened with F12, an ImGui panel hosting the debug and developer tools;
- the first tools: flight and noclip, two separate things (flight still collides; noclip does not), granted and enforced by the server;
- debug mode on by default until the project reaches BETA, except in a playtest flavour made for normal playtest sessions, which has it off;
- the mechanisms every later tool uses: a tool is a content entry naming a mechanism, the panel lists what content names, the server says which tools it grants a player.

Out:
- tools past flight and noclip: each is a task or a backlog item of its own when someone needs it (the panel is built so that adding one is an entry and a mechanism, PLAN.md);
- free flight without a body, for a server's admin (B-POK4PYL5G3AJ7QF2), and a third-person or chase camera (B-VQSGKBTRW4UB5PSD): flight and noclip move the player's own body and keep its first-person eye;
- prediction of the own player's walk (slice 8): the client still shows what the server steps, flying or not;
- single-player's own server (survival-loop builds it, D-B55FU43Y54ZJ5EEM): the grant to the player who owns the server waits for it (PLAN.md, the operators task);
- moving the walking keys into content (B-VXMLRC5DXCKQLQL7): the descend key this slice adds is held as the walking keys are, and moves with them;
- stacking several UI mods (milestone/moddable): a modder changes the panel today as they change any base screen, by their own copy of the base script or by content overlays of the tool list.

## Context & constraints
The owner's words: "a menu (mainly designed for keyboard use) that contains all the debug tools"; "flight and noclip mode (separate things -> flight still collides)"; "debug mode is on by default until we've hit BETA except for if we build a specific playtest build for normal playtest operations"; "F12 as the devtools accelerator which opens a imgui panel hosting the debug/devtools"; worked "iteratively and parallel".

Records it is held to (DESIGN.md weighs each):
- D-KLDRXVXUNT5YLWRL (cornerstone): UI, base game included, is player-installable Luau; servers never push code. D-XWZZ4ZLC54CTEBWR: Luau trees, lowered by C into a bounded draw list that only reaches Dear ImGui; intents are the only way a UI acts. D-3UEHKHOBQGEXZVHF: the windows' look is content.
- D-B55FU43Y54ZJ5EEM (cornerstone): one authoritative server; every player action is an intent the server admits or refuses. D-276Z5EFVMZJ73CIW (cornerstone): the step is deterministic per build. D-PSG42SGCEEZ762OS (cornerstone): tables sized from declared capacities.
- D-TKTNTXRXZDPJEZTA: a choice travels as an optional field of an input; D-6QHJOSKYWLWC7E27: a refusal keeps the client and says why. D-PGXHPDFUMPM7NPDX: a player is their key's fingerprint, which a grant to named players keys on.
- D-UHPSJ722ZYLIDYK3: keys are content, checked against each other at load; F12 is bound by nothing today (F3 debug text, F9 profile, 1 to 9 the kit, the walk's and the pointer's held keys).
- D-SD7M4DRPYS7VCG7N: a build id is told, never judged.
- Pull rule (AGENTS.md): the owner asked for this slice, so it runs beside the frontier as its own work, tracer first.

## Next
Held for the owner's sheet (drive-calls/2026-12-11-devtools): the panel's home, the playtest flavour, who a server grants tools to, and what debug mode covers. Task 1's server half (DESIGN.md, Flight and noclip under the server) rests on none of them and may start; its client half waits for the panel's home.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
- [ ] decision: the devtools panel's home against D-KLDRXVXUNT5YLWRL, as the owner rules on the sheet
- [ ] decision: a movement mode is actor state the server grants per player and the shared step honours; refused, it keeps the client (DESIGN.md)
- [ ] decision: what a playtest flavour is and how a run says it is one, as the owner rules
- [ ] decision: tools are content entries naming engine mechanisms; the panel draws what content lists
- [ ] backlog: grant tools to a server's named operators by fingerprint, and to single-player's own player once survival-loop builds the child server
- [ ] perf: the panel is a Luau screen drawn only while open; the step's mode branch and the input's one byte are its whole cost while closed; to be stated with figures at finalize

## Log
- 2026-12-11 initialized, from the owner's proposal
- 2026-12-11 scope, criteria, design and plan written; the owner's calls put on one sheet
- 2026-12-11 phase initialize → execute
