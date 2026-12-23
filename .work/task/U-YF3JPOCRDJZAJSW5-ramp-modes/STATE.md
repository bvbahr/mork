---
phase: finalize
parent: U-QK36SQWLGL4C4XC2
owner:
  - BR
  - claude
created: 2026-12-21
success_criteria:
  - DESIGN.md settles the representation, its allocated and encoded worst cases and common case, overflow, mode-only edits, save, hash, wire, prediction and tests, and the reviewer has judged it before any code
  - A chunk without modes costs nothing on the wire and in the save, and every capacity is declared and counted in the permanent block
  - Dig and place write off, an explicit mode is kept as written, and round trips through save, codec, hash, rejoin and a refused predicted edit are tested
  - Play with shipped content is unchanged, and scenarios and scenario-world on the reference machine stay within the standing budgets
---

# task/ramp-modes

## Purpose
A voxel's ramp mode is real state: stored, versioned, hashed, saved, sent and predicted, inert until the slice's tracer opens the gate (PLAN step 2).

## Scope
In: the voxel's word and every place that holds, copies, sends, saves or hashes it; the edit that writes it, from the store to the client's prediction; off on every dig and placing; the model shortening a mark to the content's cap.
Out: the player tool and its request (PLAN step 7), any read of slopes by drawing, movement, rays or sight (steps 3 to 5), and the gate, which stays closed.

## Context & constraints
- The palette holds at most 64 kinds and the model at most 17 modes, so both fit the 16 bits a voxel takes today
- The client's slots double. The figures and the budget they are held to are in DESIGN.md
- Mixed builds and older saves are refused, on purpose
- Generated chunks keep their hashes: a worldgen pin that moves is a defect of this task

## Next
-

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1: the reviewer (astra, 2026-12-21) judged the contract NOT READY with nine findings, all accepted. Its check of the fixes closed eight and named two points of the test plan, the retune's illegal reach and the message pin's sample, both corrected as it asked
- Criterion 2: a chunk without marks keeps its hash and encoded bytes, and no worldgen pin moved. The client's slot payloads at the shipped view (31 429 slots) go from 128 733 184 to 257 466 368 bytes, and at the judged view (16 729) from 68 521 984 to 137 043 968
- Criterion 3: DESIGN.md's order of work, commits 995720f4, 7fa0acbb, 58348c2d, 42db7ab1, ee276911, 63a009fd. Every test of its table was seen to fail with the code broken by hand. Rejoin and repair are phases of the clean and lossy world scenarios
- Save format 2 to 3; `PROTOCOL_DIGEST` 0xbfc4e47f8f3400ba to 0x0d37e21c6a816961; `MORK_API_DIGEST` 2100444854 to 3915573134
- The code review's four findings (astra, `mork.ramp-modes-code`): 077fb502, 6bab9513, f93ee516, ab3aeec9. Each new or changed test was seen to fail with its fault put in
- Gates on 63a009fd, build host: `mise run check` and `mise run analysis` pass; `mise run test` 1849 passed, 21 skipped, 110 s (not judged)
- `mesh_job::bench`, user-space instructions per job (callgrind, the mean over the 5070 timed jobs; 342 467 quads in every build), against d1a314e4's 9 494 243: 995720f4 the same; 7fa0acbb (two bytes a voxel) +2.2 %; 58348c2d, 42db7ab1 and 91e50c90 (each slot word's mode checked on the mesh job's read) +12.3 %; main ac392f0f the same as d1a314e4; f93ee516 (modes not judged) +3.4 %, of which two bytes a voxel is 2.2 and masking the mode off the rest; 698e65bd (`lay` counts once) -2.4 %. Wall time on the loaded build host (load 25) does not separate the builds
- Gates on 6d5b4044 with main merged in: check, analysis and test pass, the suite 124 s of its 151 (not judged)
- Reference machine, a0f60f12 (runs 20261222T011932Z-scenarios and 20261222T014125Z-scenario-world) against three stored runs of main (20261218T063854Z, 20261218T071131Z, 20261219T033241Z, all scenario-world): frame level with main (GPU p99 6592..6655 us, terrain p99 4352..4395). The horde's tick figures (`hunt*`, `r128.*`, `run.*`) are in main's spread or at most 5 % over it. The desk's are not: 340 and 346 us an edit against 174 to 181, a full tick 8177 and 8311 us against 4194 to 4357, p95 12159 and 12543 against 5439 to 5759, over the 8 ms budget. The horde's ticks are over it on main too (B-IZCKTFB64LTVZQRD)
- The desk's figure is not this change's cost: 92 of the 288 blocks the scenario places are rock on rock, which main skips and a mark off makes real edits. Timed apart, a real edit that generates its chunk costs 2.3 % more than on main, with ground in the chunk (88.1 to 91.6 us) and without (42.3 to 43.6): the median of 100 pairs of runs on one core of the build host, judged against 5 %, set beforehand. What main's figure hides is B-VVVVT2UG6OOZKN7A
- The owner (sheet desk-tick-2, 2026-12-22): admin-edit-limit = fewer: 13 ms stays and the desk takes 22 edits a tick instead of 24.
- At 22 edits and spawn weight 21 (82a1e560, three runs on the reference machine): `desk.edits.tick.cpu.p95` 14.72, 15.23 and 15.62 ms, over the 13, at 416 to 422 us an edit against 343 to 346 before main came in. Not the count: 0a2a8ca1 made the terrain generator generic, so the server's was compiled in its own crate without the inlining, 98 us an edit against 74 on gpc21. Mended at ccdf8d9d; measured again.
- With the generator mended (ccdf8d9d, three runs on the reference machine): `desk.edits.tick.cpu.p95` 11.01, 10.62 and 11.01 ms, within the 13, no missed tick; `desk.spawns` 5.8 to 5.9 ms.
- Merged: the desk's own budget and its 22 edits a tick at 0f3144bb (CI 51253437252). The generator's lost inlining is L-MWW4RVWMDU4CSUGF's; the horde's ticks over 8 ms, on main too, are B-IZCKTFB64LTVZQRD's.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: a voxel is one 16-bit word of block and ramp mode: D-WAOXUGTAMGD2HA2M, which also holds what a cellar changes in a chunk and that a slot could pack a voxel into 12 bits
- [x] decision: a mark longer than the content's cap keeps its word and is drawn at the cap: D-VRK6YNZQP772FXA3
- [x] process: D-4Y4EBIKXBMFBDA77 no longer names a type that is gone
- [x] learning: a check on a per-voxel read costs the mesh job: dropped, the comment of `blocks` in core/src/world/chunk.rs says it where it matters

perf: done: the mesh job reads a slot's blocks without judging modes, and `lay` counts its voxels once; instructions per job are 2.4 % under the branch's start (Evidence). A chunk without marks costs nothing more on the wire or in the save, and no capacity was added. Not done: the reference machine's `scenarios` and `scenario-world` (the lead's), and any time measurement on a quiet machine. Gaps: the client's slot payloads double (Evidence), accepted by DESIGN.md
