//! The C API the sokol client links: one world per handle, its streaming, edits, meshing and sim
//! light. The client is built for the 16 edge only (D-BRJGP6EVDI7UABQI); the bench keeps both.
//!
//! Handles come from `cl_world_new` and are freed with `cl_world_free`. Every other function
//! takes a valid handle; a panic aborts.

use crate::blocks::{BLOCKS, BlockId};
use crate::coords::{ChunkPos, EDGE, MAX_Y, MIN_Y, VoxelPos, WorldPos};
use crate::mesh::{Mesher, Vertex};
use crate::sim::{Cone, Sky};
use crate::world::{Role, World, WorldError};
use crate::worldgen::{block_at, surface_height, tower_near_origin};

pub const CL_EDGE: i32 = 16;
pub const CL_MIN_Y: i32 = -1024;
pub const CL_MAX_Y: i32 = 1024;
const _: () = assert!(CL_EDGE as usize == EDGE && CL_MIN_Y == MIN_Y && CL_MAX_Y == MAX_Y);

/// The blocks the client names; the ids are the core's.
#[repr(u16)]
#[derive(Clone, Copy)]
pub enum ClBlock {
    Air = 0,
    Stone = 1,
    Dirt = 2,
    Grass = 3,
    Brick = 4,
    Concrete = 5,
    Glass = 6,
    Glowstick = 7,
    Lamp = 8,
}
const _: () = assert!(BLOCKS.len() == ClBlock::Lamp as usize + 1);

#[repr(C)]
#[derive(Clone, Copy)]
pub enum ClStatus {
    Ok,
    NotLoaded,
    OutOfWorld,
    PoolFull,
}

impl From<WorldError> for ClStatus {
    fn from(e: WorldError) -> Self {
        match e {
            WorldError::NotLoaded => ClStatus::NotLoaded,
            WorldError::OutOfWorld => ClStatus::OutOfWorld,
            WorldError::PoolFull => ClStatus::PoolFull,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ClChunkPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ClVoxel {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ClVec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

/// A point as the core holds it: chunk plus offset inside it (D-NSOU4ADVCOQXUYOB).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ClWorldPos {
    pub chunk: ClChunkPos,
    pub offset: ClVec3,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ClCone {
    pub origin: ClWorldPos,
    /// Unit length.
    pub direction: ClVec3,
    pub cos_half_angle: f32,
    /// Voxels.
    pub range: f32,
    pub level: u8,
}

#[repr(C)]
pub struct ClHit {
    pub hit: bool,
    pub voxel: ClVoxel,
    pub before: ClVoxel,
}

#[repr(C)]
pub struct ClEditStats {
    pub light_writes: u32,
    pub height_changed: bool,
}

/// A building's footprint (max exclusive), base and roof y.
#[repr(C)]
pub struct ClBuilding {
    pub min_x: i32,
    pub min_z: i32,
    pub max_x: i32,
    pub max_z: i32,
    pub base: i32,
    pub roof: i32,
}

/// One quad corner, as `mesh::Vertex`: 8 bytes.
#[repr(C)]
pub struct ClVertex {
    pub x: u8,
    pub y: u8,
    pub z: u8,
    /// -x, +x, -y, +y, -z, +z.
    pub face: u8,
    pub block: u16,
    /// Sky light in the high nibble, block light in the low one.
    pub light: u8,
    /// 0 (darkest) to 3.
    pub ao: u8,
}
const _: () = assert!(size_of::<ClVertex>() == size_of::<Vertex>() && align_of::<ClVertex>() == align_of::<Vertex>());

pub struct ClWorld {
    world: World,
    mesher: Mesher,
    mesh: Vec<Vertex>,
    dirty: Vec<u32>,
    dirty_read: usize,
}

impl From<ClChunkPos> for ChunkPos {
    fn from(p: ClChunkPos) -> Self {
        ChunkPos::new(p.x, p.y, p.z)
    }
}

impl From<ChunkPos> for ClChunkPos {
    fn from(p: ChunkPos) -> Self {
        ClChunkPos { x: p.x, y: p.y, z: p.z }
    }
}

impl From<ClVoxel> for VoxelPos {
    fn from(v: ClVoxel) -> Self {
        VoxelPos::new(v.x, v.y, v.z)
    }
}

impl From<VoxelPos> for ClVoxel {
    fn from(v: VoxelPos) -> Self {
        ClVoxel { x: v.x, y: v.y, z: v.z }
    }
}

impl From<ClVec3> for [f32; 3] {
    fn from(v: ClVec3) -> Self {
        [v.x, v.y, v.z]
    }
}

impl From<[f32; 3]> for ClVec3 {
    fn from(v: [f32; 3]) -> Self {
        ClVec3 { x: v[0], y: v[1], z: v[2] }
    }
}

impl From<ClWorldPos> for WorldPos {
    fn from(p: ClWorldPos) -> Self {
        WorldPos::new(p.chunk.into(), p.offset.into())
    }
}

impl From<WorldPos> for ClWorldPos {
    fn from(p: WorldPos) -> Self {
        ClWorldPos { chunk: p.chunk.into(), offset: p.offset.into() }
    }
}

impl From<&ClCone> for Cone {
    fn from(c: &ClCone) -> Self {
        Cone {
            origin: c.origin.into(),
            direction: c.direction.into(),
            cos_half_angle: c.cos_half_angle,
            range: c.range,
            level: c.level,
        }
    }
}

/// # Safety
/// `w` is a live handle from `cl_world_new`, used by one thread at a time.
unsafe fn world<'a>(w: *const ClWorld) -> &'a ClWorld {
    unsafe { &*w }
}

/// # Safety
/// As `world`.
unsafe fn world_mut<'a>(w: *mut ClWorld) -> &'a mut ClWorld {
    unsafe { &mut *w }
}

/// An authority world (this client edits locally) with its pools allocated now.
#[unsafe(no_mangle)]
pub extern "C" fn cl_world_new(seed: u64, chunk_capacity: u32, column_capacity: u32) -> *mut ClWorld {
    Box::into_raw(Box::new(ClWorld {
        world: World::new(seed, Role::Authority, chunk_capacity as usize, column_capacity as usize),
        mesher: Mesher::new(),
        mesh: Vec::with_capacity(crate::mesh::MAX_QUADS * 4),
        dirty: Vec::with_capacity(chunk_capacity as usize),
        dirty_read: 0,
    }))
}

/// # Safety
/// `w` is a handle from `cl_world_new`, or null; it is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cl_world_free(w: *mut ClWorld) {
    if !w.is_null() {
        drop(unsafe { Box::from_raw(w) });
    }
}

/// Generates, links and lights chunk `pos`; `slot` receives its slot.
///
/// # Safety
/// `w` is a live handle; `slot` is valid for a write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cl_world_load_chunk(w: *mut ClWorld, pos: ClChunkPos, slot: *mut u32) -> ClStatus {
    match unsafe { world_mut(w) }.world.load_chunk(pos.into()) {
        Ok(s) => {
            unsafe { *slot = s };
            ClStatus::Ok
        }
        Err(e) => e.into(),
    }
}

/// # Safety
/// `w` is a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cl_world_is_loaded(w: *const ClWorld, pos: ClChunkPos) -> bool {
    unsafe { world(w) }.world.slot(pos.into()).is_some()
}

/// # Safety
/// `w` is a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cl_world_loaded_count(w: *const ClWorld) -> u32 {
    unsafe { world(w) }.world.loaded_count() as u32
}

