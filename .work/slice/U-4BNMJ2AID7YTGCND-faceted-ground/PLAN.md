# Plan: slice/faceted-ground

1. **The box** (task/facet-body, U-DTHOFXEEUHXOL5IO), on a branch of its own beside slice/tiers. Nothing else of the slice starts before it works, since every other part is wasted if a body cannot move on facets.
2. **The rest of the slice** is planned here once the box is shown to work, the generator to point 3. It lands on main after the first version of bashing (the owner, 2026-12-23, sheet rough-ground).
3. **The generator** is built to DESIGN-map.md beside this file (from task/map-design, U-B3DYJFH5EUPAZBQV): countries, places, roads, tunnels, lone buildings, and squares that are there at a fixed tick. "What the generator has to do" there is its list. The sketch on proto/map-layout says the rules most exactly and is not merged.

   **First, before it relies on the pace** of a square every 10 ticks, there after 30. The worst square is estimated at about a second of work on the build host, and the pace allows a third:
   - The work of a square has a complete bound: the nodes a strip can hold, the road's curved length, looking up the graph, and a worker's scratch. If the worst does not fit, pace and waits are set anew.
   - A tunnel is checked against every link near by, those that share a place included.
   - It is proven that the 3 m allowed cover what lies between two test points 4 m apart, and the rounding.
   - Cover is tested from the room's outline. The film of air there has a proven bound and never counts as rock.
   - Joiners get the six chunks a tick, or a share set aside. Otherwise the times until one stands do not hold.

   **Two ways to make the worst square smaller,** weighed before the pace is settled:
   - *A closer count of the roads that can shape a square.* Proven are 141, seen are 10. No link spans three squares, so 69 would do if both ends lay in 5 by 5 squares. For the sketch's filter that is not shown: a place lies 160 m off its square's edge, and the filter's box reaches 192 m past it. It takes a filter by the link's own line, or a proof for that margin.
   - *One store of roads that squares share.* It is about memory first: a table of whole squares is 91 MB and mostly empty. Whether it also saves work is not known, and what it holds must not depend on the order in which squares are built.

   **Measured on the reference machine, in this order,** each with its bound written before:
   1. cold squares that take much work, beside normal chunk generation
   2. whole chunks with a tunnel in them
   3. 256 mobs far apart that read points, some of them near an edited tunnel, against today's limit on reads a tick

   **The owner judges** from the real client: whether the span feels wide, whether the deep cuts, short tunnels and straight roads look right. The spacings are content, and DESIGN-map.md has the figures of a wider range to try.

   **The body's trial** (point 1) gets a tunnel as well: 6 m high, on a slope, in a bend, and through both mouths.
4. **What slice/hanging-ground (U-NKRKKR4ZQKDC7326) has to take over** is in its Context: hollows that the generator makes, and the road under a dug-out roof.
