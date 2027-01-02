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
  - Loose bodies and a car move by Box3D, or the owner has chosen another engine on its figures
---

# milestone/blood

## Purpose
mork becomes a program written in Blood, as the owner decided on 2027-01-02. The criteria above are the lead's reading of that and not yet the owner's words.

## Scope
In: the game's core, server and client, on the new ground; Box3D for loose bodies.
Out: the old ground of whole blocks; new play that main doesn't have; content, which stays TypeScript and Luau; `tools/`, until the game is ported.

## Context & constraints
- The owner, 2027-01-02: Claude subagents only, four at once; it needn't be exact to the byte; Box3D is likely and not settled.
- rira (`../rira`) is the example: its toolchain, its Box3D and its way to the graphics card.
- The branch is `port/blood`. Main stays Rust, and the looks and the first game go on there under agent2.
- At most two Rust builds run on the build host at once (the owner, 2026-12-26), so the port's share one cargo folder, whose lock lets one run.
- D-EXHBTKQYWWCHTYMC (a cornerstone), D-SELCD3GEJU4FD2IF and D-3HPAQES75JLJC2T7 hold for main until the port replaces it. They are replaced then, with the owner's word.

## Next
The first round of PLAN.md's rung 0: ground, step, window, and transport with the sim's thread. Then the plan is reviewed against what they found.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
