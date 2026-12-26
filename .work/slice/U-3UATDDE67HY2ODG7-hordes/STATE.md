---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-24
success_criteria:
  - In a new demo world hordes stand in the land from the start. You walk 250 m and meet one
  - A zombie is put into the world only strictly outside the reach within which any player is told of others, 96 m sideways in the base game, at the tick it is put there. If you walk toward it, it may first show a few metres inside that. If you join, you see those that are already out, however near
  - You leave a horde, wait, and come back. It has moved on, and the server's report shows as many zombies as before
  - The same holds after the server is stopped, or killed, in the middle of a horde coming out. After a kill it is the count of the last save
  - Hordes move while the server runs with nobody on it, and stand still while it is stopped
  - No zombie comes out inside a block, on a roof, or within 16 m of ground that anybody changed. Where there is no room it waits, and the report counts how many wait, how long and why
  - With 512 bodies in the world the server's tick holds 8 ms on the reference machine at the performance setting, beside 2,048 zombies in hordes, on the ticks on which zombies come out, and on those on which every try is refused
  - The same seed and the same inputs give the same hordes, in the same places, on the same ticks
---

# slice/hordes

## Purpose
The world is inhabited beyond what a player has around them. Today a zombie exists only as one of a few hundred bodies, so the land is empty wherever nobody has put one, and those left behind keep their places in the table for good. Folded into hordes they cost next to nothing, go on moving, and are there when somebody comes.

## Scope
In:
- hordes as a table of their own, saved with the world
- hordes standing in a new world, from content
- their travel, with players on or without
- zombies coming out of a horde near a player, and folding back when all players are gone
- what the server's report says of them, and a demo set to see it in

Out, each because the approved plan does not ask for it here:
- hordes in the base game: they wait for zombies that can hurt, and are a backlog item under Harvest
- noise, light or a lost fight drawing a horde: nothing heard carries farther than 14 m today, and the rule belongs with the game's own spawning (B-P4QVZO3FSG7XQSKZ)
- night risers, spawning about a player and refilling the land (survival-loop, the same backlog item)
- zombies hurting players or being killed, and wounds carried through a fold (survival-loop)
- hordes that merge or fight; more kinds than zombie_1
- a map of hordes for players or operators
- hordes beyond the area that is seeded

## Context & constraints
- PLAN.md of milestone/horde, section 6, is what the owner approved. Calls 5 and 11 and C2 there are the owner's answers. DESIGN.md says where later rulings overtook the wording.
- Starts after slice/tiers and slice/bashing. It uses the far mob's check of its ground (`server/src/sim/reduced.rs`) and must not have one of its own, so whatever ground slice/faceted-ground brings holds here too. The height it is asked at is another matter: a horde keeps no height, and today it comes from the generator's columns. On ground of facets it has to be asked of the facets, whichever of the two lands second.
- It can be built on today's world or on the new map. DESIGN.md, "The bond to the map", says what differs.
- Any set a client can play announces 256 actors at most (D-PAK4L33SHA4XJCYR), so 248 live zombies beside 8 players. The milestone's 512 holds for the measured crowd that nobody draws.
- The suite's time on main is nearly used up. The rules are tested as module tests on a small table. The approved cases run end to end in the world scenario, which is not part of the suite.
- The save's format changes, so worlds from before are refused (D-D6P6OYIFXHKOTV7Z). That includes the owner's demo world, and they are told before the first step merges.

- Whether bodies stop a player (B-YHDP2UFC2B7ZGML2) is asked, and no part of this slice.

## Next

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Step 1a (48567f3ce, closed): `dp dig U-TCRCVR6GRVWY3DEU` holds its proof: hordes stand in a new world from content and are saved with it.
- Steps 1b, 2 and 3: the Evidence of their tasks (U-LBVJNB4KJ6E7O6NP, U-M2PIULBUS7FBKHEV, U-GDEXE25B2UO4OCDZ), with the passes measured alone on the reference machine: with nobody near 0.006 ms at the 99th percentile, looking at 504 live zombies while 64 hordes travel 0.053 of 0.1, on ticks on which zombies come out or are refused at most 0.13 of 0.5, on ticks on which the most fold at most 0.053 of 0.2. The whole tick beside 2,048 folded is step 4's.

## Harvest
- [ ] decision: a horde is a kind, a count and a place, with no record of any one member; its line lives as long as any of its zombies, folded or out (structural; DESIGN.md, "What a horde is")
- [ ] decision: a zombie comes out only strictly outside the reach in which any player is told of others, so that no look at the ground has to prove it unseen (structural; the owner's `beyond-96`, 2026-12-25, with the comment that 96 is variable: coming out and folding are stated as what they add to the server's reach; replaces the wording of call 5)
- [ ] decision: a mob folds by distance and sixty looks a second apart, not by leaving the interest: the two distances and the wait are content (amends D-JVZKFAZKHJMQBQBJ, which draws the line at the interest's edge)
- [ ] decision: hordes, how far each has come with coming out, and which horde a live member belongs to are saved, in one image with the mobs, and seeds are used for a new world only (extends D-REPCQO4RHZF3I3F3, whose refs gain where hordes are seeded and memberships restored)
- [ ] decision: a live member keeps to its horde's place, which goes on travelling (the owner's `walks-on`, 2026-12-25)
- [ ] learning: a round that is bounded by what it reads is not bounded at all while a try can fail before its first read; tries need a bound of their own
- [ ] learning: proving a body hidden by lines of sight takes thousands of reads, and is still no proof: an opening can lie between two lines
- [ ] backlog: the base game gets hordes, with a live table of 256, once zombies can hurt (waits on survival-loop, U-QPVAAEMLDG63AZ3I)
- [ ] backlog: a zombie fades in over the last metres before the edge of what is told, if the owner dislikes how they turn up in step 1's demo. How it is drawn and what it costs the horde night's frame are not known
- [ ] backlog: a noise, a light or a siege sets where a horde goes (with B-P4QVZO3FSG7XQSKZ)
- [ ] backlog: hordes in land beyond the seeded area
- [ ] backlog: a pit or a pen holds no zombie once everybody has left it, if play shows that it matters
- [ ] perf: to be stated at finalize: the bounded pass by itself (step 1), the tick with 2,048 folded beside L512, on the ticks on which zombies come out and on those that refuse every try (step 4), all on the reference machine, and the size of the save
- [ ] learning: on the base land neither a player nor a zombie can walk far, so what a horde does on open ground is judged on laid (stepped) ground until the new ground is on main. Measured 2026-12-26 over 1.6 million columns: a quarter of the neighbouring ones differ by two blocks or more, and the longest straight way three metres wide without such a step is 33.5 m. A demo set checked by coordinates and a headless visit had hidden it; a client that holds one key found it
