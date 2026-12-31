#![allow(clippy::cast_precision_loss, reason = "places within a chunk")]

use std::collections::BTreeMap;
use std::sync::Arc;

use mork_core::actors::position::MorkPosition;
use mork_core::content::{MorkHabitus, ServerContent, ServerLocal, SharedContent};
use mork_core::world::block::{AIR, MORK_SHAPE_PANEL, MORK_SHAPE_POST, MORK_SHAPE_SLANT, MorkBlock};
use mork_core::world::chunk::air;
use mork_core::world::coords::VOXEL_METRES;
use mork_core::world::coords::VoxelPos;
use mork_core::world::ground::{TestSquares, generate_map_chunk};
use mork_core::world::map::{square_of, square_of_voxel};
use mork_core::world::store::SavedChunk;
use mork_core::world::voxel::RampMode;

use super::*;
use crate::actors::{PlacingRoom, StoreFacetGround};

/// Numbers that look drawn, the same every run.
pub(in crate::actors) struct Draw(pub(in crate::actors) u64);

impl Draw {
    pub(in crate::actors) fn below(&mut self, n: u32) -> i32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut v = self.0;
        v = (v ^ v >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        v = (v ^ v >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        i32::try_from((v ^ v >> 31) % u64::from(n)).expect("under a bound that fits")
    }
}

/// `table` with a slant, a post and a panel after its own blocks, as `new-ground` has none.
pub(in crate::actors) fn with_shapes(mut table: MorkBlockTable) -> MorkBlockTable {
    for shape in [MORK_SHAPE_SLANT, MORK_SHAPE_POST, MORK_SHAPE_PANEL] {
        table.blocks[table.kinds as usize] = MorkBlock {
            opaque: u32::from(shape == MORK_SHAPE_SLANT).try_into().expect("a flag"),
            emission: 0,
            solid: 1,
            shape,
            ramp_length: 0,
            own_slopes: 0,
        };
        table.kinds += 1;
    }
    table.validate().expect("the shapes are blocks");
    table
}

/// A voxel word of a cube of `cube`, of air that clears the ground, and of every shape `table` has, each way it lies.
pub(in crate::actors) fn words(table: &MorkBlockTable, cube: u16) -> Vec<Voxel> {
    let mut words = vec![
        Voxel::new(cube, RampMode::Off).expect("a cube fits a voxel word"),
        Voxel::new(AIR, RampMode::Off).expect("air fits a voxel word"),
    ];
    let mut shapes = Vec::new();
    for mode in (0..32_u8).filter_map(RampMode::of_code) {
        for block in (0..table.kinds).filter_map(|block| u16::try_from(block).ok()) {
            let Some(voxel) = Voxel::new(block, mode).filter(|voxel| voxel.legal(table, true)) else { continue };
            if let Some(shape) = SolidShape::of(voxel, table).filter(|shape| !shapes.contains(shape)) {
                shapes.push(shape);
                words.push(voxel);
            }
        }
    }
    assert_eq!(shapes.len(), SolidShape::all().count(), "a word of every shape, each way it lies");
    words
}

/// The voxel columns the test reads, from `LOW` each way.
const LOW: i32 = -6;
const SIZE: i32 = 25;
/// Layers of chunks: at the world's bottom, over a word's edge of the rows, and at its top.
const LAYERS: [usize; 5] = [0, 3, 4, 64, ROWS / EDGE - 1];

/// The columns as the voxels say them, looked at one by one: the oracle of [`Shaft::next`].
struct Plain<'a> {
    table: &'a MorkBlockTable,
    /// Rows of natural ground by cell column, and the edited chunks over them.
    natural: BTreeMap<[i32; 2], WorldRows>,
    chunks: BTreeMap<(usize, i32, i32), Box<Blocks>>,
}

