---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-16
success_criteria:
  - 'Stair blocks: a stair block from content holds two quarter-metre steps in one 0.5 m block, its facing set where it is placed; movement collides with it as two boxes, its mesh shows two steps, and a player walks a staircase of four stair blocks up and down with their own prediction corrected on none of the walk''s ticks (prediction''s module test, the server stepping the same inputs), and does so on the demo; outside test fixtures, content validation refuses a stair until movement, drawing, prediction and navigation are proven over stair blocks together'
  - 'Control: on every course below, a steering-only pursuer is not within its reach of the player by the course''s bound; it stalls at the wall or gives up. It has zombie_1''s habitus, sight and hunt and the same knowledge of the target as the navigator, and differs from it only in lacking the navigation entry'
  - 'Courses: a navigating pursuer with zombie_1''s habitus, sight and hunt, which saw a lit player before the player went out of sight, arrives within its reach of the player within 1.5 × L / walk_speed + 2 s of the tick the player left its sight. L is the course''s shortest walkable route, measured by hand in the test and not read from navigation; each course states where the pursuer regains sight. The courses are: around a wall across a chunk boundary; up a staircase of whole-block steps and down one; up a staircase of stair blocks and down one'
  - 'Replanning: an edit that closes the route a pursuer is on, mid-pursuit, is replanned through the region graph''s portals, and the pursuer arrives within the same bound measured from the edit over the new route'
  - 'Separation: in a pack of eight pursuing one player over the wall course, every member arrives within the course''s bound. Over the window from the course''s start tick to the last arrival, for each pair, over the ticks both pursue, the two centres are closer than the content''s minimum (0.5 m for zombie_1) on at most 10 % of those ticks. This is by soft separation in steering, with no hard collision between actors (call 9)'
  - 'Data: the walkability graph, its regions and portals, and the flow fields are derived and server-only (in no datagram and no save). They are sized at freeze from one sizing description, which both allocation and accounting use, with the worst case stated for cells, edges, portals, the queue and both fields. A saturated legal fixture fits that size, and they allocate nothing across steady ticks with a pack pursuing and edits landing, held by the counting-allocator test; an edge carries a kind and a cost, and ground is read through movement''s shapes, so a costed bash edge (D-3SOHCVQ423MB7P2D) and corpse ground (B-RMV4ODXLXYLFTNGH) are additions, not rework'
  - 'Cost: navigation''s work in a tick never exceeds the content''s budgets (module test). One budget covers graph builds, field relaxation and region traversal; separation has its own bound, mobs × candidates, even when the whole pack shares one bucket. The work is counted in the server''s stats, and the world scenario''s hunt phases on the reference machine report it beside tick CPU p99 with navigating hunters, against told''s steering-only baseline of the same phases'
  - 'Play: the clean and impaired demo servers run a course with a wall, a staircase of whole-block steps and one of stair blocks, zombie_1 navigating it, and the owner has played it'
---

# slice/flow

## Purpose
Milestone horde's slice 3, the frontier's navigation rung (criterion 2): a small pack of zombies finds its way to a
player around walls and up and down stairs, where steering alone stalls. It is the first rung where a horde chases
rather than gathers, so it is played as soon as the first pursuer paths.

## Scope
In:
- navigation's three layers but bashing (D-ZCXI4AUT53R6AEKI): a walkability graph per held chunk and body class with
  regions and portals, a flow field per pursued player and body class, local steering with soft separation;
- the kind's optional `navigation` entry that selects it (D-SAINYWY2CZTTDPCV), zombie_1 taking it;
- the hunt's knowledge of a player it has lost from sight, as the owner rules (question 2 in Next), the same for
  every hunting kind;
- stair blocks (B-H2OKIPFGUELPROWL, call 6): content, shape and facing, two-box collision in movement for every
  actor and in prediction, the mesh's two steps, gated in content until all of these and navigation hold;
- replanning on edits and on residency's reuse of places, whatever made them;
- the demo course from generated buildings, the client manual, the measured runs below.

Out:
- ladders and the climb mode: slice 4, which adds ladder edges per body class to this graph;
- bashing (D-3SOHCVQ423MB7P2D) and corpse ground (B-RMV4ODXLXYLFTNGH): survival-loop; the graph only leaves room;
- the 256-pursuer tick gate with an edit burst (P256), and pursuit beyond the held chunks: slice 5;
- hard collision between actors (call 9);
- players placing stair blocks by choice in play, unless the owner rules otherwise (question 1 in Next);
- sound over the region graph, smarter enemies (D-T5XZ24HUDQ6WR2KP).

