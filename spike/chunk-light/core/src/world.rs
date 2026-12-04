//! The chunk store: fixed pools of chunk slots and column summaries, sized at creation
//! (D-PSG42SGCEEZ762OS), with each chunk's face neighbours linked so the light flood crosses
//! chunk borders without a lookup.
//!
//! A world plays one of two roles. The authority (the server) owns every edit and keeps each
//! column's sky height current, scanning down when a column's top is dug away. A replica (a
//! client) holds only the chunks of its interest volume; it takes column summaries from the
//! authority, so an edit far above its volume still reaches its light.

use crate::blocks::{AIR, BlockId, emission, is_opaque};
use crate::coords::{
    AREA, ChunkPos, ColumnPos, DIRS, EDGE, FLOOR_HEIGHT, MASK, MIN_Y, SHIFT, VOLUME, VoxelPos, column_of, local_index,
    local_xyz, opposite,
};
use crate::hash::FastMap;
use crate::light::Flood;
use crate::palette::Blocks;
use crate::worldgen::{Generator, block_at};

pub const NONE: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Authority,
    Replica,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldError {
    /// The chunk is not loaded here.
    NotLoaded,
    /// Outside the world's vertical range.
    OutOfWorld,
    /// The chunk pool is full: the interest volume has to shrink.
    PoolFull,
}

/// What one edit cost, for the bench.
#[derive(Clone, Copy, Debug, Default)]
pub struct EditStats {
    /// Voxels whose light was set during the relight, both channels.
    pub light_writes: u32,
    /// Whether the column's sky height moved.
    pub height_changed: bool,
}

/// The sky summary of one chunk column: the topmost opaque voxel of each voxel column. Sky light
/// is full above it; below it, sky light only floods sideways. This is what the authority
/// replicates, versioned, for every column of a wide 2D radius.
pub struct Column {
    pub pos: ColumnPos,
    pub heights: [i32; AREA],
    /// The heights worldgen gives: the authority's scan shortcut for chunks never loaded, and
    /// what a summary is sent as a difference from.
    pub generated: [i32; AREA],
    pub version: u32,
    /// Loaded chunks' y range, inclusive; empty while `loaded_min > loaded_max`.
    loaded_min: i32,
    loaded_max: i32,
}

pub struct Chunk {
    pub pos: ChunkPos,
    pub blocks: Blocks,
    /// Sky light in the high nibble, block light in the low one.
    pub light: Box<[u8; VOLUME]>,
    /// Face neighbours' slots in `DIRS` order, `NONE` where unloaded.
    pub neighbours: [u32; 6],
    /// Column summaries by `DIRS`: the side columns for x and z, the chunk's own for y.
    pub columns: [u32; 6],
    pub mesh_dirty: bool,
}

impl Chunk {
    fn new() -> Self {
        Self {
            pos: ChunkPos::new(0, 0, 0),
            blocks: Blocks::new(),
            light: vec![0; VOLUME].into_boxed_slice().try_into().expect("VOLUME bytes"),
            neighbours: [NONE; 6],
            columns: [NONE; 6],
            mesh_dirty: false,
        }
    }

    pub const fn column(&self) -> u32 {
        self.columns[2]
    }
}

pub struct World {
    pub(crate) role: Role,
    generator: Generator,
    pub(crate) chunks: Vec<Chunk>,
    loaded: usize,
    chunk_map: FastMap<ChunkPos, u32>,
    pub(crate) columns: Vec<Column>,
    column_map: FastMap<ColumnPos, u32>,
    scratch: Box<[BlockId; VOLUME]>,
    pub(crate) flood: Flood,
    dirty: Vec<u32>,
}

impl World {
    /// A world with room for `chunk_capacity` chunks and `column_capacity` column summaries,
    /// all allocated now.
    pub fn new(seed: u64, role: Role, chunk_capacity: usize, column_capacity: usize) -> Self {
        let empty_column = || Column {
            pos: ColumnPos { x: 0, z: 0 },
            heights: [FLOOR_HEIGHT; AREA],
            generated: [FLOOR_HEIGHT; AREA],
            version: 0,
            loaded_min: i32::MAX,
            loaded_max: i32::MIN,
        };
        let mut chunk_map = FastMap::default();
        chunk_map.reserve(chunk_capacity);
        let mut column_map = FastMap::default();
        column_map.reserve(column_capacity);
        Self {
            role,
            generator: Generator::new(seed),
            chunks: (0..chunk_capacity).map(|_| Chunk::new()).collect(),
            loaded: 0,
            chunk_map,
            columns: (0..column_capacity).map(|_| empty_column()).collect(),
            column_map,
            scratch: vec![AIR; VOLUME].into_boxed_slice().try_into().expect("VOLUME ids"),
            flood: Flood::new(chunk_capacity),
            dirty: Vec::with_capacity(chunk_capacity),
        }
    }