impl Plain<'_> {
    /// What the voxel at (`x`, `z`) of row `row` blocks of the square from `square`, in units of the voxel: how far up.
    fn blocks(&self, x: i32, z: i32, row: usize, square: [[i32; 2]; 2]) -> i32 {
        let [cx, cz] = [x, z].map(|v| v >> SHIFT);
        let local = [x, z].map(|v| usize::try_from(v & ((1 << SHIFT) - 1)).expect("within a chunk"));
        let chunk = self.chunks.get(&(row / EDGE, cx, cz));
        let mark = chunk.and_then(|blocks| voxel_mark(blocks[local_index(local[0], row % EDGE, local[1])], self.table));
        match mark {
            Some(facets::Mark::Nothing) => 0,
            Some(facets::Mark::Whole) => VOXEL,
            Some(facets::Mark::Shaped(SolidShape::Slant(uphill))) => {
                let (axis, positive) = uphill.direction();
                // The slant is as high at a point as the point is far up its way, and the body's far edge is highest.
                let [from, to] = square[axis / 2];
                if positive { to } else { VOXEL - from }
            }
            Some(facets::Mark::Shaped(shape)) => {
                let [low, high] = shape.thin().expect("a post or a panel");
                let in_units = |part: i32| part * VOXEL / PARTS;
                let meets = (0..2).all(|i| in_units(low[2 * i]) < square[i][1] && square[i][0] < in_units(high[2 * i]));
                if meets { VOXEL } else { 0 }
            }
            None => {
                let ground = self.natural.get(&[x, z].map(|v| v >> 2));
                if ground.is_some_and(|rows| rows[row / 64] >> (row % 64) & 1 != 0) { VOXEL } else { 0 }
            }
        }
    }

    /// Whether something is in the way of `body` in the middle of column (`x`, `z`) with its feet `low` units over the
    /// world's bottom.
    fn blocked(&self, x: i32, z: i32, body: facets::BodyBox, low: i64) -> bool {
        let voxel = i64::from(VOXEL);
        let (middle_x, middle_z) = (x * VOXEL + VOXEL / 2, z * VOXEL + VOXEL / 2);
        let [west, east] = [middle_x - body.radius, middle_x + body.radius];
        let [north, south] = [middle_z - body.radius, middle_z + body.radius];
        (west.div_euclid(VOXEL)..=(east - 1).div_euclid(VOXEL)).any(|vx| {
            (north.div_euclid(VOXEL)..=(south - 1).div_euclid(VOXEL)).any(|vz| {
                let square = [[west - vx * VOXEL, east - vx * VOXEL], [north - vz * VOXEL, south - vz * VOXEL]]
                    .map(|[a, b]| [a.max(0), b.min(VOXEL)]);
                (low / voxel..=(low + i64::from(body.height) - 1) / voxel).any(|row| {
                    let up_to = self.blocks(vx, vz, usize::try_from(row).expect("a row"), square);
                    up_to > 0 && row * voxel + i64::from(up_to) > low
                })
            })
        })
    }

    /// The highest feet at or under `feet` with nothing in the way: `feet`, or under a roof, at a row's edge.
    fn highest(&self, x: i32, z: i32, body: facets::BodyBox, feet: i64) -> Option<i64> {
        let (voxel, height) = (i64::from(VOXEL), i64::from(body.height));
        let bottom = i64::from(MIN_Y) * voxel;
        let low = feet - bottom;
        if low < 0 {
            return None;
        }
        let under_roofs = (0..=(low + height) / voxel).rev().map(|row| row * voxel - height);
        std::iter::once(low)
            .chain(under_roofs.filter(|&at| at >= 0 && at < low))
            .find(|&at| !self.blocked(x, z, body, at))
            .map(|at| at + bottom)
    }
}