## Context & constraints
- **Design:** DESIGN.md here; the milestone's DESIGN.md and PLAN.md section 3 hold the why of the slice's place.
- **Already true:** a hunting mob perceives, then steers straight at what it sees or walks to where it last saw it until
  `hunt.give_up_s` (`server/src/sim.rs#step_mob`, `server/src/mobs.rs#steer_towards`), and jumps only a ledge its jump
  clears (D-ZJUQEWFEX5COOMCE). Movement's solids are whole voxels (`core/src/movement.rs#Solids`). Every world edit,
  a player's build or the desk's, goes through `server/src/sim.rs#edit`, which keeps the held chunks current
  (`server/src/residency.rs#edited`) and counts a revision. Nothing paths, and actors do not avoid each other.
- **Must stay true:**
  - the cornerstones: per-build determinism (D-276Z5EFVMZJ73CIW), static allocation sized from declared capacities
    (D-PSG42SGCEEZ762OS), mods change content and never code (D-KLDRXVXUNT5YLWRL), the authoritative server
    (D-B55FU43Y54ZJ5EEM);
  - navigation data derived and server-only, never sent or saved; clients never predict other actors
    (D-ZCXI4AUT53R6AEKI);
  - one movement for every actor (D-BN5TKHGKJBAZO7PI, D-PEN2IMC2LDAPWBO2); one block of rise walked, two a wall
    (D-4DJW22T654YXHX4K); zombie_1 climbs nothing (D-5QXBUJ72AO4XZ4JQ);
  - the determinism guard covers the new tick code (D-F7KKKDRXO7MCKKZR).
- **Beside it:** slice/ramps (milestone vehicles) changes movement's ground and the mesh's encoding too. The two
  agree one geometry contract and one quad encoding before either implements its part, and ramps' activation
  verifies navigation over its ground query (DESIGN.md, Stair blocks).
- **Budgets** (D-CBCY4M2MH23FPM7A, the reference machine): tick CPU p99 8 ms. Told's unchanged-sender baseline
  already breached it with 32 hunters (p99 13,951 µs, perception's floods, B-YHZKS4NJBEIHOW4T), so this slice
  reports navigation's own share by its counters beside the tick, and the tick gate at scale stays slice 5's.
- **Runs, named up front** (one serial queue on the reference machine): `mise run deploy U-XFKJDTOISW6S4YUI
  scenario-world` after step 1b and after step 4b. No frame run: stair blocks add a few quads where content places
  them, and the frame budget is not in question unless a run says otherwise.
- **Appetite:** the slice, nine tasks (PLAN.md), about three weeks of the frontier slot; its tracer, steps 1a to 1c,
  about seven working days (1a three, 1b three to four, 1c one). Past either, the lead re-scopes rather than extends.

## Next
Initialize: the design and plan await their review (one round, AGENTS.md's reviews), then `phase execute` and step
1a. Owner questions (put to the owner on a sheet). Question 2 gates step 1b, which changes pursuit; neither gates 1a:
1. Do players place stair blocks themselves in this slice? Recommended: no; flow's stair blocks come from content (the
   demo course), and a player choosing what to place, with the facing from where they look, comes with building
   work, which keeps this rung on pursuit.
2. While the hunt remembers a player it has lost from sight (`hunt.give_up_s`, 5 s for zombie_1), does the pursuer
   follow the player where they are now, not where it last saw them, as the milestone's "keeps after them" reads?
   That means zombies track an unseen player for those seconds. It holds for every hunting kind, so the steering
   control knows what the navigator knows. Recommended: yes, with 5 s kept and judged in play. A no means fields per
   remembered place, and a re-read of the milestone's criterion.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: navigation's shape: graphs per held chunk and body class built on demand from movement's own box, directed edges, regions and portals, a cell field per pursued player built backwards from a goal snapshot under a per-tick work budget (DESIGN.md)
- [ ] decision: a stair block is four palette ids, one per facing, expanded at load; movement reads voxel shapes, not solidity (DESIGN.md)
- [ ] perf: to be written at finalize

## Log
- 2026-12-16 initialized
- 2026-12-16 purpose, scope, criteria, design and plan drafted for review
- 2026-12-16 review round 1 (fix first) taken: transitions from movement's box, directed fields, residency in the tracer, the pursuit question gating 1b, the stair gate, tighter courses, one sizing description, a shorter tracer
- 2026-12-16 phase initialize → execute
