---
phase: initialize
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
- The independent review of DESIGN.md: the bounds, the rule's order, and the line "tell it more often", which was added after the throwaway look.
- The three questions at DESIGN.md's end go to the owner. None holds the measurement up; question 1 sets the bound its figures are judged by, so it is answered before the runs.
- Then the order of work in DESIGN.md, from the tap on. No code is written yet.

## Evidence
A throwaway look for the design, 2026-12-22, on a build host at a load of 15 to 25 on 16 processors, in a build that is not a release's, from 1b0ef209 with a crude tap. It shaped the design and proves nothing. Two runs of 60 s with different link seeds, two players in regular legs of 1.5 s, 48 zombies, rtt-100, bodies within 12 m; the first figure is run 1's.

| misplaced frames of zombies, by candidate | told every tick | told in turn, under 14 ticks silent | told in turn, 14 or more |
|---|---|---|---|
| as shown today | 4.2 %, 5.3 % | 52 %, 57 % | 72 %, 77 % |
| faster blend (24 a second), carried 500 ms | 2.4 %, 2.9 % | 47 %, 51 % | 73 %, 76 % |
| no blend | 1.6 %, 2.1 % | 40 %, 45 % | 72 %, 76 % |
| last velocity to the judged time, eased | 7.8 %, 8.8 % | 58 %, 62 % | 74 %, 78 % |
| the same, not eased | 2.9 %, 3.2 % | 45 %, 49 % | 73 %, 78 % |
| steered at its prey, eased, no walls | 7.4 %, 8.2 % | 54 %, 58 % | 72 %, 75 % |
| today's rule, told every 5 ticks (run 2 only) | | 23 % | 20 % |
| today's rule, told every 3 ticks (run 2 only) | | 11 % | 9 % |

- The parts at the 95th percentile, run 2: told every tick, easing 0.09 m, silence 0.05 m, link 0.29 m; told in turn, easing 0.41 m, silence 0.77 m, link 0.30 m. For a zombie told in turn the silence is the harm, not the link.
- Of the frames of zombies within 3 m of the player, 23 % were of zombies told in turn, and 66 % of those were misplaced (run 2).
- Telling the 33 others every 3 ticks instead of every 15 is, by arithmetic, 8.8 records of 36 bytes more a tick, some 76 kbit/s a client, inside the told wire's 1536 bytes a tick.
- A switch: 150 of 150 answered with the item asked in both runs; key to the server's word 150 ms at the median in both, 267 and 251 ms at the 95th percentile; the next frame came 17 ms after the key.
- Checks: 263,000 words equal the tap's state of their tick, none off; today's rule replayed lands within 32 mm of the shown place at the 95th percentile; a tick was heard 18 and 17 ms late at the 95th percentile, a frame being 17; no tick was skipped.
- Not looked at: the step over the held blocks, falls, zombies in blocks, along and across the motion, and telling more often together with a faster blend.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: the verdict, by the rule in DESIGN.md, for zombies told every tick, zombies told in turn, and held items; with what a client may predict from
- [ ] decision: an item in the own hand changes at the key when it is first drawn, as the own strike does (the owner's question 3)
- [ ] learning: a player's act stamped for tick `p` meets the zombies as tick `p - 1` left them, since the sim steps players first; compare a shown body with that tick, not with the newest one heard
- [ ] learning: a tick is heard up to a frame late by the frame alone, so a bound on a client's lateness starts at one frame
- [ ] learning, if the measured runs agree: easing toward a goal that jumps with each word costs more than carrying the goal to the judged tick wins; a prediction needs an easing of its own
- [ ] backlog, if the measured runs agree: zombies told in turn are misplaced in about half the frames, some of them within 3 m of the player: the ranking asks whom a zombie hunts and whether it is in front before how near it is
- [ ] backlog: a body told in turn is carried on for 250 ms, and its words are 500 ms apart
- [ ] backlog: a zombie's random stream comes from the secret seed by steps that can be run backwards, and a client can watch what it drives (the bearing and length of a wander's leg, its pause); by the code the seed could be worked out from enough of it, which nobody has tried. Seed the stream through a one-way hash
- [ ] backlog: no client draws the item in anyone's hand though the core fills it for every figure, and the own figure's is never set (`Remotes::tell` returns before it)
- [ ] perf: nothing the game runs changes; one named run of about five minutes on demand, none in the suite, no budget moved