/// Every shape and way, natural ground under some and dug out of some, sparse to solid, at the world's bottom, its
/// top and over the edges of the rows' words: the shaft says what a plain look at the voxels says.
#[test]
fn a_shaft_gives_the_heights_a_plain_look_at_the_voxels_gives() {
    let folder = mork_test_support::content::compiled("new-ground");
    let shared = SharedContent::load(&folder).expect("new-ground shared loads");
    let ServerLocal { .. } = ServerLocal::load(&folder, &shared).expect("new-ground server loads");
    let table = with_shapes(shared.table());
    let words = words(&table, shared.worldgen().rock);
    let store = ChunkStore::new(1, shared.worldgen(), &table, 1);
    let player = *shared.actors().habitus_table().player();
    let bodies = [
        facets::BodyBox::new(player.radius, player.height),
        // A hunter's, a body as wide as a voxel, one thinner than a post, and the widest content may have.
        facets::BodyBox::new(0.25, 2.2),
        facets::BodyBox::new(0.25, 0.5),
        facets::BodyBox::new(0.1, 0.6),
        facets::BodyBox::new(2.0, 4.0),
    ];
    let mut shaft = Shaft::new(&table);
    let mut draw = Draw(1);
    let (mut asked, mut moved, mut none) = (0, 0, 0);
    for _ in 0..24 {
        let mut plain = Plain { table: &table, natural: BTreeMap::new(), chunks: BTreeMap::new() };
        shaft.open([LOW, LOW], [SIZE, SIZE]);
        (shaft.read, shaft.asked) = (true, true);
        shaft.columns.fill(VoxelColumn::OPEN);
        // Natural ground in runs of rows by cell column, as the depths give it.
        for cz in LOW >> 2..=(LOW + SIZE - 1) >> 2 {
            for cx in LOW >> 2..=(LOW + SIZE - 1) >> 2 {
                let mut rows: WorldRows = [0; WORDS];
                for layer in LAYERS {
                    if draw.below(3) == 0 {
                        let quarter = usize::try_from(draw.below(4)).expect("small");
                        rows[layer / 4] |= 0xffff_u64 << (layer % 4 * 16) & 0xf << (layer % 4 * 16 + quarter * 4);
                    }
                }
                plain.natural.insert([cx, cz], rows);
            }
        }
        for z in LOW..LOW + SIZE {
            for x in LOW..LOW + SIZE {
                if let Some(rows) = plain.natural.get(&[x >> 2, z >> 2]) {
                    let at = shaft.at(x, z);
                    shaft.columns[at].planes[0] = *rows;
                }
            }
        }
        // One word, or some of all, strewn thinly to thickly.
        let kinds: Vec<Voxel> =
            (0..=draw.below(4)).map(|_| words[usize::try_from(draw.below(11)).expect("small")]).collect();
        let share = [1, 4, 20, 60, 100][usize::try_from(draw.below(5)).expect("small")];
        let untouched = Voxel::bare(shared.worldgen().rock).expect("rock");
        for layer in LAYERS {
            for cz in LOW >> SHIFT..=(LOW + SIZE - 1) >> SHIFT {
                for cx in LOW >> SHIFT..=(LOW + SIZE - 1) >> SHIFT {
                    if draw.below(4) == 0 {
                        continue;
                    }
                    let mut blocks = air();
                    for voxel in &mut *blocks {
                        *voxel = if draw.below(100) < share {
                            kinds[usize::try_from(draw.below(u32::try_from(kinds.len()).expect("few"))).expect("few")]
                        } else {
                            untouched
                        };
                    }
                    let edge = i32::try_from(EDGE).expect("a handful");
                    let xs = LOW.max(cx * edge)..=(LOW + SIZE - 1).min(cx * edge + edge - 1);
                    let zs = LOW.max(cz * edge)..=(LOW + SIZE - 1).min(cz * edge + edge - 1);
                    shaft.read_layer(layer, &blocks, xs, zs);
                    plain.chunks.insert((layer, cx, cz), blocks);
                }
            }
        }
        for body in bodies {
            let reach = body.reach_columns();
            let span = u32::try_from(SIZE - 2 * reach).expect("the columns are wide enough");
            let (x, z) = (LOW + reach + draw.below(span), LOW + reach + draw.below(span));
            let top = i64::from(MAX_Y) * i64::from(VOXEL) - i64::from(body.height);
            let bottom = i64::from(MIN_Y) * i64::from(VOXEL);
            // From the top down, and from heights drawn about the layers filled.
            let mut feet = top;
            for n in 0..60 {
                let said = shaft.next(&store, [x, z], body, feet);
                let seen = plain.highest(x, z, body, feet);
                assert_eq!(said, seen, "{body:?} at {x} {z} from {feet}");
                asked += 1;
                moved += u32::from(said.is_some_and(|at| at < feet));
                none += u32::from(said.is_none());
                let layer = LAYERS[usize::try_from(draw.below(5)).expect("small")];
                let about = i64::from(MIN_Y + i32::try_from(layer * EDGE).expect("a row")) * i64::from(VOXEL);
                // Eighths of a voxel, a unit off them or on them: the rows' edges come up often.
                let step = i64::from(VOXEL / 8);
                feet = match said {
                    Some(at) if n % 2 == 0 => at - 1 - i64::from(draw.below(32)) * step,
                    _ => about + i64::from(draw.below(150) - 40) * step + i64::from(draw.below(3)) - 1,
                }
                .clamp(bottom - 100, top);
            }
        }
    }
    assert!(asked > 5000 && moved > 500 && none > 20, "the heights asked try both answers: {asked} {moved} {none}");
}

