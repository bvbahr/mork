//! Light (D-DN5S2O3ILYK6OQWP): two channels of `0..=MAX_LIGHT`. Sky light is full in every open
//! voxel above its column's top and spreads from there; block light starts at emitting blocks.
//! Both fall by one for each open voxel they cross, and stop at opaque ones.
//!
//! So the light of a voxel is a function of the blocks within `MAX_LIGHT` voxels of it and of the
//! column tops there, and nothing else: no light is carried from chunk to chunk, a chunk is lit
//! from its neighbourhood alone, any time, in any order, and gets the same light however its
//! neighbours came. A `LightVolume` lights one chunk's neighbourhood, and is the sim's light model:
//! the mesh and the server's perception read the same values.

use super::block::{AIR, BlockId, MorkBlockTable};
use super::coords::{AREA, ChunkPos, EDGE, MIN_Y, SHIFT, VOLUME, VoxelPos, column_index, local_xyz};

/// The brightest a light level gets; a level falls by one for each voxel it travels.
pub const MAX_LIGHT: u8 = 15;

/// Both channels of one voxel: sky light in the high nibble, block light in the low one.
pub type Light = u8;

pub const fn sky(light: Light) -> u8 {
    light >> 4
}

pub const fn block(light: Light) -> u8 {
    light & 0x0f
}

/// The topmost opaque voxel of each voxel column of a chunk column, by `column_index`: sky light
/// is full above it. `NO_TOP` where a column has no opaque voxel in the world.
pub type ColumnTops = [i32; AREA];
pub const NO_TOP: i32 = MIN_Y - 1;

/// How lit voxel light `light` is under a sky at `sky_level`: the brighter channel, sky scaled by
/// the sky's own level and rounded down, so that a picture drawing the same scale unrounded is
/// never darker than this.
pub fn perceived(light: Light, sky_level: u8) -> u8 {
    let scaled = u16::from(sky(light)) * u16::from(sky_level) / u16::from(MAX_LIGHT);
    u8::try_from(scaled).expect("at most MAX_LIGHT").max(block(light))
}

/// The voxels lit around a chunk: the chunk and its 26 neighbours. A voxel's light depends on
/// blocks `MAX_LIGHT` away, and a mesh reads the light one voxel outside its chunk, so a
/// neighbourhood one chunk wide on each side holds all that a chunk's mesh depends on.
pub const SIDE: usize = 3 * EDGE;
const SIDE_AREA: usize = SIDE * SIDE;
const SIDE_VOLUME: usize = SIDE_AREA * SIDE;
/// Where the centre chunk starts inside the volume, on each axis.
pub const CENTRE: usize = EDGE;
const _: () = assert!(CENTRE > MAX_LIGHT as usize, "the shell's light depends on MAX_LIGHT voxels around it");

/// The chunks of a neighbourhood, by their offset from its centre on each axis, x fastest, then z,
/// then y, as voxels are ordered.
pub const NEIGHBOURS: usize = 27;
/// The chunk columns of a neighbourhood, x fastest.
pub const NEIGHBOUR_COLUMNS: usize = 9;

pub const fn neighbour(dx: i32, dy: i32, dz: i32) -> usize {
    ((dx + 1) + 3 * ((dz + 1) + 3 * (dy + 1))) as usize
}

/// The offset from the centre of neighbour `n`.
pub const fn neighbour_offset(n: usize) -> [i32; 3] {
    [(n % 3) as i32 - 1, (n / 9) as i32 - 1, (n / 3 % 3) as i32 - 1]
}

pub const fn neighbour_column(dx: i32, dz: i32) -> usize {
    ((dx + 1) + 3 * (dz + 1)) as usize
}

/// The offset from the centre of neighbour column `c`.
pub const fn neighbour_column_offset(c: usize) -> [i32; 2] {
    [(c % 3) as i32 - 1, (c / 3) as i32 - 1]
}

/// A voxel's index in the volume, from its coordinates in it.
pub const fn volume_index(x: usize, y: usize, z: usize) -> usize {
    x + SIDE * (z + SIDE * y)
}

