//! What surely blocks a body in a search's voxel columns, row by row over the world's height, told from the voxels and
//! the ground's depths alone, so that a search for a place asks the facets about the heights that may serve and no
//! others: asking about every hollow of a stack of builds costs far more than a tick. It claims a row blocked only
//! where a solid is, and leaves open what it does not know: cells the ground's surface runs through, unedited chunks a
//! building stands in, plants. So it never passes over a place, and the facets judge every one given.

use std::mem;
use std::ops::RangeInclusive;

use mork_core::movement::facets::{self, VOXEL};
use mork_core::world::ChunkPos;
use mork_core::world::block::MorkBlockTable;
use mork_core::world::chunk::Blocks;
use mork_core::world::coords::{EDGE, MAX_Y, MIN_Y, SHIFT, local_index};
use mork_core::world::ground::{WorldRows, cell_rows, voxel_mark};
use mork_core::world::map::square_of;
use mork_core::world::shape::{PARTS, SolidShape};
use mork_core::world::store::ChunkStore;
use mork_core::world::voxel::Voxel;

use super::ROOM_COLUMNS;

const ROWS: usize = (MAX_Y - MIN_Y) as usize;
const WORDS: usize = ROWS / 64;
const _: () = assert!(ROWS.is_multiple_of(64) && WORDS == size_of::<WorldRows>() / size_of::<u64>());
/// The first plane has the rows a solid is in, the rest the code of its shape, 0 for a cube.
const PLANES: usize = 1 + SolidShape::CODE_BITS as usize;
/// The bit of a voxel's mark that says it clears the ground it is in, past those a plane each.
const DUG: u8 = 1 << PLANES;
/// The voxel words there are.
const WORDS_OF_VOXELS: usize = 1 << u16::BITS;

/// What one voxel column holds, over the world's height.
#[derive(Clone, Copy)]
struct VoxelColumn {
    planes: [WorldRows; PLANES],
    /// The codes of the shapes in it, a bit each.
    shaped: u32,
}

impl VoxelColumn {
    const OPEN: Self = Self { planes: [[0; WORDS]; PLANES], shaped: 0 };
}

/// The voxel columns a search covers and what of them is surely solid, read when first asked past the first height.
pub(super) struct Shaft {
    /// The mark of each voxel word there is ([`mark_byte`]), so that reading a chunk costs the same whatever it holds.
    marks: Box<[u8]>,
    columns: Box<[VoxelColumn]>,
    /// The first voxel column held, and how many each way.
    low: [i32; 2],
    size: [i32; 2],
    read: bool,
    /// Whether the search has asked before.
    asked: bool,
    /// The place `any` and `fits` are of.
    place: Option<[i32; 2]>,
    /// Of that place: the rows with something solid in the body's way.
    any: WorldRows,
    /// Of that place: the rows the body's feet fit in with its top at a row's top.
    fits: WorldRows,
}

/// The highest bit of `rows` at or below `at`.
fn highest(rows: &WorldRows, at: i32) -> Option<i32> {
    let at = usize::try_from(at).ok()?;
    let mut word = at / 64;
    let mut left = rows[word] & (u64::MAX >> (63 - at % 64));
    while left == 0 {
        word = word.checked_sub(1)?;
        left = rows[word];
    }
    Some(i32::try_from(word * 64).expect("the world's rows fit") + 63 - left.leading_zeros().cast_signed())
}

/// How high from its row's bottom the shape of `code` blocks a body that covers `cover` of its voxel along x and along
/// z, in units: 0 where the two do not meet. A slant counts to the highest point under the body.
fn blocks_up_to(code: u8, cover: [[i32; 2]; 2]) -> i32 {
    match SolidShape::of_code(code) {
        None => VOXEL,
        Some(SolidShape::Slant(uphill)) => {
            let (axis, positive) = uphill.direction();
            let [from, to] = cover[axis / 2];
            if positive { to } else { VOXEL - from }
        }
        Some(shape) => {
            let [low, high] = shape.thin().expect("a post or a panel");
            let part = VOXEL / PARTS;
            let meets = (0..2).all(|i| low[2 * i] * part < cover[i][1] && cover[i][0] < high[2 * i] * part);
            if meets { VOXEL } else { 0 }
        }
    }
}