/// A panel in the body's own voxel and a post in the one beside it, each way they lie: a body whose side comes to the
/// shape's face stands there, and one a unit wider is put under it.
#[test]
fn a_body_that_only_touches_a_panel_or_a_post_is_not_blocked() {
    let land = Land::load();
    let store = ChunkStore::new(1, land.shared.worldgen(), &land.table, 1);
    let words = words(&land.table, land.shared.worldgen().rock);
    let mut shaft = Shaft::new(&land.table);
    let (column, layer) = ([2, 2], 64);
    let row = MIN_Y + i32::try_from(layer * EDGE).expect("a row");
    let feet = i64::from(row) * i64::from(VOXEL);
    let (mut panels, mut posts) = (0, 0);
    for word in words {
        // A panel is 2 parts of 16 thick, so 3/8 of a voxel from the middle; a post begins 5 parts in, so 13/16 of one.
        let (radius, sides): (f32, &[[i32; 2]]) = match SolidShape::of(word, &land.table) {
            Some(SolidShape::Panel(_)) => (0.1875, &[[0, 0]]),
            Some(SolidShape::Post) => (0.40625, &[[-1, 0], [1, 0], [0, -1], [0, 1]]),
            _ => continue,
        };
        for &[dx, dz] in sides {
            let [x, z] = [column[0] + dx, column[1] + dz];
            let mut blocks = air();
            let [lx, lz] = [x, z].map(|v| usize::try_from(v).expect("within the chunk"));
            blocks[local_index(lx, 0, lz)] = word;
            let touching = facets::BodyBox::new(radius, 1.0);
            let past = facets::BodyBox { radius: touching.radius + 1, ..touching };
            for (body, expected) in [(touching, feet), (past, feet - i64::from(past.height))] {
                shaft.open([0, 0], [5, 5]);
                (shaft.read, shaft.asked) = (true, true);
                shaft.columns.fill(VoxelColumn::OPEN);
                shaft.read_layer(layer, &blocks, 0..=4, 0..=4);
                let said = shaft.next(&store, column, body, feet);
                assert_eq!(said, Some(expected), "{word:?} at {dx} {dz}, radius {}", body.radius);
            }
        }
        if sides.len() == 1 {
            panels += 1;
        } else {
            posts += 1;
        }
    }
    assert_eq!((panels, posts), (4, 1), "each way a panel lies, and the post");
}

/// New-ground with a block of every shape, and stores of its land.
pub(in crate::actors) struct Land {
    pub(in crate::actors) shared: SharedContent,
    pub(in crate::actors) content: ServerContent,
    pub(in crate::actors) table: MorkBlockTable,
}

impl Land {
    pub(in crate::actors) fn load() -> Self {
        let folder = mork_test_support::content::compiled("new-ground");
        let shared = SharedContent::load(&folder).expect("new-ground shared loads");
        let ServerLocal { server: content, .. } = ServerLocal::load(&folder, &shared).expect("new-ground server loads");
        let table = with_shapes(shared.table());
        Self { shared, content, table }
    }

    pub(in crate::actors) fn reach(&self, habitus: &MorkHabitus) -> facets::Reach {
        facets::walks_on_facets("a kind", habitus, self.content.tick_hz, facets::Limit::FIFTY_DEGREES).expect("walks")
    }

    /// A store that holds the squares round (`x`, `z`).
    pub(in crate::actors) fn store(&self, x: i32, z: i32) -> ChunkStore {
        let seed = self.content.world.terrain_seed;
        let mut store = ChunkStore::new(seed, self.shared.worldgen(), &self.table, 2048);
        let [sx, sz] = square_of_voxel(x, z);
        let squares: Vec<_> = (sz - 1..=sz + 1).flat_map(|z| (sx - 1..=sx + 1).map(move |x| [x, z])).collect();
        let map = Arc::new(self.shared.map().expect("new-ground has a map"));
        TestSquares::new(map, seed).attach(&mut store, &squares);
        store
    }

