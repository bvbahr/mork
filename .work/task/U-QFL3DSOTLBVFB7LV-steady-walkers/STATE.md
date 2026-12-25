---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-24
success_criteria:
  - A zombie that walks at a steady speed and is told of twice a second is shown between half and one and a half times that speed in every frame between its words
  - One that stops, turns or is blocked is shown no farther past its place than the way it walks in one floor interval, and never inside a wall it stands before
  - An actor whose words come more often than today's carry lasts is shown as it is today, so the close pursuers of D-PLHL4VJV6T22U665's fight are untouched
  - The owner has seen a horde walk with it and is content
awaiting: owner
awaiting_since: 2026-12-24
---

# task/steady-walkers

## Purpose
A horde that comes at you walks evenly. A client is told of most of a horde's zombies twice a second and carries each on for only half of that time, so between two words a walking zombie nearly stands and then hurries after its next one, while its legs keep walking.

## Scope
In: how the client shows an actor between two of its words: how long it is carried, how fast it closes on its goal, and where the carry ends.
Out: what the server tells and how often (D-PLHL4VJV6T22U665), predicting what a zombie will do (D-RCY6ZJRXVPRCO5TQ), the walk's clips, how a falling body is carried (task/landing-dip).

## Context & constraints
- Promoted from B-WAZSORG7IHA6SOJE. The time between words on the floor of the told set is 15 ticks, 500 ms; content's `carry_ms` is 250.
- Read from the code on 2026-12-24, not measured: the carry stops the goal and not the body. `core/src/actors/table.rs#pump` goes on adding the told velocity after `capi/src/remotes.rs#advance` eased the body, so a silent one settles velocity / `blend_per_s` past its goal, 0.33 m at 4 m/s, maybe into a wall. That is not what `core/src/content/client.rs` says of `carry_ms`. While the goal still moves, the same addition is what keeps the body from lagging behind.
- By that arithmetic a zombie told every 500 ms is shown at some 0.05 to 3 times its speed, twice a second. The owner called the far crowd of 512 "pretty good" on 2026-12-24, so whether it is seen is part of the question.
- The first criterion's bounds were set before any measurement: the legs walk at the told speed, so the body's own speed is what slides under them.
- D-RCY6ZJRXVPRCO5TQ tried carrying the last velocity to the moment judged, eased as today: no better for close pursuers on a slow link, and farther off just after a turn or a stop. It did not look at how evenly a body moves, and since then close pursuers are told more often.
- An overshoot is a matter of taste, so the owner judges it on the demo.
- task/moving-zombie (not on main) builds on how a body moves between its words: its legs go by the told speed, as every actor's do, so a planted foot stays within the 50 mm it may wander only while the drawn place keeps that speed, and a swing may start at any age. mork-looks-1 checks the clips against the new way before this merges.

## Next
Hold: The owner answers one question: sheet drive-calls/2026-12-24-walkers/walkers.ask.json on the shelf, handed over 2026-12-24

The cost missed its rule by 28 us and the review's second round left three small faults, so nothing more is built until the answer. They compare both on the far-crowd demo (10.11.1.21:7777, rebuilt from main), with a client of main and one of task/steady-walkers (pushed, 5d5988c50); how-to-compare.md is beside the sheet. take-it: fault (a) mended with its test and checked once, the frame that stands (b) and 46 cm of 45 (c) accepted in criteria 1 and 2, mork-looks-1's look at the feet, a decision record, the merge. wait-for-new-zombie: the branch is kept and tied to task/moving-zombie. keep-today: scrapped, with a decision saying why.

