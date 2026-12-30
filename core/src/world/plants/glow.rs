//! The light of the world's blocks over a standing plant, as it is drawn by.
//!
//! A mesh job that lit its chunk finds, for each plant that reaches into the chunk, the [`Glows`] over the voxels of the
//! chunk the plant may be in. The client's core joins those of the chunks a plant spans ([`Glows::add`]). So an edit
//! that changes the light anywhere over a plant changes what it is drawn by, as every chunk the light may reach is
//! meshed again.
//!
//! The glows are never under the sim's light over the plant. In the open they are that light where one or two lamps
//! light the plant. They are over it behind a wall, and where more lamps than [`GLOWS`] light a plant, as the light of
//! some is then taken for one's: by no more than the brightest voxel over the plant is over the voxel in question.

// Casts are between voxel offsets and levels, a few dozen at most.
#![allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, clippy::cast_sign_loss)]

use super::{CELL, CELLS_PER_COLUMN_SIDE, ColumnPlants, Plant, PlantId, PlantKind, PlantRules, PlantShape, place};
use crate::world::block::MorkBlockTable;
use crate::world::coords::{ChunkPos, ColumnPos, EDGE, VOLUME, VoxelPos};
use crate::world::light::{LightVolume, MAX_LIGHT, Store, block};
use crate::world::map::Q;

/// Plant cells a side that a chunk keeps a glow for: its column's own and one more all round.
const SIDE: i64 = CELLS_PER_COLUMN_SIDE + 2;
/// The plants a chunk keeps glows for, a cell each. A cell has one plant at most and none reaches past the next cell, so no plant
/// of the chunk is without a place.
pub const CHUNK_GLOWS: usize = (SIDE * SIDE) as usize;
/// The glows a plant is drawn by at most, the brightest of which it takes at each point: one a lamp, up to two lamps.
pub const GLOWS: usize = 2;
/// The glows of a chunk's plants, packed (`Glow::pack`); 0 for none.
pub type ChunkGlows = [[u32; GLOWS]; CHUNK_GLOWS];

/// Millimetres per voxel.
const VOXEL_MM: i64 = 500;
/// How far past its envelope a plant may be drawn, for the turn and the rounding of its mesh, in `Q`ths of a voxel.
const MARGIN_Q: i64 = Q / 8;

const _: () = {
    let shapes = PlantShape::ALL;
    let mut at = 0;
    while at < shapes.len() {
        let envelope = shapes[at].envelope();
        let widest = if envelope.crown_radius_mm > envelope.body_radius_mm {
            envelope.crown_radius_mm
        } else {
            envelope.body_radius_mm
        };
        assert!(widest as i64 * Q / VOXEL_MM + MARGIN_Q < CELL * Q, "a plant reaches no further than the next cell");
        at += 1;
    }
};

/// A light that falls one level a voxel along the axes from the voxel `at`, and is nowhere over `peak`: at `v` it is
/// `min(peak, apex - |v - at|)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glow {
    /// Where it falls from: the lamp that lights the plant, where that is one.
    pub at: VoxelPos,
    /// The light there, more than 0.
    pub peak: u8,
    /// What it falls from: `peak`, or as much more as keeps it no darker anywhere than what it was made of.
    pub apex: i32,
}

/// The most voxels a plant stands over the ground at its foot.
const TALLEST: i32 = {
    let shapes = PlantShape::ALL;
    let (mut tallest, mut at) = (0, 0);
    while at < shapes.len() {
        let mm = shapes[at].envelope().max_y_mm;
        tallest = if mm > tallest { mm } else { tallest };
        at += 1;
    }
    (tallest as i64 / VOXEL_MM) as i32 + 2
};

/// Whether a plant may stand in `volume`'s centre chunk, not yet lit, and a block of the volume light it: what says no
/// says so cheaply, as most chunks are air or ground with neither.
pub fn may_glow<S: Store>(volume: &LightVolume<S>, table: &MorkBlockTable) -> bool {
    let low = volume.centre().y * EDGE as i32;
    volume.highest_top_about(CELL as usize).saturating_add(TALLEST) >= low
        && volume.centre_is_open()
        && volume.emitting(table).next().is_some()
}