/// A voxel word's mark in bits: solid, then its shape's code, and [`DUG`]; none for a voxel that leaves the ground as
/// it is, or is no legal word of `table`.
fn mark_byte(bits: u16, table: &MorkBlockTable) -> u8 {
    let voxel = Voxel::from_bits(bits).filter(|voxel| table.knows(voxel.block()));
    match voxel.and_then(|voxel| voxel_mark(voxel, table)) {
        None => 0,
        Some(facets::Mark::Nothing) => DUG,
        Some(facets::Mark::Whole) => 1,
        Some(facets::Mark::Shaped(shape)) => 1 | shape.code() << 1,
    }
}

/// For each mark, each of its bits at the bottom of sixteen of its own.
const SPREAD: [u128; 2 * DUG as usize] = {
    let mut all = [0; 2 * DUG as usize];
    let mut mark = 0;
    while mark < all.len() {
        let mut k = 0;
        while k <= PLANES {
            all[mark] |= ((mark >> k & 1) as u128) << (16 * k);
            k += 1;
        }
        mark += 1;
    }
    all
};

/// The voxel columns a body of `body` in the middle of column (`x`, `z`) covers, and what of each, along x and z.
fn covered(x: i32, z: i32, body: facets::BodyBox) -> impl Iterator<Item = ([i32; 2], [[i32; 2]; 2])> {
    let (reach, radius) = (body.reach_columns(), body.radius);
    let part = move |d: i32| [(VOXEL / 2 - radius - d * VOXEL).max(0), (VOXEL / 2 + radius - d * VOXEL).min(VOXEL)];
    (-reach..=reach).flat_map(move |dz| (-reach..=reach).map(move |dx| ([x + dx, z + dz], [part(dx), part(dz)])))
}

impl Shaft {
    pub(super) fn new(table: &MorkBlockTable) -> Self {
        let marks = (0..=u16::MAX).map(|bits| mark_byte(bits, table)).collect();
        Self {
            marks,
            columns: vec![VoxelColumn::OPEN; ROOM_COLUMNS].into_boxed_slice(),
            low: [0; 2],
            size: [0; 2],
            read: false,
            asked: false,
            place: None,
            any: [0; WORDS],
            fits: [0; WORDS],
        }
    }

    /// The bytes `new` takes from the heap.
    pub(super) const fn bytes() -> usize {
        WORDS_OF_VOXELS + ROOM_COLUMNS * size_of::<VoxelColumn>()
    }

    /// The voxel columns from `low` on, `size` each way, are asked about next. Nothing is read yet.
    pub(super) fn open(&mut self, low: [i32; 2], size: [i32; 2]) {
        let held = usize::try_from(size[0] * size[1]).expect("sizes are not negative");
        assert!(held <= ROOM_COLUMNS, "a search covers more columns than the room set aside");
        (self.low, self.size, self.read, self.asked, self.place) = (low, size, false, false, None);
    }

    fn at(&self, x: i32, z: i32) -> usize {
        let [along, across] = [x - self.low[0], z - self.low[1]];
        debug_assert!((0..self.size[0]).contains(&along) && (0..self.size[1]).contains(&across));
        usize::try_from(along + self.size[0] * across).expect("within the columns held")
    }

