# Plan: slice/faceted-ground

1. **The box** (task/facet-body, U-DTHOFXEEUHXOL5IO), on a branch of its own beside slice/tiers. Nothing else of the slice starts before it works, since every other part is wasted if a body cannot move on facets. The one exception is the map's squares (task/map-squares, U-PZS647AMJC2QUWZG), which do not depend on how a body moves. The owner asked for them on 2026-12-24.
2. **The rest of the slice** is planned here once the box is shown to work, the generator to point 3. It lands on main after the first version of bashing (the owner, 2026-12-23, sheet rough-ground).
3. **The generator** is built to DESIGN-map.md beside this file (from task/map-design, U-B3DYJFH5EUPAZBQV): countries, places, roads, tunnels, lone buildings, and squares that are there at a fixed tick. "What the generator has to do" there is its list. The sketch on proto/map-layout says the rules most exactly and is not merged. Task/map-squares takes the layout, its bound and the first measurement below. The table of squares, joining and the chunks stay here.

   **First, before it relies on the pace** of a square every 10 ticks, there after 30. The worst square's work is bounded (task/map-squares, DESIGN.md), and its time is not measured. The pace allows a third of a second:
   - The work of a square has a complete bound, and task/map-squares measures the worst. If it does not fit, pace and waits are set anew.
   - One worker makes squares and nothing else, beside at least one for chunks. The pace is measured that way and does not hold otherwise.
   - A tunnel is checked against every link near by, those that share a place included.
   - A tunnel's test points are worked out in 256ths of a voxel. Then the 3 m allowed are proven to cover what lies between two of them, and the rounding.
   - Cover is asked for as a whole layer of rock cells round the room, from 7 m behind each mouth on. A tunnel is 18 m long at the least, so that it has such a middle.
   - Joiners get the six chunks a tick, or a share set aside. Otherwise the times until one stands do not hold.
   - A join outlives its wait: with eight at once a square may take 11.7 s, and a request for a seat is given up after 5 s. The seat comes before the square, or the pace fits under the patience. A longer patience is the owner's to say.

   **What made the worst square smaller** (task/map-squares, DESIGN.md): at most 25 roads can shape a square, by an octagon round each link, and a link tries 500 m of tunnel at most. A store of roads that squares share is left out. It does nothing for a square asked for first, and a table of whole squares is 21 MB.

   **Measured on the reference machine, in this order,** each with its bound written before:
   1. cold squares that take much work, beside normal chunk generation
   2. whole chunks with a tunnel in them
   3. 256 mobs far apart that clear whole turns, some of them near an edited tunnel, against what the tier may read in a tick

   **The owner judges** from the real client: whether the span feels wide, whether the deep cuts, short tunnels and straight roads look right. The spacings are content, and DESIGN-map.md has the figures of a wider range to try.

   **The body's trial** (point 1) gets a tunnel as well: 6 m high, on a slope, in a bend, and through both mouths.
4. **What slice/hanging-ground (U-NKRKKR4ZQKDC7326) has to take over** is in its Context: hollows that the generator makes, and the road under a dug-out roof.
5. **The horde on this ground,** designed before its code and shown to the horde's lead first:
   - *The far mobs need a bound of their own.* Today's counts voxels: 128 for a turn, 500 for a tick. A turn walks up to 15 ticks' way. On facets the prototype's hunter took 12 sweeps a step at the mean, so such a turn takes some 180. With 504 far mobs about 34 have their turn in a tick. At the 0.28 µs a sweep takes at p99 on the reference machine that is 1.7 ms, and the tier may take 1 ms. So one piece covers several ticks' way, which facet-body's design allows up to 1 m, or fewer turns are served; and the bound counts cells or sweeps. A bound within the 1 ms is settled with the horde's lead. One that needs more goes to the owner.
   - *P256 and L512,* both tiers stepping on facets, against 8 ms and beside the same build without, before any of it comes to main (the horde's lead, 2026-12-24).
6. **One more reader of the ground,** found after the callers were listed: `carry_fallen` in capi/src/remotes.rs moves a falling actor's drawn box with `Collider` against held ground, in every frame.