/// How many steps along the axes lie between two voxels.
fn steps(a: VoxelPos, b: VoxelPos) -> i32 {
    (a.x - b.x).abs() + (a.y - b.y).abs() + (a.z - b.z).abs()
}

impl Glow {
    /// The glow over `lit`, voxels each with the block light in it, that falls from one of `lamps`, each with the light
    /// it gives: the one whose lamp must give the least more for it, and of those the least too bright. `None` where
    /// there is no voxel.
    fn over(lit: &(impl Iterator<Item = (VoxelPos, u8)> + Clone), lamps: &[(VoxelPos, u8)]) -> Option<Self> {
        let peak = lit.clone().map(|(_, level)| level).max()?;
        let from = |&(at, gives): &(VoxelPos, u8)| {
            let apex = lit.clone().map(|(v, level)| i32::from(level) + steps(v, at)).max().expect("a voxel");
            let glow = Self { at, peak, apex };
            let shown: u32 = lit.clone().map(|(v, _)| u32::from(glow.level(v))).sum();
            (((apex - i32::from(gives)).max(0), shown), glow)
        };
        lamps.iter().map(from).min_by_key(|&(cost, _)| cost).map(|(_, glow)| glow)
    }

    /// The glow no darker anywhere than `self` and `other` that falls from where `self` does, and how much more it falls
    /// from than `self`.
    fn widened(self, other: Self) -> (i32, Self) {
        let apex = self.apex.max(other.apex + steps(self.at, other.at));
        (apex - self.apex, Self { apex, peak: self.peak.max(other.peak), ..self })
    }

    /// The level at `v`.
    pub fn level(&self, v: VoxelPos) -> u8 {
        (self.apex - steps(v, self.at)).clamp(0, i32::from(self.peak)) as u8
    }

    /// As a word, for a glow that falls from a voxel of the chunk at `pos` or of one next to it.
    pub(crate) fn pack(self, pos: ChunkPos) -> u32 {
        let edge = EDGE as i32;
        let near = |at: i32, chunk: i32| {
            let off = at - (chunk - 1) * edge;
            assert!((0..3 * edge).contains(&off), "a lamp next to the chunk");
            off as u32
        };
        near(self.at.x, pos.x)
            | near(self.at.y, pos.y) << 6
            | near(self.at.z, pos.z) << 12
            | u32::from(self.peak) << 18
            | (self.apex as u32) << 22
    }

    /// The glow `word` holds for the chunk at `pos`.
    pub fn unpack(pos: ChunkPos, word: u32) -> Option<Self> {
        let along = |shift: u32, chunk: i32| (chunk - 1) * EDGE as i32 + (word >> shift & 63) as i32;
        (word != 0).then(|| Self {
            at: VoxelPos::new(along(0, pos.x), along(6, pos.y), along(12, pos.z)),
            peak: (word >> 18 & 15) as u8,
            apex: (word >> 22) as i32,
        })
    }
}
/// What a plant is drawn by: at each point the brightest of these.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Glows(pub [Option<Glow>; GLOWS]);

impl Glows {
    /// Makes these no darker anywhere than `glow`: beside those there are, or as part of one where there is no room, or
    /// where one falls from the same lamp.
    pub fn add(&mut self, glow: Glow) {
        let mut all = [None; GLOWS + 1];
        all[..GLOWS].copy_from_slice(&self.0);
        all[GLOWS] = Some(glow);
        let pairs = (0..=GLOWS).flat_map(|from| (0..=GLOWS).map(move |of| (from, of))).filter(|(from, of)| from != of);
        let joined = pairs.filter_map(|(from, of)| {
            let (more, glow) = all[from]?.widened(all[of]?);
            Some((more, from, of, glow))
        });
        let full = all.iter().all(Option::is_some);
        if let Some((_, from, of, glow)) = joined.min_by_key(|&(more, ..)| more).filter(|&(more, ..)| full || more == 0)
        {
            all[from] = Some(glow);
            all[of] = None;
        }
        let mut left = all.into_iter().flatten();
        self.0 = std::array::from_fn(|_| left.next());
    }

