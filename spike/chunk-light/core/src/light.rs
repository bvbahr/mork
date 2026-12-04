//! Voxel light in two channels, each 0..=15 and one less per step through non-opaque voxels:
//!
//! - block light, flooding from emitters;
//! - sky light, full (15) in every voxel above its column's sky height and flooding from there,
//!   so it reaches under overhangs and through windows, and fades within 15 voxels.
//!
//! Light at a voxel is therefore the brightest source minus the path length to it, a pure
//! function of the blocks within 15 voxels and the column heights. That keeps relighting local:
//! an edit far above changes only column heights, and the column summary carries them.
//!
//! Loaded chunks are lit as one region. Across an unloaded neighbour, block light is 0, and sky
//! light is 15 above that column's height and 0 below, so a chunk on the edge of the interest
//! volume is lit as it will be once its neighbours load, except under cover.
//!
//! Edits relight with the usual two queues: remove the light that may have come through the
//! changed voxels, then flood back from what remains and from the sources.

use std::collections::VecDeque;

use crate::blocks::{MAX_LIGHT, emission};
use crate::coords::{AREA, EDGE, SHIFT, VOLUME, column_index, column_of, local_index};
use crate::world::{NONE, World};

/// Work queues of the flood, allocated with the world.
pub(crate) struct Flood {
    add: VecDeque<u64>,
    remove: VecDeque<u64>,
    reseed: Vec<u64>,
    /// Voxels an edit changed; the caller fills it, `relight` drains it.
    pub(crate) changed: Vec<u64>,
    /// The longest any queue grew: what a frozen pool would have to hold.
    pub high_water: usize,
}

impl Flood {
    pub(crate) fn new(chunk_capacity: usize) -> Self {
        // A guess that the bench's high-water mark checks; growth past it allocates.
        let capacity = (chunk_capacity * VOLUME / 8).max(1 << 16);
        Self {
            add: VecDeque::with_capacity(capacity),
            remove: VecDeque::with_capacity(capacity / 4),
            reseed: Vec::with_capacity(capacity / 4),
            changed: Vec::with_capacity(1 << 14),
            high_water: 0,
        }
    }

    pub(crate) fn capacity_bytes(&self) -> usize {
        (self.add.capacity() + self.remove.capacity() + self.reseed.capacity() + self.changed.capacity()) * 8
    }

    pub(crate) const fn entry(slot: u32, index: usize) -> u64 {
        (slot as u64) << 32 | index as u64
    }

    const fn with_level(slot: u32, index: usize, level: u8) -> u64 {
        Self::entry(slot, index) | (level as u64) << 24
    }

    const fn slot(entry: u64) -> u32 {
        (entry >> 32) as u32
    }

    const fn index(entry: u64) -> usize {
        (entry & 0xff_ffff) as usize
    }

    const fn level(entry: u64) -> u8 {
        (entry >> 24) as u8
    }

    fn note_depth(&mut self) {
        self.high_water = self.high_water.max(self.add.len()).max(self.remove.len());
    }
}

/// The voxel on face `dir` of a chunk at face coordinates (`a`, `b`), and the voxel facing it in
/// the neighbour across that face.
fn face_pair(dir: usize, a: usize, b: usize) -> (usize, usize) {
    let last = EDGE - 1;
    match dir {
        0 => (local_index(0, a, b), local_index(last, a, b)),
        1 => (local_index(last, a, b), local_index(0, a, b)),
        2 => (local_index(a, 0, b), local_index(a, last, b)),
        3 => (local_index(a, last, b), local_index(a, 0, b)),
        4 => (local_index(a, b, 0), local_index(a, b, last)),
        _ => (local_index(a, b, last), local_index(a, b, 0)),
    }
}

const HORIZONTAL: [usize; 4] = [0, 1, 4, 5];

impl World {
    #[inline]
    pub(crate) fn get<const SKY: bool>(&self, s: u32, i: usize) -> u8 {
        let l = self.chunks[s as usize].light[i];
        if SKY { l >> 4 } else { l & 15 }
    }

    #[inline]
    fn put<const SKY: bool>(&mut self, s: u32, i: usize, level: u8) {
        let l = &mut self.chunks[s as usize].light[i];
        *l = if SKY { (*l & 0x0f) | level << 4 } else { (*l & 0xf0) | level };
        self.mark_dirty(s, i);
    }

    #[inline]
    fn opaque(&self, s: u32, i: usize) -> bool {
        self.chunks[s as usize].blocks.is_opaque(i)
    }