    pub fn seed(&self) -> u64 {
        self.generator.seed()
    }

    pub fn role(&self) -> Role {
        self.role
    }

    pub fn loaded_count(&self) -> usize {
        self.loaded
    }

    /// Slots of the loaded chunks, in load order.
    pub fn loaded_slots(&self) -> impl Iterator<Item = u32> + use<> {
        0..self.loaded as u32
    }

    pub fn chunk(&self, slot: u32) -> &Chunk {
        &self.chunks[slot as usize]
    }

    pub fn slot(&self, pos: ChunkPos) -> Option<u32> {
        self.chunk_map.get(&pos).copied()
    }

    pub fn column(&self, pos: ColumnPos) -> Option<&Column> {
        self.column_map.get(&pos).map(|&c| &self.columns[c as usize])
    }

    pub fn column_count(&self) -> usize {
        self.column_map.len()
    }

    /// The sky height of voxel column (`x`, `z`); the column summary must exist.
    pub fn height(&self, x: i32, z: i32) -> i32 {
        let v = VoxelPos::new(x, 0, z);
        self.column(v.column()).expect("column summary").heights[v.column_index()]
    }

    pub fn block(&self, v: VoxelPos) -> Option<BlockId> {
        self.slot(v.chunk()).map(|s| self.chunk(s).blocks.get(v.index()))
    }

    /// Sky and block light at voxel `v`, if its chunk is loaded.
    pub fn voxel_light(&self, v: VoxelPos) -> Option<(u8, u8)> {
        self.slot(v.chunk()).map(|s| {
            let l = self.chunk(s).light[v.index()];
            (l >> 4, l & 15)
        })
    }

    /// The column summary for `pos`, generated from the seed on first use.
    pub fn ensure_column(&mut self, pos: ColumnPos) -> u32 {
        if let Some(&c) = self.column_map.get(&pos) {
            return c;
        }
        let c = self.column_map.len() as u32;
        assert!((c as usize) < self.columns.len(), "column pool exhausted");
        let column = &mut self.columns[c as usize];
        self.generator.column_tops(pos, &mut self.scratch, &mut column.generated);
        column.heights = column.generated;
        column.pos = pos;
        column.version = 0;
        self.column_map.insert(pos, c);
        c
    }

    /// Generates chunk `pos` and links it to its loaded neighbours; its light is all zero until
    /// `light_new_chunk` or `relight_all`.
    pub fn load_chunk_unlit(&mut self, pos: ChunkPos) -> Result<u32, WorldError> {
        if let Some(s) = self.slot(pos) {
            return Ok(s);
        }
        if !pos.in_world() {
            return Err(WorldError::OutOfWorld);
        }
        if self.loaded == self.chunks.len() {
            return Err(WorldError::PoolFull);
        }
        let s = self.loaded as u32;
        self.loaded += 1;
        let mut columns = [NONE; 6];
        for (dir, d) in DIRS.iter().enumerate() {
            columns[dir] = self.ensure_column(pos.offset(*d).column());
        }
        let own = &mut self.columns[columns[2] as usize];
        own.loaded_min = own.loaded_min.min(pos.y);
        own.loaded_max = own.loaded_max.max(pos.y);

        let all_air = self.generator.generate_chunk(pos, &mut self.scratch);
        let mut neighbours = [NONE; 6];
        for (dir, d) in DIRS.iter().enumerate() {
            if let Some(n) = self.slot(pos.offset(*d)) {
                neighbours[dir] = n;
                self.chunks[n as usize].neighbours[opposite(dir)] = s;
                self.mark_slot_dirty(n);
            }
        }
        let chunk = &mut self.chunks[s as usize];
        chunk.pos = pos;
        if all_air {
            chunk.blocks.fill_uniform(AIR);
        } else {
            chunk.blocks.fill_from(&self.scratch);
        }
        chunk.light.fill(0);
        chunk.neighbours = neighbours;
        chunk.columns = columns;
        chunk.mesh_dirty = false;
        self.chunk_map.insert(pos, s);
        self.mark_slot_dirty(s);
        Ok(s)
    }

