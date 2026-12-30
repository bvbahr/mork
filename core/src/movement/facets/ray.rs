//! Exact ray intersection against faceted ground: shares the `i16` corner depths, voxel marks and
//! strict `depth > 0` tie of [`ChunkGround`] and [`super::step`] so what a ray hits is what the
//! mesh draws and what a body stands on.
//!
//! All arithmetic is IEEE-754 basic operations (`+`, `-`, `*`, `/`, `sqrt`) on `f64` with no
//! trigonometry, anchored at the ray's starting chunk so client and server walk the same ray to
//! the bit from any place in the world (`D-6YBFH3WEBI7SLHEA`, `D-NSOU4ADVCOQXUYOB`).

use super::depth::{self, TETRAHEDRA};
use super::shapes;
use super::{CELL_VOXELS, CHUNK_CELLS, ChunkGround, Ground, METRE, Mark, R_PLANT_MAX, VOXEL};
use crate::actors::position::MorkPosition;
use crate::world::block::Facing;
use crate::world::coords::{ChunkPos, ColumnPos, EDGE, SHIFT, VOXEL_METRES, VoxelPos};
use crate::world::plants::PlantId;
use crate::world::shape::{PARTS, SolidShape};

#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "chunk edge is 16 voxels")]
const CHUNK_VOXELS: i32 = EDGE as i32;
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "cell edge is 4 voxels")]
const CELL_SPAN: i32 = CELL_VOXELS as i32;

/// How a ray met solid matter inside a voxel. Of a slant, its slope is met as a facet and its other sides as faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitKind {
    /// The ray started inside a whole cube or strictly inside natural ground (`depth > 0`) or a shape.
    Inside,
    /// The ray entered a whole cube or the solid cut face of an unmarked voxel through a voxel
    /// face, or met an upright side or the bottom or top of a shape; holds the face's outward unit normal.
    Face([i32; 3]),
    /// The ray crossed the natural ground's depth-zero facet inside an unmarked voxel, or a slant's slope; holds
    /// the depth's gradient (pointing into the ground, so `-gradient` faces outward).
    Facet([i32; 3]),
}

/// The first solid voxel a ray meets on faceted ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// The hit voxel in world coordinates.
    pub voxel: VoxelPos,
    /// Distance along the ray in metres (`<= reach`).
    pub distance: f32,
    /// How the ray met the voxel.
    pub kind: HitKind,
    /// The voxel the ray stepped from to enter `voxel`, or `None` when the ray started inside
    /// `voxel`.
    pub before: Option<VoxelPos>,
}

/// Outcome of casting a ray against faceted ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cast {
    /// Hit solid ground or a whole cube within reach.
    Hit(Hit),
    /// Nothing solid was hit within reach; every chunk visited was held.
    Miss,
    /// The ray entered a voxel whose chunk or voxel state was not held before hitting anything.
    Unheld(VoxelPos),
}

/// The first standing plant cylinder met by a ray.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlantHit {
    pub id: PlantId,
    /// Distance along the ray in metres (`<= reach`).
    pub distance: f32,
}

/// Outcome of casting a ray against standing plant cylinders on faceted ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlantCast {
    Hit(PlantHit),
    Miss,
    /// The ray entered an unheld plant column at the given distance in metres before any nearer
    /// plant hit.
    Unheld(f32),
}

/// Combined outcome of casting one ray against both faceted ground/blocks and standing plants.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CombinedCast {
    /// Hit solid ground or a whole cube ahead of any standing plant.
    Voxel(Hit),
    /// Hit a standing plant cylinder strictly ahead of any solid voxel.
    Plant(PlantHit),
    /// Hit neither within reach, and every visited chunk and plant column was held.
    Miss,
    /// Entered an unheld voxel before hitting anything nearer.
    Unheld(VoxelPos),
    /// Entered an unheld plant column before hitting anything nearer.
    UnheldPlant,
}

/// Returns the entry parameter `t_enter` in `[0.0, reach_m]` where the 2D ray
/// `p0 + t * dir` intersects `[low_x, high_x] x [low_z, high_z]`, or `None` if it misses.
fn ray_enters_xz_slab(p0: [f64; 3], dir: [f64; 3], reach_m: f64, low: [f64; 2], high: [f64; 2]) -> Option<f64> {
    let mut t0 = 0.0_f64;
    let mut t1 = reach_m;
    for (axis, slab_idx) in [(0usize, 0usize), (2usize, 1usize)] {
        if dir[axis] == 0.0 {
            if p0[axis] < low[slab_idx] || p0[axis] > high[slab_idx] {
                return None;
            }
        } else {
            let a = (low[slab_idx] - p0[axis]) / dir[axis];
            let b = (high[slab_idx] - p0[axis]) / dir[axis];
            t0 = t0.max(a.min(b));
            t1 = t1.min(a.max(b));
            if t0 > t1 {
                return None;
            }
        }
    }
    Some(t0)
}