    /// The voxel one step along `dir`, if its chunk is loaded.
    #[inline]
    pub(crate) fn step(&self, s: u32, i: usize, dir: usize) -> Option<(u32, usize)> {
        let last = EDGE - 1;
        let inside = match dir {
            0 => (i & last != 0).then(|| i - 1),
            1 => (i & last != last).then(|| i + 1),
            2 => (i >= AREA).then(|| i - AREA),
            3 => (i < VOLUME - AREA).then(|| i + AREA),
            4 => ((i >> SHIFT) & last != 0).then(|| i - EDGE),
            _ => ((i >> SHIFT) & last != last).then(|| i + EDGE),
        };
        if let Some(i) = inside {
            return Some((s, i));
        }
        let n = self.chunks[s as usize].neighbours[dir];
        if n == NONE {
            return None;
        }
        let across = match dir {
            0 => i + last,
            1 => i - last,
            2 => i + VOLUME - AREA,
            3 => i - (VOLUME - AREA),
            4 => i + AREA - EDGE,
            _ => i - (AREA - EDGE),
        };
        Some((n, across))
    }

    fn y_of(&self, s: u32, i: usize) -> i32 {
        self.chunks[s as usize].pos.min_y() + (i >> (2 * SHIFT)) as i32
    }

    /// Full sky above the column's height.
    fn sky_source(&self, s: u32, i: usize) -> u8 {
        let chunk = &self.chunks[s as usize];
        let height = self.columns[chunk.column() as usize].heights[column_of(i)];
        if !chunk.blocks.is_opaque(i) && self.y_of(s, i) > height { MAX_LIGHT } else { 0 }
    }

    /// Sky light flowing in sideways from unloaded neighbours: 15 above their column's height.
    /// Vertical neighbours never add anything a voxel's own source does not.
    fn sky_inflow(&self, s: u32, i: usize) -> u8 {
        let chunk = &self.chunks[s as usize];
        if chunk.blocks.is_opaque(i) {
            return 0;
        }
        let (x, z) = (i & (EDGE - 1), (i >> SHIFT) & (EDGE - 1));
        let y = self.y_of(s, i);
        for dir in HORIZONTAL {
            if chunk.neighbours[dir] != NONE {
                continue;
            }
            let outside = match dir {
                0 if x == 0 => column_index(EDGE - 1, z),
                1 if x == EDGE - 1 => column_index(0, z),
                4 if z == 0 => column_index(x, EDGE - 1),
                5 if z == EDGE - 1 => column_index(x, 0),
                _ => continue,
            };
            if y > self.columns[chunk.columns[dir] as usize].heights[outside] {
                return MAX_LIGHT - 1;
            }
        }
        0
    }

    fn seed_value<const SKY: bool>(&self, s: u32, i: usize) -> u8 {
        if SKY {
            self.sky_source(s, i).max(self.sky_inflow(s, i))
        } else if self.opaque(s, i) {
            0
        } else {
            emission(self.chunks[s as usize].blocks.get(i))
        }
    }

    /// Floods the add queue outward, raising every voxel to one less than its brightest neighbour.
    fn propagate<const SKY: bool>(&mut self) -> u32 {
        let mut writes = 0;
        while let Some(e) = self.flood.add.pop_front() {
            let (s, i) = (Flood::slot(e), Flood::index(e));
            let level = self.get::<SKY>(s, i);
            if level <= 1 {
                continue;
            }
            for dir in 0..6 {
                let Some((ns, ni)) = self.step(s, i, dir) else { continue };
                if !self.opaque(ns, ni) && self.get::<SKY>(ns, ni) + 1 < level {
                    self.put::<SKY>(ns, ni, level - 1);
                    self.flood.add.push_back(Flood::entry(ns, ni));
                    writes += 1;
                }
            }
            self.flood.note_depth();
        }
        writes
    }

    /// Relights one channel after the voxels in `flood.changed` changed their blocks or their
    /// sky source; drains `changed`. Returns the light writes.
    pub(crate) fn relight<const SKY: bool>(&mut self) -> u32 {
        let mut writes = 0;
        let changed = std::mem::take(&mut self.flood.changed);
        for &e in &changed {
            let (s, i) = (Flood::slot(e), Flood::index(e));
            let old = self.get::<SKY>(s, i);
            if old > 0 {
                self.put::<SKY>(s, i, 0);
                self.flood.remove.push_back(Flood::with_level(s, i, old));
            }
            self.flood.reseed.push(e);
            // A voxel that opened up fills from its neighbours.
            for dir in 0..6 {
                if let Some((ns, ni)) = self.step(s, i, dir)
                    && self.get::<SKY>(ns, ni) > 0
                {
                    self.flood.add.push_back(Flood::entry(ns, ni));
                }
            }
        }
        self.flood.changed = changed;
        self.flood.changed.clear();

        while let Some(e) = self.flood.remove.pop_front() {
            let (s, i, level) = (Flood::slot(e), Flood::index(e), Flood::level(e));
            for dir in 0..6 {
                let Some((ns, ni)) = self.step(s, i, dir) else { continue };
                let neighbour = self.get::<SKY>(ns, ni);
                if neighbour == 0 {
                    continue;
                }
                if neighbour < level {
                    // May have come through the removed voxel: remove it too, and reseed it if it
                    // is a source itself.
                    self.put::<SKY>(ns, ni, 0);
                    self.flood.remove.push_back(Flood::with_level(ns, ni, neighbour));
                    self.flood.reseed.push(Flood::entry(ns, ni));
                    writes += 1;
                } else {
                    // Lit from elsewhere: flood back from it.
                    self.flood.add.push_back(Flood::entry(ns, ni));
                }
            }
            self.flood.note_depth();
        }

        let reseed = std::mem::take(&mut self.flood.reseed);
        for &e in &reseed {
            let (s, i) = (Flood::slot(e), Flood::index(e));
            let value = self.seed_value::<SKY>(s, i);
            if value > self.get::<SKY>(s, i) {
                self.put::<SKY>(s, i, value);
                self.flood.add.push_back(e);
                writes += 1;
            }
        }
        self.flood.reseed = reseed;
        self.flood.reseed.clear();

        writes + self.propagate::<SKY>()
    }