    /// Puts `voxels` in `store`, as edits of what the seed has there.
    pub(in crate::actors) fn lay(&self, store: &mut ChunkStore, voxels: impl IntoIterator<Item = (VoxelPos, Voxel)>) {
        let mut chunks: BTreeMap<[i32; 3], SavedChunk> = BTreeMap::new();
        for (at, voxel) in voxels {
            let pos = at.chunk();
            let saved = chunks.entry([pos.x, pos.y, pos.z]).or_insert_with(|| {
                let mut saved = SavedChunk::empty();
                (saved.pos, saved.version) = (pos, 1);
                if let Some(blocks) = store.edited_blocks(pos) {
                    saved.blocks.copy_from_slice(blocks);
                    saved.version = 2;
                } else {
                    store
                        .with_square(square_of(pos), |map, built, seed| {
                            generate_map_chunk(store.worldgen(), &self.table, map, built, seed, pos, &mut saved.blocks);
                        })
                        .expect("the square is there");
                }
                saved
            });
            saved.blocks[at.index()] = voxel;
        }
        for saved in chunks.values() {
            store.restore(saved).expect("room for the chunk");
        }
    }

    pub(in crate::actors) fn cube(&self) -> Voxel {
        Voxel::new(self.shared.worldgen().rock, RampMode::Off).expect("rock fits a voxel word")
    }
}

/// The height of the natural ground's highest solid row over the column (`x`, `z`).
pub(in crate::actors) fn surface(store: &ChunkStore, x: i32, z: i32) -> i32 {
    let rows = store
        .with_square(square_of_voxel(x, z), |map, built, seed| cell_rows(map, built, seed, x >> SHIFT, z >> SHIFT))
        .expect("the square is there");
    let cell = usize::try_from(((x & 15) >> 2) + 4 * ((z & 15) >> 2)).expect("a cell");
    highest(&rows[cell], i32::try_from(ROWS - 1).expect("the rows")).expect("ground") + MIN_Y
}

fn stands_a_building(store: &ChunkStore, chunk: ChunkPos) -> bool {
    store.with_square(square_of(chunk), |_, built, _| built.has_building_in_chunk(chunk)).expect("the square is there")
}

/// Whether the column of cells at (`x`, `z`) has open rows under solid ones: a tunnel.
fn is_bored(store: &ChunkStore, x: i32, z: i32) -> bool {
    let rows = store
        .with_square(square_of_voxel(x, z), |map, built, seed| cell_rows(map, built, seed, x >> SHIFT, z >> SHIFT))
        .expect("the square is there");
    let cell = usize::try_from(((x & 15) >> 2) + 4 * ((z & 15) >> 2)).expect("a cell");
    let solid = |row: usize| rows[cell][row / 64] >> (row % 64) & 1 != 0;
    let top = surface(store, x, z) - MIN_Y;
    (0..usize::try_from(top).expect("over the bottom")).any(|row| !solid(row) && row > 0 && solid(row - 1))
}