    /// Reads the columns as `world` has them. What is not there to read stays open.
    fn read(&mut self, world: &ChunkStore) {
        self.read = true;
        let count = usize::try_from(self.size[0] * self.size[1]).expect("sizes are not negative");
        self.columns[..count].fill(VoxelColumn::OPEN);
        let edge = i32::try_from(EDGE).expect("a chunk is a handful of voxels");
        let [x0, z0] = self.low;
        let [x1, z1] = [x0 + self.size[0] - 1, z0 + self.size[1] - 1];
        for cz in z0 >> SHIFT..=z1 >> SHIFT {
            for cx in x0 >> SHIFT..=x1 >> SHIFT {
                let chunk = ChunkPos::new(cx, 0, cz);
                if !chunk.in_world() {
                    continue;
                }
                let xs = x0.max(cx * edge)..=x1.min(cx * edge + edge - 1);
                let zs = z0.max(cz * edge)..=z1.min(cz * edge + edge - 1);
                let layer_of = |n: usize| ChunkPos::new(cx, (MIN_Y >> SHIFT) + i32::try_from(n).expect("a layer"), cz);
                // The natural ground, and a bit for each layer a building stands in.
                let known = world.with_square(square_of(chunk), |map, built, seed| {
                    let buildings = (0..ROWS / EDGE).filter(|&n| built.has_building_in_chunk(layer_of(n)));
                    (cell_rows(map, built, seed, cx, cz), buildings.fold(0_u128, |all, n| all | 1 << n))
                });
                let Some((natural, buildings)) = known else { continue };
                for z in zs.clone() {
                    for x in xs.clone() {
                        let cell = ((x & (edge - 1)) >> 2) + 4 * ((z & (edge - 1)) >> 2);
                        let at = self.at(x, z);
                        self.columns[at].planes[0] = natural[usize::try_from(cell).expect("a cell of the chunk")];
                    }
                }
                for n in 0..ROWS / EDGE {
                    if let Some(blocks) = world.edited_blocks(layer_of(n)) {
                        self.read_layer(n, blocks, xs.clone(), zs.clone());
                    } else if buildings >> n & 1 != 0 {
                        for z in zs.clone() {
                            for x in xs.clone() {
                                let at = self.at(x, z);
                                self.columns[at].planes[0][n / 4] &= !(0xffff << (n % 4 * 16));
                            }
                        }
                    }
                }
            }
        }
    }

    /// Takes the voxels of the edited chunk `n` layers up from the world's bottom into the columns `xs` by `zs`.
    fn read_layer(&mut self, n: usize, blocks: &Blocks, xs: RangeInclusive<i32>, zs: RangeInclusive<i32>) {
        let (word, shift) = (n / 4, n % 4 * 16);
        for z in zs {
            for x in xs.clone() {
                let [lx, lz] = [x, z].map(|v| usize::try_from(v.rem_euclid(1 << SHIFT)).expect("within a chunk"));
                // Sixteen rows of each plane side by side, the dug ones after them.
                let (mut rows, mut codes) = (0_u128, 0_u32);
                for y in 0..EDGE {
                    let mark = self.marks[usize::from(blocks[local_index(lx, y, lz)].bits())];
                    rows |= SPREAD[usize::from(mark)] << y;
                    codes |= 1 << (mark >> 1 & 15);
                }
                let at = self.at(x, z);
                let column = &mut self.columns[at];
                // What is marked, dug or not, replaces the natural ground.
                #[allow(clippy::cast_possible_truncation, reason = "the sixteen rows of one plane")]
                let marked = |rows: u128, k: usize| u64::from((rows >> (16 * k)) as u16) << shift;
                column.planes[0][word] &= !marked(rows, PLANES);
                for (k, plane) in column.planes.iter_mut().enumerate() {
                    plane[word] |= marked(rows, k);
                }
                column.shaped |= codes & !1;
            }
        }
    }

