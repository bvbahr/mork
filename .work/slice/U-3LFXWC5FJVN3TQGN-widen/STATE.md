---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - Under rtt-100 with slice 1's horde, the time from switching a held item to seeing it is measured with its tail against an immediate-feedback baseline
  - Under the same link, other actors' shown positions are compared, time-aligned, with the server's, with the tail, by refresh class (every tick, and at the maximum age) and by controller (mobs, and other players), against the current easing
  - 'A decision records the verdict: whether prediction widens to held items; for mobs, what a client would predict them from and how what the secret seed drives stays underivable by a client (D-FM5HROUS7T3JWQNK); a verdict for predicting other actors reverses D-ZCXI4AUT53R6AEKI and is accepted by the owner before any unit opens'
---

# slice/widen

## Purpose
A player on a slow link sees their own steps and builds at once, and everything else late. This slice measures how late held items and other actors are, and decides from it whether more is predicted (the horde's PLAN.md, slice 7).

## Scope
In:
- a measurement of both under rtt-100, in the scenarios that already carry slice 1's horde
- the verdict, with what a client would predict mobs from

Out:
- building any prediction: a unit of its own after the verdict (the owner's call C3)
- the own light's look under a held switch, which task/own-beam (U-OWJ7KIOLKJZPX46J) has with the owner

## Context & constraints
- The owner leans toward predicting computer-controlled actors (call C3, 2026-12-16), and found the flashlight's switch "pretty distinct in its latency" when playing the ladder on the impaired server (2026-12-21)
- D-ZCXI4AUT53R6AEKI keeps other actors unpredicted today, and is the owner's to reverse
- Rung 6 of the horde's ladder waits for this verdict
- A feature extends a scenario before it adds a test (D-XZPKTZAKR3B25SHE), and a measurement names its machine, load and commit (D-RD4M4XKIL3AKTVZI)

## Next
- Steps 1 to 3 of DESIGN.md's order of work are on main: the tap, the shares with the rule, the window, and the level floor that keeps the horde hunting.
- Step 4, the runs: six windows on the reference machine, then the verdict. The owner answered the four questions before any run (2026-12-22, slow-link-bodies sheet; DESIGN.md, For the owner): 1 in 20, telling first, the hand changes when the server confirms, the close pursuers judged on their own.

## Evidence
The fight holds its hunters on the level floor: 48.00 of 48 on average in each of ten windows on a loaded build host, with 15.58 close pursuers a player at the fewest, where 40 and 4 count. On the world's own ground two windows of three had held 37 and 22.

What telling more zombies every tick takes, 2026-12-22, from the server's own packer (`Budget::derive` and `Budget::layout` at 931b0dd4, in a test that was not kept). Bytes are a tick's fullest, envelopes included; kbit/s are a tick's mean, with the 303 bytes of the other datagrams a player who stands is sent.

| told every tick, bytes a tick allowed | 49 others | 127 others | 255 others | slots without dropping anyone |
|---|---|---|---|---|
| 16, 1536 (today) | 836 B, 266 | 1016 B, 311 | 1366 B, 400 | 313 |
| 18, 1536 | 908 B, 283 | 1088 B, 328 | 1438 B, 416 | 285 |
| 20, 1536 | 944 B, 299 | 1160 B, 344 | 1510 B, 432 | 257 |
| 21, 1536 | 980 B, 307 | 1196 B, 352 | 1546 B, over | 243 |
| 29, 1840 | 1330 B, 386 | 1510 B, 431 | 1834 B, 505 | 257 |
| 16, and every other each 5 ticks | 980 B, 304 | 1618 B, 454 | 2580 B, 690 | no such value exists |
| 16, and every other each 3 ticks | 1124 B, 342 | 2122 B, 582 | 3794 B, 980 | no such value exists |

29 is the most the wire holds. It is not run, since at 256 actors it needs more than the 500 kbit/s a player may be sent.

A throwaway look for the design, 2026-12-22, on a build host at a load of 15 to 25 on 16 processors, in a build that is not a release's, from 1b0ef209 with a crude tap. It shaped the design and proves nothing. Two runs of 60 s with different link seeds, two players in regular legs of 1.5 s, 48 zombies, rtt-100, bodies within 12 m; the first figure is run 1's. The class was guessed from the spacing of a zombie's words, which misses changes of class.

| misplaced frames of zombies, by candidate | told every tick | told in turn, under 14 ticks silent | told in turn, 14 or more |
|---|---|---|---|
| as shown today | 4.2 %, 5.3 % | 52 %, 57 % | 72 %, 77 % |
| faster blend (24 a second), carried 500 ms | 2.4 %, 2.9 % | 47 %, 51 % | 73 %, 76 % |
| no blend | 1.6 %, 2.1 % | 40 %, 45 % | 72 %, 76 % |
| last velocity to the judged time, eased | 7.8 %, 8.8 % | 58 %, 62 % | 74 %, 78 % |
| the same, not eased | 2.9 %, 3.2 % | 45 %, 49 % | 73 %, 78 % |
| steered at its prey, eased, no walls | 7.4 %, 8.2 % | 54 %, 58 % | 72 %, 75 % |

- For a zombie told in turn the silence between words is the harm, not the link: at the 95th percentile of run 2, 0.77 m came from what it did since its last word, 0.41 m from the easing and 0.30 m from the link.
- Of the frames of zombies within 3 m of the player, 23 % were of zombies told in turn, and 66 % of those were misplaced; of the others 5.5 %, so about 1 in 5 of all (run 2). Whom each zombie hunted was not kept.
- A switch: 150 of 150 answered with the item asked in both runs; key to the server's word 150 ms at the median in both, 267 and 251 ms at the 95th percentile; the next frame came 17 ms after the key.
- Checks: 263,000 words equal the tap's state of their tick, none off; no tick was skipped. Today's rule replayed gave shares about 0.2 percentage points above what the clients showed, because it worked out a word's age in another way: a replay has to repeat the client's own operations.
- Not looked at: the step over the held blocks, and a server that really tells more zombies every tick.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: the verdict, by the rule in DESIGN.md, for zombies and for held items; with what a client may predict from
- [ ] decision: an item in the own hand changes when the server confirms it, not at the key, whatever the measured wait (the owner's answer to question 3, 2026-12-22, against the recommendation: a switch the server has not confirmed is never shown)
- [ ] learning: a player's act that arrives in time meets the zombies as the last tick run before its own left them, since the sim steps players first; compare a shown body with that tick, not with the newest one heard
- [ ] learning: the actor table steps every body by its velocity after the easing, so a replay of what a client shows must take that step too (1.8 m off without it, exact with it), and easing alone would trail a walking body
- [ ] learning, if the measured runs agree: easing toward a goal that jumps with each word costs more than carrying the goal to the judged tick wins; a prediction needs an easing of its own
- [ ] backlog, if the measured runs agree: a close zombie that hunts the player may still be told only once in 15 ticks. Content can raise the number told every tick to 20 at 256 actors and no further; telling the nearest first, or the close ones in a shorter turn, needs new code in the told wire
- [ ] backlog: an unverified concern: a zombie's wandering is drawn from a stream seeded from the secret seed without a one-way step, and a client sees where the zombie goes. Nobody has shown that the seed can be worked out from that. Find out, or seed the stream through a one-way hash
- [ ] backlog: no client draws the item in anyone's hand though the core fills it for every figure, and the own figure's is never set (`Remotes::tell` returns before it)
- [ ] perf: nothing the game runs changes; one named run of about eight minutes, once, on demand, none in the suite, no budget moved
- [ ] learning: a test whose players walk by the clock needs a laid floor (support::level): the world is nowhere level for the length of a leg, so they drop off ledges the zombies will not follow over, and the hunt ends without a word
- [ ] backlog: a player shakes a horde off by dropping from a ledge of about 11 m, since zombies look for no way down to a player they no longer see; whether that is wanted is a question of play
- [ ] backlog: the other horde scenarios on the spawn's own ground may lose hunters over ledges the same way; not looked at
- [ ] backlog, if the measured runs agree: in a fight the other player is told in turn for over 90 % of the frames, even with 20 told every tick, and so is shown far worse than the zombies that are judged (about 71 % of the frames misplaced, on a loaded host)
