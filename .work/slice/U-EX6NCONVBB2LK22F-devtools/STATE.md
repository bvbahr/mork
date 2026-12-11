---
phase: initialize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - 'TODO (initialize): observable outcome that proves this unit is done'
---

# slice/devtools

## Purpose
Developers and modders get their debug tools inside the game, before there is an inventory or any other UI to hang them on: one keyboard-driven menu that hosts every tool, grown a tool at a time alongside the other work (the owner, 2026-12-11).

## Scope
In (the owner's proposal, 2026-12-11):
- a devtools menu, designed mainly for keyboard use, opened with F12, an ImGui panel hosting the debug and developer tools;
- the first tools: flight and noclip, two separate things (flight still collides; noclip does not);
- debug mode on by default until the project reaches BETA, except in a playtest build made for normal playtest sessions, which has it off.
Out: TODO (initialize)

## Context & constraints
The owner's words: "a menu (mainly designed for keyboard use) that contains all the debug tools"; "flight and noclip mode (separate things -> flight still collides)"; "debug mode is on by default until we've hit BETA except for if we build a specific playtest build for normal playtest operations"; "F12 as the devtools accelerator which opens a imgui panel hosting the debug/devtools"; worked "iteratively and parallel".

Questions initialize settles, or puts to the owner on a sheet:
- the panel's place against D-KLDRXVXUNT5YLWRL (cornerstone: UI, base game included, is player-installable Luau) and D-XWZZ4ZLC54CTEBWR (Luau trees lowered by C into ImGui): a Luau screen through the same path, so modders can add tools, or host-side C ImGui outside the moddable UI;
- flight and noclip under the authoritative server (D-B55FU43Y54ZJ5EEM): the server grants and enforces the movement modes, and what debug mode means on a server a client joins;
- what a playtest build is (a build flavour, its stamp per D-SD7M4DRPYS7VCG7N), and how BETA ends the default;
- F12 and the other keys already bound (F9 writes a profile; D-UHPSJ722ZYLIDYK3).

## Next
Initialize: find and read the records above, settle purpose, scope, criteria and the design calls (sheet for the owner's), plan the first tools as tasks.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-11 initialized, from the owner's proposal