/// One chunk's neighbourhood, lit. Its buffers are made once and reused, so lighting a chunk
/// allocates nothing.
pub struct LightVolume {
    centre: ChunkPos,
    ids: Vec<BlockId>,
    opaque: Vec<bool>,
    light: Vec<Light>,
    /// Column tops by `x + SIDE * z`.
    tops: Vec<i32>,
    /// The voxels a flood is spreading from, and the ones it reaches next; a voxel is in at most
    /// one wave of a channel, as it is reached at its brightest.
    wave: Vec<u32>,
    next: Vec<u32>,
    /// The open emitting voxels, sorted by emission, brightest last.
    emitters: Vec<u32>,
}

impl Default for LightVolume {
    fn default() -> Self {
        Self::new()
    }
}

impl LightVolume {
    pub fn new() -> Self {
        Self {
            centre: ChunkPos::new(0, 0, 0),
            ids: vec![AIR; SIDE_VOLUME],
            opaque: vec![false; SIDE_VOLUME],
            light: vec![0; SIDE_VOLUME],
            tops: vec![NO_TOP; SIDE_AREA],
            wave: Vec::with_capacity(SIDE_VOLUME),
            next: Vec::with_capacity(SIDE_VOLUME),
            emitters: Vec::with_capacity(SIDE_VOLUME),
        }
    }

    pub fn centre(&self) -> ChunkPos {
        self.centre
    }

    /// Starts the neighbourhood of `centre` from its column tops, by `neighbour_column`. Until a
    /// chunk is laid in, its voxels are what the tops make of them: open air above the top, and
    /// below it an opaque voxel of no block, through which no light passes and no face is seen.
    pub fn begin(&mut self, centre: ChunkPos, tops: [&ColumnTops; NEIGHBOUR_COLUMNS]) {
        self.centre = centre;
        for z in 0..SIDE {
            for x in 0..SIDE {
                let column = neighbour_column((x / EDGE) as i32 - 1, (z / EDGE) as i32 - 1);
                self.tops[x + SIDE * z] = tops[column][column_index(x % EDGE, z % EDGE)];
            }
        }
        let y0 = self.min_y();
        for y in 0..SIDE {
            for z in 0..SIDE {
                let row = volume_index(0, y, z);
                for x in 0..SIDE {
                    self.ids[row + x] = AIR;
                    self.opaque[row + x] = y0 + y as i32 <= self.tops[x + SIDE * z];
                }
            }
        }
    }

    /// Lays neighbour `n`'s blocks in, in voxel order.
    pub fn lay(&mut self, n: usize, blocks: impl Iterator<Item = BlockId>, table: &MorkBlockTable) {
        let [dx, dy, dz] = neighbour_offset(n).map(|d| (d + 1) as usize * EDGE);
        for (i, id) in blocks.take(VOLUME).enumerate() {
            let (x, y, z) = local_xyz(i);
            let v = volume_index(dx + x, dy + y, dz + z);
            self.ids[v] = id;
            self.opaque[v] = table.opaque(id);
        }
    }

    /// The lowest voxel y of the volume.
    fn min_y(&self) -> i32 {
        (self.centre.y - 1) << SHIFT
    }

    pub fn id(&self, v: usize) -> BlockId {
        self.ids[v]
    }

    pub fn opaque(&self, v: usize) -> bool {
        self.opaque[v]
    }

    pub fn light(&self, v: usize) -> Light {
        self.light[v]
    }

    /// The volume index of world voxel `v`, if it lies in the volume.
    pub fn index_of(&self, v: VoxelPos) -> Option<usize> {
        let low = |c: i32| (c - 1) << SHIFT;
        let (x, y, z) = (v.x - low(self.centre.x), v.y - low(self.centre.y), v.z - low(self.centre.z));
        let inside = |c: i32| (0..SIDE as i32).contains(&c);
        (inside(x) && inside(y) && inside(z)).then(|| volume_index(x as usize, y as usize, z as usize))
    }

