//! Limb-by-limb flashlight shadows on actors: for each live beam, a worker (or the main thread on
//! picture runs) builds one bit-record per actor the beam looks into, one bit a bone (clear = 1,
//! shadowed or vertexless = 0). A figure proved clear from its feet up gets every vertex-bearing
//! bone set without walking; otherwise bones inside a proved upper span are set without walking and
//! the rest are walked to each bone's posed middle.

use super::{BEAM_BOX_SIDE, Beam, MorkBounds, OpacityBox, PROOF_FLOORS, Walk, beam_box_origin, proof_from};
use crate::actors::position::MorkPosition;
use crate::actors::table::MorkActorHandle;
use crate::world::coords::{SHIFT, VOXELS_PER_METRE};

/// One drawn actor's pose for flashlight shading: its handle, bone count, and bounding box in
/// metres from the snapshot's origin (`bounds.low[1]` is its feet). Its posed bone middles lie in
/// the snapshot's middles slice at `[index * max_bones .. index * max_bones + bones]`, with a
/// non-finite `y` for any bone that owns no vertices.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShadeActorPose {
    pub handle: MorkActorHandle,
    pub bones: u32,
    pub bounds: MorkBounds,
}

/// The read-only pose snapshot `shade_beam_snapshot` shades against one beam.
#[derive(Clone, Copy)]
pub struct ShadeSnapshot<'a> {
    pub origin: MorkPosition,
    pub actors: &'a [ShadeActorPose],
    pub middles: &'a [[f32; 3]],
    pub max_bones: usize,
}

/// The `u32` words needed to hold one shadow bit per bone for a rig of `bones` bones.
pub const fn shade_words_for(bones: usize) -> usize {
    bones.div_ceil(32)
}

/// Whether two posed bone middles are unchanged: exact equality with no threshold, treating two
/// vertexless bones (non-finite `y`) as unchanged rather than unequal.
#[allow(clippy::float_cmp)] // exact change test: no threshold, NaN-for-vertexless stays unchanged
pub fn middle_same(a: [f32; 3], b: [f32; 3]) -> bool {
    if !a[1].is_finite() && !b[1].is_finite() {
        return true;
    }
    a[1].is_finite() && b[1].is_finite() && a == b
}

/// Whether two pose snapshots hold identical origins, drawn actors, bounds and bone middles (with
/// no threshold, treating vertexless NaN bones as unchanged).
pub fn shade_snapshots_match(a: &ShadeSnapshot<'_>, b: &ShadeSnapshot<'_>) -> bool {
    if a.origin != b.origin || a.max_bones != b.max_bones || a.actors.len() != b.actors.len() {
        return false;
    }
    for (index, (actor_a, actor_b)) in a.actors.iter().zip(b.actors).enumerate() {
        if actor_a != actor_b {
            return false;
        }
        let bones = actor_a.bones as usize;
        let base = index * a.max_bones;
        for bone in 0..bones {
            if !middle_same(a.middles[base + bone], b.middles[base + bone]) {
                return false;
            }
        }
    }
    true
}

