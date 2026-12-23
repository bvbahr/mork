---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - In widen's six-window fight on the reference machine, run on the same build with the change and without it, fewer close pursuers are misplaced; the owner's aim is at most 1 in 20, and what is reached is stated against it
  - In the same fight the share of frames in which the other player is misplaced is lower with players first, and what it costs the close pursuers is stated
  - A tick's bytes, the 500 kbit/s a player may be sent at 256 actors, and every told actor heard at least each 0.5 s hold as before, by module tests and the world scenario
  - The change stays only if the fight shows it helps; if not it is taken out, and the owner is told
---

# slice/told-close

## Purpose
On a slow link, the zombies hunting a player up close and the players beside them are shown nearer to where they are: close hunters past the 16 told every tick are told more often, and players are told before zombies (the owner, 2026-12-22, sheet told-close).

## Scope
In:
- close hunters past the 16 told every tick are told in a shorter turn than once in 15 ticks, from the bytes a tick has to spare
- the players near a player are ranked before its zombies

Out:
- telling 20 every tick, dropping the easing, and any prediction (D-RCY6ZJRXVPRCO5TQ)
- a larger downlink

## Context & constraints
- The owner's answers, 2026-12-22 (sheet told-close, both as recommended): `often-when-close`, "for example every 3rd tick instead of every 15th, within today's limit on data ... unproven: we would run the same fight again and keep it only if it helps", and `players-first`.
- Today (widen's windows, its STATE.md at the commit before its close): 11.0 to 13.1 % of close pursuers misplaced, 1.0 to 1.7 % of those told every tick and 39 to 45 % of those told in turn; the other player in 69 to 74 % of the frames. 16 to 21 hunters were close to each player.
- The packer's figures there: today a tick's fullest is 836 bytes of 1536 with 49 others, 1016 with 127 and 1366 with 255; every other told each 5 ticks does not fit at 255.
- The told wire is D-PLHL4VJV6T22U665, structural: "spare bytes buy no refresh" (`server/src/told.rs`) is what this changes, so it is amended with the change.
- The ranking puts hunters first and the nearest of them first already (`server/src/actors.rs#Interest`).


## Next
The owner chose 64 m. Built on task/told-close (be991228), in review (briefs/told-close-review.md on the shelf); then main in, CI, counted merge, harvest, close.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The fight (2026-12-22, rob1, 79583cd1, `widen::windows`, 1028 s, other processes 0.0 % of the CPU; all twelve windows count): the verdict is **both kept, no harm, the aim reached**. Share of samples drawn misplaced, average of three windows, worst less best in brackets:
| Setting | Close pursuers | Other player | Other zombies in sight |
|---|---|---|---|
| none | 15.11 % (7.87) | 69.73 % (5.97) | 42.53 % (4.61) |
| turn | 2.46 % (0.74) | 71.40 % (2.69) | 40.27 % (2.93) |
| players | 14.59 % (3.69) | 22.50 % (8.97) | 42.92 % (7.90) |
| both | 2.37 % (0.53): 2.21, 2.71, 2.18 | 22.90 % (7.22) | 40.24 % (2.07) |
Players first costs the close pursuers nothing measurable (-0.52 and -0.10 points). In window 3, "both" sent 1161 bytes a client a tick with 1.55 repeated words, its busiest connection at 279 kbit/s; "players" 1110 bytes and 267 kbit/s. The other player is still misplaced in about a quarter of frames, as DESIGN foresaw.
- World scenario on the reference machine at 79583cd1, with the change and with both halves off, one run each (stored 20261222T163657Z and the next): r256.busiest 415 against 380 kbit/s, limit 500; hunt128.busiest 342 against 308. world.tick is over its 8 ms in both, run.tick.cpu.p99 14.8 against 15.2 ms, hunt128 12.7 against 14.1, r128.concentrated 12.4 against 11.6, so the breach is main's own and the change adds none that one run each can show. Every other budget holds. Missed ticks 0.
- The packer's guarantees: module tests in `server/src/told/tests.rs`. The last fix of the code review was closed by the lead alone; overarching review 76 read it and found that it keeps the byte limit, the turns and what each setting at 0 gives (review-overarching-2026-12-22f.md on the shelf).
- The owner (sheet cliffs-and-words, 2026-12-22): near-player = 64, so another player within 64 m is told at the freshest word, where it is 32.
- The close (task/told-close, be991228): 64 m, the fight, its tap and its test support removed, and the repeated words reported. World scenario on the reference machine, one run each at 64 and 32 m: r256.busiest 414 and 414 kbit/s, hunt128.busiest 341 and 338, repeated words a client tick at r256 1.60 and 1.65; nothing untold, no missed tick, world.tick over its 8 ms in both, as on main. The scenario gathers its players before the hunt, so the runs say that 64 m does no harm there, not what it costs a player 32 to 64 m from another; that is held by the module test alone (bytes, holds, 7 near players among 256 actors).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] process: the fight's replay (`server/tests/world/widen/rule.rs`) models the client before remote-slide (246a9943): it lacks the placing of an actor that missed a turn, so its check against the client can fail on a sound recording (overarching review 77, finding 1). Mend it before any further recording; if none is wanted it goes at the close with the rest
- [x] process: widen's window and tap (server/tests/world/widen.rs and its rule) are this unit's acceptance; they go when it closes, unless it says otherwise
- [ ] backlog: nothing measures a client told of players 32 to 64 m from it, so what 64 m costs the zombies' places is unmeasured
