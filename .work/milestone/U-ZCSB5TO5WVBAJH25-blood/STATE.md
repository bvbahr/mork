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
  - The first version of milestone/first-game is built in Blood, and the owner has played every step of it there
---

# milestone/blood

## Purpose
mork becomes a program written in Blood, as the owner decided on 2027-01-02, and "the port is done when the first game is implemented on it" (the owner, the same day). The fifth criterion is that sentence. The four before it are the lead's: they are what has to stand before a game can be built on it.

## Scope
In: the game's core, server and client, on the new ground; an engine for loose bodies; a checker for content in Blood; what the first version of milestone/first-game asks of the engine, by that milestone's own slices and criteria, with the car from milestone/vehicles.
Out: the old ground of whole blocks; route finding, which no enemy that ships uses; new play that neither main nor the first game's first version has, such as sound; the first game's design and content, which are private (D-GL3QX5ZY5AVEO5GA); content's languages, which stay TypeScript and Luau; `tools/`, until the game is ported.

## Context & constraints
- The owner, 2027-01-02: four agents at once; "agy,neon,xhigh via agent-herder for any and all coding/implementation", which replaced Claude subagents later that day, so that those already at work finish the brief they have and nothing new goes to one; it needn't be exact to the byte; Box3D is likely and not settled.
- rira (`../rira`) is the example: its toolchain, its Box3D and its way to the graphics card.
- The owner, 2027-01-02: every design, plan, sheet and implementation is reviewed, by "agy,carbon,high via agent-herder" (PLAN, "Reviews").
- The owner's answers of 2027-01-02 (`blood/port-start/port-start.ask.json` on the shelf): finish the new ground in Rust, then only repairs there; SDL3 for the client's window in place of sokol; the port is done as said above.
- The lead's reading of the first answer, told to the owner and to the other leads (`handoff/2027-01-02-the-port-to-blood.md` on the shelf): merges 2b to 5 of task/base-on-facets are the last new Rust and C. Jolt's gate (task/engine-choice) and slice/prone stop there. Houses, light and the first game go on as designs, pictures and content, and their code is written in Blood. Their leads work under agent2, and who builds the first game's slices in Blood isn't settled.
- The owner, 2026-12-26: no slice of the first game compiles before milestone/horde is finished, and its last step is the owner's night with a second player. Whether that still holds in Blood is asked of the owner before the first such slice starts.
- The branch is `port/blood`. Main stays Rust until the port plays what main plays. The first game is then built on main, in Blood, and not on a branch beside it: the lead's reading too.
- At most two agents that compile run on the build host at once, one for each lead (the owner, 2026-12-26). The lead's reading for the port, told to the owner on the sheet: one Rust build at a time over its workers, held by a lock; Blood's own builds take seconds and don't count.
- D-EXHBTKQYWWCHTYMC (a cornerstone), D-SELCD3GEJU4FD2IF, D-3HPAQES75JLJC2T7, D-25NNWIRHCCKJBMSL, D-WAITJHUJJGGWCIPM and D-W3SPMXD4LR43EUIB hold for main until the port replaces it. They are replaced then, with the owner's word.

## Next
Rungs 0 and 1 side by side; the briefs are on the shelf under `blood/briefs/`. Scaffold, windows, capture, tick and the step over the ground are merged into `port/blood`: the first overarching review of the port has read them as one (2027-01-02, at b177f30f4) and found no fault in what they compute. What it found around them is shared out: `blood/briefs/1-guards.md` has the port's tests run on GitHub, on Windows too, as nothing but a hand runs them today; the step's findings go before its plants. The map, the ground, the window, the light of bare ground and the step's plants are in since. Being built: the faces of bare ground (`blood/briefs/1-mesh.md`, part b), and the loading of chunks (`blood/briefs/1-loading.md`), which the flight then joins. The transport's choice is open again: msquic with our patch holds every limit of its third round but one, a stall of 132 ms in one round of five where 117 is allowed. A tick's datagrams wait whenever msquic's window or its pacing lets nothing out, and more than one thing leads there. So msquic gets one last round, in which they don't wait for it, on a load corrected to the game's (`blood/briefs/0-transport-4.md`); if it misses again, ngtcp2 is tried. One of the four places goes to task/base-on-facets until its merge 5. Merges into `port/blood` since the last overarching review: 4 of 5.

## Evidence
None yet against a criterion. What the first rungs have shown, on `port/blood`:
- Blood answers as the Rust does over 2,000 made-up chunks, their hash and the ground's answers (`mise run blood:oracle`), and hashes a chunk in the Rust's time on the measuring host, 1.00. That is one chain of multiplications, and says little of other code.
- Blood programs, alone, with SDL3 and with Luau, are built and run on CI's Windows: https://github.com/bvbahr/mork/actions/runs/53239064033
- What today's client draws of the ground is recorded in four captures, and a C program draws them again with no pixel different (`tools/blood/capture/README.md`).
- The server's sim begins its ticks as punctually as the Rust's under the same load (`mise run blood:steady`, on the measuring host, 5 rounds of 60 s): 2 µs later at the 99th of 100, where 1 ms is allowed, with no tick skipped and no allocation. The tick's own work isn't ported yet.
- A body's step over the new ground and among standing plants gives the same places, flags and bits as the Rust's over 3 million drawn steps, the siege's with its trees and without, and 201,000 from the Rust tests' hard cases (`mise run blood:oracle step`). On the reference machine the hardest siege's steps, trees and all, take 1.07 times the Rust's and the worst step 0.96, where 1.25 is allowed. That adds 0.11 ms to a tick at the middle and 0.14 at the 99th, of the 0.2 that are free. One limit is missed, and the review holds that sound: where plants grow and none is in reach, a step is 4.5 % slower than before it knew of plants, where 2 % was allowed; the Rust pays 3.2 % for the same.
- The map's squares and the chunks made of them are the Rust's to the last voxel, node and mark, over 4,400 squares and 2,400 chunks chosen for their hard cases, out to the world's last row (`mise run blood:oracle map` and `ground`); the review compared 56,000 chunks more. On the measuring host a chunk takes 0.73 of the Rust's time at the middle and 1.16 at the 99th of 100, and the map's costliest squares 1.18, where 1.25 is allowed.
- A window opened by SDL3 draws the recorded ground with mork's shaders, and none of seven pictures differs in a pixel from today's client's, by day and by night (`tools/blood/capture/window.sh`, in software). On the reference machine, paced by its display, Blood takes 1.001 of C's time on the graphics card for the terrain and 1.002 for the window's pass, where 1.05 is allowed, and 0.96 on the main thread, where 1.25 is; no steady frame allocates. It draws a capture and not yet a world it loads, and hasn't been run on Windows.
- The light in and around a chunk of bare ground is the Rust's in every voxel, over 1,000 chunks chosen for their hard cases, and so are the tops of their columns (`mise run blood:oracle light`). On the measuring host, laying a chunk's surroundings and lighting them takes 0.84 of the Rust's time at the middle and 0.98 at the 99th of 100, where 1.25 is allowed. No faces are made of it yet.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
