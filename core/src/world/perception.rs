//! Pure-core perception (slice/zombie DESIGN): whether a viewer sees a target's body, using the
//! same light model (`world::light`) and line-of-sight walk (`world::cone::line_of_sight_clear`)
//! that the client's picture uses (D-DN5S2O3ILYK6OQWP, D-IKUFEJPLYD5D3JUI).
//!
//! Evaluation follows one explicit order:
//! 1. Cull without light: if no body voxel lies within the viewer's full sight range and field of
//!    view, the verdict is `Verdict::OutOfSight` and the target's light is not computed.
//! 2. Compute the target's per-voxel perceived light (`BodyLight`) from its `ActorBox`, carried
//!    point lights and beams; if any in-world box chunk or column top is missing, the verdict is
//!    `Verdict::Unavailable`.
//! 3. Test every body voxel individually for field of view, light threshold and light-dependent
//!    range (`SightRanges`), then line of sight (`Verdict::Dark`, `Verdict::Hidden` or
//!    `Verdict::Seen`).

// Perception is the same on every machine of one build (D-276Z5EFVMZJ73CIW).
#![allow(clippy::float_arithmetic, clippy::cast_precision_loss)]

use super::block::{MorkBlockId, MorkBlockTable};
use super::cone::{Beam, line_of_sight_clear};
use super::coords::{ChunkPos, ColumnPos, SHIFT, VOXEL_METRES, VOXELS_PER_METRE, VoxelPos};
use super::day::Day;
use super::light::{
    ActorBox, Body, CARRIED_REACH, ColumnTops, Light, MAX_BODY_VOXELS, MAX_LIGHT, SkyLevels, Store, block, box_chunk,
    perceived,
};
use crate::actors::position::MorkPosition;
use crate::content::SightRanges;
use crate::movement::heading_radians;

/// How many bytes hold one 4-bit perceived light level per voxel of the largest body
/// (`MAX_BODY_VOXELS`³ nibbles, two per byte).
pub const BODY_LIGHT_BYTES: usize = MAX_BODY_VOXELS.pow(3).div_ceil(2);

/// How many voxels about a body its light for sight is flooded (`ActorBox::set_reach`) under `day`,
/// for mobs that see from `seen_from_level`: as far as light can come from and still be at that
/// level, unless a phase's sky floor lifts any sky light at all to it, when it is as far as light
/// comes from at all. It is judged over every phase, not the sky of the moment, as a body's kept
/// world light outlives a change of the sky.
pub fn sight_reach(day: &Day, seen_from_level: u8) -> usize {
    if day.phases().iter().any(|phase| phase.sky_floor >= seen_from_level) {
        CARRIED_REACH
    } else {
        usize::from(MAX_LIGHT - seen_from_level)
    }
}

/// Perceived light level (`0..=MAX_LIGHT`) for each voxel of a target's `Body`, packed two 4-bit
/// nibbles per byte so the server can cache one entry per actor slot without retaining a flood box.
///
/// Under an `ActorBox` of a shorter reach than the whole (`sight_reach`), a level below the one
/// mobs see at may be lower than the voxel's light.
///
/// It also keeps the sky and block light the world gives each voxel before any sky level or carried
/// light is applied, which only a change to the world's chunks or tops alters: a caller that knows
/// the world is unchanged and the body has not moved lights it again with `relight`, without the
/// box's flood, the costliest part of lighting a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyLight {
    body: Body,
    levels: [u8; BODY_LIGHT_BYTES],
    /// The world's light of each voxel of `body`, by `slot`, once `compute` made it.
    world: [Light; MAX_BODY_VOXELS.pow(3)],
    world_made: bool,
}

impl Default for BodyLight {
    fn default() -> Self {
        Self::empty(Body { low: VoxelPos::new(0, 0, 0), high: VoxelPos::new(0, 0, 0) })
    }
}

impl BodyLight {
    /// A zeroed light record for `body`.
    pub fn empty(body: Body) -> Self {
        Self { body, levels: [0; BODY_LIGHT_BYTES], world: [0; MAX_BODY_VOXELS.pow(3)], world_made: false }
    }

    /// Whether the world's light of `body` is held, for `relight`.
    pub fn holds_world_of(&self, body: Body) -> bool {
        self.world_made && self.body == body
    }

    pub fn body(&self) -> Body {
        self.body
    }