impl OpacityBox<'_> {
    /// Whether the straight walk from `beam.eye` to `point` (both in `beam.frame` voxels) stays
    /// within this box and crosses no opaque voxel: matches the shader's `beam_clear` bounds check
    /// before walking so a bone past the box's edge never panics `walk`.
    #[allow(clippy::cast_possible_wrap)] // box side is a few dozen voxels
    pub fn sees(&self, beam: &Beam, point: [f32; 3]) -> bool {
        let origin = beam_box_origin(self.centre);
        let shift = [
            (beam.frame.x << SHIFT) - origin.x,
            (beam.frame.y << SHIFT) - origin.y,
            (beam.frame.z << SHIFT) - origin.z,
        ];
        let side = BEAM_BOX_SIDE as f32;
        for (axis, &offset) in shift.iter().enumerate() {
            let local_eye = beam.eye[axis] + offset as f32;
            let local_point = point[axis] + offset as f32;
            if !(local_eye >= 0.0 && local_eye < side && local_point >= -1.0 && local_point <= side + 1.0) {
                return false;
            }
        }
        let walk = Walk::new(beam.eye, point);
        let inside = 0..BEAM_BOX_SIDE as i32;
        for (axis, &offset) in shift.iter().enumerate() {
            let start = walk.voxel[axis] + offset;
            let end = start + walk.sign[axis] * walk.left[axis];
            if !(inside.contains(&start) && inside.contains(&end)) {
                return false;
            }
        }
        self.walk(beam.frame, walk)
    }

    /// Shades one actor's bones against `beam` through this box, writing one bit a bone into `out`
    /// (clear = 1, shadowed or vertexless = 0). `from` is the pose origin in `beam.frame` voxels
    /// (`proof_from`); `bounds` and `middles` are in metres from that origin. Returns `false`
    /// without touching `out` when the beam, widened by `BEAM_EDGE_COSINE` to cover the shader's
    /// soft edge, does not look into `bounds`.
    pub fn shade_actor(
        &self,
        beam: &Beam,
        from: [f32; 3],
        bounds: &MorkBounds,
        middles: &[[f32; 3]],
        out: &mut [u32],
    ) -> bool {
        let voxels = VOXELS_PER_METRE as f32;
        let low: [f32; 3] = std::array::from_fn(|axis| from[axis] + bounds.low[axis] * voxels);
        let high: [f32; 3] = std::array::from_fn(|axis| from[axis] + bounds.high[axis] * voxels);
        if !(0..3).all(|axis| low[axis] <= high[axis]) {
            return false;
        }
        if !beam.looks_into_widened(low, high) {
            return false;
        }
        out.fill(0);
        let over = |floor: f32| [low[0], low[1] + floor, low[2]];
        let proved = PROOF_FLOORS
            .into_iter()
            .enumerate()
            .find_map(|(i, floor)| self.clear_to(beam, over(floor), high).then_some((i, low[1] + floor)));
        if matches!(proved, Some((0, _))) {
            // Proved from the feet up: every bone with vertices is lit without walking.
            for (bone, middle) in middles.iter().enumerate() {
                if middle[1].is_finite() {
                    out[bone / 32] |= 1 << (bone % 32);
                }
            }
            return true;
        }
        for (bone, middle) in middles.iter().enumerate() {
            if !middle[1].is_finite() {
                continue;
            }
            let point: [f32; 3] = std::array::from_fn(|axis| from[axis] + middle[axis] * voxels);
            let clear = match proved {
                Some((_, floor_y))
                    if point[1] >= floor_y
                        && point[1] <= high[1]
                        && point[0] >= low[0]
                        && point[0] <= high[0]
                        && point[2] >= low[2]
                        && point[2] <= high[2] =>
                {
                    true
                }
                _ => self.sees(beam, point),
            };
            if clear {
                out[bone / 32] |= 1 << (bone % 32);
            }
        }
        true
    }
}

/// Shades every actor in `snapshot` against `beam` through `box_`, writing `gens_out[slot]` (the
/// actor's generation where the beam looks into it, 0 elsewhere) and its bone bits in
/// `words_out[slot * words_per_record ..]`. Shared by the worker job and the in-step path so their
/// records are bit-for-bit identical for the same poses and box.
pub fn shade_beam_snapshot(
    box_: &OpacityBox<'_>,
    beam: &Beam,
    snapshot: &ShadeSnapshot<'_>,
    gens_out: &mut [u32],
    words_out: &mut [u32],
) {
    gens_out.fill(0);
    let words_per_record = shade_words_for(snapshot.max_bones);
    if snapshot.actors.is_empty() || words_per_record == 0 {
        return;
    }
    let Some(from) = proof_from(beam.frame, &snapshot.origin) else { return };
    for (index, actor) in snapshot.actors.iter().enumerate() {
        let slot = actor.handle.slot as usize;
        let bones = actor.bones as usize;
        let middles = &snapshot.middles[index * snapshot.max_bones..index * snapshot.max_bones + bones];
        let out = &mut words_out[slot * words_per_record..(slot + 1) * words_per_record];
        if box_.shade_actor(beam, from, &actor.bounds, middles, out) {
            gens_out[slot] = actor.handle.generation;
        }
    }
}