/// # Safety
/// `w` is a live handle; `slot` is loaded.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cl_world_chunk_pos(w: *const ClWorld, slot: u32) -> ClChunkPos {
    unsafe { world(w) }.world.chunk(slot).pos.into()
}

/// Sets a block and relights; `stats` (may be null) receives what it cost.
///
/// # Safety
/// `w` is a live handle; `stats` is null or valid for a write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cl_world_set_block(w: *mut ClWorld, v: ClVoxel, block: ClBlock, stats: *mut ClEditStats) -> ClStatus {
    match unsafe { world_mut(w) }.world.set_block(v.into(), block as BlockId) {
        Ok(s) => {
            if !stats.is_null() {
                unsafe { *stats = ClEditStats { light_writes: s.light_writes, height_changed: s.height_changed } };
            }
            ClStatus::Ok
        }
        Err(e) => e.into(),
    }
}

/// The block at `v`, or -1 where its chunk is not loaded.
///
/// # Safety
/// `w` is a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cl_world_block(w: *const ClWorld, v: ClVoxel) -> i32 {
    unsafe { world(w) }.world.block(v.into()).map_or(-1, i32::from)
}

/// The sky height of voxel column (`x`, `z`): its topmost opaque voxel.
///
/// # Safety
/// `w` is a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cl_world_height(w: *mut ClWorld, x: i32, z: i32) -> i32 {
    let world = &mut unsafe { world_mut(w) }.world;
    world.ensure_column(VoxelPos::new(x, 0, z).column());
    world.height(x, z)
}

