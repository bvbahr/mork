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
- The design: what is measured where, what each figure is compared with, and the figure that would settle the verdict either way, named before anything is measured. The reviewer judges it, then the measurement is built.

## Evidence

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