    fn slot(&self, v: VoxelPos) -> usize {
        debug_assert!(self.body.holds(v), "voxel {v:?} is outside {:?}", self.body);
        let dx = (v.x - self.body.low.x) as usize;
        let dy = (v.y - self.body.low.y) as usize;
        let dz = (v.z - self.body.low.z) as usize;
        dx + MAX_BODY_VOXELS * (dz + MAX_BODY_VOXELS * dy)
    }

    /// The perceived light level (`0..=MAX_LIGHT`) of body voxel `v`.
    pub fn level(&self, v: VoxelPos) -> u8 {
        let slot = self.slot(v);
        (self.levels[slot / 2] >> ((slot & 1) * 4)) & 0x0f
    }

    fn set(&mut self, v: VoxelPos, level: u8) {
        let slot = self.slot(v);
        let shift = (slot & 1) * 4;
        let byte = &mut self.levels[slot / 2];
        *byte = (*byte & !(0x0f << shift)) | ((level.min(MAX_LIGHT)) << shift);
    }

    /// How many voxels of the body are lit at or above `threshold`.
    pub fn lit_count(&self, threshold: u8) -> u16 {
        let mut count = 0u16;
        for y in self.body.low.y..=self.body.high.y {
            for z in self.body.low.z..=self.body.high.z {
                for x in self.body.low.x..=self.body.high.x {
                    if self.level(VoxelPos::new(x, y, z)) >= threshold {
                        count += 1;
                    }
                }
            }
        }
        count
    }

    /// Computes `body`'s per-voxel perceived light into `self` using `actor_box`, returning `false`
    /// if any chunk column of the box lacks tops or any in-world chunk of the box is unheld.
    /// Chunks outside the world's vertical span stay as `ActorBox::begin_from` laid them from tops.
    #[allow(clippy::too_many_arguments)]
    pub fn compute<S: Store, B: Fn(usize) -> MorkBlockId>(
        &mut self,
        actor_box: &mut ActorBox<S>,
        body: Body,
        table: &MorkBlockTable,
        sky: SkyLevels,
        point_lights: &[(VoxelPos, u8)],
        beams: &[Beam],
        column_tops: impl FnMut(ColumnPos, &mut ColumnTops) -> bool,
        chunk_blocks: impl FnMut(ChunkPos) -> Option<B>,
        opaque: impl FnMut(VoxelPos) -> bool,
    ) -> bool {
        self.light(false, actor_box, body, table, sky, point_lights, beams, column_tops, chunk_blocks, opaque)
    }

    /// `compute` for the body whose world light `self` holds (`holds_world_of`), the chunks and tops
    /// being as they were when it was made: the box is flooded no more, and is not even laid unless
    /// a carried point light needs it.
    #[allow(clippy::too_many_arguments)]
    pub fn relight<S: Store, B: Fn(usize) -> MorkBlockId>(
        &mut self,
        actor_box: &mut ActorBox<S>,
        table: &MorkBlockTable,
        sky: SkyLevels,
        point_lights: &[(VoxelPos, u8)],
        beams: &[Beam],
        column_tops: impl FnMut(ColumnPos, &mut ColumnTops) -> bool,
        chunk_blocks: impl FnMut(ChunkPos) -> Option<B>,
        opaque: impl FnMut(VoxelPos) -> bool,
    ) -> bool {
        assert!(self.world_made, "a body is relit only once it has been lit");
        let body = self.body;
        self.light(true, actor_box, body, table, sky, point_lights, beams, column_tops, chunk_blocks, opaque)
    }

