# What flow's tracer taught about the big picture

Slice/flow's tracer (steps 1a to 1c: the navigation module, pursuit with the real body on corner anchors, and the doorway demo) is on main. The doorway demo runs clean on port 7780 and impaired (50 ms, 2 % loss) on port 7781. The owner's play judgement of both is pending, so nothing below is a judgement of how it feels. The tracer's figures are in flow's Evidence.

- **Demonstrating a route is not demonstrating pursuit.** The first field over ungenerated graphs takes about 390 ticks to the first route on the doorway course (about 430 for one hunter's box), against the 150 ticks a zombie remembers. The course works only because it is staged: the player stays in the zombie's sight until the route is adopted, then steps out of it, and the zombie goes to the place it last sensed. A zombie that loses sight earlier keeps asking for the route to the remembered place, but gives up once its 150 ticks of memory run out, which on this course comes before the first route is ready; nothing in the tracer shows the general lost-sight course. This must not be read as the lost-sight course being met, and hearing (step 1d) must not be tasked on the assumption that a route is there when the target is lost.
- **The steering control isolates the route.** The same body, sight and hunt with navigation off bumps the doorframe for the same ticks, never crosses and never arrives, having seen the same place. The difference is the route alone. The wall course at the shipped budget holds beside it.
- **Scale fails beyond one hunter.** Pricing a graph step cut the one-hunter phase's tick p99 from 13,055 us back under its budget (2,783). With 32 and 128 hunters the tick p99 stays over the 8 ms budget (18,175 and 23,039 us), the navigation stage alone peaking at about 7 and 13 ms, and 18 to 23 % of hunter-ticks steer without a route. The whole-stage cost is about 490 ns a unit at 128 hunters against about 120 ns in the graph-heavy one-hunter phase, so the unit weights may be off. Where the tick goes is not split out yet. This is the scale follow-up's, not the next navigation step's.
- **What remains unproved.**
  - The owner's play, clean and impaired, of whether the pursuit is credible given the initial wait, and whether it follows to the last sensed place as expected.
  - Pursuit that survives losing sight before a first route exists: the memory or the budget is the owner's call and is not extended here.
  - Routes through terrain other than one generated building's doorway, up stairs, and from several hunters at once.
  - Hearing, to re-acquire and to wake (step 1d).
  - The horde's tick at 32 and 128 hunters.

**After the tracer:** the owner's play of both demo servers, then the direction review with the open sheet ids, their dependencies and the unapplied answers, before the next frontier scope is treated as settled. The body choice is not reopened.