    /// Sets a chunk's own sources and queues the ones that can flood elsewhere. Sky: every voxel
    /// above its column's height, queued only where a side column is higher (elsewhere it meets
    /// only other sources and the opaque top); plus inflow from unloaded sides.
    fn seed_chunk<const SKY: bool>(&mut self, s: u32) {
        if !SKY {
            if !self.chunks[s as usize].blocks.has_emitters() {
                return;
            }
            for i in 0..VOLUME {
                let value = self.seed_value::<false>(s, i);
                if value > 0 {
                    self.put::<false>(s, i, value);
                    self.flood.add.push_back(Flood::entry(s, i));
                }
            }
            return;
        }
        let chunk = &self.chunks[s as usize];
        let y0 = chunk.pos.min_y();
        let columns = chunk.columns;
        for z in 0..EDGE {
            for x in 0..EDGE {
                let ci = column_index(x, z);
                let height = |dir: usize, ox: usize, oz: usize| self.columns[columns[dir] as usize].heights[column_index(ox, oz)];
                let own = height(2, x, z);
                let start = (own.saturating_add(1).saturating_sub(y0)).clamp(0, EDGE as i32) as usize;
                if start == EDGE {
                    continue;
                }
                let last = EDGE - 1;
                let side = [
                    if x > 0 { height(2, x - 1, z) } else { height(0, last, z) },
                    if x < last { height(2, x + 1, z) } else { height(1, 0, z) },
                    if z > 0 { height(2, x, z - 1) } else { height(4, x, last) },
                    if z < last { height(2, x, z + 1) } else { height(5, x, 0) },
                ]
                .into_iter()
                .max()
                .unwrap_or(i32::MIN);
                for y in start..EDGE {
                    let i = ci | y << (2 * SHIFT);
                    if self.opaque(s, i) {
                        continue;
                    }
                    self.put::<true>(s, i, MAX_LIGHT);
                    if y0 + y as i32 <= side {
                        self.flood.add.push_back(Flood::entry(s, i));
                    }
                }
            }
        }
        for dir in HORIZONTAL {
            if self.chunks[s as usize].neighbours[dir] != NONE {
                continue;
            }
            for a in 0..EDGE {
                for b in 0..EDGE {
                    let (i, _) = face_pair(dir, a, b);
                    let value = self.sky_inflow(s, i);
                    if value > self.get::<true>(s, i) {
                        self.put::<true>(s, i, value);
                        self.flood.add.push_back(Flood::entry(s, i));
                    }
                }
            }
        }
    }

    /// Lights a chunk that just loaded: its own sources, the light its loaded neighbours shine
    /// in, then the flood, which also raises the neighbours where the chunk lights them.
    pub fn light_new_chunk(&mut self, s: u32) -> u32 {
        self.light_new_chunk_channel::<true>(s) + self.light_new_chunk_channel::<false>(s)
    }

    fn light_new_chunk_channel<const SKY: bool>(&mut self, s: u32) -> u32 {
        self.seed_chunk::<SKY>(s);
        for dir in 0..6 {
            let n = self.chunks[s as usize].neighbours[dir];
            if n == NONE {
                continue;
            }
            for a in 0..EDGE {
                for b in 0..EDGE {
                    let (i, j) = face_pair(dir, a, b);
                    let level = self.get::<SKY>(n, j);
                    if level > 1 && !self.opaque(s, i) && self.get::<SKY>(s, i) + 1 < level {
                        self.put::<SKY>(s, i, level - 1);
                        self.flood.add.push_back(Flood::entry(s, i));
                    }
                }
            }
        }
        self.propagate::<SKY>()
    }

    /// Recomputes the light of every loaded chunk from nothing: the reference that incremental
    /// relighting must match, and the cost of lighting a region at once.
    pub fn relight_all(&mut self) {
        for s in self.loaded_slots() {
            self.chunks[s as usize].light.fill(0);
        }
        for s in self.loaded_slots() {
            self.seed_chunk::<true>(s);
        }
        self.propagate::<true>();
        for s in self.loaded_slots() {
            self.seed_chunk::<false>(s);
        }
        self.propagate::<false>();
    }

    /// The longest a flood queue grew so far.
    pub fn flood_high_water(&self) -> usize {
        self.flood.high_water
    }
}
