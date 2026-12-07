---
phase: finalize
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
Criterion 4 met by the owner in play (two clients, one workstation, LAN). Next: finalize: harvest every line (mouse look, crosshair and fly-through go to backlog as play-feel items), then close.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Branch slice/dig at 44c4a44 (4 commits): suite 94 s of 120 s, check 14 s of 60 s; logs and shots under /opt/coding/share/mork/dig/
- Criterion 1 (rob1-world.log, release on rob1): 3 players clean and lossy, 22 of 22 builds applied, every client's chunk hashes agree, 22 chunks and columns refetched under loss; 8 players building every tick for 8 s, 1214 applied and 196 ignored, tick work p99 1.1 ms, no missed tick
- Criterion 2: second-client-before.png, second-client-dug.png, second-client-built.png from a second window client watching a scripted first (llvmpipe, loopback); mouse controls not tried by a person
- Criterion 3 (rob1-dig.log against rob1-frame.log, Radeon, stamped at 44c4a44): client CPU p99 1.17 ms of 8, largest system p99 0.49 ms of 3, GPU p99 6.4 ms of 14, server tick busy p99 1.17 ms and max 4.9 ms of 8; only 17 edits in 24 s, and rob1 was busy with other work
- Criterion 4 is the owner's: two-player LAN session, commands in the worker's report
- Review fixes, slice/dig at 505f88d (6 commits on 44c4a44): suite 94 s of 120 s, check 10 s; all ten findings fixed and the sight rule D-6YBFH3WEBI7SLHEA added; logs under /opt/coding/share/mork/dig/ named after-review
- rob1 after the fixes: frame while building, tick busy p99/max 0.14/0.17 ms (1.15/4.9 before), generation work max 0.48 ms (5.2), frame CPU p99 1.73 ms of 8, GPU p99 6.4 ms of 14; 8 players building every tick, tick p99 1.0 ms; full desk plus first edits of fresh chunks, tick p99/max 2.8/3.3 ms with 31 of 31 applied (control with builds generating 5.2/7.8 ms)
- Open: with 8 scripted players building every tick, 364 of 1298 builds are ignored, 151 as Unseen (about 11 % of honest aims); a static-terrain probe denied 1 of about 2340; unexplained, under re-review
- Second review (Fable) of 44c4a44..505f88d: earlier findings closed; two must-fixes (the tick-budget world test passes with the fix reverted and is load-sensitive; the sight rule samples nine lines a face instead of the client's ray); /opt/coding/share/mork/dig/review2-findings.md
- The 11 % Unseen is explained: the scripted players build every tick against a replica a tick behind; spaced 8 ticks apart none of 192 is Unseen, Empty, Taken or Floating (28 Occupied, placings into the player's own box)
- Second-review fixes, slice/dig at be3f999 (9 commits on 505f88d): suite 93 s of 120 s, check 7 s; the input carries the client's quantised look (3 x i16) and the server walks that one ray, the sampling grid is gone; a deterministic test holds builds to no generation on the tick; logs named after-review2 under /opt/coding/share/mork/dig/
- rob1 at be3f999: 8 players building every tick apply 1097 of 1216 (934 of 1298 before), Occupied 0 (95), Unseen 66 (151), tick p99 1.03 ms of 8, 145 kbit/s of 256; frame while building GPU p99 6.85 ms of 14, frame CPU p99 2.59 ms of 8, tick busy p99 0.28 ms; an edit shows in the replica in one frame (p99 17.4 ms), not 5-6 ticks
- Open: single-player frame run applies 13 of 20; the denials are inputs waiting up to about 1.2 s behind chunk requests on the shared control stream while the view streams in (67 late inputs in one burst)
- Third check (Fable) of 505f88d..be3f999: merge as is, no must-fix; merged to main as 083385a, suite on the merged result 100 s of 120 s
- task/input-stream at 9f10cbc (5 commits): suite 104 s of 120 s, check 11 s; inputs travel on their own one-way stream: input-to-applied p99 while a view streams in fell from 2.40 s to 34 ms locally and on rob1, across chunk borders from 103.5 to 37.5 ms, inputs late 95 to 0; rob1 single-player frame-while-building applies 15 of 15 and 13 of 13 (10 of 20 before); builds are judged from the position the client was told; logs named input-stream under /opt/coding/share/mork/dig/
- Unexplained on rob1: 8 players building every tick, Unseen 78-80 of about 1400 against 31 in the one before run (locally unchanged at 31-34; earlier rob1 runs 66-158); input-to-applied p99 there is about 565 ms before and after
- task/input-stream with main merged, f4b529d: protocol 11, API 11; suite 101 s of 120 s, check 12 s; rob1 (powersave) dig frame run 13 of 13 builds applied, inputs late 1 (110 before); world run 20 of 20 with view-streaming input-to-applied p99 34.2 ms (governor changed during that run, so its CPU times are not comparable)
- Review (Fable) of task/input-stream at f4b529d: merge as is, no must-fix, four should-fixes; the 565 ms input latency and the Unseen spread with 8 players building are the test starting with clients up to 102 ticks stale, not the server (pumped current first: p99 68 ms, 1418 of 1424 applied); /opt/coding/share/mork/dig/review4-input-stream.md
- task/input-stream at 1740857 (should-fixes dcdc378, 3532f98, 0ad7512; main merged 608c248): a reset or early-finished input stream ends the session as a breach, the input stream refuses a non-input at its first byte; eight hostile-stream scenarios (reset and large-message fail with the fix removed); dig test pumps clients current: 1418 of 1418 applied, input-to-applied p99 39 ms (565 before), no Unseen; allocation test warms inputs, 0 allocations. Check 52 s cold. CI dispatch 47917417781: check and windows pass, linux test fails only an_edit_costs_the_tick_no_more_than_its_share_of_the_budget (debug 1.59-1.92 ms of 1.39), which fails on main too (2.18 ms) behind the roof panic (task/green-ci U-7PFGRDLAIGOQ6FZH). rob1 powersave at 1740857: dig run frame CPU p99 2.64 ms of 8, pump p99 1.25 ms of 3, GPU p99 6.9 ms of 14, tick busy p99/max 0.29/0.34 ms of 8, 15 of 15 applied, 0 late, edit shown p99 17.3 ms; world 20 of 20, 8 builders tick p99 0.6 ms, 151 kbit/s, walk-in input p99 34 ms.
- Fable review of f4b529d..1740857: merge as is, no must-fix; four should-fixes and nits to B-RX4RYV6EPQ253CC6, the control stream's early refusal to B-5ZGZAWETLHGSLQQG. Merged to main as 72421a5.
- Criterion 4 (owner, 2026-12-07, in play): two window clients with separate keys on the owner's workstation joined the demo server on rob1 (main 9253ffd, 192.168.9.73:7777) over the LAN; both walked, edits made in one showed in the other. Found in play: no mouse look (arrow keys only), the OS cursor shows, a join starts in the content's camera fly-through until a walk key is pressed; the aim shows as a plus-shaped crosshair, which the owner would rather have as a small dot. Owner's manual: scratchpad demo/client-manual.md

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning: the actors' view rows are grouped by kind and include remote players, so a client system never assumes its own actors come first (crowd.c glanced at other players)
- [x] learning: this host's mise config has no MORK_DEPLOY_HOST, so mise run deploy exits 2 until it is set
- [x] backlog: mouse look; looking is arrow keys only
- [x] backlog: highlight the aimed block
- [x] backlog: a build on a refused input is counted only as inputs_refused
- [x] backlog: the window client ends after visit.ticks unless --ticks is given; play should be open-ended
- [x] backlog: commit a two-client scenario script
- [x] backlog: (perf) a denser scripted build pattern in dig.sh to stress remesh and upload; B-F6MSKIKCY23PY5YI stays the tick's largest single cost at 5.0 ms
- [x] process: the suite hides the dig lines of passing tests, so scenario numbers show only in the rob1 world log
- [x] perf: tick and frame measured while editing; sim thread allocation-free with builds; one build per player per tick. Not done: prediction (slice 9). Gaps: first edit in an ungenerated chunk generates on the sim thread (B-F6MSKIKCY23PY5YI); dig.sh's load is light
- [x] decision: builds are judged by sampled sight within a voxel's tolerance, not the client's exact ray, since the server has no aim direction and positions lag a tick until prediction (pending the re-review)
- [x] learning: rob1 timing runs are dominated by other users' load bursts; read the stamp's others cpu-seconds before trusting a percentile
- [x] learning: under a decimal-comma locale awk compares /proc/loadavg as strings; use LC_ALL=C and add 0
- [x] backlog: the allocation test's network-heap floor check is flaky under heavy host load
- [x] backlog: close or narrow B-F6MSKIKCY23PY5YI: builds copy from the residency now, only the desk's first edit of an unheld chunk still generates, under its cap
- [x] decision: a build carries the client's quantised look as a direction (3 x i16), not angles, so client and server walk a bit-identical ray without libm
- [x] decision: the client's aim reads edits it has heard ahead of the chunk's rebuild
- [x] learning: the replica shows an edit within a frame; lag a player feels in building is inputs blocked behind chunk requests on the control stream; edit-shown and the server's inputs-late count are where to look
- [x] learning: the deploy console log keeps only some timing lines; worker-job, worker-latency, column-job and edit-shown are in the run's client log
- [x] backlog: (perf) inputs wait behind chunk requests on the control stream while a view streams in, about 1.2 s; give inputs their own path before slice 8
- [x] backlog: a C-side test of dig_rest; the client has no C harness for dig
- [x] perf: tick budgets hold on rob1 with one ray walk a build; edit-shown measured; not done: input latency during streaming; gap: the frame run's client CPU timings doubled against the earlier run, apparently machine state, to re-measure
- [x] decision: D-NQZOY45L24TQMRQ7 gains a sentence: inputs travel on their own stream so held wants never delay them
- [x] learning: rob1 runs the powersave governor at 800 MHz idle, and client CPU timings there are about double the older runs (frame p50 1.47 ms against 0.64) since before c89cb26; compare runs only at the same governor
- [x] backlog: (perf) the real client reports input-to-applied latency in its own stats, not only the scripted one
- [x] backlog: (perf) the control reader's channel carries 328-byte items in 10.5 KB blocks; box or split the large variants
- [x] backlog: (perf) 8 players building every tick: input-to-applied p99 is about 565 ms and the Unseen count spreads 31-158 on rob1; cause not found
- [x] backlog: a placing in a sliver at the edge of the player's own box is still denied Occupied, since the server judges bodies from exact positions
- [x] decision: a stream the peer finishes or resets while its session goes on is a breach, whichever stream; the input stream takes only inputs, refused at the first byte
- [x] learning: scripted clients must be pumped current before measuring; the 565 ms input latency and Unseen spread were clients up to 100 ticks stale (closes the 8-builders perf backlog line)
- [x] perf: input-stream follow-ups: dig scenario measures current clients (p99 39 ms, all applied), oversized inputs refused before reading; gaps: none new (the debug edit-cost test goes to task/green-ci)
- [x] backlog: a join starts in the content's camera fly-through until a walk key is pressed; play should start in the player's eyes, with the fly-through behind a flag (owner, in the LAN demo)
- [x] backlog: the aim mark is a plus-shaped crosshair; the owner prefers a single small dot (owner taste, in the LAN demo)

## Log
- 2026-12-07 initialized
- 2026-12-07 phase initialize → execute
- 2026-12-07 Opus review: no must-fix; ten findings, nine going into the branch, one (builds never fold) recorded on D-WOOMKLKSYA4SIZUH
- 2026-12-07 phase execute → finalize
- 2026-12-07 finalize: harvested into L-DKE6PW55RUZ5O5UH, L-KJ3JEKDUXOPNVGSC, L-B4FDU6J4UGHQGRBS, L-IR7E26O44WORR6HL, L-3WVI7KBKQKGUZNY4, D-WCYUPM2IJV7XZDQD, D-A3PKFAYI5N7Q5QMI, D-Y44D3GMEBBFV7MLS, an amended D-NQZOY45L24TQMRQ7 and 14 backlog items