/// Exact `f64` ray-vs-finite-vertical-cylinder intersection distance in `[0.0, reach_m]`.
#[allow(clippy::cast_precision_loss, reason = "chunk-local facet offsets and power-of-two scale fit cleanly in f64")]
fn plant_cylinder_hit(
    p0: [f64; 3],
    dir: [f64; 3],
    reach_m: f64,
    origin_u: [i64; 3],
    plant: crate::world::plants::Plant,
    kind: &crate::world::plants::PlantKind,
) -> Option<f64> {
    let inv_metre = 1.0_f64 / f64::from(METRE);
    let [plant_x, plant_z] = plant.centre_units();
    let pcx = (plant_x - origin_u[0]) as f64 * inv_metre;
    let pcz = (plant_z - origin_u[2]) as f64 * inv_metre;
    let base_y = (plant.base_y_units(kind) - origin_u[1]) as f64 * inv_metre;
    let top_y = (plant.top_y_units(kind) - origin_u[1]) as f64 * inv_metre;
    let radius = f64::from(kind.radius_units()) * inv_metre;

    let (ty0, ty1) = if dir[1] == 0.0 {
        if p0[1] < base_y || p0[1] >= top_y {
            return None;
        }
        (0.0, reach_m)
    } else {
        let ta = (base_y - p0[1]) / dir[1];
        let tb = (top_y - p0[1]) / dir[1];
        let lo = ta.min(tb).max(0.0);
        let hi = ta.max(tb).min(reach_m);
        if lo > hi {
            return None;
        }
        (lo, hi)
    };

    let dx = p0[0] - pcx;
    let dz = p0[2] - pcz;
    let a = dir[0] * dir[0] + dir[2] * dir[2];
    let b = dx * dir[0] + dz * dir[2];
    let c = dx * dx + dz * dz - radius * radius;
    if a == 0.0 {
        return (c < 0.0).then_some(ty0);
    }
    let disc = b * b - a * c;
    if disc <= 0.0 {
        return None;
    }
    let sq = disc.sqrt();
    let t0 = ty0.max((-b - sq) / a);
    let t1 = ty1.min((-b + sq) / a);
    (t0 <= t1).then_some(t0)
}

/// Casts a ray from `from` along `direction` up to `reach` metres against standing plant cylinders
/// in `ground`, anchored in `from.chunk` with IEEE-754 `f64` arithmetic and zero allocation.
#[must_use]
#[allow(clippy::cast_possible_truncation, reason = "chunk-local ray extents and metres fit i32 and f32 cleanly")]
pub fn cast_plants(from: &MorkPosition, direction: [i16; 3], reach: f32, ground: &impl Ground) -> PlantCast {
    let Some(rules) = ground.plant_rules() else {
        return PlantCast::Miss;
    };
    if !reach.is_finite() || reach < 0.0 || !from.is_valid() || direction == [0; 3] {
        return PlantCast::Miss;
    }
    let raw = direction.map(f64::from);
    let length = (raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2]).sqrt();
    if !(length.is_finite() && length > 0.0) {
        return PlantCast::Miss;
    }
    let dir = raw.map(|part| part / length);
    let p0 = from.offset.map(f64::from);
    let reach_m = f64::from(reach);
    let r_max_m = f64::from(R_PLANT_MAX) / f64::from(METRE);
    let chunk_m = f64::from(CHUNK_VOXELS) * f64::from(VOXEL_METRES);
    let chunk_u = i64::from(CHUNK_VOXELS) * i64::from(VOXEL);
    let origin_u = from.chunk.map(|c| i64::from(c) * chunk_u);

    let end_x = p0[0] + dir[0] * reach_m;
    let end_z = p0[2] + dir[2] * reach_m;
    let cx0 = ((p0[0].min(end_x) - r_max_m) / chunk_m).floor() as i32;
    let cx1 = ((p0[0].max(end_x) + r_max_m) / chunk_m).floor() as i32;
    let cz0 = ((p0[2].min(end_z) - r_max_m) / chunk_m).floor() as i32;
    let cz1 = ((p0[2].max(end_z) + r_max_m) / chunk_m).floor() as i32;

    let mut best: Option<(f64, PlantId)> = None;
    let mut earliest_unheld: Option<f64> = None;

    for cz in cz0..=cz1 {
        for cx in cx0..=cx1 {
            let (Some(wx), Some(wz)) = (from.chunk[0].checked_add(cx), from.chunk[2].checked_add(cz)) else {
                continue;
            };
            let col = ColumnPos::new(wx, wz);
            if !col.in_chunk_world() {
                continue;
            }
            let slab_low = [f64::from(cx) * chunk_m - r_max_m, f64::from(cz) * chunk_m - r_max_m];
            let slab_high = [f64::from(cx + 1) * chunk_m + r_max_m, f64::from(cz + 1) * chunk_m + r_max_m];
            let Some(slab_enter) = ray_enters_xz_slab(p0, dir, reach_m, slab_low, slab_high) else {
                continue;
            };
            let Some(col_plants) = ground.plant_column(col) else {
                earliest_unheld = Some(earliest_unheld.map_or(slab_enter, |cur| cur.min(slab_enter)));
                continue;
            };
            for (id, plant) in col_plants.iter(col) {
                let Some(t_hit) = plant_cylinder_hit(p0, dir, reach_m, origin_u, plant, rules.kind(plant.kind)) else {
                    continue;
                };
                if best.is_none_or(|(bt, bid)| t_hit < bt || (t_hit.to_bits() == bt.to_bits() && id < bid)) {
                    best = Some((t_hit, id));
                }
            }
        }
    }

    match (best, earliest_unheld) {
        (Some((t, id)), Some(tu)) if t <= tu => PlantCast::Hit(PlantHit { id, distance: t as f32 }),
        (Some((t, id)), None) => PlantCast::Hit(PlantHit { id, distance: t as f32 }),
        (_, Some(tu)) => PlantCast::Unheld(tu as f32),
        (None, None) => PlantCast::Miss,
    }
}

