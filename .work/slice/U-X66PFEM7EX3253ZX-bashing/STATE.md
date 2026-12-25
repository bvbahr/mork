---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - On the demo server a horde breaks through a closed brick wall to a player behind it, and you see the swings and the blocks go
  - 'A zombie bashes only when sliding brings nothing and a block is in its way. Any such block can be its target: terrain, built blocks and the top of a ladder'
  - A hit that is not above a block's threshold never damages it, however many there are
  - With 256 zombies at walls the server's tick holds 8 ms, and the busiest player's download 500 kbit/s, both on the reference machine at the performance setting
  - Broken blocks survive a restart, and no edit is lost
  - The same inputs give the same damage and the same breaks
---

# slice/bashing

## Purpose
A wall between a player and the horde breaks block by block, and the zombies come through (D-4CAVBY52XNUR55NB). Without it any closed wall stops the straight walk for good.

## Scope
In: when a zombie hits, which block, toughness in content, the damage table and breaking; above and below a player's last known place; the swing a client sees; then cracks.
Out: zombies hurting players, noise from bashing (only players make noise, D-TDBHLMSH64FG3TOK), repair, drops and rubble, collapse, bashing by zombies far from players, any change to players' digging.

## Context & constraints
- After slice/tiers: it stands on that slice's straight walk, its states and its obstruction. DESIGN.md is the design, reviewed twice by astra.
- The owner, 2026-12-18 (sheet pack-door): "we should also add that mobs bash terrain/built blocks. Any built block is a valid bash target (see deadvox for inspiration) - that is, a threshold above which a mob's attack does damage".
- The owner, 2026-12-23 (sheet drive-calls/2026-12-23-walk-and-bash): the answers at the end of DESIGN.md. The criteria are that sheet's, with "use performance, not powersave".
- The fourth criterion is the doubtful one: an early trial with an edit in every tick took 9.9 ms, on powersave. It is measured before the first breaking zombie merges, and the owner is asked if it does not fit.
- Block damage comes here from survival-loop.

