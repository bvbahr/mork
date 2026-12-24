# What would disprove the method (written before the first run of the sketch, 2026-12-23)

The method: kinds of country as blended numbers over two slow fields; one place in each square of 1024 m;
places joined by the relative neighbourhood graph; each road a stage-by-stage least-cost route inside a rhombus
round its edge; its height the middle of the two slope-limited envelopes of the land, as a quadratic B-spline.

Bounds come from the spec, from geometry or from the car's measured figures, not from the sketch.

1. AGREEMENT. A road, a place or a node's height that differs in one bit when it is asked for by another chunk,
   in another order, or from an empty cache: the method fails. Bound: 0 differences.
2. JOINED. Before any road is refused for steepness, a place inside the window that no chain of roads joins to the
   others: the method fails (the graph must hold the least spanning tree). Bound: 0. After refusals: more than one
   place in ten off the largest net means roads do not serve the world and the rules need changing.
3. NO CROSSING OUTSIDE A PLACE. Two roads' rhombi that overlap anywhere but at a shared place: then crossings need a
   rule of their own. Bound: 0.
4. SLOPE. Along the middle of a road, on the real 2 m facets with the rounding, a rise over 8 m steeper than the
   road's limit by more than half a percent: the method fails. Bound: 0 stretches.
5. RIDE. 0.30 g RMS at the seat (the limit the car spike set before its first drive) at each road kind's design
   speed: asphalt 20 m/s, gravel 15, dirt 10. Read with a simple sprung model that is first held against the car's
   measured figures on the trial's fields. A road above it fails.
6. NO SEAM. The largest rise between neighbouring nodes over the edges of squares, regions and cells of the noise
   must not exceed the largest one elsewhere on the same kind of country.
7. GENTLE WHERE ONE LIVES. Within 500 m of a village or town (its own kind of ground), the median lean is over 12
   degrees (the lean up to which the spike's `mixed` field was calm): the layout does not do what the owner chose.
8. CROSS-FALL. A road's surface leans sideways by more than 6 % anywhere on its tread away from its ends: the method
   does not keep a road level.

# Second round: written after the review and before any of these checks was run (2026-12-23)

Changed first: distant places cannot overflow; a road's rise is per real metre; roads are level until they leave a
place's ground; cuts are tested along the final line and at the tread's edges; the bank is 2 in 3 for the first 8 m of
height; where banks disagree the nearer one weighs more, and on a tread nothing but the best road counts.

10. FAR OUT. Nodes 1 000 million voxels out (`coords.rs#MAX_CHUNK_XZ`), at the fade's edges and at 16 777 216, in all
    four sign pairs: a panic in the debug build, or one bit between debug and release. Bound: 0.
11. GRADE ON FACETS. Every accepted road, every 2 m facet with a corner on its tread: the facet's slope along the road
    over the road's limit by more than 1 % of slope. (A road bent to 120 m stretches the inside of a 13 m wide level
    core by 6 %, so 22 % may read 23.3: 1.3 for dirt, 0.6 for asphalt.) Bound: 0 facets over limit times 1.06 + 0.5 %.
12. CROSS-FALL ON FACETS. The same facets, slope across the road over 6 %, at any distance from the ends. Bound: 0.
    A failure where two treads merge near a place is counted apart, since there two roads share facets.
13. EARTHWORKS. Every node on a tread and off the pads, final height against the land with pads and no roads: over 8 m
    plus 2.7 m (the most a 45 degree slope climbs between the samples of 4 m by half a tread). Bound: 0. Those over 8 m
    are counted too.
14. A TREAD IS NEVER CUT. A node on a tread whose height is not its road's, but for a better road's tread. Bound: 0.
    And two treads that overlap with heights more than 0.25 m apart: bound 0, else junctions need a rule of their own.
15. CUT-OFF. A place or road left out just inside the distance where it stops being asked: the ground there must be the
    same with and without it. Bound: 0 nodes differ.
16. BORDERS. Nodes on x borders, z borders and corners, from every square that shares them: height, road and pad alike.
    Bound: 0.