    #[allow(clippy::too_many_arguments)]
    fn light<S: Store, B: Fn(usize) -> MorkBlockId>(
        &mut self,
        world_held: bool,
        actor_box: &mut ActorBox<S>,
        body: Body,
        table: &MorkBlockTable,
        sky: SkyLevels,
        point_lights: &[(VoxelPos, u8)],
        beams: &[Beam],
        column_tops: impl FnMut(ColumnPos, &mut ColumnTops) -> bool,
        chunk_blocks: impl FnMut(ChunkPos) -> Option<B>,
        mut opaque: impl FnMut(VoxelPos) -> bool,
    ) -> bool {
        assert!(body.fits(), "a body fits its box");
        if !world_held {
            self.world_made = false;
            self.world.fill(0);
        }
        if (!world_held || !point_lights.is_empty()) && !lay_box(actor_box, body, table, column_tops, chunk_blocks) {
            return false;
        }
        if !world_held {
            actor_box.flood_world(table, body);
            self.body = body;
            for y in body.low.y..=body.high.y {
                for z in body.low.z..=body.high.z {
                    for x in body.low.x..=body.high.x {
                        let v = VoxelPos::new(x, y, z);
                        self.world[self.slot(v)] = actor_box.voxel_light(v);
                    }
                }
            }
            self.world_made = true;
        }
        self.levels.fill(0);
        for y in body.low.y..=body.high.y {
            for z in body.low.z..=body.high.z {
                for x in body.low.x..=body.high.x {
                    let v = VoxelPos::new(x, y, z);
                    self.set(v, perceived(self.world[self.slot(v)], sky));
                }
            }
        }
        if !point_lights.is_empty() {
            actor_box.flood_carried(point_lights);
            for y in body.low.y..=body.high.y {
                for z in body.low.z..=body.high.z {
                    for x in body.low.x..=body.high.x {
                        let v = VoxelPos::new(x, y, z);
                        let carried = block(actor_box.voxel_light(v));
                        if carried > self.level(v) {
                            self.set(v, carried);
                        }
                    }
                }
            }
        }
        for beam in beams {
            for y in body.low.y..=body.high.y {
                for z in body.low.z..=body.high.z {
                    for x in body.low.x..=body.high.x {
                        let v = VoxelPos::new(x, y, z);
                        let point = voxel_centre_in_frame(beam.frame, v);
                        let cone = beam.light_at(point, &mut opaque);
                        if cone > self.level(v) {
                            self.set(v, cone);
                        }
                    }
                }
            }
        }
        true
    }
}

/// Lays `body`'s box in `actor_box` from the tops and chunks it meets, `false` if any in-world
/// chunk of it is unheld or any column of it lacks tops.
fn lay_box<S: Store, B: Fn(usize) -> MorkBlockId>(
    actor_box: &mut ActorBox<S>,
    body: Body,
    table: &MorkBlockTable,
    column_tops: impl FnMut(ColumnPos, &mut ColumnTops) -> bool,
    mut chunk_blocks: impl FnMut(ChunkPos) -> Option<B>,
) -> bool {
    if !actor_box.begin_from(body, column_tops) {
        return false;
    }
    let (first, last) = body.box_chunks();
    for cy in first.y..=last.y {
        for cz in first.z..=last.z {
            for cx in first.x..=last.x {
                let chunk = ChunkPos::new(cx, cy, cz);
                if !chunk.in_world() {
                    continue;
                }
                let Some(blocks) = chunk_blocks(chunk) else {
                    return false;
                };
                let n = box_chunk((cx - first.x) as usize, (cy - first.y) as usize, (cz - first.z) as usize);
                actor_box.lay(n, blocks, table);
            }
        }
    }
    true
}

/// What a viewer perceived of a target, in the order of the tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The target's light box lacked a held chunk inside the world or a column's tops.
    Unavailable,
    /// No body voxel lay within the viewer's full sight range and field of view; light was not computed.
    OutOfSight,
    /// Light was computed, and no body voxel in the field of view was lit enough for its distance.
    Dark,
    /// Some body voxel in the field of view was lit enough for its distance, but none had clear line of sight.
    Hidden,
    /// At least one body voxel was in the field of view, lit enough for its distance, and in clear line of sight.
    Seen,
}

/// A viewer's pose and sight parameters for perception queries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewer {
    pub eye: MorkPosition,
    pub yaw: u16,
    pub field_of_view_deg: f32,
    pub ranges: SightRanges,
}

impl Viewer {
    fn frame(&self) -> ChunkPos {
        ChunkPos::new(self.eye.chunk[0], self.eye.chunk[1], self.eye.chunk[2])
    }

    fn eye_voxels(&self) -> [f32; 3] {
        self.eye.offset.map(|m| m * VOXELS_PER_METRE as f32)
    }

    fn forward_xz(&self) -> [f32; 2] {
        let heading = heading_radians(self.yaw);
        [heading.sin(), heading.cos()]
    }

    fn cos_half_fov(&self) -> Option<f32> {
        (self.field_of_view_deg < 360.0).then(|| (self.field_of_view_deg * 0.5).to_radians().cos())
    }

    fn in_fov(delta_xz: [f32; 2], forward_xz: [f32; 2], cos_half_fov: Option<f32>) -> bool {
        let Some(cos_half) = cos_half_fov else {
            return true;
        };
        let horiz_sq = delta_xz[0] * delta_xz[0] + delta_xz[1] * delta_xz[1];
        if horiz_sq == 0.0 {
            return true;
        }
        let dot = delta_xz[0] * forward_xz[0] + delta_xz[1] * forward_xz[1];
        dot >= horiz_sq.sqrt() * cos_half
    }