## Next
- **Step 4** (task/bash-above-main 3be0a7104, on step 3's merge; reviewed as task/bash-above f0135758) merges next: its gate runs.
- **Step 5**, the gate: B256 and the besieged R256 run on that same commit.
- **Step 6**, cracks: planned and reviewed (DESIGN.md section 6; the shelf's `briefs/cracks-plan.md`). Its first part, how cracks are told and held (task/bash-cracks-main 212472c64 on step 4; reviewed as task/bash-cracks 8310923e), merges after the gate. The second, how they are drawn (task/bash-cracks-drawn-main ff29365da on it; reviewed as task/bash-cracks-drawn 5f486acf1, which held its budget on the reference machine), is not built on this base yet, and merges after the first.
- The owner tunes the numbers of the swing and the hits, once they can play it.

With the owner: how strong the cracks look (question crack-look on the shelf's drive-calls/2026-12-24-cracks/cracks.ask.json); bolder is content alone, a light edge is a change of the shader and new cost runs.

Settled: a zombie may hit the wall beside an open door while it is still getting to it, like whatever else holds it up, so nothing is built to spare it (the owner, 2026-12-24, the shelf's drive-calls/2026-12-24-door, wall-beside-a-door = let-them). Some damage beside doors is the price, and it can add up as packs come.

## Evidence
- Step 1, 2026-12-24 (task/bash-toughness 819c53ef): every block states its toughness or `null`, and the damage table is a module only its tests call. For criterion 3, a thousand hits at a block's threshold leave it whole. Check, analysis and the suite (2,291) passed. Reviewed by astra (shelf `briefs/bash-toughness-review-result.md`): the table is sound; one medium point, that `"toughness": [80, 4]` loads by position. It was merged with that open, since the load read its other entries so too. Mended there by task/content-lists (68908630).
- Step 2's behaviour, 2026-12-24 (task/bash-zombies 8a1dbe50, not merged): check, analysis and the suite pass (gpc21, time not judged). A zombie hits once an interval, only while blocked and hardly moving; only blocks its body needs go; its hits follow the remembered place and not a hidden player. Each of its tests was seen to fail with its rule broken (gpc21:/scratch/agent1/mork-lead-1/bash/faults.md).
- Criterion 4, the tick, 2026-12-24 (ff2e5e7a, B256 alone on rob1, governor performance, scripts/deploy.sh with `MORK_WORLD_ALONE=b256`): p99 5.18 ms of 8, no missed tick, no failed check. 256 hunted throughout; 148 to 183 blocked, 171 to 188 hits a second and a break in 0.61 to 0.66 of the ticks in every fifth; no breach. P256 alone the same way: p99 3.81 ms, as on the straight walk without bashing. The suite on the measuring host: 150 of 158 s. To be taken again at the gate, with swings and later cracks.
- Criterion 4 with swings, 2026-12-24 (47858199, alone on rob1, governor performance, other processes at most 0.1 % of the CPU). The tick, B256: p99 5.06 ms of 8, no missed tick, no failed check; a break in 0.51 to 0.66 of the ticks by fifth, near its floor of 0.5 in the fourth. The download, the besieged R256: 430 kbit/s of 500 in the worst fifth, nothing dropped or skipped, and no client tick left the word of a close zombie's swing waiting. The worst it could be is 482. Two earlier runs there, on harnesses since mended, gave 429 to 431.
- Criterion 4 with step 4 and cracks told, 2026-12-24 (task/bash-cracks 3bd76af7, alone on rob1, governor performance; gpc21:/scratch/agent1/mork-lead-1/cracks/rob1-b256.log and rob1-r256.besieged.log). The tick, B256: p99 5.18 ms of 8, no missed tick, no failed check; a break in 0.55 to 0.62 of the ticks by fifth. The download, the besieged R256: 430 kbit/s of 500 in the worst fifth, 481 at the worst, nothing dropped or skipped. Every client was told 8 cracks in each of its turns, 9 kbit/s, which the digests gave up. The gate still takes both on the merged result.
- Step 6's first part, 2026-12-24 (task/bash-cracks 8310923e): check, analysis and the suite (2,382) pass (gpc21, time not judged). A block that stays among a player's 64 nearest is told again within 32 ticks, and the last of a full set hit at once within 37. Reviewed (shelf `briefs/cracks-told-review-result.md`, `cracks-told-verify-result.md`); the fixes after the runs above touch the client's table, a run's check and tests, nothing the server sends.
- Step 3's reviews, 2026-12-24 (shelf `briefs/bash-swings-verify-result.md`, `bash-swings-run-review-result.md`, `bash-swings-guards-verify-result.md`, `bash-swings-last-result.md`). Not done of them: a skip that the sim publishes between two counters at the run's very last tick is not seen.
- Step 4, 2026-12-24 (task/bash-above f0135758): check, analysis and the suite pass (gpc21, time not judged). Alone a zombie opens a hole for its body in some 72 s from below and is down in 56 from above, eight in 9 to 14; none of the trial's starts was left without a way in 120 s (gpc21:/scratch/agent1/mork-lead-1/above/figures5.log). Its rule was wrong three times and is mended: section 3 has it as it stands. Reviewed (shelf `briefs/bash-above-review-result.md`, `bash-above-verify-result.md`, `bash-above-last-result.md`).
- Step 2's reviews, 2026-12-24: the run and the rule (shelf `briefs/bash-siege-review-result.md`), then the fixes and the dropped limit on one tick's movement (`briefs/bash-siege-verify-result.md`). Not done of it: a breach that begins and ends between two reports is not seen; no hunter came deeper than 0.65 m into a wall of 6 m in any run of the shipped zombie.
- Step 6's second part, how cracks are drawn, 2026-12-24 (task/bash-cracks-drawn 2924ac282): check, analysis and the suite (2,385) pass (gpc21, time not judged). In software a wall of 64 cracks draws 145 cracked runs a frame, 64 scattered cracks 2,396 runs of 127 chunks, and the standing frame none; its cost on a graphics card is not measured yet. Shots by day and by lamp, near and at 10 m: gpc21:/scratch/agent1/mork-lead-1/cracks/look/. The two later stages read on every surface by day; the first is faint at 10 m, and by night at 10 m it is lost on brick and dirt.
- The drawing's cost, one run each on rob1, 2026-12-24 (2924ac282, governor performance; gpc21:/scratch/agent1/mork-lead-1/cracks/gpu/): a wall of 64 cracks filling the picture takes 10.2 ms gpu-terrain p99 of 7 (whole GPU 11.5 of 14), so it does not merge as it is. The standing frame, without a crack, takes 4.6. The scattered scene held 49 of its 64 cracks and is void.
- The drawing mended, 2026-12-24 (task/bash-cracks-drawn 44c1e2f49; check, analysis and the suite, 2,387, pass; logs gpc21:/scratch/agent1/mork-lead-1/cracks/cost/). The three bugs of the review are fixed, each with a test but the derivatives' order. The cracks' lines come from a texture made once at start: gpu-terrain p99 3.65 to 3.68 ms for the wall of 64 cracks in three runs, 3.20 for the same wall without a crack, 4.34 for 64 cracks in chunks of their own (one run each), of 7. Working the lines out for each pixel took 10.4, and a cheaper form of that 6.8. Making the texture takes 200 ms of a thread at start, which is being cut.
- The drawing reviewed to its end, 2026-12-24 (task/bash-cracks-drawn-fix 61e85f83e, not yet on task/bash-cracks-drawn; check, analysis and the suite pass; shelf briefs/cracks-drawn-verify-2-result.md: MERGE, no findings). A line covers no more of a pixel than its width, so a face seen along itself no longer goes dark; the gate sees a crack on a ladder alone; the lines are made in 34 to 40 ms at start on gpc21. The owner is asked how the cracks look: gpc21:/opt/coding/share/mork/drive-calls/2026-12-24-cracks/cracks.ask.json.
- The drawing's cost, five rounds on rob1, 2026-12-24 (task/bash-cracks-drawn 44c1e2f49 against task/bash-cracks 8310923e, governor performance; gpc21:/scratch/agent1/mork-lead-1/cracks/gpu/). gpu-terrain p99, median of five: the wall of 64 cracks 3.65 to 3.68 ms, the same wall without a crack 3.20 to 3.23, 64 cracks in chunks of their own 4.29 to 4.33, of 7; the whole GPU at most 5.9 of 14; no main-thread system over 0.4 ms of 3. The standing frame without cracks takes 4.54 to 4.61 on the tip and on the base, so terrain without cracks pays nothing. Every run's gate passed. The rules were set before the runs, and none is broken. The fixes after the review (36ce7f244) get one round more.
- The final drawing (36ce7f244) once more on the reference machine, 2026-12-24: gpu-terrain p99 3.65 to 3.68 ms for the wall with cracks, 3.20 to 3.23 bare, 4.29 to 4.34 scattered, 4.54 to 4.61 in the plain frame run, as in the five rounds before; all gates pass (gpc21:/scratch/agent1/mork-lead-1/cracks/gpu/6-tip-*.log). D-ZS43UVPNS5JBWJAV says why it is drawn so, on the branch.
- Step 2 on main's line, 2026-12-25 (task/bash-zombies-main 9afff57f2, on the straight walk with the step to a door): check, analysis and the suite (2,364) pass (gpc21, time not judged). Reviewed (shelf `briefs/bash-zombies-merge-review-result.md`: MERGE; its one low finding, a bound the pack's course did not hold for each zombie, is mended). The pack of eight before a closed brick wall opens it at 40.9 s of the 64 it may take, and the last is at the player 4.37 s later, of 8; 28 bricks go in 242 hits. B256 alone on rob1, governor performance, other processes at 0.1 % of the CPU: p99 5.44 ms of 8, no missed tick, no failed check, no break refused for want of room; a break in 0.60 to 0.67 of the ticks by fifth, 5,974 hits (gpc21:/scratch/agent1/mork-lead-1/bash/rob1-b256-main.log).
- Step 3 on main's line, 2026-12-25 (task/bash-swings-main 8e9ebc653): its code is the reviewed 47858199's. Check, analysis and the suite (2,380) pass (gpc21, time not judged); the first of two suites fell on the known late part of the clean link's build check (B-7YR3YQS5MOCVVG4Q). The besieged R256 alone on rob1, governor performance: 431 kbit/s of 500 in the worst fifth, 481 at the worst it could be, nothing dropped or skipped, no swing's word waiting at the end of its wind-up (gpc21:/scratch/agent1/mork-lead-1/bash/rob1-r256b-swings.log).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] backlog: when the new zombie's entry lands (task/moving-zombie, body about 1.5 m and eyes about 1.3 m, the owner, 2026-12-25), a passage is three blocks high and not four, so a wall holds about a quarter less long, and the highest floor it opens is 0.3 m lower: B256, R256, the hunts and the door courses run again, and the owner looks at bashing's numbers again
- [ ] backlog: a player who stands on a ladder's top over an open hatch cannot be reached from below, though the ladder is within reach: `between` (server/src/sim/states.rs, branch task/bash-above) offers only solid voxels above the head, and a ladder's top bears a body without being solid. Whoever builds a ladder can use it. The top would have to count as a block from below as it does from above (mork-looks-1's review of the buildings, 2026-12-25; read and confirmed in the code, not played)