/// Entry distance in metres along the ray `from + t * dir` into voxel `at`'s AABB, or `None` if
/// the ray does not meet `at` within `[0, reach]`.
#[allow(clippy::cast_precision_loss, reason = "chunk-local voxel offsets fit cleanly in f64")]
fn ray_enters_voxel_m(from: &MorkPosition, direction: [i16; 3], reach: f32, at: VoxelPos) -> Option<f64> {
    let raw = direction.map(f64::from);
    let length = (raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2]).sqrt();
    if !(length.is_finite() && length > 0.0) {
        return None;
    }
    let dir = raw.map(|part| part / length);
    let p0 = from.offset.map(f64::from);
    let voxel_m = f64::from(VOXEL_METRES);
    let origin_v = from.chunk.map(|c| i64::from(c) * i64::from(CHUNK_VOXELS));
    let low = [
        (i64::from(at.x) - origin_v[0]) as f64 * voxel_m,
        (i64::from(at.y) - origin_v[1]) as f64 * voxel_m,
        (i64::from(at.z) - origin_v[2]) as f64 * voxel_m,
    ];
    let high = low.map(|c| c + voxel_m);
    let mut t0 = 0.0_f64;
    let mut t1 = f64::from(reach);
    for axis in 0..3 {
        if dir[axis] == 0.0 {
            if p0[axis] < low[axis] || p0[axis] > high[axis] {
                return None;
            }
        } else {
            let a = (low[axis] - p0[axis]) / dir[axis];
            let b = (high[axis] - p0[axis]) / dir[axis];
            t0 = t0.max(a.min(b));
            t1 = t1.min(a.max(b));
            if t0 > t1 {
                return None;
            }
        }
    }
    Some(t0)
}

/// Casts a ray against both faceted ground/blocks (via `mark`) and standing plants in `ground`,
/// returning whichever solid surface is met first. When `ground.plant_rules()` is `None`,
/// performs no plant work beyond checking that option.
#[must_use]
pub fn cast_with_plants(
    from: &MorkPosition,
    direction: [i16; 3],
    reach: f32,
    ground: &impl Ground,
    mark: impl Fn(VoxelPos) -> Option<Option<Mark>>,
) -> CombinedCast {
    let voxel = cast_with_marks(from, direction, reach, ground, mark);
    let plant = cast_plants(from, direction, reach, ground);
    match (voxel, plant) {
        (Cast::Hit(vh), PlantCast::Hit(ph)) => {
            if ph.distance < vh.distance {
                CombinedCast::Plant(ph)
            } else {
                CombinedCast::Voxel(vh)
            }
        }
        (Cast::Hit(vh), PlantCast::Unheld(tu)) => {
            if tu <= vh.distance {
                CombinedCast::UnheldPlant
            } else {
                CombinedCast::Voxel(vh)
            }
        }
        (Cast::Hit(vh), PlantCast::Miss) => CombinedCast::Voxel(vh),
        (Cast::Miss, PlantCast::Hit(ph)) => CombinedCast::Plant(ph),
        (Cast::Miss, PlantCast::Unheld(_)) => CombinedCast::UnheldPlant,
        (Cast::Miss, PlantCast::Miss) => CombinedCast::Miss,
        (Cast::Unheld(at), PlantCast::Hit(ph)) => {
            if ray_enters_voxel_m(from, direction, reach, at).is_none_or(|tv| f64::from(ph.distance) < tv) {
                CombinedCast::Plant(ph)
            } else {
                CombinedCast::Unheld(at)
            }
        }
        (Cast::Unheld(at), PlantCast::Unheld(tu)) => {
            if ray_enters_voxel_m(from, direction, reach, at).is_some_and(|tv| tv <= f64::from(tu)) {
                CombinedCast::Unheld(at)
            } else {
                CombinedCast::UnheldPlant
            }
        }
        (Cast::Unheld(at), PlantCast::Miss) => CombinedCast::Unheld(at),
    }
}

/// The voxel face that a tetrahedron's outward plane normal (`-gradient`) faces most, breaking
/// ties in `Y > X > Z` order (matching `look_ground::field::faces`).
#[must_use]
pub fn face_of_gradient(grows: [i32; 3]) -> [i32; 3] {
    let outward = grows.map(|g| -i64::from(g));
    if outward == [0; 3] {
        return [0, 1, 0];
    }
    let most = (0..3).fold(1, |m, i| if outward[i].abs() > outward[m].abs() { i } else { m });
    let mut side = [0; 3];
    side[most] = if outward[most] < 0 { -1 } else { 1 };
    side
}

/// Casts a ray from `from` along `direction` up to `reach` metres against `ground`, reading voxel
/// marks directly from [`ChunkGround::mark`].
#[must_use]
pub fn cast(from: &MorkPosition, direction: [i16; 3], reach: f32, ground: &impl Ground) -> Cast {
    cast_inner(from, direction, reach, ground, |_, chunk, in_chunk| Some(chunk.mark(in_chunk)))
}