    /// Fills `any` and `fits` with what `body` finds in the middle of column (`x`, `z`).
    fn stand_at(&mut self, x: i32, z: i32, body: facets::BodyBox) {
        self.place = Some([x, z]);
        self.any = [0; WORDS];
        // With its top at a row's top the body fills `above` rows whole, and `most` of the one below those.
        let above = (body.height + VOXEL - 1) / VOXEL - 1;
        let most = VOXEL - (body.height - above * VOXEL);
        let mut tight = [0; WORDS];
        for ([cx, cz], cover) in covered(x, z, body) {
            let column = &self.columns[self.at(cx, cz)];
            // The rows something meets the body in, and those where it reaches past `most`.
            let (mut rows, mut full) = (column.planes[0], column.planes[0]);
            let mut left = column.shaped;
            while left != 0 {
                let code = u8::try_from(left.trailing_zeros()).expect("a bit of 32");
                left &= left - 1;
                let filled = blocks_up_to(code, cover);
                if filled > most {
                    continue;
                }
                let turn: [u64; PLANES - 1] = std::array::from_fn(|k| if code >> k & 1 != 0 { 0 } else { u64::MAX });
                let empty = if filled == 0 { u64::MAX } else { 0 };
                let [_, shape @ ..] = &column.planes;
                for w in 0..WORDS {
                    let is = shape.iter().zip(turn).fold(u64::MAX, |is, (plane, turn)| is & (plane[w] ^ turn));
                    full[w] &= !is;
                    rows[w] &= !(is & empty);
                }
            }
            for w in 0..WORDS {
                self.any[w] |= rows[w];
                tight[w] |= full[w];
            }
        }
        self.fits = tight.map(|w| !w);
        for up in 1..=above {
            let up = up.unsigned_abs();
            let (words, bits) = (up as usize / 64, up % 64);
            for w in 0..WORDS {
                // Past the world's top nothing fits.
                let low = self.any.get(w + words).map_or(0, |w| !w);
                let high = self.any.get(w + words + 1).map_or(0, |w| !w);
                self.fits[w] &= if bits == 0 { low } else { low >> bits | high << (64 - bits) };
            }
        }
    }

    /// How high from the bottom of row `row` what is in it blocks `body` in the middle of column (`x`, `z`).
    fn filled(&self, x: i32, z: i32, body: facets::BodyBox, row: usize) -> i32 {
        covered(x, z, body)
            .filter_map(|([cx, cz], cover)| {
                let planes = &self.columns[self.at(cx, cz)].planes;
                let is = |k: usize| u8::from(planes[k][row / 64] >> (row % 64) & 1 != 0);
                (is(0) != 0).then(|| blocks_up_to((1..PLANES).fold(0, |code, k| code | is(k) << (k - 1)), cover))
            })
            .max()
            .unwrap_or(0)
    }

    /// The highest feet, `feet` or lower, at which nothing known is in the way of `body` in the middle of column
    /// (`x`, `z`), in units from the world's y 0; none where there are no such feet in the world. The body at `feet`
    /// ends within the world. The first height of a search is given back as it is: who finds a place there, as most
    /// who come do, pays nothing for the reading.
    pub(super) fn next(
        &mut self,
        world: &ChunkStore,
        [x, z]: [i32; 2],
        body: facets::BodyBox,
        feet: i64,
    ) -> Option<i64> {
        if !mem::replace(&mut self.asked, true) {
            return Some(feet);
        }
        if !self.read {
            self.read(world);
        }
        if self.place != Some([x, z]) {
            self.stand_at(x, z, body);
        }
        let (voxel, height) = (i64::from(VOXEL), i64::from(body.height));
        let bottom = i64::from(MIN_Y) * voxel;
        let low = feet - bottom;
        if low < 0 {
            return None;
        }
        let row_of = |units: i64| i32::try_from(units / voxel).expect("the world's rows");
        // The highest row at or under the body's top that has something in its way.
        let Some(met) = highest(&self.any, row_of(low + height - 1)) else { return Some(feet) };
        let under = low - i64::from(met) * voxel;
        let row = usize::try_from(met).expect("a row");
        if under >= voxel || under >= 0 && i64::from(self.filled(x, z, body, row)) <= under {
            return Some(feet);
        }
        // Every shape begins at its voxel's bottom, so a body as high as it goes under a roof has its top at a row's.
        let above = (body.height + VOXEL - 1) / VOXEL - 1;
        let row = highest(&self.fits, met - 1 - above)?;
        Some(i64::from(row + above + 1) * voxel - height + bottom)
    }
}

#[cfg(test)]
pub(super) mod tests;