## Evidence
- The fault, 2026-12-24 (ec42742b, its test in `capi/src/remotes/tests/walk.rs`; figures in gpc21:/scratch/agent1/mork-lead-1/steady/U-QFL3DSOTLBVFB7LV-ways.log and -probe.log). At 3 m/s with a word every 15 ticks a body is shown at 0.06 to 3.01 times its speed, 61 % of the frames outside the first criterion's bounds; the legs run up to 0.51 m away from it. With no new word it settles 0.28 m past its carried goal, and it is drawn up to 1 m inside a wall. In a horde of 256 near one player 91 % of the walking time lies between words more than 250 ms apart, 82 to 90 % within 3 m too.
- Built, 2026-12-24 (ab0bdae3; check, analysis and the suite pass; figures from its rig in gpc21:/scratch/agent1/mork-lead-1/steady/U-QFL3DSOTLBVFB7LV-today.log and -try5.log). With punctual words a steady walker is shown at 1.00 times its speed, none is drawn inside a wall (1.01 m today), and one that stops at 3 m/s is 1.40 m past its place (0.91 m today, bound 1.5) and comes back at 8.2 m/s (10.3 today). Missed: with words 14 and 16 ticks apart by turns, or one lost, a body stands until the late word comes, which the first criterion forbids; after a lost word it is up to 0.38 m deep on a slope down (0.24 today) and 0.27 m at a 4 m ledge (0 today); and 256 words heard in one frame cost 0.7 ms on this host, over the 0.1 ms allowed, where spread words add some 0.06.
- What a late word may cost the new zombie's walk (mork-looks-1's reckoning from its clips, 2026-12-24): a body that stands while its legs go on moves a planted foot past the 50 mm after about 21 ms at 0.9 m/s and 6 ms at 3.0 m/s, as the clip itself takes up to 31 mm. A word one tick late is 33 ms. So if late words are common in a real client, either the body goes on or its legs stand with it.
- Late words and the cost on the build host, 2026-12-24 (b46e67ddd; load 20 to 50, 13 to 30 frames a second, so upper bounds; gpc21:/scratch/agent1/mork-lead-1/steady/). In a real client with 256 near, 25 to 44 % of the words came after the carry's end, by 26 ms at the median and 86 at p99, and 1.2 to 2.4 % of the walking frames stood for it, over the 1 % set. Two ticks more of carry took that to 0, and take a body that stops on a word 67 ms late 1.60 m past its place at 3 m/s, over the 1.50 allowed. With the 32 words a tick a player hears, a frame costs 0.12 to 0.15 ms more at p99, over the 0.1 allowed. The reference machine decides both.
- On the reference machine, 2026-12-24 (b46e67ddd against today's cf242fa31; gpc21:/scratch/agent1/mork-lead-1/steady/U-QFL3DSOTLBVFB7LV-rob1/results/). Real client, 60 frames a second, 256 near, 60 s, one run each: 0.04 % of the walking frames stand for a late word (35 % today, bound 1 %), 0.16 % are outside 0.5 to 1.5 for no known reason (1.38 % today); a word is at most 21 ms late. So the carry stays at the floor interval. The frame's cost with 32 words a tick, three runs each: p99 122 us against 23, 99 more of 100 allowed; the worst frame 152 to 454 more, over the bound. The ground is therefore to be asked a stride at a time.
- The ground asked a stride at a time, 2026-12-24 (99364bd0a; suite passes; three pairs on the reference machine, gpc21:/scratch/agent1/mork-lead-1/steady/U-QFL3DSOTLBVFB7LV-stride/results/). After a lost word no body is deeper in the ground than today, on slopes, stairs and ledges of 2 and 4 m (at most 1 mm; 0.38 m before). A frame costs 118 to 127 us more at p99, over the 100 allowed, as every walker's stride falls due in the frame that brings the words; 256 words in one frame 200 to 300 us in place of 600. After a lost word some bodies are in the air for longer than today (0.7 s against 0.15 on a slope at 0.9 m/s); how high is still to be measured.
- The strides spread over a tick, 2026-12-24 (a42b31bd2; suite passes; six pairs on the reference machine, 256 walkers, 32 words a tick; gpc21:/scratch/agent1/mork-lead-1/steady/U-QFL3DSOTLBVFB7LV-stride/results/ and results-two/). p99 73 to 87 us over today, inside the 100 allowed, in all pairs. The worst frame is 63 to 127 over, past it in three. Half as many strides missed too and drew bodies up to 0.2 m off at steps. How high a body is after a lost word (slope at 0.9 m/s 0.49 m at most and 0.34 at the median, 2 m ledge 1.99 and 1.16) is what it is with none lost; today it was drawn down through the ground.
- The review's three findings are fixed, each with a test that failed before (7f7904499; suite passes). With a real client on the reference machine it fails its cost rule, 2026-12-24 (256 near, 60 s, five runs each in turn; gpc21:/scratch/agent1/mork-lead-1/steady/U-QFL3DSOTLBVFB7LV-rob1/results-client/): actors-pump p99 1,903 us at the median against today's 871, pump 1,151 against 1,135, so 1,048 more where 100 are allowed; the most in any run 2.4 ms of 3. Some 800 of it is the look back at changed ground, which every arriving chunk sets off; without it (results-diag/) about 200 to 260 remain. Walking frames that stand: 0.00 to 0.03 %, today 34.8 to 35.5; outside 0.5 to 1.5 for no known reason 0.17 to 0.19 %, today 1.38 to 1.50.
- The last step for the cost, 2026-12-24 (5d5988c50; check, analysis and the suite pass; gpc21:/scratch/agent1/mork-lead-1/steady/U-QFL3DSOTLBVFB7LV-rob1/results-final10/). The ground is looked at again only when a block is put down, and a chunk is looked up once for the voxels read of it in a row. The same ten runs with a real client: actors-pump p99 1,055 us at the median against today's 895, pump 1,103 against 1,135, so 128 more where 100 are allowed: the rule FAILS. The most in any run is 1.47 ms for actors-pump and 2.03 for pump (today 1.75), of 3. By a profile the rest is spread over the look-up, what the carry asks of the ground and its own sums; no single part mends it. One look back with 256 near is about 0.5 ms in its frame.
- The one verification of the fixes, 2026-12-24 (gpc21:/opt/coding/share/mork/briefs/steady-walkers-verify-result.md): the review's cases are closed, three narrower ones are not, each checked against the code. (a) A block put right before a walker whose body is drawn well off its line to the side (0.4 m in the case given) is not looked back at, so it is walked into until the next word; the test for ground put behind a walker does not test it. (b) A frame that begins within 33 us of the carry's end stands; in the real client 0.00 to 0.03 % of the walking frames stand for any reason, so it costs nothing seen. (c) At 0.9 m/s and 16.5 ms a frame, one that stops on the tick after its word is shown 0.460 m past its place where criterion 2 allows 0.450; it comes of carrying the last frame whole, and (b) pulls the other way.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