    /// Cull without light: whether at least one voxel of `body` lies within full sight range and
    /// the viewer's field of view.
    pub fn in_range_and_fov(&self, body: Body) -> bool {
        let frame = self.frame();
        let eye = self.eye_voxels();
        let forward = self.forward_xz();
        let cos_half = self.cos_half_fov();
        let full_sq = self.ranges.full_squared_m();
        for y in body.low.y..=body.high.y {
            for z in body.low.z..=body.high.z {
                for x in body.low.x..=body.high.x {
                    let point = voxel_centre_in_frame(frame, VoxelPos::new(x, y, z));
                    let delta = std::array::from_fn::<f32, 3, _>(|a| (point[a] - eye[a]) * VOXEL_METRES);
                    let dist_sq = delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2];
                    if dist_sq <= full_sq && Self::in_fov([delta[0], delta[2]], forward, cos_half) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Judges an already-computed `BodyLight` for this viewer: per voxel, checks field of view,
    /// threshold and light-dependent range, and walks line of sight only for voxels that pass all
    /// three (`Verdict::Dark`, `Verdict::Hidden` or `Verdict::Seen`).
    pub fn judge_lit(&self, light: &BodyLight, mut opaque: impl FnMut(VoxelPos) -> bool) -> Verdict {
        let frame = self.frame();
        let eye = self.eye_voxels();
        let forward = self.forward_xz();
        let cos_half = self.cos_half_fov();
        let body = light.body();
        let mut any_lit_in_range = false;
        for y in body.low.y..=body.high.y {
            for z in body.low.z..=body.high.z {
                for x in body.low.x..=body.high.x {
                    let v = VoxelPos::new(x, y, z);
                    let point = voxel_centre_in_frame(frame, v);
                    let delta = std::array::from_fn::<f32, 3, _>(|a| (point[a] - eye[a]) * VOXEL_METRES);
                    if !Self::in_fov([delta[0], delta[2]], forward, cos_half) {
                        continue;
                    }
                    let range_sq = self.ranges.squared_m(light.level(v));
                    let dist_sq = delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2];
                    if range_sq > 0.0 && dist_sq <= range_sq {
                        any_lit_in_range = true;
                        if line_of_sight_clear(frame, eye, point, &mut opaque) {
                            return Verdict::Seen;
                        }
                    }
                }
            }
        }
        if any_lit_in_range { Verdict::Hidden } else { Verdict::Dark }
    }
}

fn voxel_centre_in_frame(frame: ChunkPos, v: VoxelPos) -> [f32; 3] {
    [
        (i64::from(v.x) - (i64::from(frame.x) << SHIFT)) as f32 + 0.5,
        (i64::from(v.y) - (i64::from(frame.y) << SHIFT)) as f32 + 0.5,
        (i64::from(v.z) - (i64::from(frame.z) << SHIFT)) as f32 + 0.5,
    ]
}

/// Evaluates whether `viewer` sees `body` in DESIGN's test order:
/// 1. cull without light (`Verdict::OutOfSight`, `out_light` untouched);
/// 2. compute `body`'s perceived light into `out_light` (`Verdict::Unavailable` if an input is missing);
/// 3. per-voxel FOV, threshold/range, and line of sight (`Verdict::Dark`, `Verdict::Hidden`, `Verdict::Seen`).
#[allow(clippy::too_many_arguments)]
pub fn perceive<S: Store, B: Fn(usize) -> MorkBlockId>(
    viewer: &Viewer,
    body: Body,
    actor_box: &mut ActorBox<S>,
    out_light: &mut BodyLight,
    table: &MorkBlockTable,
    sky: SkyLevels,
    point_lights: &[(VoxelPos, u8)],
    beams: &[Beam],
    column_tops: impl FnMut(ColumnPos, &mut ColumnTops) -> bool,
    chunk_blocks: impl FnMut(ChunkPos) -> Option<B>,
    mut opaque: impl FnMut(VoxelPos) -> bool,
) -> Verdict {
    if !viewer.in_range_and_fov(body) {
        return Verdict::OutOfSight;
    }
    if !out_light.compute(actor_box, body, table, sky, point_lights, beams, column_tops, chunk_blocks, &mut opaque) {
        return Verdict::Unavailable;
    }
    viewer.judge_lit(out_light, opaque)
}

#[cfg(test)]
mod tests;