    /// Lights the volume as laid. Exact within `MAX_LIGHT` voxels of its faces' insides, which
    /// holds the centre chunk and its shell: a path of light to them never leaves the volume.
    pub fn flood(&mut self, table: &MorkBlockTable) {
        self.light.fill(0);
        self.flood_sky();
        self.flood_blocks(table);
    }

    /// Every open voxel above its column's top is full. Only those beside a voxel that is not can
    /// spread anything: below the top's own height, or with a lower neighbour column beside them.
    fn flood_sky(&mut self) {
        self.wave.clear();
        let y0 = self.min_y();
        for z in 0..SIDE {
            for x in 0..SIDE {
                let top = self.tops[x + SIDE * z];
                let side = [
                    x.checked_sub(1).map(|x| (x, z)),
                    (x + 1 < SIDE).then_some((x + 1, z)),
                    z.checked_sub(1).map(|z| (x, z)),
                    (z + 1 < SIDE).then_some((x, z + 1)),
                ]
                .into_iter()
                .flatten()
                .map(|(x, z)| self.tops[x + SIDE * z])
                .max()
                .unwrap_or(top);
                let first = (top + 1 - y0).clamp(0, SIDE as i32) as usize;
                for y in first..SIDE {
                    let v = volume_index(x, y, z);
                    if self.opaque[v] {
                        continue;
                    }
                    self.light[v] = MAX_LIGHT << 4;
                    let height = y0 + y as i32;
                    if height == top + 1 || height <= side {
                        self.wave.push(v as u32);
                    }
                }
            }
        }
        for level in (2..=MAX_LIGHT).rev() {
            self.spread::<true>(level);
        }
    }

    fn flood_blocks(&mut self, table: &MorkBlockTable) {
        self.emitters.clear();
        for (v, &id) in self.ids.iter().enumerate() {
            if !self.opaque[v] && table.emission(id) > 0 {
                self.emitters.push(v as u32);
            }
        }
        let ids = &self.ids;
        self.emitters.sort_unstable_by_key(|&v| table.emission(ids[v as usize]));
        self.wave.clear();
        for level in (1..=MAX_LIGHT).rev() {
            while let Some(&v) = self.emitters.last() {
                if table.emission(self.ids[v as usize]) != level {
                    break;
                }
                self.emitters.pop();
                if block(self.light[v as usize]) < level {
                    self.light[v as usize] = (self.light[v as usize] & 0xf0) | level;
                    self.wave.push(v);
                }
            }
            if level > 1 {
                self.spread::<false>(level);
            }
        }
    }

