---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2027-01-02
success_criteria:
  - A player joins a server and plays what main plays today on the new ground (walk, climb, dig, build, lamps, hordes by night, leave and come back), with client and server both written in Blood
  - The figures of the standing budgets hold on the reference machine for the Blood build, or the owner has ruled on each one missed
  - No Rust and no C of mork's own is left in the game, apart from the thin files that Blood needs to reach a C library
  - An engine for loose bodies is chosen by the gate's figures, Box3D tried first, and a crate moves by it
---

# milestone/blood

## Purpose
mork becomes a program written in Blood, as the owner decided on 2027-01-02. The criteria above are the lead's reading of that and not yet the owner's words (asked on the shelf, `blood/port-start/port-start.ask.json`).

## Scope
In: the game's core, server and client, on the new ground; an engine for loose bodies; a checker for content in Blood.
Out: the old ground of whole blocks; route finding, which no enemy that ships uses; cars, which are milestone/vehicles; new play that main doesn't have, such as sound, doors that open and a map; content, which stays TypeScript and Luau; `tools/`, until the game is ported.

## Context & constraints
- The owner, 2027-01-02: Claude subagents only, four at once; it needn't be exact to the byte; Box3D is likely and not settled.
- rira (`../rira`) is the example: its toolchain, its Box3D and its way to the graphics card.
- The owner, 2027-01-02: every plan and design is reviewed before it is carried out, and every implementation too.
- The branch is `port/blood`. Main stays Rust, and the looks and the first game go on there under agent2, unless the owner says otherwise on the sheet.
- The work in Rust that was handed to this session on 2027-01-01 rests until the sheet is answered: merges 2b to 5 of task/base-on-facets, Jolt's gate (task/engine-choice) and slice/prone.
- At most two agents that compile run on the build host at once, one for each lead (the owner, 2026-12-26). The lead's reading for the port, told to the owner on the sheet: one Rust build at a time over its workers, held by a lock; Blood's own builds take seconds and don't count.
- D-EXHBTKQYWWCHTYMC (a cornerstone), D-SELCD3GEJU4FD2IF and D-3HPAQES75JLJC2T7 hold for main until the port replaces it. They are replaced then, with the owner's word.

## Next
Rung 0, the first four: scaffold, transport, windows, capture. Their briefs and the sheet are on the shelf under `blood/`.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