/// Moves up to `capacity` slots that need remeshing into `out`; returns how many. Call until it
/// returns less than `capacity` to drain them all.
///
/// # Safety
/// `w` is a live handle; `out` is valid for `capacity` writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cl_world_take_dirty(w: *mut ClWorld, out: *mut u32, capacity: u32) -> u32 {
    let w = unsafe { world_mut(w) };
    if w.dirty_read == w.dirty.len() {
        w.world.take_dirty(&mut w.dirty);
        w.dirty_read = 0;
    }
    let n = (w.dirty.len() - w.dirty_read).min(capacity as usize);
    let out = unsafe { std::slice::from_raw_parts_mut(out, n) };
    out.copy_from_slice(&w.dirty[w.dirty_read..w.dirty_read + n]);
    w.dirty_read += n;
    n as u32
}

/// Meshes the chunk in `slot`; `vertices` receives the quads' corners, four per quad, valid
/// until the next call on this handle. Returns the quad count.
///
/// # Safety
/// `w` is a live handle; `slot` is loaded; `vertices` is valid for a write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cl_world_mesh(w: *mut ClWorld, slot: u32, vertices: *mut *const ClVertex) -> u32 {
    let w = unsafe { world_mut(w) };
    let quads = w.mesher.mesh(&w.world, slot, &mut w.mesh);
    unsafe { *vertices = w.mesh.as_ptr().cast() };
    quads as u32
}

/// Sky and block light of voxel `v`; false where its chunk is not loaded.
///
/// # Safety
/// `w` is a live handle; `sky` and `block` are valid for writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cl_world_voxel_light(w: *const ClWorld, v: ClVoxel, sky: *mut u8, block: *mut u8) -> bool {
    match unsafe { world(w) }.world.voxel_light(v.into()) {
        Some((s, b)) => {
            unsafe { (*sky, *block) = (s, b) };
            true
        }
        None => false,
    }
}

/// What a perceiver sees at `p` under sky level `sky` (0..=15) and the `count` cones: the sim's
/// truth that rendering must never undercut.
///
/// # Safety
/// `w` is a live handle; `cones` is valid for `count` reads (or null when `count` is 0).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cl_world_perceived_light(w: *const ClWorld, p: ClWorldPos, sky: u8, cones: *const ClCone, count: u32) -> u8 {
    let cones: Vec<Cone> = if count == 0 {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(cones, count as usize) }.iter().map(Cone::from).collect()
    };
    unsafe { world(w) }.world.perceived_light(p.into(), Sky { level: sky }, &cones)
}

/// The first opaque voxel within `range` of `from` along unit `direction`.
///
/// # Safety
/// `w` is a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cl_world_raycast(w: *const ClWorld, from: ClWorldPos, direction: ClVec3, range: f32) -> ClHit {
    let none = ClVoxel { x: 0, y: 0, z: 0 };
    match unsafe { world(w) }.world.raycast(from.into(), direction.into(), range) {
        Some(h) => ClHit { hit: true, voxel: h.voxel.into(), before: h.before.into() },
        None => ClHit { hit: false, voxel: none, before: none },
    }
}

/// `p` moved by `by` voxels, renormalised into its chunk.
#[unsafe(no_mangle)]
pub extern "C" fn cl_pos_translated(p: ClWorldPos, by: ClVec3) -> ClWorldPos {
    WorldPos::from(p).translated(by.into()).into()
}

/// `p` in the frame of chunk `origin`, in voxels.
#[unsafe(no_mangle)]
pub extern "C" fn cl_pos_relative_to(p: ClWorldPos, origin: ClChunkPos) -> ClVec3 {
    WorldPos::from(p).relative_to(origin.into()).into()
}

/// The centre of voxel `v`.
#[unsafe(no_mangle)]
pub extern "C" fn cl_pos_voxel_centre(v: ClVoxel) -> ClWorldPos {
    WorldPos::voxel_centre(v.into()).into()
}

/// The generated block at `v`, ignoring edits.
#[unsafe(no_mangle)]
pub extern "C" fn cl_worldgen_block(seed: u64, v: ClVoxel) -> u16 {
    block_at(seed, v.into())
}

/// The generated terrain surface of voxel column (`x`, `z`), buildings aside.
#[unsafe(no_mangle)]
pub extern "C" fn cl_worldgen_surface(seed: u64, x: i32, z: i32) -> i32 {
    surface_height(seed, x, z)
}

/// The landmark tower the bench measures around; false if none within `plots`.
///
/// # Safety
/// `out` is valid for a write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cl_worldgen_tower(seed: u64, plots: i32, out: *mut ClBuilding) -> bool {
    match tower_near_origin(seed, plots) {
        Some(b) => {
            let building =
                ClBuilding { min_x: b.min_x, min_z: b.min_z, max_x: b.max_x, max_z: b.max_z, base: b.base, roof: b.roof };
            unsafe { *out = building };
            true
        }
        None => false,
    }
}