    /// The level at `v`.
    pub fn level(&self, v: VoxelPos) -> u8 {
        self.0.iter().flatten().map(|glow| glow.level(v)).max().unwrap_or(0)
    }
}

const _: () = assert!(3 * EDGE <= 64, "a voxel of a chunk or of one next to it is 6 bits an axis");
const _: () = assert!(MAX_LIGHT as usize + 3 * 3 * EDGE < 1 << 10, "the most a glow falls from is 10 bits");

/// Which of a chunk's glows is of the plant `id`; `None` for one too far from the chunk's column to reach it.
pub fn glow_index(chunk: ColumnPos, id: PlantId) -> Option<usize> {
    let [x, z] = id.world_cell();
    let from = |at: i64, chunk: i32| at - i64::from(chunk) * CELLS_PER_COLUMN_SIDE + 1;
    let (x, z) = (from(x, chunk.x), from(z, chunk.z));
    ((0..SIDE).contains(&x) && (0..SIDE).contains(&z)).then(|| (x + SIDE * z) as usize)
}

/// The chunk columns that own the plants a chunk of `column` keeps glows for.
pub fn glow_columns(column: ColumnPos) -> impl Iterator<Item = ColumnPos> {
    (-1..=1).flat_map(move |dz| (-1..=1).map(move |dx| ColumnPos::new(column.x + dx, column.z + dz)))
}

/// The voxels a plant is drawn in, by its envelope at any drawing scale.
#[derive(Clone, Copy, Debug)]
pub struct PlantVoxels {
    at: [i64; 2],
    /// Its lowest and its highest voxel layer.
    low: i32,
    high: i32,
    /// The lowest layer its crown is in.
    crown_from: i32,
    body_q: i64,
    crown_q: i64,
}

impl PlantVoxels {
    pub fn of(plant: &Plant, kind: &PlantKind) -> Self {
        let envelope = kind.shape.envelope();
        let q = |mm: i64| (mm * Q).div_euclid(VOXEL_MM);
        let layer = |q: i64| q.div_euclid(Q) as i32;
        let radius = |mm: i32| if mm == 0 { 0 } else { q(i64::from(mm)) + 1 + MARGIN_Q };
        let crown_mm = i64::from(envelope.crown_min_y_mm) * place::MIN_PLANT_SCALE_PERCENT / 100;
        let body_q = radius(envelope.body_radius_mm);
        Self {
            at: plant.at,
            low: layer(plant.height + q(i64::from(envelope.min_y_mm)) - MARGIN_Q),
            high: layer(plant.height + q(i64::from(envelope.max_y_mm)) + 1 + MARGIN_Q),
            crown_from: layer(plant.height + q(crown_mm) - MARGIN_Q),
            body_q,
            crown_q: radius(envelope.crown_radius_mm).max(body_q),
        }
    }

    /// The chunks it may be in, the first and the last on each axis.
    pub fn chunks(&self) -> (ChunkPos, ChunkPos) {
        let along = |at: i64, by: i64| (at + by).div_euclid(Q) as i32;
        let r = self.crown_q;
        (
            VoxelPos::new(along(self.at[0], -r), self.low, along(self.at[1], -r)).chunk(),
            VoxelPos::new(along(self.at[0], r), self.high, along(self.at[1], r)).chunk(),
        )
    }

    /// Whether the plant may be drawn in `v`.
    fn holds(&self, v: VoxelPos) -> bool {
        if !(self.low..=self.high).contains(&v.y) {
            return false;
        }
        let radius = if v.y >= self.crown_from { self.crown_q } else { self.body_q };
        let off = |at: i64, voxel: i32| {
            let low = i64::from(voxel) * Q;
            (low - at).max(at - (low + Q)).max(0)
        };
        let (x, z) = (off(self.at[0], v.x), off(self.at[1], v.z));
        x * x + z * z <= radius * radius
    }
}