    /// Generates, links and lights chunk `pos`, as it streams in.
    pub fn load_chunk(&mut self, pos: ChunkPos) -> Result<u32, WorldError> {
        if let Some(s) = self.slot(pos) {
            return Ok(s);
        }
        let s = self.load_chunk_unlit(pos)?;
        self.light_new_chunk(s);
        Ok(s)
    }

    pub(crate) fn mark_slot_dirty(&mut self, s: u32) {
        let chunk = &mut self.chunks[s as usize];
        if !chunk.mesh_dirty {
            chunk.mesh_dirty = true;
            self.dirty.push(s);
        }
    }

    /// Marks the chunk of voxel `i` in slot `s` for remeshing, and every neighbour whose mesh
    /// samples that voxel (faces, edges and corners: meshing reads the 26-neighbourhood).
    pub(crate) fn mark_dirty(&mut self, s: u32, i: usize) {
        self.mark_slot_dirty(s);
        let (x, y, z) = local_xyz(i);
        let side = |c: usize| -> i32 {
            if c == 0 {
                -1
            } else if c == EDGE - 1 {
                1
            } else {
                0
            }
        };
        let (dx, dy, dz) = (side(x), side(y), side(z));
        if (dx, dy, dz) == (0, 0, 0) {
            return;
        }
        // Offsets 0 and the side's, once each when the side is 0.
        let offsets = |d: i32| [0, d].into_iter().take(if d == 0 { 1 } else { 2 });
        let pos = self.chunks[s as usize].pos;
        for ox in offsets(dx) {
            for oy in offsets(dy) {
                for oz in offsets(dz) {
                    if (ox, oy, oz) == (0, 0, 0) {
                        continue;
                    }
                    if let Some(n) = self.slot(pos.offset([ox, oy, oz])) {
                        self.mark_slot_dirty(n);
                    }
                }
            }
        }
    }

    /// Moves the slots that need remeshing into `out` and clears their marks.
    pub fn take_dirty(&mut self, out: &mut Vec<u32>) {
        out.clear();
        for &s in &self.dirty {
            self.chunks[s as usize].mesh_dirty = false;
        }
        out.append(&mut self.dirty);
    }

    /// Sets the block at `v`, updates the column's sky height (authority only) and relights.
    pub fn set_block(&mut self, v: VoxelPos, id: BlockId) -> Result<EditStats, WorldError> {
        let s = self.slot(v.chunk()).ok_or(WorldError::NotLoaded)?;
        let i = v.index();
        let old = self.chunks[s as usize].blocks.get(i);
        let mut stats = EditStats::default();
        if old == id {
            return Ok(stats);
        }
        self.chunks[s as usize].blocks.set(i, id);
        self.mark_dirty(s, i);
        let opacity_changed = is_opaque(old) != is_opaque(id);

        if opacity_changed || emission(old) != emission(id) {
            self.flood.changed.push(Flood::entry(s, i));
            stats.light_writes += self.relight::<false>();
        }

        if opacity_changed {
            let c = self.chunks[s as usize].column() as usize;
            let ci = column_of(i);
            let old_h = self.columns[c].heights[ci];
            let new_h = match self.role {
                Role::Replica => old_h,
                Role::Authority if is_opaque(id) && v.y > old_h => v.y,
                Role::Authority if !is_opaque(id) && v.y == old_h => self.scan_down(v.x, v.y - 1, v.z),
                Role::Authority => old_h,
            };
            self.flood.changed.push(Flood::entry(s, i));
            if new_h != old_h {
                self.columns[c].heights[ci] = new_h;
                self.columns[c].version += 1;
                self.column_change(v.x, v.z, old_h, new_h);
                stats.height_changed = true;
            }
            stats.light_writes += self.relight::<true>();
        }
        Ok(stats)
    }

    /// Takes a column summary from the authority and relights what it changes; returns false if
    /// the summary is not newer than the one held.
    pub fn apply_column(&mut self, pos: ColumnPos, heights: &[i32; AREA], version: u32) -> bool {
        let c = self.ensure_column(pos) as usize;
        if version <= self.columns[c].version {
            return false;
        }
        self.columns[c].version = version;
        for ci in 0..AREA {
            let (old_h, new_h) = (self.columns[c].heights[ci], heights[ci]);
            if old_h != new_h {
                self.columns[c].heights[ci] = new_h;
                let (x, z) = ((pos.x << SHIFT) + (ci & (EDGE - 1)) as i32, (pos.z << SHIFT) + (ci >> SHIFT) as i32);
                self.column_change(x, z, old_h, new_h);
            }
        }
        self.relight::<true>();
        true
    }