/// Casts a ray from `from` along `direction` up to `reach` metres against `ground`, resolving each
/// visited voxel's mark through `mark` (`None` signals an unheld voxel and stops the ray as
/// [`Cast::Unheld`]).
#[must_use]
pub fn cast_with_marks(
    from: &MorkPosition,
    direction: [i16; 3],
    reach: f32,
    ground: &impl Ground,
    mark: impl Fn(VoxelPos) -> Option<Option<Mark>>,
) -> Cast {
    cast_inner(from, direction, reach, ground, |at, _, _| mark(at))
}

#[allow(clippy::cast_possible_truncation, reason = "a hit's distance is told in f32")]
fn cast_inner<G: Ground>(
    from: &MorkPosition,
    direction: [i16; 3],
    reach: f32,
    ground: &G,
    mark: impl Fn(VoxelPos, &ChunkGround, [usize; 3]) -> Option<Option<Mark>>,
) -> Cast {
    if !reach.is_finite() || reach < 0.0 || !from.is_valid() || direction == [0; 3] {
        return Cast::Miss;
    }
    let raw = direction.map(f64::from);
    let length = (raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2]).sqrt();
    if !(length.is_finite() && length > 0.0) {
        return Cast::Miss;
    }
    let voxel_m = f64::from(VOXEL_METRES);
    // `VOXEL_METRES` is 0.5 (a power of two), so converting offsets and reach to voxel lengths is exact.
    let eyes = from.offset.map(|c| f64::from(c) / voxel_m);
    let mut walk = Walk::new(eyes, raw, f64::from(reach) / voxel_m / length);
    let mut cached: Option<(ChunkPos, Option<&ChunkGround>)> = None;
    let base_voxel = from.chunk.map(|c| c << SHIFT);
    let in_world = |voxel: [i32; 3]| {
        VoxelPos::new(
            base_voxel[0].wrapping_add(voxel[0]),
            base_voxel[1].wrapping_add(voxel[1]),
            base_voxel[2].wrapping_add(voxel[2]),
        )
    };
    loop {
        let world_at = in_world(walk.voxel);
        let (held, in_chunk) = chunk_of(ground, from.chunk, walk.voxel, &mut cached);
        let Some(chunk) = held else {
            return Cast::Unheld(world_at);
        };
        let Some(voxel_mark) = mark(world_at, chunk, in_chunk) else {
            return Cast::Unheld(world_at);
        };
        let stay = walk.stay();
        if let Some((t, kind)) = walk.meets(&stay, chunk, in_chunk, voxel_mark) {
            let before = walk.entered.map(|axis| {
                let mut from = walk.voxel;
                from[axis] = from[axis].wrapping_sub(walk.step[axis]);
                in_world(from)
            });
            return Cast::Hit(Hit { voxel: world_at, distance: (t * length * voxel_m) as f32, kind, before });
        }
        if !walk.cross(&stay) {
            return Cast::Miss;
        }
    }
}

/// The held chunk of the voxel `at`, told from the low corner of `base_chunk`, and where in it the voxel lies. The
/// chunk looked up last is kept in `cached`.
#[allow(clippy::cast_sign_loss, reason = "local offsets lie in 0..16")]
pub(super) fn chunk_of<'a, G: Ground>(
    ground: &'a G,
    base_chunk: [i32; 3],
    at: [i32; 3],
    cached: &mut Option<(ChunkPos, Option<&'a ChunkGround>)>,
) -> (Option<&'a ChunkGround>, [usize; 3]) {
    let pos = ChunkPos::new(
        base_chunk[0].wrapping_add(at[0].div_euclid(CHUNK_VOXELS)),
        base_chunk[1].wrapping_add(at[1].div_euclid(CHUNK_VOXELS)),
        base_chunk[2].wrapping_add(at[2].div_euclid(CHUNK_VOXELS)),
    );
    let held = match *cached {
        Some((last, chunk)) if last == pos => chunk,
        _ => {
            let chunk = ground.chunk(pos);
            *cached = Some((pos, chunk));
            chunk
        }
    };
    (held, at.map(|c| c.rem_euclid(CHUNK_VOXELS) as usize))
}

/// A ray's walk through the voxels it crosses, one at a time: the aim's, a blow's and the ladder's (`climb.rs`). Places
/// are in voxels, from the low corner of the chunk the ray starts in, and how far along it something is in multiples of
/// its direction, as that was given.
///
/// So where it meets a plane is one division, of what is exact by what is exact: the eyes lie on a grid of `EYE_GRID`,
/// and a plane on one of 1/16. Rounding keeps order, so planes met at once are so here too, and no way out of a box comes
/// before the way in for being rounded. For a direction of whole numbers, as an aim's, two that are not met at once are
/// told apart as well.
///
/// It starts in the voxel that rounding down gives, also on a face or an edge. Where it crosses several faces at once
/// it steps in the order down, -z, -x, +x, +z, up, which turned round is the order of the ray turned round, so that both
/// visit the same voxels. What lies at exactly the reach is met, and nothing past it.
pub(super) struct Walk {
    eyes: [f64; 3],
    dir: [f64; 3],
    reach: f64,
    step: [i32; 3],
    /// The axes in the order in which they step where they cross at once.
    order: [usize; 3],
    /// How far along the ray its voxel's far side is, across each axis.
    next: [f64; 3],
    pub(super) voxel: [i32; 3],
    t_enter: f64,
    /// The axis it stepped along into its voxel; none in the one it starts in.
    entered: Option<usize>,
}