    /// Spreads the wave at `level` one voxel, and makes what it reached the next wave.
    fn spread<const SKY: bool>(&mut self, level: u8) {
        let get = |light: Light| if SKY { sky(light) } else { block(light) };
        let reached = level - 1;
        self.next.clear();
        for &v in &self.wave {
            let v = v as usize;
            let (x, rest) = (v % SIDE, v / SIDE);
            let (z, y) = (rest % SIDE, rest / SIDE);
            let steps = [
                (x > 0).then(|| v - 1),
                (x + 1 < SIDE).then(|| v + 1),
                (y > 0).then(|| v - SIDE_AREA),
                (y + 1 < SIDE).then(|| v + SIDE_AREA),
                (z > 0).then(|| v - SIDE),
                (z + 1 < SIDE).then(|| v + SIDE),
            ];
            for n in steps.into_iter().flatten() {
                if self.opaque[n] || get(self.light[n]) >= reached {
                    continue;
                }
                self.light[n] =
                    if SKY { (self.light[n] & 0x0f) | reached << 4 } else { (self.light[n] & 0xf0) | reached };
                self.next.push(n as u32);
            }
        }
        std::mem::swap(&mut self.wave, &mut self.next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::block::{GLASS, LAMP, MorkBlockLight, STONE};

    fn table() -> MorkBlockTable {
        let mut table = MorkBlockTable::default();
        table.blocks[usize::from(STONE)] = MorkBlockLight { opaque: true, emission: 0 };
        table.blocks[usize::from(LAMP)] = MorkBlockLight { opaque: false, emission: 14 };
        table
    }

    /// The light at `v` by its definition: the brightest of every source less the shortest open
    /// path from it, found by a search that knows nothing of waves or seeding shortcuts.
    fn reference(volume: &LightVolume, table: &MorkBlockTable, v: usize) -> Light {
        if volume.opaque(v) {
            return 0;
        }
        let mut distance = vec![u32::MAX; SIDE_VOLUME];
        let mut queue = std::collections::VecDeque::from([v]);
        distance[v] = 0;
        let (mut sky_level, mut block_level) = (0u8, 0u8);
        let y0 = volume.min_y();
        while let Some(at) = queue.pop_front() {
            let d = distance[at];
            if d >= u32::from(MAX_LIGHT) {
                continue;
            }
            let (x, y, z) = (at % SIDE, at / SIDE_AREA, at / SIDE % SIDE);
            if y0 + y as i32 > volume.tops[x + SIDE * z] {
                sky_level = sky_level.max(MAX_LIGHT - d as u8);
            }
            block_level = block_level.max(table.emission(volume.id(at)).saturating_sub(d as u8));
            for (axis, size) in [(x, 1), (y, SIDE_AREA), (z, SIDE)] {
                for n in [(axis > 0).then(|| at - size), (axis + 1 < SIDE).then(|| at + size)].into_iter().flatten() {
                    if !volume.opaque(n) && distance[n] == u32::MAX {
                        distance[n] = d + 1;
                        queue.push_back(n);
                    }
                }
            }
        }
        sky_level << 4 | block_level
    }

    #[test]
    fn the_flood_is_the_light_of_the_nearest_sources() {
        let table = table();
        let mut tops = [0; AREA];
        for (c, top) in tops.iter_mut().enumerate() {
            *top = 8 + (c % 5) as i32;
        }
        // Over the centre a roof above the volume, but for one open shaft.
        let mut cave = [40; AREA];
        cave[3] = NO_TOP;
        let mut volume = LightVolume::new();
        let columns = std::array::from_fn(|c| if c == 4 { &cave } else { &tops });
        volume.begin(ChunkPos::new(0, 1, 0), columns);
        // The centre chunk: stone with a pocket of air holding a lamp, and a glass pane.
        let blocks = (0..VOLUME).map(|i| {
            let (x, y, z) = local_xyz(i);
            match (x, y, z) {
                (4..=9, 2..=7, 4..=9) if (x, y, z) == (6, 3, 6) => LAMP,
                (4..=9, 2..=7, 4..=9) => AIR,
                (_, 12.., _) => GLASS,
                _ => STONE,
            }
        });
        volume.lay(neighbour(0, 0, 0), blocks, &table);
        volume.flood(&table);
        // The centre and its shell, sampled: the reference search is slow.
        let inner = (EDGE - 1..=2 * EDGE).step_by(2);
        for y in inner.clone() {
            for z in inner.clone() {
                for x in inner.clone() {
                    let v = volume_index(x, y, z);
                    assert_eq!(volume.light(v), reference(&volume, &table, v), "at {x} {y} {z}");
                }
            }
        }
        assert_eq!(block(volume.light(volume_index(EDGE + 6, EDGE + 3, EDGE + 6))), 14);
    }

    #[test]
    fn perception_rounds_the_sky_down_and_takes_the_brighter_channel() {
        assert_eq!(perceived(15 << 4, 15), 15);
        assert_eq!(perceived(15 << 4 | 3, 4), 4);
        assert_eq!(perceived(7 << 4 | 3, 4), 3, "7 * 4 / 15 rounds down to 1");
        assert_eq!(perceived(0, 15), 0);
    }

    #[test]
    fn neighbours_are_numbered_as_voxels_are() {
        for n in 0..NEIGHBOURS {
            let [dx, dy, dz] = neighbour_offset(n);
            assert_eq!(neighbour(dx, dy, dz), n);
        }
        assert_eq!(neighbour(0, 0, 0), 13);
        for c in 0..NEIGHBOUR_COLUMNS {
            let [dx, dz] = neighbour_column_offset(c);
            assert_eq!(neighbour_column(dx, dz), c);
        }
        assert_eq!(neighbour_column(0, 0), 4);
    }
}