    /// Queues for relighting every loaded voxel whose sky source changed because column
    /// (`x`, `z`) moved from `old_h` to `new_h`, and, where that column runs through an unloaded
    /// chunk, the loaded voxels beside it, whose inflow from the unloaded side changed.
    fn column_change(&mut self, x: i32, z: i32, old_h: i32, new_h: i32) {
        let (lo, hi) = (old_h.min(new_h).saturating_add(1), old_h.max(new_h));
        let col = VoxelPos::new(x, 0, z).column();
        // Only chunks that are loaded, here or beside, can hold an affected voxel.
        let mut range = (i32::MAX, i32::MIN);
        for d in [[0, 0, 0], DIRS[0], DIRS[1], DIRS[4], DIRS[5]] {
            if let Some(c) = self.column(ColumnPos { x: col.x + d[0], z: col.z + d[2] }) {
                range = (range.0.min(c.loaded_min), range.1.max(c.loaded_max));
            }
        }
        let first = (lo >> SHIFT).max(range.0);
        let last = (hi >> SHIFT).min(range.1);
        let (lx, lz) = ((x & MASK) as usize, (z & MASK) as usize);
        for cy in first..=last {
            let pos = ChunkPos::new(col.x, cy, col.z);
            let ys = (lo.max(pos.min_y()) - pos.min_y()) as usize..=(hi.min(pos.min_y() + MASK) - pos.min_y()) as usize;
            if let Some(s) = self.slot(pos) {
                for y in ys {
                    self.flood.changed.push(Flood::entry(s, local_index(lx, y, lz)));
                }
                continue;
            }
            for (dir, edge) in [(0, lx == 0), (1, lx == EDGE - 1), (4, lz == 0), (5, lz == EDGE - 1)] {
                if !edge {
                    continue;
                }
                let Some(n) = self.slot(pos.offset(DIRS[dir])) else { continue };
                let (nx, nz) = match dir {
                    0 => (EDGE - 1, lz),
                    1 => (0, lz),
                    4 => (lx, EDGE - 1),
                    _ => (lx, 0),
                };
                for y in ys.clone() {
                    self.flood.changed.push(Flood::entry(n, local_index(nx, y, nz)));
                }
            }
        }
    }

    /// The topmost opaque voxel at or below `y` in column (`x`, `z`), reading loaded chunks and,
    /// for chunks never loaded, the generated world. Authority only: in this spike every edited
    /// chunk stays loaded, so an unloaded chunk is untouched.
    fn scan_down(&self, x: i32, y: i32, z: i32) -> i32 {
        let v = VoxelPos::new(x, 0, z);
        let generated = self.column(v.column()).expect("column summary").generated[v.column_index()];
        let (lx, lz) = ((x & MASK) as usize, (z & MASK) as usize);
        let mut y = y;
        while y >= MIN_Y {
            let pos = VoxelPos::new(x, y, z).chunk();
            let bottom = pos.min_y();
            if let Some(s) = self.slot(pos) {
                let blocks = &self.chunk(s).blocks;
                if blocks.uniform() != Some(AIR) {
                    for ly in (0..=(y - bottom) as usize).rev() {
                        if blocks.is_opaque(local_index(lx, ly, lz)) {
                            return bottom + ly as i32;
                        }
                    }
                }
            } else if generated <= y && generated >= bottom {
                return generated;
            } else if generated > y {
                // Below the generated top in an untouched chunk: the slow per-voxel path.
                for wy in (bottom..=y).rev() {
                    if is_opaque(block_at(self.seed(), VoxelPos::new(x, wy, z))) {
                        return wy;
                    }
                }
            }
            y = bottom - 1;
        }
        FLOOR_HEIGHT
    }

    /// Bytes of one chunk slot: the slot itself, and the block indices and light it points to.
    pub const fn chunk_slot_bytes() -> usize {
        size_of::<Chunk>() + 2 * VOLUME
    }

    /// Bytes this world allocated for its pools.
    pub fn footprint_bytes(&self) -> usize {
        self.chunks.len() * Self::chunk_slot_bytes()
            + self.columns.len() * size_of::<Column>()
            + self.flood.capacity_bytes()
    }
}