/// What a walk's eyes are rounded to, in voxels, by adding and taking away what has this as its last place: 2^-28. Only
/// eyes within 2^-5 of a chunk's low side are changed by it.
const EYE_GRID: f64 = 1.5 * 16_777_216.0;

/// The order of a walk's axes by which of them fall, bit 0 of the place being x: down, -z, -x, +x, +z, up.
const ORDERS: [[usize; 3]; 8] =
    [[0, 2, 1], [0, 2, 1], [1, 0, 2], [1, 0, 2], [2, 0, 1], [2, 0, 1], [1, 2, 0], [1, 2, 0]];

/// A walk's way through the voxel it is in.
pub(super) struct Stay {
    /// The axis it steps along next.
    axis: usize,
    /// How far along the ray it leaves the voxel.
    leaves: f64,
    /// Where the way ends: at the reach, if that is first.
    end: f64,
}

impl Walk {
    #[allow(clippy::cast_possible_truncation, reason = "a ray starts within a chunk or its neighbour")]
    #[inline]
    pub(super) fn new(eyes: [f64; 3], dir: [f64; 3], reach: f64) -> Self {
        let eyes = eyes.map(|c| (c + EYE_GRID) - EYE_GRID);
        let step = dir.map(|d| if d > 0.0 { 1 } else { -i32::from(d < 0.0) });
        let falls = usize::from(step[0] < 0) | usize::from(step[1] < 0) << 1 | usize::from(step[2] < 0) << 2;
        // Rounded down, without the call that `floor` is where a processor's own is not counted on.
        let voxel = eyes.map(|c| c as i32 - i32::from(f64::from(c as i32) > c));
        let mut walk = Self {
            eyes,
            dir,
            reach,
            step,
            order: ORDERS[falls],
            next: [f64::INFINITY; 3],
            voxel,
            t_enter: 0.0,
            entered: None,
        };
        for axis in 0..3 {
            walk.next[axis] = walk.far_side(axis);
        }
        walk
    }

    /// How far along the ray it meets the plane across `axis` at `plane`, which lies on a grid of 1/16.
    fn meets_plane(&self, axis: usize, plane: f64) -> f64 {
        (plane - self.eyes[axis]) / self.dir[axis]
    }

    /// How far along the ray it leaves its voxel across `axis`.
    fn far_side(&self, axis: usize) -> f64 {
        if self.step[axis] == 0 {
            return f64::INFINITY;
        }
        self.meets_plane(axis, f64::from(self.voxel[axis] + i32::from(self.step[axis] > 0)))
    }

    #[inline]
    pub(super) fn stay(&self) -> Stay {
        let [first, second, third] = self.order;
        let axis = if self.next[second] < self.next[first] { second } else { first };
        let axis = if self.next[third] < self.next[axis] { third } else { axis };
        let leaves = self.next[axis];
        Stay { axis, leaves, end: leaves.min(self.reach) }
    }

    /// Steps to the next voxel; whether there is one within the reach.
    #[inline]
    pub(super) fn cross(&mut self, stay: &Stay) -> bool {
        if stay.leaves > self.reach || !stay.leaves.is_finite() {
            return false;
        }
        let axis = stay.axis;
        self.voxel[axis] = self.voxel[axis].wrapping_add(self.step[axis]);
        self.t_enter = stay.leaves;
        self.next[axis] = self.far_side(axis);
        self.entered = Some(axis);
        true
    }

    /// How far along the ray it came into its voxel.
    pub(super) fn t_enter(&self) -> f64 {
        self.t_enter
    }

    /// Whether the ray only comes to its voxel at exactly the reach.
    pub(super) fn is_spent(&self) -> bool {
        self.t_enter >= self.reach
    }

    /// Where the ray goes through the side of its voxel that faces `facing`, from within, if it does so within the
    /// reach: where it crosses the panel of a ladder there. An edge of the side counts.
    pub(super) fn crosses_side(&self, stay: &Stay, facing: Facing) -> Option<f64> {
        let (axis, positive) = facing.direction();
        if self.step[axis] != if positive { 1 } else { -1 } {
            return None;
        }
        let along = self.next[axis];
        (along <= stay.leaves && along <= self.reach).then_some(along)
    }

    /// The face across `axis` that the ray enters something by, as its outward normal.
    fn side(&self, axis: usize) -> [i32; 3] {
        std::array::from_fn(|along| if along == axis { -self.step[axis] } else { 0 })
    }

    /// What the ray meets where it comes into its voxel, if that is solid there.
    fn at_entry(&self) -> (f64, HitKind) {
        (self.t_enter + 0.0, self.entered.map_or(HitKind::Inside, |axis| HitKind::Face(self.side(axis))))
    }