17. TOWN PAIRS. No bound comes from the spec: whether broken main roads are acceptable is the owner's. Counted: pairs
    asked for, with a way in the window, all asphalt, all some road, broken. A pair with no way in the window: more than
    0 means the no-path result must be defined.
18. NO ACCIDENTAL REFUGE. The walking limit is 50 degrees (slice/faceted-ground's fourth criterion). On final facets:
    any over 50 degrees on a tread or a pad (bound 0). A village or town where more than half of 16 straight ways in,
    from 150 m outside its ground, meet a facet over 50 degrees uphill (bound 0). A bank of a cut of 8 m or less that is
    itself over 50 degrees (counted as facets within 12 m of a tread, against the same nodes without roads).

After the first run of 10 to 18: all bounds held, but 160 of 384 town pairs were broken and 2 had no way. One change is
tried: a link whose two places' heights cannot be joined at the best road's slope over the length off their grounds costs
four times as much to the main way. It is kept only if fewer than 160 pairs are broken and 1 to 18 hold on all seeds.

The change above gave 158 broken pairs for 160: dropped. Tried next: asphalt may be cut or raised by 16 m, gravel and dirt
by 8 as before, and a bank stays 2 in 3 for as much height as its own road may be cut. It becomes the draft's rule only
if, on all 12 seeds: fewer than half as many pairs are broken as the 160; 1 to 18 hold, with 13's bound for asphalt
16 + 2.7 = 18.7 m; and the banks are no steeper than before, that is no more facets over 50 degrees within 12 m of a
tread than the same land has without roads (an 8 m cut is 12 m wide, a 16 m one 24, so 24 m is looked at too).

First run of the 16 m rule: 75 broken for 160, 1 to 17 held, but THE BANKS FAILED: more facets over 50 degrees within 24 m
than without roads on 10 of 12 seeds (13413 for 12577 in all). The push came back at full strength 8 m from the tread, on
the middle of a 24 m bank. It now comes back over the length the road's bank may have. Same bounds, run again.

Second run: 75 broken, all else holds, the banks on 11 seeds of 12 (8583 for 12577 in all); seed 11 FAILED, 641 for 558. A
road along a side slope passes the test at its tread while its bank never meets the rising land within its even part. A
road is now refused too where, at the far end of that part (once and a half its cut from its level ground), the land lies
off by more than its cut. Same bounds, run again. Expected cost: more refusals; it is dropped if 80 or more are broken.

Third run: banks 385 facets for 2492, no seed over, but 126 pairs broken: DROPPED by the rule above. That test was stricter
than the limit it stands for. The bank's slope is 2/3 + b/16 at b voxels beyond its even part, so it passes 50 degrees
(1.19) at b = 8.4, where it stands 7.8 voxels past the cut. Fourth and last form: the land there, 8 voxels past the
even part, off by no more than the cut and 7 voxels. Same bounds. If it fails too, asphalt stays at 8 m.

Fourth run: banks 1775 facets for 5227, no seed over, 103 pairs broken: FAILED, 80 was the bound. So asphalt stays at 8 m
in the draft, and 16 m is an option on the owner's sheet with these figures. Kept from it: the bumps come back over the
length the bank may have. Added, with no bound: town pairs one can drive between by any road at all.

Fifth run, asphalt at 8 m again, banks now looked at to 24 m: 10076 facets for 10987, and TWO seeds over (9 and 11). So the
8 m rule fails the banks' bound worse than 16 m did (one seed), and dropping 16 m for it was a comparison never made.
AND CHECK 2 OF THE FIRST ROUND FAILS: with cuts tested along the whole road more are refused, and 18, 26 and 21 of 144
places are off the largest net on seeds 13, 14 and 16; the bound is 1 in 10, 14 of 144. Compared next on the same bounds, all
12 seeds: 8 m; 16 m for asphalt; 16 m for every kind. Whichever fails fewest is the draft's rule, with its failures told.

Sixth run, the comparison: places off the largest net at worst 26, 24 and 3 of 144; seeds over the banks' bound 2, 1 and 0;
broken pairs 160, 75 and 43 of 384, for 8 m, 16 m for asphalt, 16 m for all. 1 to 18 hold for the last on every seed, so 16 m
for every kind of road is the draft's rule. Town pairs one can drive between came out alike for the last two, which points at
the window the search was given (2 squares round the area): it is widened to 5.

Seventh run, the files kept beside this one, window 5: 10 to 18 hold on all 12 seeds; 301 of 384 pairs asphalt all along, 38
by a road, 43 broken, 2 with no way; 3554 steep facets by the treads for 29216 on the bare land; 3 of 144 places cut off at worst.

The rule was chosen by looking at seeds 5 to 16, so none of them is unseen any more. Written before running seeds 17 to 22,
not looked at before: the same bounds, 1 to 8 and 10 to 18, and no more than 1 in 6 town pairs broken (43 of 384 is 1 in 9).
A failure is told and not tuned away.

Seeds 17 to 22: 1 to 5, 8 and 10 to 17 hold, 154 of 192 pairs asphalt all along, 20 by a road, 18 broken, none without a
way, 2 of 144 places cut off at worst, 2325 steep facets for 18837. 18 FAILS on seed 19: one village is shut on more than
half of 16 straight ways in, and the bound is 0. Left as it is.

THIRD ROUND. The verification found that 11 to 14 and 18 looked at samples and not at every facet, that 11 allowed 1.06 times
the limit and 0.005 more, that 18 saw one triangle of a pad's two, and that 13 was held against the bare land and not
against the land with its pads, as promised above. The rules of the layout stay as they are; only the checks are mended.
Written before the first run of the mended checks. Seeds 5 to 22, none of them unseen any more.

11b. GRADE. Every facet, both triangles, of which all three corners lie within the tread's half and a facet's diagonal
     (2.83 m) of the road's middle. That is every facet the tread touches, and some it does not. Along the road's way at the
     nearest metre of its middle. Two bounds: none over the limit itself, as DESIGN.md says; and none over 1.06 times the
     limit and 0.5 %, which the inner edge of a 120 m bend and rounding explain. The first may well fail; then the design
     has to say that the limit is the middle's.
12b. CROSS-FALL. The same facets: none over 6 %.
13b. EARTHWORKS. Every node of those facets on a tread and off the pads, against the land with its places and no roads:
     none over the cut's 16 m and 2.7 m. Those over 16 m are counted. Nodes on pads are given apart, with no bound.
14b. TREADS. As 14, over those nodes. Bound 0.
18b. NO REFUGE. Those facets, and both triangles of every facet with a corner on the level ground of a town, village or
     farm: none over 50 degrees. The banks stay sampled, at every fourth metre and six distances: no more over 50 degrees
     than on the land with its places and no roads, on any seed.
10b. JUNCTIONS, no bound: the bend between two main roads that are both asphalt and the only two at a place.
17b. TOWN PAIRS, no bound: of the same 32 pairs a seed, those one can drive between by some road when only the search is
     widened, and how many of the broken ones.

Run on seeds 5 to 22, output in checks2-every-facet, checks-accepted-junctions and options:
11b FAILS its first bound on every seed: 210 242 of 28 753 611 facets are over the limit itself, by 0.96 % of slope at
    most. None is over what the second bound allows.
12b holds, worst 1.15 %. 14b holds. 18b holds: 0 facets on treads, on 288 towns', 615 villages' and 1639 farms' ground;
    banks 5879 facets for 45 707, no seed over.
13b holds: none over 18.7 m. 95 nodes of 8 243 927 are over 16 m, the deepest 17.3 m. On places' ground at most 1.2 m.
18 as before: one village of 615 is shut (seed 19), FAILED. Farms, asked for the first time and with no bound: 7 of 1639.
10b: p90 29 to 49 degrees by seed, the worst 115.
17b: all 576 pairs have some drive between them, the 63 without a whole main road among them.

# FOURTH ROUND, after the owner's answers. Written before any code of it was written or run (2026-12-23)

Seeds 5 to 22 may be looked at and tuned on. Seeds 23 to 28 have never been run and are run once, at the end, with the rules
as they then are. A failure there is told and not tuned away.

THE SPAN. Measured as on the sheet: from each place with something in it to the nearest other one, as the crow flies. The
owner's words are "a wider span, so e.g. between 450-1350 m", and the task's are "not bunched round 800".
20. INSIDE. At least 90 % of the places have their next one 450 to 1350 m off, all seeds together, and at least 85 % on each
    seed alone. None is nearer than 450 m: that end is a rule and not odds.
21. SPREAD. Each third of the span (450-750, 750-1050, 1050-1350) holds at least 20 % of all places, all seeds together.
    Even would be 30. Below 20 it is bunched.
22. WHAT RESTS ON THE SQUARE. The longest link at most 2443 m, no link past 3 squares, the roads shaping a square at most
    141, the finished square no larger than its slot, checks 1 to 3, 15 and 16 at 0.
23. THE OLD RULES STAY WHAT THEY WERE with the new ones switched off: the same hash on seeds 5, 9 and 14 as before this
    round's code. Otherwise "before and after" compares nothing.

TUNNELS. A road that cannot keep to its cut may go through instead. No deeper cut and no way round is mixed in.
24. WHAT IT IS FOR. Of the 96 main roads of seeds 5, 9 and 14, 13 break off now. At most 6 may with tunnels, less than half.
    If more do, tunnels are not the answer to steep land, whatever they look like.
25. DRIVEN THROUGH. In every tunnel, each metre, and 20 m out of both mouths: a space as wide as the tread and 4.5 m high
    (what road law lets a lorry have, and some) over the road is open. Bound: 0 points in the rock.
26. THE FLOOR IS A ROAD. In the tunnel over the whole tread: leaning across at most 6 %, along at most the limit times 1.06
    and 0.5 %, as outside. Bound: 0 points over.
27. IT HOLDS. Over the bore and beside it, at least 4 m of ground (two cells of the lattice, so that a layer of nodes lies
    whole inside the rock) but in the 4 m behind a mouth. Bound: 0 points with less.
28. THE REST OF THE ROAD. Checks 10 to 14 and 16 to 18 on the open stretches as before, same bounds. Check 16 on the depth
    field itself, not on the height alone.
29. LENGTH. The longest that is allowed is the shortest of 250, 500 and 1000 m that meets 24. A tunnel is dark: at 20 m/s
    500 m is 25 s, on foot 100 s.
30. NOT NEAR A PLACE. No tunnel within a place's own underground (its level ground and 64 m, at most 160 m), and no road's
    middle within 160 m of a place that is not its own. Bound: 0.

LONE BUILDINGS. The owner took the middle picture, "a little under 20 on a square kilometre".
31. HOW MANY. 15 to 20 on a square kilometre of land outside places, all seeds together.
32. ONE GETS IN. The ground a metre before the door is within 0.6 m (every walking kind's step) of the floor. Bound: 0 worse.
33. OUT OF THE WAY. None on a road's level ground, on a place's, or within 8 m of a tunnel's mouth. Bound: 0.

SQUARES ASKED FOR. A model of the queue and no engine: bodies, squares, one builder.
34. A FUNCTION OF THE STATE. The run is the same tick for tick with a builder that takes nothing, and one that always takes
    its longest, and one that varies. Bound: 0 ticks differ.
35. NOBODY HANGS. A body that falls where four squares meet gets all four, and lands, within the wait that is worked out for
    the longest queue. Bound: 0 later.
36. THE TABLE. Never more squares held than the count worked out, with bodies that turn back at a border over and over.
    Bound: 0 over. Asking again for one being built sends no second one. Bound: 0.

CHANGED ON THE TUNING SEEDS (5 to 22), before seeds 23 to 28 were run for the first time
- 24: a deeper cut IS mixed in, against the heading above: up to 24 m within 64 m before a mouth. Tunnels without it left
  7 of 96 broken, over the bound of 6. Mouths may also lie 16 m off a crossroads with nothing in it.
- 13: its bound is therefore 24 + 2.7 m within 64 m before a mouth, and 16 + 2.7 m elsewhere as before.
- 30: a crossroads with nothing in it has no underground of its own, so it is not asked.
- 27: the measure is mended. On seed 13 a ray nicked a corner of the wall (0.3 m of rock, 0.1 m of air, then rock for
  19 m) and called it the wall. With under half a metre of air behind, what comes after is measured.
- The land over a bore's walls is tested once, at the widest road's, so that the worst build stays inside the pace.
- 29: 250 m, not 500: both leave 4 of 96, and the rule was the shortest that meets 24.
ON THE FRESH SEEDS: every bound above, unchanged. For 24, 6 of 96 is 12 of 192. The other 15 tuning seeds leave 46 of 480,
which would be 18 of 192, so we expect it to FAIL there, and say so before the run. Without tunnels is run beside it.

RESULTS, one binary for all (seeds 5 to 22 tuned on; 23 to 28 run once, after the text above)
- FAILED 24 on the fresh seeds: 13 of 192 break off, over 12. Without tunnels 21. On 5, 9, 14: 4 of 96, holds; without 8.
  On the other tuning seeds 46 of 480, without 60. Towns' pairs one can drive between by some road: 768 of 768.
- FAILED 26: one floor point of 486 398 is 0.11 % of slope over along the road (seed 18), and one of 165 199 leans 7.8 %
  across (a fresh seed). Left untuned. An earlier try with 500 m had a third, 24.03 % for 23.82 (seed 14).
- FAILED 18 for villages: one of 710 shut (seed 19, as before), 0 of 249 fresh. Farms, no bound: 10 of 1515 and 2 of 517.
- FAILED 21 at the first try (least distance 450 m everywhere): 11.7 % in the upper third. The spacing now differs by
  district: 23.5 / 46.8 / 23.4 % tuned, 28.1 / 46.5 / 20.1 % fresh, which only just holds.
- 20: inside 93.6 % (each seed 89.7 to 95.5) and 94.7 % (93.0 to 96.1); nearest 451 m in both.
  What the bounds do not show: the first draft was inside at 93.0 % too, and p10 to p90 is 624 m wide for 612. It fails
  21 (13.2 % in the upper third) and the rule at 450 m (3.5 % nearer).
- 22: longest link 1752 m; checks 1 to 3, 15, 16 at 0. 23: same three hashes.
- 25: 0 of 4 941 706 and 0 of 1 656 235 points in the way, 261 and 86 tunnels. 27: least 4.1 m. 30: 0, nearest 333 m.
- 28: 10 as before fails (0.96 % over the bare limit), 11 to 14 at 0, deepest cut 24.0 m, no seed with more steep points
  near roads than without them.
- 31: 16.9 to 19.2, and 18.1 to 19.4 on a square kilometre. At 9 of 100 plots it was 21.0, over. 32: 0.25 m. 33: 0.
- 34: 0 runs differ. 35: landed at 10 599 of at most 10 611. 36: 1056 of 1059, none twice.
- Debug and release agree with the new rules on seeds 5 and 6, out to 2^30 voxels each way, depth in 39 tunnels as well.

# FIFTH ROUND, after the review of the answers (NOT SOUND, ten findings). Written before its code or any run (2026-12-24)

Seeds 5 to 22 are tuned on. Seeds 29 to 34 have never been run and are run once, at the end. All bounds above stay, but for
what is said here. What mends a check does not loosen it.

26b. THE FLOOR, on the final field: every facet, both triangles, of every accepted road, whose three corners lie within the
     tread's half and a facet's diagonal of the middle, in tunnels, outside and across mouths alike. The floor's height at a
     corner is where the field itself changes sign there, not the planned height. Bound: 0 over the limit x 1.06 + 0.5 % along,
     0 over 6 % across, 0 over 50 degrees. Seeds 18 and 27 are run too. Samples a metre apart (26) stay beside it.
27b. COVER, on the final field: from every point on a grid over the roof and both walls, from 4 m behind each mouth on, straight
     out, unbroken rock from the first rock met, and its true thickness (measured on to 40 m). A nicked corner counts as rock
     that ends there. The ray up has to have 4 m; the ray sideways too. Bound: 0 under 4 m (0.05 m for the steps of the ray).
     [First run: 32 of 188 790 rays, all upward and 1 m from a wall, met an edge of 0.05 to 0.3 m of rock that juts into the room
     where wall and roof meet, then air of the bore, then the real roof. So the start of the measure is changed: from the
     outline of the room as meant, which no air of the bore may pass, rock has to be whole for 4 m. The bound stays 0.]
     And nothing but the road's own ground, its places and its own bores reaches the bore (30b).
27c. NO TUNNEL without a middle: none shorter than the least length, by its road's own length. Bound: 0.
29b. LENGTH along the curved road, at most 250 m. Bound: 0 over.
30b. ALONE. The footprint of a tunnel is its room, 4 m of cover and two cells. Bound: 0 tunnels whose footprint meets another
     road's corridor and the 64 m its banks have, a place's reserve, or another tunnel's footprint, measured against every
     road there is and not against the rule's own list. A tunnel differs when its road is asked for from an empty cache: 0.
     Tested as such: roads that share a place, mouths close to each other, bends, tunnels side by side.
30c. WHAT THE RULE MAY COST, the simple one (no other link's corridor and banks): kept if at most 6 of 96 main roads break off
     on seeds 5, 9 and 14, and at most 53 of 480 on the other tuning seeds (half of what tunnels won: 60 without, 46 with).
     Otherwise the smallest bounded rule that keeps 27b.
13c. EARTHWORKS with cut and fill apart: fill never over 16 m and 2.7 m; cut over 16 + 2.7 m only within 64 m of a mouth along
     the road, and never over 24 + 2.7 m. Bound: 0 each. A node's place along the road is taken by its nearest point, so half a
     cell's diagonal (1.5 m) is allowed on the 64.
24b. The comparison without deeper cuts, and all others about tunnels, with the length as built (250 m).
40. THE SPAN'S ONE TRIAL. The odds of a place follow its district's spacing. Kept only if on seeds 5 to 22 each third of the
     span holds at least 27 %, at least 90 % lie inside it (85 on each seed), none nearer than 450 m, and no other bound of
     any check gets worse, main roads among them. Even over 450 to 1350 would have eight in ten within 720 m; now 624.

     [Result, 20 settings on seeds 5 to 22, outputs `w/span*`: FAILED, left out. Kept as it was: 23.5 / 46.8 / 23.4 %, p10 to p90
     633 to 1257 m. The odds tilted (`tilt=`) at 128, 256, 384: 26.5/46.5/20.5, 29.0/46.3/17.6, 33.0/48.2/13.2. They always
     take from the far third what they give the near one: where places may not lie close and fewer stand, the next is over
     1350 m off. With higher odds, a wider spread or a steeper noise beside it, the far third is 25.0 % at most.
     Not the trial, seen beside it: no tilt, but settle 512, spread 1200, stretch 16: 27.4 / 36.6 / 26.7 %, 90.8 % inside,
     604 to 1330 m (726 wide), worst seed 83.8 %. That misses two of the bounds by a little and is not taken either.]
30c. [Result: 6 of 96 and 53 of 480, kept. Beside it: all of a road's tunnels no longer than 250 m together: 6 and 54, not taken.]

FIXED HERE, before seeds 29 to 34: rules and bounds as above, binary `sketch-final`. On seeds 5 to 22 and 27 every bound of this round
holds. Still failing, as before: the bare slope limit, a village in seed 19, and main roads on the 15 others (53 of 480, bound 1 in 16).
Expected on the fresh ones: main roads over 1 in 16 again, about 1 in 10. Everything else within its bound.

THE QUEUE, with classes at the moment of handing out, and chunks after it (6 sent a tick, held 2 ticks later, 27 a body).
34b. As 34, with all scenarios below. Bound 0 runs differ.
35b. A PLAYER'S GROUND. n squares that players want at most, 4 a player: a player's last square is there within 10 n + 30 ticks of
     its first being wanted, the 27 chunks of each of p players within 27 p / 6 (rounded up) + 2 after that. One more tick for each
     hand-over. So 8 players: 350 + 38 + 2 = 390; one: 70 + 7 + 2 = 79. Held whatever mobs ask for. Bound: 0 later, in:
     eight who join while 256 mobs far apart wait; one who joins on squares a mob asked for long before; players who ask, let go and
     ask again; players who come and go without end.
36b. The table: as 36, in all of those.
37b. MOBS: no bound is claimed while players ask. Told: the share of the pace that 8 players driving at 20 m/s in 8 directions take,
     and how long the last of 256 mobs far apart then waits. If that share is over a half, the pace is too slow for the design.
     [Result, `U-B3DYJFH5EUPAZBQV-draft-fifth-queue.txt`: nine scenes, four builders each, 0 runs differ, 0 later than either
     bound, 0 over the table. Longest: a square 345 of 350, a joiner of eight 348 of 390, one who joins on the last mob's squares
     68 of 79. Eight who drive take 10.9 % of the pace; the last of 256 mobs then has ground after 11 460 ticks, 10 260 with no
     player. With eight players who come and go without end NO mob had ground in 20 000 ticks: players took the whole pace.]

FIFTH ROUND, RESULTS, all from `sketch-final` (outputs `…-draft-fifth-*`; every option of tunnels in `-fifth-tunnel-options.txt`,
the span's trials in `-fifth-span-trials.txt`).
Tuned seeds 5 to 22, and seed 27 as a case. Held: 20, 21, 27b (least 5.85 m), 27c (12.2 m), 29b (231.7 m), 30b, 13c, facets on the
final field with a corner in a tunnel (46 496), queue. FAILED: 24 on the 15 others (53 of 480), the bare slope limit (0.8 % of facets),
one village of 710 (seed 19).
Fresh seeds 29 to 34, run once. Held: the same (least cover 5.75 m, least length 12.2 m, 12 017 facets). FAILED: 24 (13 of 192, bound 12)
and the bare slope limit (0.7 %), both as expected.
The far comparison of debug and release: seeds 5 and 6 only, same.
FOUND AFTER THE RUNS: testing the cover on the final field raises the proven worst for a square from 6.4 to some 26 million noises,
about a second at the sketch's speed. The pace is 0.333 s, so the proof no longer covers it. The most seen is 169 000 noises, over
2160 cold squares (`-fifth-bench.txt`). No bound had been written for this sum.
The `fourth` outputs are the build before this round. They are kept for the 4 and 46 main roads it had.
`…-draft-tunnel-options.txt` is older still: first draft, and 500 and 1000 m.

AFTER THE LAST LOOK (reviews/answers-verify.md). An omission: 27b as run began 0.2 m past the outline and counted those 0.2 m as rock.
The reason in the code was that the road bends a little; it was never bounded and never written here. So 5.85 and 5.75 m are not
thickness from the outline.
27d. COVER FROM THE OUTLINE ITSELF. The same rays as 27b. The measure starts on the outline of the room as meant. If the field is not
     rock there, the ray's cover is 0. Else it is the way to the last point, every 0.05 m, that is still rock. Nothing not looked at
     counts. Bound: 0 rays under 4 m, with no allowance. Written before the run; run once on 5 to 22 and once on 29 to 34.
     The outline is where the field is nought by its own formula, so a rounding can fail this without any fault in the rock. To tell
     the two apart the same run gives, for each ray that starts in air: how far on the first rock is (every 0.005 m), and how much
     unbroken rock lies from there. That is told beside the bound and does not replace it.
     [Result, `sketch-cover`, outputs `…-draft-sixth-cover-*`; the tunnels are those of the fifth round, line for line. FAILED:
     42 065 of 188 790 rays on 5 to 22 and 12 152 of 50 169 on 29 to 34 have 0 m. Every one of them starts in air on the outline, by
     0.010 m at most in the roof and 0.030 m at most in a wall (0.010 and 0.015 m fresh). From the first rock on the least
     unbroken is 5.80 m, and 5.70 m fresh, and none is under 4 m; those that start in rock are none of them under 4 m either.
     What moves the edge: the field is nought on the outline, whole numbers round it, the lattice cuts bends straight, and the
     nearest point of the line is found in two steps only. How far that can go together is NOT bounded. 0.030 m is what was seen.
     So the 0.2 m of 27b were seven times what was needed, and counted as rock.]
A PLACE'S SEARCH FOR ITS LINKS needs 24 squares: `…-draft-reach.py`. No link spans three squares (least room 202 m, over a grid of
     spots 16 m apart). And where a pair is long enough for a place three squares off to rule it out (over 2368 m), a place within two
     squares does so too, wherever it stands (least room 291 m), so nothing is lost by not asking further.