/// Over slopes, a building, a tunnel, holes dug and shapes laid: a body as flat as can be, at the bottom and at the top
/// of what the shaft claims of a row, overlaps the facets' solid.
#[test]
#[allow(clippy::too_many_lines, reason = "one walk over sites, bodies and rows")]
fn a_shaft_claims_only_what_the_facets_have_as_solid() {
    let land = Land::load();
    let words = words(&land.table, land.shared.worldgen().rock);
    let players = &land.content.players;
    let spawn = [players.spawn_x, players.spawn_z];
    let probe = land.store(spawn[0], spawn[1]);
    // The first column from the spawn that a building stands in, and the first a tunnel passes through.
    let columns = || (0..64).flat_map(|r: i32| (-r..=r).flat_map(move |a| [[a, -r], [a, r], [-r, a], [r, a]]));
    let near = |[dx, dz]: [i32; 2]| [spawn[0] + 16 * dx, spawn[1] + 16 * dz];
    let built = columns().map(near).find(|&[x, z]| {
        let top = surface(&probe, x, z);
        stands_a_building(&probe, ChunkPos::new(x >> SHIFT, (top - 4) >> SHIFT, z >> SHIFT))
    });
    // Where `content/sets/places.ts` has a road's tunnel.
    let tunnel = [-444, 4283];
    let under = land.store(tunnel[0], tunnel[1]);
    let bored = columns().map(|[dx, dz]| [tunnel[0] + dx, tunnel[1] + dz]).find(|&[x, z]| is_bored(&under, x, z));
    let sites = [spawn, built.expect("a building near the spawn"), bored.expect("a tunnel")];
    let mut draw = Draw(5);
    let reach = land.reach(land.shared.actors().habitus_table().player());
    let (mut cubes, mut shaped, mut ground, mut left_open) = (0, 0, 0, 0);
    let mut room = PlacingRoom::new(&land.table);
    let mut shaft = Shaft::new(&land.table);
    let mut cells = facets::Cells::new(reach.limit());
    for [sx, sz] in sites {
        for edited in [false, true] {
            let mut store = land.store(sx, sz);
            let top = surface(&store, sx, sz);
            let rows = top - 16..top + 16;
            if edited {
                let mut voxels = Vec::new();
                for x in sx - 4..=sx + 4 {
                    for z in sz - 4..=sz + 4 {
                        for y in rows.clone() {
                            if draw.below(8) == 0 {
                                let word = words[usize::try_from(draw.below(11)).expect("small")];
                                voxels.push((VoxelPos::new(x, y, z), word));
                            }
                        }
                    }
                }
                land.lay(&mut store, voxels);
            }
            let around = (
                ChunkPos::new((sx - 8) >> SHIFT, rows.start >> SHIFT, (sz - 8) >> SHIFT),
                ChunkPos::new((sx + 8) >> SHIFT, rows.end >> SHIFT, (sz + 8) >> SHIFT),
            );
            let facets_ground = StoreFacetGround::new(&mut room.ground, around, &store, &land.table, None, None);
            shaft.open([sx - 7, sz - 7], [15, 15]);
            shaft.read(&store);
            for radius in [0.1, 0.25, 0.5] {
                let mut habitus = *land.shared.actors().habitus_table().player();
                (habitus.radius, habitus.height) = (radius, 1.0 / facets::METRE as f32);
                let body = facets::BodyBox::new(habitus.radius, habitus.height);
                assert_eq!(body.height, 1);
                for x in sx - 6..=sx + 6 {
                    for z in sz - 6..=sz + 6 {
                        shaft.stand_at(x, z, body);
                        for y in rows.clone() {
                            let row = usize::try_from(y - MIN_Y).expect("a row of the world");
                            let filled = shaft.filled(x, z, body, row);
                            let chunk = VoxelPos::new(x, y, z).chunk();
                            if radius < 0.2 && store.edited_blocks(chunk).is_none() && stands_a_building(&store, chunk)
                            {
                                assert_eq!(filled, 0, "nothing is claimed of a building's unedited chunk: {x} {y} {z}");
                                left_open += u32::from(y < surface(&store, x, z));
                            }
                            assert_eq!(filled > 0, shaft.any[row / 64] >> (row % 64) & 1 != 0, "{x} {y} {z}");
                            if filled == 0 {
                                continue;
                            }
                            for up in [0, filled - 1] {
                                let at = i64::from(y) * i64::from(VOXEL) + i64::from(up);
                                let chunk_high = i64::from(VOXEL) * 16;
                                let cy = at.div_euclid(chunk_high);
                                let position = MorkPosition {
                                    chunk: [x >> SHIFT, i32::try_from(cy).expect("a chunk"), z >> SHIFT],
                                    offset: [
                                        ((x & 15) as f32 + 0.5) * VOXEL_METRES,
                                        (at - cy * chunk_high) as f32 / facets::METRE as f32,
                                        ((z & 15) as f32 + 0.5) * VOXEL_METRES,
                                    ],
                                };
                                assert!(
                                    facets::overlaps_solid(&mut cells, &habitus, &position, &facets_ground),
                                    "the shaft claims {filled} of {x} {y} {z}, edited {edited}, radius {radius}, \
                                     where at {up} of it the facets have nothing"
                                );
                            }
                            if store.edited_blocks(VoxelPos::new(x, y, z).chunk()).is_none() {
                                ground += 1;
                            } else if filled < VOXEL {
                                shaped += 1;
                            } else {
                                cubes += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(ground > 1000 && cubes > 1000 && shaped > 100, "claims of every sort: {ground} {cubes} {shaped}");
    assert!(left_open > 100, "ground of a building's chunk was asked about: {left_open}");
}