/// How many lamps the second glow of a plant is tried from.
const LAMPS_TRIED: usize = 4;

/// The lamps of `emitting`, each with the light it gives, that would light `voxel` the most were nothing between, the
/// most first; where there are fewer, the voxel itself, which gives none.
fn lamps_of<const N: usize>(voxel: VoxelPos, emitting: impl Iterator<Item = (VoxelPos, u8)>) -> [(VoxelPos, u8); N] {
    let mut lamps = [(i32::MIN, (voxel, 0)); N];
    for (at, gives) in emitting {
        let here = i32::from(gives) - steps(at, voxel);
        if let Some(place) = lamps.iter().position(|&(other, _)| here > other) {
            lamps[place..].rotate_right(1);
            lamps[place] = (here, (at, gives));
        }
    }
    lamps.map(|(_, lamp)| lamp)
}

/// What gives light in a volume. The first are kept, as to look for them goes through the whole of it, and is done twice a
/// plant; any more are looked for each time.
struct Lamps<'a, S: Store> {
    volume: &'a LightVolume<S>,
    table: &'a MorkBlockTable,
    kept: [(VoxelPos, u8); LAMPS_KEPT],
    count: usize,
}

const LAMPS_KEPT: usize = 64;

impl<'a, S: Store> Lamps<'a, S> {
    fn of(volume: &'a LightVolume<S>, table: &'a MorkBlockTable) -> Self {
        let mut kept = [(VoxelPos::new(0, 0, 0), 0); LAMPS_KEPT];
        let mut count = 0;
        for (place, lamp) in kept.iter_mut().zip(volume.emitting(table)) {
            *place = lamp;
            count += 1;
        }
        Self { volume, table, kept, count }
    }

    fn iter(&self) -> impl Iterator<Item = (VoxelPos, u8)> + '_ {
        let more = if self.count == LAMPS_KEPT { usize::MAX } else { 0 };
        self.kept[..self.count].iter().copied().chain(self.volume.emitting(self.table).skip(LAMPS_KEPT).take(more))
    }
}

/// The glows over the part of a plant in `volume`'s centre chunk, which is lit by `lamps`: one of the lamp that lights its
/// brightest voxel, and one of another for what that one's light does not reach as brightly.
fn glows_in<S: Store>(volume: &LightVolume<S>, lamps: &Lamps<S>, voxels: &PlantVoxels) -> Glows {
    let pos = volume.centre();
    let mut held = [(0u16, 0u8); VOLUME];
    let mut count = 0;
    for index in 0..VOLUME {
        let v = pos.voxel(index);
        if !voxels.holds(v) {
            continue;
        }
        let level = block(volume.light(volume.index_of(v).expect("of the centre chunk")));
        if level > 0 {
            held[count] = (index as u16, level);
            count += 1;
        }
    }
    let lit = held[..count].iter().map(|&(index, level)| (pos.voxel(usize::from(index)), level));
    let mut glows = Glows::default();
    let Some((brightest, _)) = lit.clone().max_by_key(|&(_, level)| level) else { return glows };
    let [first] = lamps_of(brightest, lamps.iter());
    let is_of_first = |v, level| i32::from(level) <= i32::from(first.1) - steps(v, first.0);
    if let Some(glow) = Glow::over(&lit.clone().filter(|&(v, level)| is_of_first(v, level)), &[first]) {
        glows.add(glow);
    }

    let rest = lit.filter(|&(v, level)| !is_of_first(v, level));
    if let Some((brightest, _)) = rest.clone().max_by_key(|&(_, level)| level) {
        let tried: [_; LAMPS_TRIED] = lamps_of(brightest, lamps.iter());
        if let Some(glow) = Glow::over(&rest, &tried) {
            glows.add(glow);
        }
    }
    glows
}

