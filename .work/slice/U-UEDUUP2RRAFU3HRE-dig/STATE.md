---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-07
success_criteria:
  - A player breaks and places blocks through input the server simulates on its tick (not predicted); scenario tests show every client's chunk hashes agreeing after scripted players dig and build, also under loss
  - The window client breaks and places the block the player looks at, and the other client sees the edit and its relight
  - The server tick and the client frame hold their budgets (D-CBCY4M2MH23FPM7A) on rob1 while players edit, measured with the stamped instruments
  - The owner and a second player walk and dig together on the LAN (owner-judged in play)
---

# slice/dig

## Purpose
Slice 6c of shared-world's PLAN.md: break and place simulated by the server, seen by every client. With it main is the first playable.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
Stopped for a harness restart (2026-12-07); no worker is running. Branch slice/dig is at 44c4a44 (builds, suite and check pass) in worktree .claude/worktrees/agent-a9c7e58e2f1470e1b, whose only uncommitted file is core/src/build.rs: finding 2 half-done (Build as an enum, judge reading the world through a closure and returning the block left or the denial), not compiling until protocol.rs, capi/src/state.rs, server/src/pilot.rs, server/src/sim.rs and the tests follow. To do: the Opus review's findings in /opt/coding/share/mork/dig/review-findings.md (none committed), with a brief to a fresh worker in that worktree; then suite on the merged result, merge, push. The owner's line-of-sight call is on /opt/coding/share/mork/drive-calls/2026-12-07-dig-rules.ask.json and does not hold the merge. Criterion 4 gates the close; the session's commands are in /opt/coding/share/mork/dig/play-two-players.md.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Branch slice/dig at 44c4a44 (4 commits): suite 94 s of 120 s, check 14 s of 60 s; logs and shots under /opt/coding/share/mork/dig/
- Criterion 1 (rob1-world.log, release on rob1): 3 players clean and lossy, 22 of 22 builds applied, every client's chunk hashes agree, 22 chunks and columns refetched under loss; 8 players building every tick for 8 s, 1214 applied and 196 ignored, tick work p99 1.1 ms, no missed tick
- Criterion 2: second-client-before.png, second-client-dug.png, second-client-built.png from a second window client watching a scripted first (llvmpipe, loopback); mouse controls not tried by a person
- Criterion 3 (rob1-dig.log against rob1-frame.log, Radeon, stamped at 44c4a44): client CPU p99 1.17 ms of 8, largest system p99 0.49 ms of 3, GPU p99 6.4 ms of 14, server tick busy p99 1.17 ms and max 4.9 ms of 8; only 17 edits in 24 s, and rob1 was busy with other work
- Criterion 4 is the owner's: two-player LAN session, commands in the worker's report

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: the actors' view rows are grouped by kind and include remote players, so a client system never assumes its own actors come first (crowd.c glanced at other players)
- [ ] learning: this host's mise config has no MORK_DEPLOY_HOST, so mise run deploy exits 2 until it is set
- [ ] backlog: mouse look; looking is arrow keys only
- [ ] backlog: highlight the aimed block
- [ ] backlog: a build on a refused input is counted only as inputs_refused
- [ ] backlog: the window client ends after visit.ticks unless --ticks is given; play should be open-ended
- [ ] backlog: commit a two-client scenario script
- [ ] backlog: (perf) a denser scripted build pattern in dig.sh to stress remesh and upload; B-F6MSKIKCY23PY5YI stays the tick's largest single cost at 5.0 ms
- [ ] process: the suite hides the dig lines of passing tests, so scenario numbers show only in the rob1 world log
- [ ] perf: tick and frame measured while editing; sim thread allocation-free with builds; one build per player per tick. Not done: prediction (slice 9). Gaps: first edit in an ungenerated chunk generates on the sim thread (B-F6MSKIKCY23PY5YI); dig.sh's load is light

## Log
- 2026-12-07 initialized
- 2026-12-07 phase initialize → execute
- 2026-12-07 Opus review: no must-fix; ten findings, nine going into the branch, one (builds never fold) recorded on D-WOOMKLKSYA4SIZUH