    /// Where on its `stay` in its voxel the ray meets something solid, and how. The voxel is `in_chunk` of `chunk` and
    /// holds `mark`.
    #[inline(always)]
    #[allow(clippy::inline_always, reason = "a call for each voxel makes a ray a sixth to a third dearer")]
    pub(super) fn meets(
        &self,
        stay: &Stay,
        chunk: &ChunkGround,
        in_chunk: [usize; 3],
        mark: Option<Mark>,
    ) -> Option<(f64, HitKind)> {
        match mark {
            Some(Mark::Whole) => return Some(self.at_entry()),
            Some(Mark::Shaped(shape)) => return self.meets_shape(stay, shape),
            Some(Mark::Nothing) => return None,
            None => {}
        }
        let cell_idx = in_chunk[0] / CELL_VOXELS
            + CHUNK_CELLS * (in_chunk[2] / CELL_VOXELS + CHUNK_CELLS * (in_chunk[1] / CELL_VOXELS));
        if chunk.solid >> cell_idx & 1 != 0 {
            return Some(self.at_entry());
        }
        if chunk.open >> cell_idx & 1 != 0 {
            return None;
        }
        let cell_base = self.voxel.map(|c| f64::from(c.div_euclid(CELL_SPAN) * CELL_SPAN));
        let q0 = std::array::from_fn(|i| self.eyes[i] - cell_base[i]);
        let nodes = chunk.cell(cell_idx).map(i32::from);
        // A voxel the ground only touches is not met, whatever rounding says. Asked last, since it costs the most.
        let (t, mixed) =
            mixed_ray_hit(&nodes, q0, self.dir, self.t_enter, stay.end).filter(|_| chunk.holds_ground(in_chunk))?;
        Some(match mixed {
            MixedHit::AtEntry => (t, self.at_entry().1),
            MixedHit::Facet(grows) => (t, HitKind::Facet(grows)),
        })
    }

    #[inline(never)] // so that ground without shapes does not carry it
    fn meets_shape(&self, stay: &Stay, shape: SolidShape) -> Option<(f64, HitKind)> {
        match shape {
            SolidShape::Slant(uphill) => self.meets_slant(stay, uphill),
            SolidShape::Post | SolidShape::Panel(_) => self.meets_thin(shape.thin()?),
        }
    }

    /// Meets a slant that rises toward `uphill`. Its bottom and its back are walls, met also where the ray only touches
    /// their edge, so that nothing passes between two courses of a roof.
    fn meets_slant(&self, stay: &Stay, uphill: Facing) -> Option<(f64, HitKind)> {
        let (rises_on, positive) = uphill.direction();
        let is_wall = |axis: usize, goes_up: bool| match axis {
            1 => goes_up,
            _ => axis == rises_on && goes_up != positive,
        };
        // How far under the slope the eyes are, were it to go on to there, and how much farther each multiple gets.
        let [run, up] = [rises_on, 1].map(|axis| self.eyes[axis] - f64::from(self.voxel[axis]));
        let begins = if positive { run - up } else { 1.0 - run - up };
        let gains = if positive { self.dir[rises_on] } else { -self.dir[rises_on] } - self.dir[1];
        let crosses = -begins / gains;
        let is_under_at_entry = if gains > 0.0 {
            crosses < self.t_enter
        } else if gains < 0.0 {
            crosses > self.t_enter
        } else {
            begins > 0.0
        };
        if is_under_at_entry || self.entered.is_some_and(|axis| is_wall(axis, self.step[axis] > 0)) {
            return Some(self.at_entry());
        }
        let t = if gains > 0.0 && crosses < stay.leaves && crosses <= self.reach {
            crosses
        } else if stay.leaves <= self.reach && is_wall(stay.axis, self.step[stay.axis] < 0) {
            // Over the slope and out by a wall is only by the edge they share.
            stay.leaves
        } else {
            return None;
        };
        Some((t + 0.0, HitKind::Facet(shapes::slope(uphill))))
    }

    /// Meets the thin box of a post or a panel, told in parts of its voxel. One that is only touched is not met; but a
    /// side of the box that is its voxel's whole side goes by the voxel, so that nothing passes between two that stand
    /// on each other.
    fn meets_thin(&self, [low, high]: [[i32; 3]; 2]) -> Option<(f64, HitKind)> {
        let place = |axis: usize, part: i32| f64::from(self.voxel[axis]) + f64::from(part) / f64::from(PARTS);
        let (mut enters, mut leaves, mut by) = (f64::NEG_INFINITY, f64::INFINITY, None);
        for axis in self.order {
            let [low, high] = [low[axis], high[axis]].map(|part| place(axis, part));
            let (near, far) = match self.step[axis] {
                0 if high - low < 1.0 && !(low < self.eyes[axis] && self.eyes[axis] < high) => return None,
                0 => continue,
                1 => (low, high),
                _ => (high, low),
            };
            let meets = self.meets_plane(axis, near);
            if meets >= enters {
                (enters, by) = (meets, Some(axis));
            }
            leaves = leaves.min(self.meets_plane(axis, far));
        }
        if enters >= leaves || leaves <= 0.0 || enters > self.reach {
            return None;
        }
        if enters < 0.0 {
            return Some((0.0, HitKind::Inside));
        }
        Some((enters + 0.0, HitKind::Face(self.side(by?))))
    }
}