/// Finds the glows of `volume`'s centre chunk, which is lit, for the plants `planted` says of a chunk column, felled ones
/// among them: what of a chunk is meshed again does not hang on them. `None` where `planted` does not know a column.
pub fn chunk_glows<S: Store>(
    volume: &LightVolume<S>,
    table: &MorkBlockTable,
    rules: &PlantRules,
    planted: impl Fn(ColumnPos) -> Option<ColumnPlants>,
) -> Option<ChunkGlows> {
    let mut glows = [[0; GLOWS]; CHUNK_GLOWS];
    let pos = volume.centre();
    let level = |index| block(volume.light(volume.index_of(pos.voxel(index)).expect("of the centre chunk")));
    if (0..VOLUME).all(|index| level(index) == 0) {
        return Some(glows);
    }
    let lamps = Lamps::of(volume, table);
    let own = ColumnPos::new(pos.x, pos.z);
    for column in glow_columns(own) {
        for (id, plant) in planted(column)?.iter(column) {
            let Some(index) = glow_index(own, id) else { continue };
            let voxels = PlantVoxels::of(&plant, rules.kind(plant.kind));
            let (first, last) = voxels.chunks();
            let within = |at: i32, first: i32, last: i32| (first..=last).contains(&at);
            if within(pos.x, first.x, last.x) && within(pos.y, first.y, last.y) && within(pos.z, first.z, last.z) {
                let found = glows_in(volume, &lamps, &voxels);
                glows[index] = found.0.map(|glow| glow.map_or(0, |glow| glow.pack(pos)));
            }
        }
    }
    Some(glows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Toughness;
    use crate::content::tests_support::{test_block, test_shared};
    use crate::world::block::{AIR, MorkBlockId};
    use crate::world::light::{NEIGHBOUR_COLUMNS, NEIGHBOURS, neighbour_offset};

    const KIND: PlantKind = PlantKind {
        shape: PlantShape::PineTall,
        radius_mm: 400,
        height_mm: 11_000,
        tree: true,
        toughness: Toughness { threshold: 0, durability: 1 },
    };

    /// The tallest and widest tree, its foot in the middle of the chunk column (0, 0), five voxels up.
    const TREE: Plant = Plant { at: [8 * Q, 8 * Q], height: 5 * Q, steep: 0, kind: 0, large: true, look: 0 };

    /// The chunk at `pos` and those round it in the open air, lit by a lamp at each of `lamps`.
    fn lit(table: &MorkBlockTable, lamp: MorkBlockId, pos: ChunkPos, lamps: &[VoxelPos]) -> LightVolume {
        let mut volume = LightVolume::new();
        volume.begin(pos, [&[0; 256]; NEIGHBOUR_COLUMNS]);
        for n in 0..NEIGHBOURS {
            let [dx, dy, dz] = neighbour_offset(n);
            let chunk = ChunkPos::new(pos.x + dx, pos.y + dy, pos.z + dz);
            volume.lay(n, (0..VOLUME).map(|i| if lamps.contains(&chunk.voxel(i)) { lamp } else { AIR }), table);
        }
        volume.flood(table);
        volume
    }

    /// What `TREE` is drawn by among `lamps`, joined as the client's core joins it, and the most it is over the sim's
    /// light in any voxel it may be in. It is under it in none.
    fn drawn(lamps: &[VoxelPos]) -> (Glows, u8) {
        let (table, lamp) = (test_shared().table(), test_block("lamp"));
        let voxels = PlantVoxels::of(&TREE, &KIND);
        let (first, last) = voxels.chunks();
        let mut lights = Vec::new();
        let mut joined = Glows::default();
        for (x, y, z) in spanned(first, last) {
            let pos = ChunkPos::new(x, y, z);
            let volume = lit(&table, lamp, pos, lamps);
            let own = (0..VOLUME).map(|i| pos.voxel(i)).filter(|&v| voxels.holds(v));
            lights.extend(own.map(|v| (v, block(volume.light(volume.index_of(v).expect("of the centre"))))));
            for glow in glows_in(&volume, &Lamps::of(&volume, &table), &voxels).0.into_iter().flatten() {
                assert_eq!(Glow::unpack(pos, glow.pack(pos)), Some(glow), "a word holds it whole");
                joined.add(glow);
            }
        }
        let mut most = 0;
        for (v, level) in lights {
            let shown = joined.level(v);
            assert!(shown >= level, "{v:?} is drawn at {shown}, under the sim's {level}, among {lamps:?}");
            most = most.max(shown - level);
        }
        (joined, most)
    }

    fn spanned(first: ChunkPos, last: ChunkPos) -> impl Iterator<Item = (i32, i32, i32)> {
        (first.y..=last.y)
            .flat_map(move |y| (first.z..=last.z).flat_map(move |z| (first.x..=last.x).map(move |x| (x, y, z))))
    }

    #[test]
    fn no_plant_is_drawn_under_the_light_of_lamps_about_it() {
        let v = VoxelPos::new;
        assert_eq!(drawn(&[]), (Glows::default(), 0));
        let (west, east, crown) = (v(1, 6, 8), v(15, 6, 8), v(8, 22, 14));
        // One lamp beside it, two on either side, one at its crown, and one at its foot and one at its crown: in the
        // open their light is drawn as it is.
        for lamps in [&[west][..], &[west, east], &[crown], &[west, crown]] {
            assert_eq!(drawn(lamps).1, 0, "{lamps:?}");
        }
        // More lamps are drawn as part of those two's light: never under it, and at the worst voxel this many levels
        // over it, of the 14 a lamp gives.
        let more = [drawn(&[west, east, crown]).1, drawn(&[west, east, crown, v(8, 16, 1)]).1];
        assert_eq!(more, [10, 14]);
    }

    /// Those past what is kept are found too, and none twice.
    #[test]
    fn every_lamp_of_a_volume_is_looked_at() {
        let (table, lamp) = (test_shared().table(), test_block("lamp"));
        for count in [0, 1, LAMPS_KEPT - 1, LAMPS_KEPT, LAMPS_KEPT + 1, 3 * LAMPS_KEPT] {
            let pos = ChunkPos::new(0, 0, 0);
            let wanted: Vec<_> = (0..count).map(|i| pos.voxel(7 * i)).collect();
            let volume = lit(&table, lamp, pos, &wanted);
            let found: Vec<_> = Lamps::of(&volume, &table).iter().map(|(at, _)| at).collect();
            assert_eq!(found.len(), count);
            assert!(wanted.iter().all(|at| found.contains(at)), "{count}");
        }
    }

    #[test]
    fn a_chunk_has_a_glow_for_every_plant_that_can_reach_it() {
        for column in [ColumnPos::new(0, 0), ColumnPos::new(-3, 5)] {
            let mut taken = [false; CHUNK_GLOWS];
            for owner in glow_columns(column) {
                for id in (0..super::super::CELLS_PER_COLUMN as u8).map(|cell| PlantId::new(owner, cell)) {
                    let index = glow_index(column, id);
                    if let Some(index) = index {
                        assert!(!std::mem::replace(&mut taken[index], true), "{id:?} has a glow of its own");
                    }
                    // The widest plant, at each corner of its cell.
                    let [x, z] = id.world_cell().map(|cell| cell * CELL * Q);
                    for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let edge = CELL * Q - 1;
                        let (first, last) =
                            PlantVoxels::of(&Plant { at: [x + dx * edge, z + dz * edge], ..TREE }, &KIND).chunks();
                        let reaches = (first.x..=last.x).contains(&column.x) && (first.z..=last.z).contains(&column.z);
                        assert!(!reaches || index.is_some(), "{id:?} reaches {column:?} and has no glow there");
                    }
                }
            }
            assert_eq!(taken, [true; CHUNK_GLOWS], "and none is spare");
        }
    }
}
