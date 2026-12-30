# What the ground is of: soil round settlements, patches at a border

Design for the soil round farms and villages, and the softer border (B-FB4OSTBQQISOYV4C). Figures with * come from a throwaway model of the two climate fields, not from the generator.

**One place.** `map/layers.rs`, now asked of a square's `List`, which has the place: `layers` for a column, `layers_about` for a chunk or a cell. Mesh near and far, slivers, digging, hunters and the server all come through it already. A place's edge says whether a column is of a place or of the open land; then the nearest country, or in patches the next one, says what that is made of. So a border through a village frays as it does outside, between what the two countries' places stand on, and no country's bare ground shows inside a place's edge. **Neither `List` nor a square's build grows**; a country gains the layers of its places, and `Map` one number from content.

**Soil**
- A country that names its ground may also name that of its settled places (`place_surface`, `place_subsoil`); one that names neither keeps its own, and only a country with ground of its own may. Crags and mountains name the world's grass and dirt.
- The farms and villages counted on rock are kinds of *place*, not lone buildings on plots. So `List::own_place()` is enough, crossroads left out; no plot and no spot that moves comes into it.
- It ends 12 ± 8 voxels past `level_radius`, by the patches' noise: 2 to 10 m past the levelled ground, which holds every house's outline. It is cut off 319 voxels from the middle, one less than a place keeps from its square's edge. So it stays off the square's outermost column, and no neighbour is asked, nor by a sliver one past the square. No height changes.
- Lone buildings (on rock, only huts) stay on rock. If the owner wants soil there: by `BuiltSquare::buildings`, ending inside `PLOT_MARGIN`.

**Patches**
- Noise `k`, −1 to 1: `noise::value` with new salts, cells of 64 and 32 voxels, eased once more. The land's own octaves give few islands (64), or mostly specks (with 8 added)*.
- Take the nearest country and the nearest with *other* layers. Where the second is less than `fray` farther, `fray · k` is added to the difference and the sign decides. Which side `k` favours goes by the order content names the layers in, so both sides draw one line.
- `fray` is content's, in the unit of `blend` (28). Proposed 6; 0 is today's hard cut.
- Width*: half of the swapped ground lies within 21 m of the old line, 90 % within 79 m.
- Size*: islands are 2.5, 7.5 and 17.5 m wide (10th, 50th, 90th percentile), 8 % under a facet cell of 2 m. At 30 m the middle one fills 14°. Coarser levels draw the same facets and blocks, so none changes with distance; whether specks shimmer far off is for the pictures.

**Cost** (p99; the mark is 104.70 us)

| | before | expected of the patches | measured, two runs |
|---|---|---|---|
| well inside a country | 103.6 us | the same: one comparison, and in rock one distance to the place | 101.4, 101.2 |
| border, alike | 112.6 us | dearer where rock lies just behind two grass countries, see below | 118.9, 118.8 |
| border, changing | 129.5 us | 135 to 150 us, a guess: two noises a column asked | 136.1, 135.8 |
| walk through many countries | 114.6 us | | 114.7, 114.7 |
| chunks without one answer* | 6.4 % | 13.1 % | |
| their cells asked by the column* | 27 % | about a third, with `k` read at the cell's middle (63 % without) | |
| rim of a settlement on rock, about 0.03 % of chunks | 151.1 us, 145.2 without soil | | 152.3, 152.3 |

The alike border's kind goes by the nearest countries of a chunk's corners alone. Of its 1,197 chunks 1,038 cost what they did. 89 had one answer and have none now, as other ground lies less than the bound and `fray` farther (at climate [125, 143] crags lie 7.3 steps behind farmland and the hills): 4.7 us more on average. 70 had none before and now ask the noise by the column: 11.7 us more (on gpc21, the least of 30 passes).

On a border 2.7 % of ground cells are split for the mesh, not 0.7 %*. If "well inside" goes over the mark, I stop.

**Tests, each seen to fail without its rule**
1. A farm and a village on rock: own layers to `level_radius` + 4, the country's past + 20, heights as before.
2. A place as large as can be ends inside its square, and voxels and slivers along a square's edge asked from both squares.
3. One answer for a chunk or cell is each column's answer, now with patches and rims.
4. `k` changes over a reach by no more than reckoned, and by not much less.
5. One line parts two grounds whichever countries have them, reckoned apart from the generator. Real borders have islands of each in the other, none beyond `fray`; with `fray` 0 the ground is today's.
6. A border of countries alike still has one answer.
7. Inside a place, only what the countries less than `fray` farther name for places, and the nearest's where no other is near.
8. The agreement tests there are (chunk and voxel, server and client, fine and coarse, drawn and dug) also run on a patch and on a farm's rim, with both blocks in them.

**Order.** Soil in its own commits with its own `WORLDGEN_VERSION`, mergeable alone. Then patches, whose pictures go to the owner before they are merged.