enum MixedHit {
    /// Depth was already strictly positive at `t_enter` (either inside ground or on a cut face).
    AtEntry,
    /// Crossed from `depth <= 0` into `depth > 0` across a tetrahedron's zero plane.
    Facet([i32; 3]),
}

/// Earliest `t` in `[t_enter, t_exit]` where the cell's piecewise-linear depth at `q0 + t * dir`
/// is strictly above 0.
#[inline(always)]
#[allow(clippy::inline_always, reason = "a call for each voxel makes a ray a sixth to a third dearer")]
fn mixed_ray_hit(nodes: &[i32; 8], q0: [f64; 3], dir: [f64; 3], t_enter: f64, t_exit: f64) -> Option<(f64, MixedHit)> {
    let mut splits = [t_enter, t_exit, 0.0, 0.0, 0.0];
    let mut len = 2_usize;
    for (a, b) in [(0, 1), (0, 2), (1, 2)] {
        let dv = dir[a] - dir[b];
        if dv != 0.0 {
            let t = -(q0[a] - q0[b]) / dv;
            if t > t_enter && t < t_exit {
                splits[len] = t;
                len += 1;
            }
        }
    }
    for i in 1..len {
        let key = splits[i];
        let mut j = i;
        while j > 0 && splits[j - 1] > key {
            splits[j] = splits[j - 1];
            j -= 1;
        }
        splits[j] = key;
    }

    let cell_span = f64::from(CELL_SPAN);
    let base_depth = f64::from(nodes[0]) * cell_span;
    let eval = |t: f64, grows: [i32; 3]| -> f64 {
        (0..3).fold(base_depth, |sum, i| sum + f64::from(grows[i]) * (q0[i] + dir[i] * t))
    };

    for k in 0..len - 1 {
        let (a_t, b_t) = (splits[k], splits[k + 1]);
        let mid_t = f64::midpoint(a_t, b_t);
        let qm: [f64; 3] = std::array::from_fn(|i| q0[i] + dir[i] * mid_t);
        let tet = (0..TETRAHEDRA)
            .find(|&t| {
                let [a, b, c] = depth::axes(t);
                qm[a] >= qm[b] && qm[b] >= qm[c]
            })
            .unwrap_or(0);
        let grows = depth::gradient(nodes, tet);
        let d_a = eval(a_t, grows);
        if d_a > 0.0 {
            let kind = if k == 0 { MixedHit::AtEntry } else { MixedHit::Facet(grows) };
            return Some((a_t, kind));
        }
        if b_t > a_t {
            let d_b = eval(b_t, grows);
            if d_b > 0.0 {
                let frac = (-d_a) / (d_b - d_a);
                return Some((a_t + (b_t - a_t) * frac, MixedHit::Facet(grows)));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::movement::facets::{NODES, NODES_A_SIDE};
    use crate::world::coords::local_xyz;

    struct MapGround(BTreeMap<ChunkPos, ChunkGround>);

    impl Ground for MapGround {
        fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
            self.0.get(&at)
        }
    }

    /// Builds a chunk whose corner depths come from `f(wx, wy, wz)` in world voxel coordinates.
    fn chunk_from(pos: ChunkPos, f: impl Fn(i32, i32, i32) -> i32) -> ChunkGround {
        let mut nodes = [0_i16; NODES];
        let base = pos.voxel(0);
        for y in 0..NODES_A_SIDE {
            for z in 0..NODES_A_SIDE {
                for x in 0..NODES_A_SIDE {
                    let wx = base.x + i32::try_from(x * CELL_VOXELS).expect("node fits i32");
                    let wy = base.y + i32::try_from(y * CELL_VOXELS).expect("node fits i32");
                    let wz = base.z + i32::try_from(z * CELL_VOXELS).expect("node fits i32");
                    nodes[x + NODES_A_SIDE * (z + NODES_A_SIDE * y)] =
                        i16::try_from(f(wx, wy, wz)).expect("depth fits i16");
                }
            }
        }
        ChunkGround::new(nodes)
    }

    fn look(dir: [f32; 3]) -> [i16; 3] {
        crate::build::Look::along(dir).expect("non-zero").parts()
    }

    #[test]
    fn ray_hits_sloped_facet_and_matches_depth_zero_surface() {
        // Plane `y = 4.0 + 0.5 * (x - 4.0)`: depth = (4 + 0.5*(x - 4) - y) * 256 = (256*(4 - y) + 128*(x - 4)).
        let origin = ChunkPos::new(0, 0, 0);
        let cg = chunk_from(origin, |x, y, _| 256 * (4 - y) + 128 * (x - 4));
        let mut map = BTreeMap::new();
        map.insert(origin, cg);
        let ground = MapGround(map);

        // Straight down at x = 6.5 (surface at y = 5.25 -> inside voxel y = 5) from y = 9.0 (4.5 m).
        let from = MorkPosition::of_voxel_centre([6, 9, 4]); // (3.25, 4.75, 2.25) m -> voxel (6.5, 9.5, 4.5)
        let Cast::Hit(hit) = cast(&from, look([0.0, -1.0, 0.0]), 4.0, &ground) else {
            panic!("expected slope hit");
        };
        assert_eq!(hit.voxel, VoxelPos::new(6, 5, 4));
        // Distance from y = 9.5 to y = 5.25 is 4.25 voxels = 2.125 m.
        assert!((hit.distance - 2.125).abs() < 1e-4, "got {}", hit.distance);
        let HitKind::Facet(grows) = hit.kind else {
            panic!("expected facet hit, got {:?}", hit.kind);
        };
        // Normal points up and -x, strongest along +y.
        assert_eq!(face_of_gradient(grows), [0, 1, 0]);
        assert!(grows[0] > 0 && grows[1] < 0);
    }

    #[test]
    fn ray_hits_unmarked_sliver_and_tunnel_roof() {
        let origin = ChunkPos::new(0, 0, 0);
        // Gentle floor `y = 2.2`: voxel y=2 has middle at 2.5 (depth = -0.3 <= 0 -> open middle),
        // bottom at 2.0 (depth = +0.2 > 0 -> sliver!).
        let cg = chunk_from(origin, |_, y, _| 256 * (2 - y) + 51);
        let (lx, ly, lz) = local_xyz(VoxelPos::new(4, 2, 4).index());
        assert!(cg.sliver([lx, ly, lz]), "voxel y=2 must be a sliver");
        let mut map = BTreeMap::new();
        map.insert(origin, cg);
        let ground = MapGround(map);

        let from = MorkPosition::of_voxel_centre([4, 6, 4]);
        let Cast::Hit(hit) = cast(&from, look([0.0, -1.0, 0.0]), 4.0, &ground) else {
            panic!("expected sliver hit");
        };
        assert_eq!(hit.voxel, VoxelPos::new(4, 2, 4));
        assert!(matches!(hit.kind, HitKind::Facet(_)));

        // Overhanging tunnel roof: solid above y = 6.25 (`depth = (y - 6.25) * 256`).
        let roof = chunk_from(origin, |_, y, _| 256 * (y - 6) - 64);
        let mut roof_map = BTreeMap::new();
        roof_map.insert(origin, roof);
        let roof_ground = MapGround(roof_map);

        let from_below = MorkPosition::of_voxel_centre([4, 2, 4]);
        let Cast::Hit(roof_hit) = cast(&from_below, look([0.0, 1.0, 0.0]), 4.0, &roof_ground) else {
            panic!("expected tunnel roof hit");
        };
        assert_eq!(roof_hit.voxel, VoxelPos::new(4, 6, 4));
        let HitKind::Facet(grows) = roof_hit.kind else {
            panic!("expected roof facet, got {:?}", roof_hit.kind);
        };
        assert_eq!(face_of_gradient(grows), [0, -1, 0]);
    }

    #[test]
    fn ray_hits_cut_face_of_dug_natural_ground_and_respects_depth_zero_open_tie() {
        let origin = ChunkPos::new(0, 0, 0);
        // Solid natural ground everywhere, with voxel [4, 4, 4] dug out (`Mark::Nothing`).
        let mut cg = ChunkGround::new([256; NODES]);
        let (lx, ly, lz) = local_xyz(VoxelPos::new(4, 4, 4).index());
        cg.set_mark([lx, ly, lz], Some(Mark::Nothing));
        let mut map = BTreeMap::new();
        map.insert(origin, cg);
        let ground = MapGround(map);

        let from = MorkPosition::of_voxel_centre([4, 4, 4]);
        let Cast::Hit(hit) = cast(&from, look([1.0, 0.0, 0.0]), 4.0, &ground) else {
            panic!("expected cut face hit");
        };
        assert_eq!(hit.voxel, VoxelPos::new(5, 4, 4));
        assert_eq!(hit.kind, HitKind::Face([-1, 0, 0]));
        assert_eq!(hit.before, Some(VoxelPos::new(4, 4, 4)));

        // Depth == 0 everywhere is open, never hit.
        let mut zero_map = BTreeMap::new();
        zero_map.insert(origin, ChunkGround::new([0; NODES]));
        assert_eq!(cast(&from, look([1.0, 0.0, 0.0]), 4.0, &MapGround(zero_map)), Cast::Miss);

        // Ray grazing along the exact `depth == 0` plane (`y = 2.5`, inside mixed voxel y=2
        // where depth is +128 at y=2 and -128 at y=3) never hits because depth == 0 is open.
        let flat = chunk_from(origin, |_, y, _| 256 * (2 - y) + 128);
        let mut flat_map = BTreeMap::new();
        flat_map.insert(origin, flat);
        let on_plane = MorkPosition { chunk: [0, 0, 0], offset: [2.25, 1.25, 2.25] }; // y = 2.5 voxels
        assert_eq!(cast(&on_plane, look([1.0, 0.0, 0.0]), 4.0, &MapGround(flat_map)), Cast::Miss);
    }

    #[test]
    fn ray_stops_at_unheld_chunk_with_unheld() {
        let origin = ChunkPos::new(0, 0, 0);
        let mut map = BTreeMap::new();
        map.insert(origin, ChunkGround::new([-256; NODES]));
        let ground = MapGround(map);

        let from = MorkPosition::of_voxel_centre([14, 4, 4]);
        assert_eq!(cast(&from, look([1.0, 0.0, 0.0]), 4.0, &ground), Cast::Unheld(VoxelPos::new(16, 4, 4)));
    }
}
