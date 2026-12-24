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
- task/moving-zombie (not on main) builds on how a body moves between its words: its walk goes by the distance the body is drawn to have gone, a planted foot may wander 50 mm, under 0.3 m/s the figure blends into its idle, and a swing may start at any age. If what the pump hands the pose changes (place, speed or distance), mork-looks-1 checks the clips against it before this merges.

## Next
- The mend is being built on task/steady-walkers (shelf `briefs/steady-walkers-build.md`): the carry lasts until the actor's next turn, what a word corrects is spread over that time, and the ground is asked once a word how far the body can go. Not taken: spreading today's carry over the interval (bodies walk backwards), and an even walk that ends at the last word's goal (everyone is shown 0.9 m behind).
- Then a review, the cost on the reference machine, mork-looks-1's check of the clips, and the owner's look.

## Evidence
- The fault, 2026-12-24 (ec42742b, its test in `capi/src/remotes/tests/walk.rs`; figures in gpc21:/scratch/agent1/mork-lead-1/steady/U-QFL3DSOTLBVFB7LV-ways.log and -probe.log). At 3 m/s with a word every 15 ticks a body is shown at 0.06 to 3.01 times its speed, 61 % of the frames outside the first criterion's bounds; the legs run up to 0.51 m away from it. With no new word it settles 0.28 m past its carried goal, and it is drawn up to 1 m inside a wall. In a horde of 256 near one player 91 % of the walking time lies between words more than 250 ms apart, 82 to 90 % within 3 m too.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
