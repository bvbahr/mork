# Plan: slice/faceted-ground

**First a version to play** (task/playable-ground, U-CXPXPXOFLHEM77MJ), on its own branch: the ground, the body and the map in one build, with rare cases and proofs on paper written down and left for later. The owner asked for that order on 2026-12-25. What follows here is the order for main, and it holds unchanged: a measured part before the next one rests on it, and the horde's word before a merge. What the first version shows in play may change it.

1. **The box** (task/facet-body, U-DTHOFXEEUHXOL5IO), on a branch of its own beside slice/tiers. Nothing else of the slice starts before it works, since every other part is wasted if a body cannot move on facets. The one exception is the map's squares (task/map-squares, U-PZS647AMJC2QUWZG), which do not depend on how a body moves. The owner asked for them on 2026-12-24.
2. **The rest of the slice** is planned here once the box is shown to work, the generator to point 3. It lands on main after the first version of bashing (the owner, 2026-12-23, sheet rough-ground).
3. **The generator** is built to DESIGN-map.md beside this file (from task/map-design, U-B3DYJFH5EUPAZBQV): countries, places, roads, tunnels, lone buildings, and squares that are there at a fixed tick. "What the generator has to do" there is its list. The sketch on proto/map-layout says the rules most exactly and is not merged. Task/map-squares takes the layout, its bound and the first measurement below. The table of squares is task/square-table's (U-RGAS4H5MIQRXOR7W), first, since no answer of the owner's about the map changes it.

   **In this order,** each designed and reviewed for itself just before it is built. That unit's PLAN.md on its branch has each part's criteria and open faults, and its CARRIED.md what was thought out for them:
   1. *The table with nothing reading it* (task/square-table), and its pace on a real server that eight join. If the pace does not hold there, all that follows is built otherwise.
   2. *A departure that follows from the tick alone.* It is wrong on main today and can land there by itself.
   3. *The server on the table:* the ground read only through a square, the seat and character held for whoever comes back.
   4. *Far mobs on it,* shown to the horde's lead first. Then eight who join and stand on ground in time, which settles whether joiners need a share of the six chunks.
   5. *The client's squares.*
   6. What a chunk holds, and the pace once more on it; how a body, a ray and a dig read it; buildings, caves, light; how a hunt goes over it.

   **The pace is a square every 2 ticks, there after 6** (task/map-squares, DESIGN.md, "The pace"). It is a target, measured over the slowest squares a search found. Eight who join at once then stand within 110 of the 150 ticks that a request for a seat lives. The generator still has to bring what it rests on:
   - Two workers make squares and nothing else, beside at least one for chunks (one was planned; the worst batch takes 99 ms of the 67 it would have). The pace is measured that way and does not hold otherwise.
   - Joiners get the six chunks a tick, or a share set aside. Otherwise the times until one stands do not hold.
   - Eight who join a real server show the pace again under its own load.

   **What made the worst square smaller** (task/map-squares, DESIGN.md): at most 12 roads can shape a square, by an octagon round each link, and a link tries 300 m of tunnel at most (D-FYDN4WUOT3WVKDJ5). A store of roads that squares share is left out. It does nothing for a square asked for first, and a table of whole squares was reckoned at 21 MB for the sketch's lists. The table as built takes 62.3 MB for 264 actors, before the squares held for the spawn.

   **Measured on the reference machine, in this order,** each with its bound written before:
   1. cold squares that take much work, beside normal chunk generation (done by task/map-squares)
   2. whole chunks with a tunnel in them
   3. 256 mobs far apart that clear whole turns, some of them near an edited tunnel, against what the tier may read in a tick

   **The owner has walked the map** (task/map-walk, 2026-12-24; answers in DESIGN-map.md): distances, cuts and short tunnels stay, the wider spacing is built on, daylight fades into a tunnel. **Three changes to the squares come before anything reads them,** since a rule is cheaper to change while nothing is built on it. They are designed as one, on task/map-squares, because each moves the bound of a square's work:
   - gentle bends for roads in flat country;
   - a worst square on paper that fits the pace. The owner does not accept a wait, however unlikely;
   - lists that also hold what reaches over a square's edge: roads and places whose clearance does, for plants and lone buildings (task/woods-and-rocks).

   **The body's trial** (point 1) gets a tunnel as well: 6 m high, on a slope, in a bend, and through both mouths.
4. **What slice/hanging-ground (U-NKRKKR4ZQKDC7326) has to take over** is in its Context: hollows that the generator makes, and the road under a dug-out roof.
5. **The horde on this ground,** designed before its code and shown to the horde's lead first:
   - *The far mobs need a bound of their own.* Today's counts voxels: 128 for a turn, 500 for a tick. A turn walks up to 15 ticks' way. On facets the prototype's hunter took 12 sweeps a step at the mean, so such a turn takes some 180. With 504 far mobs about 34 have their turn in a tick. At the 0.28 µs a sweep takes at p99 on the reference machine that is 1.7 ms, and the tier may take 1 ms. So one piece covers several ticks' way, which facet-body's design allows up to 1 m, or fewer turns are served; and the bound counts cells or sweeps. A bound within the 1 ms is settled with the horde's lead. One that needs more goes to the owner.
   - *P256, L512 and the siege,* both tiers stepping on facets, against 8 ms and beside the same build without, before any of it comes to main (the horde's lead, 2026-12-24). The siege, 256 zombies at walls, takes the most: 5.18 ms at p99 before swings and cracks, where the pursuit in the open takes 3.81. What a step on facets costs a body pressed against walls and others is not measured; facet-body timed hunters in the open. With swings in, the siege takes 5.06 ms.
   - *What a broken natural block sends.* It marks up to seven voxels, itself and the slivers it owns, where the swings' budget counts one voxel for each of at most 4 breaks a tick. The besieged client's download is 482 of 500 kbit/s at the worst it could be. So whether the marks are sent, or the client works them out from the seed, is settled with that figure and shown to the horde's lead before any code.
   - *What the cracks in damaged blocks need of the facets* (agreed with the horde's lead, 2026-12-24). A chunk with cracks is drawn by the terrain's shader built with cracks on, which finds the voxel from the point it shades. A dug face is drawn with its corners up to 10 cm off, so that point can lie in the open voxel in front over a whole face. So whatever places a corner also hands on where it was before it was moved, pulled a little to the facet's inward side. A facet on a chunk's border belongs to the chunk its ground is in, or the pull leads out of the chunk's own grid. Damage, and the edit that ends a crack, name the block that was hit, and a hit on a sliver counts for its owner.
   - *A hunter that steps to a door* (task/straight-walk; alone or in a pack, the owner's answer `step-too` of 2026-12-25) does so because a wall held it. On cubes that is read off the way it tried. On facets it has to come from the step's own rule, or a hunter that a slope turns aside is taken for one at a wall. A tick that ran out of work reports no wall either.
   - *Terrain's 7 ms have to hold the cracks as well.* The trial's facets with the new look took 6.9 to 7.9 ms at p99 at four viewpoints on the reference machine, without cracks or actors (task/look-study's STATE.md). On today's ground, cracks take 0.5 ms where a wall of such chunks fills the picture (3.2 ms bare, 3.7 cracked, one to three runs each, slice/bashing).
6. **One more reader of the ground,** found after the callers were listed: `carry_fallen` in capi/src/remotes.rs moves a falling actor's drawn box with `Collider` against held ground, in every frame.
