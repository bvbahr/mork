//! Whether a box overlaps the ground, and how far it gets along an axis. A sweep asks of the space the box newly
//! enters what the overlap asks of the box. That space only grows with the way gone, so the first contact is exact at
//! any speed: a box that was clear before a sweep is clear after it, and never ends on the far side of a thing.

use super::cells::Piece;
use super::depth::{TETRAHEDRA, greatest, shares};
use super::{Aabb, Axis, Cells};
use crate::world::plants::PlantId;

/// The face a sweep met.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    /// The side of a voxel marked whole, or of a shape but for a slant's slope: the voxel's place in voxels from the chunk the places are measured from.
    Cube([i32; 3]),
    /// The side of a voxel or cell with natural ground right behind it.
    Cut,
    /// A plane of the ground's depth or a slant's slope, with how the depth grows along x, y and z, in depth a cell's
    /// edge.
    Facet([i32; 3]),
    /// The vertical cylindrical wall of a standing plant, carrying its identity and inward
    /// horizontal normal `[px - bx, pz - bz]` at contact (same sign convention as [`Self::Facet`]).
    PlantSide(PlantId, [i32; 2]),
    /// The flat walkable top face of a rock (`PlantKind::flat_top() == true`).
    PlantTop,
    /// The end of what was gathered, or a chunk or map square that is not held. Nothing is known of what lies there.
    Unread,
}

/// The steepest ground that bears a body and may be walked up: the squared tangent of its slope, in 65536ths. A sweep
/// also tells of a facet within it ahead of steeper ones. Content sets it (`MorkWorldgen::walk_limit`).
///
/// cbindgen:ignore
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limit {
    squared: u32,
    /// The root of `squared` in 65536ths, rounded down, taken once here for the steps that ask it in every tick.
    tangent: u32,
}

impl Limit {
    /// Level ground alone, for a world without faceted ground, whose content names no slope and which never asks one.
    pub const LEVEL: Self = Self { squared: 0, tangent: 0 };

    /// The steepest slope a world may walk up, as a squared tangent: 64 degrees. Past it a window read for a body of
    /// the content's greatest box, `MAX_BODY_METRES` (a radius of 2 m, a height of 4 m), can take more than the
    /// `MOST_CELLS` cells, each 2 m a side, that a gather holds. The tightest is the drawing's search for the ground
    /// under a walker (`probe_faceted_walker` in the C API): across it takes 3 by 3 cells, which leaves 7 up and down,
    /// so 12 m of height; the box takes 4 m of it and the search 1 m each way, which leaves 6 m for the drop under the
    /// box's middle, √2 × 2 m × tan. So tan ≤ 2.12, or 64.7 degrees. The others have more room: a hunter's half-metre
    /// wall probe takes 4 by 3 cells and so 5 up and down, 3.6 m of rise in its 0.5 m, or 82 degrees; a door's search
    /// holds its rise to 1.5 m; and a step whose climb takes too many cells is refused by the kind's name
    /// (`walks_on_facets`).
    ///
    /// cbindgen:ignore
    pub const MOST_SQUARED_TANGENT: u32 = 275_497;

    /// The slope the game is played at, for tests that are not about the limit.
    #[cfg(any(test, feature = "test-hooks"))]
    pub const FIFTY_DEGREES: Self = Self::new(93_080).expect("within bounds");

    /// None above [`Self::MOST_SQUARED_TANGENT`].
    #[must_use]
    pub const fn new(squared_tangent: u32) -> Option<Self> {
        if squared_tangent > Self::MOST_SQUARED_TANGENT {
            return None;
        }
        #[allow(clippy::cast_possible_truncation, reason = "the root of 47 bits")]
        let tangent = ((squared_tangent as u64) << 16).isqrt() as u32;
        Some(Self { squared: squared_tangent, tangent })
    }

    /// Whether a facet whose depth grows by `[x, y, z]` faces up and is no steeper than the limit.
    #[must_use]
    pub fn holds(self, [x, y, z]: [i32; 3]) -> bool {
        let square = |c: i32| i64::from(c) * i64::from(c);
        y < 0 && (square(x) + square(z)) << 16 <= i64::from(self.squared) * square(y)
    }

    /// The limit's tangent in 65536ths, rounded down.
    #[must_use]
    pub fn tangent(self) -> i64 {
        i64::from(self.tangent)
    }

    /// How far a way of `dist` grid units rises at the limit, and two units of rounding. Kept to a quarter of an `i32`,
    /// past which no box is gathered, so that whoever adds a body's height to it stays in range.
    #[must_use]
    pub fn rise(self, dist: i32) -> i32 {
        let rise = (i64::from(dist.unsigned_abs()) * self.tangent()) >> 16;
        i32::try_from(rise).map_or(i32::MAX / 4, |rise| rise.min(i32::MAX / 4)) + 2
    }

    #[must_use]
    pub fn squared_tangent(self) -> i64 {
        i64::from(self.squared)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sweep {
    /// How far the box gets, with the sign of what was asked.
    pub moved: i32,
    /// What stopped it short of what was asked.
    pub met: Option<Face>,
}

/// Which facet is told of where a box meets several at one distance.
#[derive(Clone, Copy, PartialEq, Eq)]
enum First {
    /// One within the limit, as it is what bears a body or may be climbed.
    Gentle,
    /// The one that is no slope, or else the steepest kind: a body with its feet drawn up has what it could climb
    /// under it, and what still stops it stands beyond.
    Steep,
}

/// The nearest contact found so far.
struct Nearest {
    distance: i32,
    met: Option<(u8, Face)>,
    first: First,
}

impl Nearest {
    /// Of faces met at one distance, the first of these is told: a cube, a cut, a facet within the limit, a steeper
    /// one that faces up, any other; the facets the other way round where the steep come first.
    fn take(&mut self, limit: Limit, distance: i32, face: Face) {
        let rank = match face {
            Face::Cube(_) => 5,
            Face::Cut | Face::PlantTop => 4,
            Face::Facet(grows) if limit.holds(grows) => {
                if self.first == First::Gentle {
                    3
                } else {
                    1
                }
            }
            Face::Facet([_, y, _]) if y < 0 => 2,
            Face::Facet(_) if self.first == First::Steep => 3,
            Face::Facet(_) | Face::PlantSide(_, _) => 1,
            Face::Unread => 0,
        };
        if distance < self.distance || (distance == self.distance && self.met.is_none_or(|(other, _)| rank > other)) {
            (self.distance, self.met) = (distance, Some((rank, face)));
        }
    }
}

/// Ceiling of the integer square root of `n`: the smallest integer `h` with `h * h >= n`.
#[inline]
const fn ceil_isqrt(n: u128) -> u128 {
    let r = n.isqrt();
    if r * r < n { r + 1 } else { r }
}

/// Exact squared Euclidean distance from point `p` to the closed axis-aligned rectangle
/// `[low[0]..=high[0]] x [low[1]..=high[1]]` (including degenerate 1D segments).
#[inline]
fn point_rect_dist_sq(p: [i32; 2], low: [i32; 2], high: [i32; 2]) -> i128 {
    let qx = p[0].clamp(low[0], high[0]);
    let qz = p[1].clamp(low[1], high[1]);
    let dx = i128::from(qx) - i128::from(p[0]);
    let dz = i128::from(qz) - i128::from(p[1]);
    dx * dx + dz * dz
}

/// How often the contact is sought along tangents before it is sought by halves.
const TANGENTS: usize = 5;

impl Cells {
    /// Whether the box shares volume with solid ground (voxels and facets only, ignoring plants),
    /// or reaches past what may be read.
    #[must_use]
    pub fn overlaps_ground(&self, body: &Aabb) -> bool {
        let within = self.within;
        if (0..3).any(|i| body.low[i] < within.low[i] || body.high[i] > within.high[i]) {
            self.outside.set(self.outside.get().saturating_add(1));
            return true;
        }
        let mut any = false;
        self.each_piece(body, |piece| match piece {
            Piece::Block { .. } | Piece::Slant { .. } => any = true,
            Piece::Field { shape, clip, asks, .. } => {
                any = any
                    || (0..TETRAHEDRA)
                        .filter(|t| asks >> t & 1 != 0)
                        .any(|t| Tetrahedron { t, low_depth: shape.low_depth, grows: shape.grows[t] }.fills(&clip));
            }
        });
        any
    }

    /// Whether the box shares volume with solid ground, or reaches past what may be read.
    /// Ground-only alias for [`Self::overlaps_ground`]; actor-circle queries that include standing
    /// plants must call [`Self::overlaps_actor`] with an explicit horizontal radius.
    #[must_use]
    pub fn overlaps(&self, body: &Aabb) -> bool {
        self.overlaps_ground(body)
    }

    /// Whether an actor of explicit horizontal `radius` with bounds `body` overlaps solid ground,
    /// any gathered plant cylinder, or any cold/unheld plant column.
    #[must_use]
    pub fn overlaps_actor(&self, body: &Aabb, radius: i32) -> bool {
        if self.overlaps_ground(body) {
            return true;
        }
        if self.plant_len == 0 && self.unread_plant_len == 0 && !self.plants_overflow {
            return false;
        }
        if self.plants_overflow {
            return true;
        }
        let bx = i32::midpoint(body.low[0], body.high[0]);
        let bz = i32::midpoint(body.low[2], body.high[2]);
        for col in &self.unread_plant_cols[..self.unread_plant_len] {
            if bx.saturating_add(radius) > col.low[0]
                && bx.saturating_sub(radius) < col.high[0]
                && bz.saturating_add(radius) > col.low[1]
                && bz.saturating_sub(radius) < col.high[1]
            {
                return true;
            }
        }
        for plant in &self.plants[..self.plant_len] {
            if body.low[1] >= plant.top_y || body.high[1] <= plant.base_y {
                continue;
            }
            let dx = i128::from(bx) - i128::from(plant.cx);
            let dz = i128::from(bz) - i128::from(plant.cz);
            let sum = i128::from(radius) + i128::from(plant.radius);
            if dx * dx + dz * dz < sum * sum {
                return true;
            }
        }
        false
    }

    /// Calls `each` with every gathered standing plant cylinder whose solid body overlaps an actor
    /// cylinder of radius `radius` centred horizontally in `body` over `[body.low[1], body.high[1])`.
    pub fn overlapping_plants(&self, body: &Aabb, radius: i32, mut each: impl FnMut(crate::world::plants::PlantId)) {
        if self.plant_len == 0 {
            return;
        }
        let bx = i32::midpoint(body.low[0], body.high[0]);
        let bz = i32::midpoint(body.low[2], body.high[2]);
        for plant in &self.plants[..self.plant_len] {
            if body.low[1] >= plant.top_y || body.high[1] <= plant.base_y {
                continue;
            }
            let dx = i128::from(bx) - i128::from(plant.cx);
            let dz = i128::from(bz) - i128::from(plant.cz);
            let sum = i128::from(radius) + i128::from(plant.radius);
            if dx * dx + dz * dz < sum * sum {
                each(plant.id);
            }
        }
    }

    /// Whether the rectangular region `region` shares volume with solid ground, any gathered plant
    /// cylinder (exact box-vs-cylinder `i128` distance), or any cold/unheld plant column. Used by
    /// `DoorProbe::column_free` / `rect_free` where the query is an arbitrary doorway box rather
    /// than an actor circle.
    #[must_use]
    pub fn overlaps_box_with_plants(&self, region: &Aabb) -> bool {
        if self.overlaps_ground(region) {
            return true;
        }
        if self.plant_len == 0 && self.unread_plant_len == 0 && !self.plants_overflow {
            return false;
        }
        if self.plants_overflow {
            return true;
        }
        for col in &self.unread_plant_cols[..self.unread_plant_len] {
            if region.high[0] > col.low[0]
                && region.low[0] < col.high[0]
                && region.high[2] > col.low[1]
                && region.low[2] < col.high[1]
            {
                return true;
            }
        }
        let low = [region.low[0], region.low[2]];
        let high = [region.high[0], region.high[2]];
        for plant in &self.plants[..self.plant_len] {
            if region.low[1] >= plant.top_y || region.high[1] <= plant.base_y {
                continue;
            }
            let r = i128::from(plant.radius);
            if point_rect_dist_sq([plant.cx, plant.cz], low, high) < r * r {
                return true;
            }
        }
        false
    }

    /// Downward sweep of rectangular slab `region` by `drop > 0` against both solid ground and
    /// gathered plant tops (box-vs-cylinder), used by `DoorProbe::rect_free`.
    #[must_use]
    pub fn sweep_down_box_with_plants(&self, region: &Aabb, drop: i32) -> Sweep {
        if drop <= 0 {
            return Sweep { moved: 0, met: None };
        }
        let mut nearest = self.sweep_ground_nearest(region, Axis::Y, -drop, First::Gentle);
        if self.plant_len == 0 && self.unread_plant_len == 0 && !self.plants_overflow {
            return Sweep { moved: -nearest.distance, met: nearest.met.map(|(_, face)| face) };
        }
        if self.plants_overflow {
            nearest.take(self.limit, 0, Face::Unread);
            return Sweep { moved: -nearest.distance, met: nearest.met.map(|(_, face)| face) };
        }
        for col in &self.unread_plant_cols[..self.unread_plant_len] {
            if region.high[0] > col.low[0]
                && region.low[0] < col.high[0]
                && region.high[2] > col.low[1]
                && region.low[2] < col.high[1]
            {
                nearest.take(self.limit, 0, Face::Unread);
            }
        }
        let low = [region.low[0], region.low[2]];
        let high = [region.high[0], region.high[2]];
        let face = region.low[1];
        for plant in &self.plants[..self.plant_len] {
            if plant.top_y > face || plant.base_y >= face {
                continue;
            }
            let dist = face - plant.top_y;
            if dist >= drop {
                continue;
            }
            let r = i128::from(plant.radius);
            if point_rect_dist_sq([plant.cx, plant.cz], low, high) < r * r {
                let hit_face = if plant.flat_top { Face::PlantTop } else { Face::PlantSide(plant.id, [0, 0]) };
                nearest.take(self.limit, dist, hit_face);
            }
        }
        Sweep { moved: -nearest.distance, met: nearest.met.map(|(_, face)| face) }
    }

    /// Which of `regions`, a bit each, the ground shares volume with, told by one walk over the cells they lie in.
    /// One that reaches past what may be read is told as filled.
    #[must_use]
    pub(super) fn filled(&self, regions: &[Aabb; 3]) -> u32 {
        self.sweeps.set(self.sweeps.get().saturating_add(1));
        let around = Aabb {
            low: std::array::from_fn(|i| regions.iter().map(|r| r.low[i]).min().unwrap_or(0)),
            high: std::array::from_fn(|i| regions.iter().map(|r| r.high[i]).max().unwrap_or(0)),
        };
        if (0..3).any(|i| around.low[i] < self.within.low[i] || around.high[i] > self.within.high[i]) {
            return 0b111;
        }
        let part = |of: &Aabb, region: &Aabb, base: [i32; 3]| {
            let part = Aabb {
                low: std::array::from_fn(|i| of.low[i].max(region.low[i] - base[i])),
                high: std::array::from_fn(|i| of.high[i].min(region.high[i] - base[i])),
            };
            (0..3).all(|i| part.low[i] < part.high[i]).then_some(part)
        };
        let mut filled = 0;
        self.each_piece(&around, |piece| {
            for (bit, region) in regions.iter().enumerate() {
                if filled >> bit & 1 != 0 {
                    continue;
                }
                let any = match piece {
                    Piece::Block { low, high, .. } => part(&Aabb { low, high }, region, [0; 3]).is_some(),
                    Piece::Slant { slant, .. } => slant.part(region).is_some(),
                    Piece::Field { base, shape, clip, asks, .. } => part(&clip, region, base).is_some_and(|part| {
                        (0..TETRAHEDRA)
                            .filter(|t| asks >> t & 1 != 0)
                            .any(|t| Tetrahedron { t, low_depth: shape.low_depth, grows: shape.grows[t] }.fills(&part))
                    }),
                };
                filled |= u32::from(any) << bit;
            }
        });
        filled
    }

    /// How far the box gets along `axis`, at most `by`, and what stops it (ground only: voxels and
    /// facets). Only what the box newly enters counts, so a box that starts inside the ground can
    /// leave it and cannot go deeper.
    #[must_use]
    pub fn sweep(&self, body: &Aabb, axis: Axis, by: i32) -> Sweep {
        if by == 0 {
            return Sweep { moved: 0, met: None };
        }
        let nearest = self.sweep_ground_nearest(body, axis, by, First::Gentle);
        let moved = if by > 0 { nearest.distance } else { -nearest.distance };
        Sweep { moved, met: nearest.met.map(|(_, face)| face) }
    }

    /// How far an actor of explicit horizontal `radius` with bounds `body` gets along `axis`, at
    /// most `by`, against both ground and gathered plant cylinders (plus any cold/unheld plant
    /// columns). Zero post-sweep overlap holds for both ground and plants.
    #[must_use]
    pub fn sweep_actor(&self, body: &Aabb, radius: i32, axis: Axis, by: i32) -> Sweep {
        self.sweep_telling(body, radius, axis, by, First::Gentle)
    }

    /// [`Self::sweep_actor`] of a body whose feet are drawn up into its box: it gets as far, and is told of the steep
    /// facet that stops it rather than of the slope beside it.
    pub(super) fn sweep_raised(&self, body: &Aabb, radius: i32, axis: Axis, by: i32) -> Sweep {
        self.sweep_telling(body, radius, axis, by, First::Steep)
    }

    fn sweep_telling(&self, body: &Aabb, radius: i32, axis: Axis, by: i32, first: First) -> Sweep {
        if by == 0 {
            return Sweep { moved: 0, met: None };
        }
        let mut nearest = self.sweep_ground_nearest(body, axis, by, first);
        if self.plant_len == 0 && self.unread_plant_len == 0 && !self.plants_overflow {
            let moved = if by > 0 { nearest.distance } else { -nearest.distance };
            return Sweep { moved, met: nearest.met.map(|(_, face)| face) };
        }
        if self.plants_overflow {
            nearest.take(self.limit, 0, Face::Unread);
            let moved = if by > 0 { nearest.distance } else { -nearest.distance };
            return Sweep { moved, met: nearest.met.map(|(_, face)| face) };
        }
        let centre = [i32::midpoint(body.low[0], body.high[0]), i32::midpoint(body.low[2], body.high[2])];
        self.sweep_unread_plants(centre, radius, axis, by, &mut nearest);
        self.sweep_gathered_plants(body, centre, radius, axis, by, &mut nearest);
        let moved = if by > 0 { nearest.distance } else { -nearest.distance };
        Sweep { moved, met: nearest.met.map(|(_, face)| face) }
    }

    /// Upward headroom sweep for a body of explicit horizontal `radius` whose centre travels along
    /// the axis-aligned segment `[c0, c1]` while its head slice `head` rises by `need`: checks
    /// ground over `head` and exact `i128` point-to-segment `dist² < R²` against plant cylinders
    /// (catching overhead slope skirts without widening sideways past `radius`).
    #[must_use]
    pub fn headroom_sweep(&self, head: &Aabb, radius: i32, c0: [i32; 2], c1: [i32; 2], need: i32) -> Sweep {
        if need <= 0 {
            return Sweep { moved: 0, met: None };
        }
        let mut nearest = self.sweep_ground_nearest(head, Axis::Y, need, First::Gentle);
        if self.plant_len == 0 && self.unread_plant_len == 0 && !self.plants_overflow {
            return Sweep { moved: nearest.distance, met: nearest.met.map(|(_, face)| face) };
        }
        if self.plants_overflow {
            nearest.take(self.limit, 0, Face::Unread);
            return Sweep { moved: nearest.distance, met: nearest.met.map(|(_, face)| face) };
        }
        let seg_low = [c0[0].min(c1[0]), c0[1].min(c1[1])];
        let seg_high = [c0[0].max(c1[0]), c0[1].max(c1[1])];
        for col in &self.unread_plant_cols[..self.unread_plant_len] {
            if seg_high[0].saturating_add(radius) > col.low[0]
                && seg_low[0].saturating_sub(radius) < col.high[0]
                && seg_high[1].saturating_add(radius) > col.low[1]
                && seg_low[1].saturating_sub(radius) < col.high[1]
            {
                nearest.take(self.limit, 0, Face::Unread);
            }
        }
        let face = head.high[1];
        for plant in &self.plants[..self.plant_len] {
            if plant.top_y <= face || plant.base_y >= face.saturating_add(need) {
                continue;
            }
            let sum = i128::from(radius) + i128::from(plant.radius);
            if point_rect_dist_sq([plant.cx, plant.cz], seg_low, seg_high) >= sum * sum {
                continue;
            }
            let dist = (plant.base_y - face).max(0);
            if dist < need {
                nearest.take(self.limit, dist, Face::Cut);
            }
        }
        Sweep { moved: nearest.distance, met: nearest.met.map(|(_, face)| face) }
    }

    /// Whether any gathered flat-top plant overlaps the actor's horizontal path `stride` along
    /// `axis` with its top in `(low_y, max_top_y]`.
    #[must_use]
    pub(super) fn has_plant_top(
        &self,
        body: &Aabb,
        radius: i32,
        axis: Axis,
        stride: i32,
        low_y: i32,
        max_top_y: i32,
    ) -> bool {
        if self.plant_len == 0 {
            return false;
        }
        let cx = i32::midpoint(body.low[0], body.high[0]);
        let cz = i32::midpoint(body.low[2], body.high[2]);
        let mut low = [cx, cz];
        let mut high = [cx, cz];
        let horiz = usize::from(axis == Axis::Z);
        low[horiz] += stride.min(0);
        high[horiz] += stride.max(0);
        self.plants[..self.plant_len].iter().any(|plant| {
            if !plant.flat_top || plant.top_y <= low_y || plant.top_y > max_top_y {
                return false;
            }
            let sum = i128::from(radius) + i128::from(plant.radius);
            point_rect_dist_sq([plant.cx, plant.cz], low, high) < sum * sum
        })
    }

    /// Whether any gathered plant or unread plant column can intersect the swept horizontal
    /// footprint `across` and vertical span `[y[0], y[1])` of `Walker::look`.
    #[must_use]
    pub(super) fn has_plant_in_footprint(&self, body: &Aabb, radius: i32, across: [i32; 2], y: [i32; 2]) -> bool {
        if self.plant_len == 0 && self.unread_plant_len == 0 && !self.plants_overflow {
            return false;
        }
        if self.plants_overflow {
            return true;
        }
        let bx = i32::midpoint(body.low[0], body.high[0]);
        let bz = i32::midpoint(body.low[2], body.high[2]);
        let low = [bx.min(bx.saturating_add(across[0])), bz.min(bz.saturating_add(across[1]))];
        let high = [bx.max(bx.saturating_add(across[0])), bz.max(bz.saturating_add(across[1]))];
        for col in &self.unread_plant_cols[..self.unread_plant_len] {
            if high[0].saturating_add(radius) > col.low[0]
                && low[0].saturating_sub(radius) < col.high[0]
                && high[1].saturating_add(radius) > col.low[1]
                && low[1].saturating_sub(radius) < col.high[1]
            {
                return true;
            }
        }
        self.plants[..self.plant_len].iter().any(|plant| {
            if plant.top_y <= y[0] || plant.base_y >= y[1] {
                return false;
            }
            let sum = i128::from(radius) + i128::from(plant.radius);
            point_rect_dist_sq([plant.cx, plant.cz], low, high) < sum * sum
        })
    }

    fn sweep_ground_nearest(&self, body: &Aabb, axis: Axis, by: i32, first: First) -> Nearest {
        let a = axis as usize;
        let (up, want) = (by > 0, by.saturating_abs());
        let mut nearest = Nearest { distance: want, met: None, first };
        self.sweeps.set(self.sweeps.get().saturating_add(1));
        // How far the box gets before what it enters may not be read.
        let within = self.within;
        let face = if up { body.high[a] } else { body.low[a] };
        let across = (0..3).all(|i| i == a || (body.low[i] >= within.low[i] && body.high[i] <= within.high[i]));
        let room = if !across || face < within.low[a] || face > within.high[a] {
            0
        } else if up {
            within.high[a] - face
        } else {
            face - within.low[a]
        };
        if room < want {
            self.outside.set(self.outside.get().saturating_add(1));
            nearest.take(self.limit, room, Face::Unread);
        }
        let length = want.min(room);
        let mut slab = *body;
        if up {
            (slab.low[a], slab.high[a]) = (face, face + length);
        } else {
            (slab.low[a], slab.high[a]) = (face - length, face);
        }
        self.each_piece(&slab, |piece| match piece {
            Piece::Block { low, high, face: met } => {
                let distance = if up { low[a] - face } else { face - high[a] }.max(0);
                if distance < want {
                    nearest.take(self.limit, distance, met);
                }
            }
            Piece::Slant { slant, voxel } => {
                let Some(part) = slant.part(&slab) else { return };
                let (distance, met) = slant.contact(voxel, part, a, up, face);
                if distance < want {
                    nearest.take(self.limit, distance, met);
                }
            }
            Piece::Field { base, shape, clip, of, asks } => {
                // The face of the box that leads, from the cell's low corner.
                let way = Way { axis: a, up, leads: face - base[a], length };
                for t in 0..TETRAHEDRA {
                    if asks >> t & 1 == 0 {
                        continue;
                    }
                    let tetrahedron = Tetrahedron { t, low_depth: shape.low_depth, grows: shape.grows[t] };
                    if tetrahedron.fills(&clip) {
                        way.contact(&tetrahedron, &clip, &of, self.limit, &mut nearest);
                    }
                }
            }
        });
        nearest
    }

    fn sweep_unread_plants(&self, centre: [i32; 2], radius: i32, axis: Axis, by: i32, nearest: &mut Nearest) {
        let (up, want) = (by > 0, by.saturating_abs());
        let [bx, bz] = centre;
        for col in &self.unread_plant_cols[..self.unread_plant_len] {
            match axis {
                Axis::Y => {
                    if bx.saturating_add(radius) > col.low[0]
                        && bx.saturating_sub(radius) < col.high[0]
                        && bz.saturating_add(radius) > col.low[1]
                        && bz.saturating_sub(radius) < col.high[1]
                    {
                        nearest.take(self.limit, 0, Face::Unread);
                    }
                }
                Axis::X | Axis::Z => {
                    let (par_idx, perp_idx, b_par, b_perp) =
                        if axis == Axis::X { (0, 1, bx, bz) } else { (1, 0, bz, bx) };
                    if b_perp.saturating_add(radius) <= col.low[perp_idx]
                        || b_perp.saturating_sub(radius) >= col.high[perp_idx]
                    {
                        continue;
                    }
                    if up {
                        let face = b_par.saturating_add(radius);
                        if col.high[par_idx] > face && col.low[par_idx] < face.saturating_add(want) {
                            let dist = (col.low[par_idx] - face).max(0);
                            if dist < want {
                                nearest.take(self.limit, dist, Face::Unread);
                            }
                        }
                    } else {
                        let face = b_par.saturating_sub(radius);
                        if col.low[par_idx] < face && col.high[par_idx] > face.saturating_sub(want) {
                            let dist = (face - col.high[par_idx]).max(0);
                            if dist < want {
                                nearest.take(self.limit, dist, Face::Unread);
                            }
                        }
                    }
                }
            }
        }
    }

    fn sweep_gathered_plants(
        &self,
        body: &Aabb,
        centre: [i32; 2],
        radius: i32,
        axis: Axis,
        by: i32,
        nearest: &mut Nearest,
    ) {
        let (up, want) = (by > 0, by.saturating_abs());
        let [bx, bz] = centre;
        if axis == Axis::Y {
            for plant in &self.plants[..self.plant_len] {
                let dx = i128::from(bx) - i128::from(plant.cx);
                let dz = i128::from(bz) - i128::from(plant.cz);
                let sum = i128::from(radius) + i128::from(plant.radius);
                if dx * dx + dz * dz >= sum * sum {
                    continue;
                }
                if up {
                    let face = body.high[1];
                    if plant.top_y > face && plant.base_y < face.saturating_add(want) {
                        let dist = (plant.base_y - face).max(0);
                        if dist < want {
                            nearest.take(self.limit, dist, Face::Cut);
                        }
                    }
                } else {
                    let face = body.low[1];
                    if plant.base_y < face && plant.top_y > face.saturating_sub(want) {
                        let dist = (face - plant.top_y).max(0);
                        if dist < want {
                            let met = if plant.flat_top {
                                Face::PlantTop
                            } else {
                                Face::PlantSide(plant.id, [plant.cx - bx, plant.cz - bz])
                            };
                            nearest.take(self.limit, dist, met);
                        }
                    }
                }
            }
            return;
        }
        let par_is_x = axis == Axis::X;
        let (b_par, b_perp) = if par_is_x { (bx, bz) } else { (bz, bx) };
        for plant in &self.plants[..self.plant_len] {
            if body.low[1] >= plant.top_y || body.high[1] <= plant.base_y {
                continue;
            }
            let (p_par, p_perp) = if par_is_x { (plant.cx, plant.cz) } else { (plant.cz, plant.cx) };
            let sum = i128::from(radius) + i128::from(plant.radius);
            let r2 = sum * sum;
            let d_perp = i128::from(b_perp) - i128::from(p_perp);
            let d_perp2 = d_perp * d_perp;
            if d_perp2 >= r2 {
                continue;
            }
            let rem2 = u128::try_from(r2 - d_perp2).expect("d_perp2 < r2");
            let h = i128::try_from(ceil_isqrt(rem2)).expect("bounded by combined radius");
            let ahead = if up { i128::from(p_par) - i128::from(b_par) } else { i128::from(b_par) - i128::from(p_par) };
            // Moving away from or tangent past the plant centre never newly enters the cylinder.
            if ahead <= 0 {
                continue;
            }
            let dist_i128 = (ahead - h).max(0);
            if dist_i128 >= i128::from(want) {
                continue;
            }
            let dist = i32::try_from(dist_i128).expect("dist < want <= i32::MAX");
            let hit_par = if up { b_par + dist } else { b_par - dist };
            let inward = if par_is_x {
                [plant.cx - hit_par, plant.cz - b_perp]
            } else {
                [plant.cx - b_perp, plant.cz - hit_par]
            };
            nearest.take(self.limit, dist, Face::PlantSide(plant.id, inward));
        }
    }
}

/// The ground's plane in one tetrahedron of a cell.
struct Tetrahedron {
    t: usize,
    low_depth: i32,
    grows: [i32; 3],
}

impl Tetrahedron {
    /// Whether the ground shares volume with the box, which lies in the cell.
    #[inline]
    fn fills(&self, clip: &Aabb) -> bool {
        greatest(self.low_depth, self.grows, self.t, clip, None).is_some_and(|g| g.depth > 0)
    }
}

/// A sweep as one cell sees it: the axis, the side, the leading face of the box from the cell's low corner and the way
/// that is asked.
struct Way {
    axis: usize,
    up: bool,
    leads: i32,
    length: i32,
}

impl Way {
    /// Where the box, going this way, first meets what the tetrahedron fills of `clip`, the part of the whole way's
    /// slab within `of`, which it does fill. Nothing is taken of a tetrahedron that is only touched there.
    #[inline]
    fn contact(&self, ground: &Tetrahedron, clip: &Aabb, of: &Aabb, limit: Limit, nearest: &mut Nearest) {
        let Self { axis: a, up, leads, length } = *self;
        // The part of the slab that the box has entered when it has gone `gone`.
        let entered = |gone: i32| {
            let mut part = *clip;
            if up {
                part.high[a] = part.high[a].min(leads + gone);
            } else {
                part.low[a] = part.low[a].max(leads - gone);
            }
            part
        };
        let reaches = |gone: i32| {
            let part = entered(gone);
            part.high[a] > part.low[a] && ground.fills(&part)
        };
        // What is met later than the nearest so far is none of the body's business.
        let far = length.min(nearest.distance.saturating_add(1));
        if far < length && !reaches(far) {
            return;
        }
        let (mut clear, mut hit) = (0, far);
        // More than half the contacts a walk finds are with what the body rests on, or moves up, which one place says.
        if reaches(1) {
            hit = 1;
        } else {
            // The greatest depth is concave in the way gone, so its tangents lead to where it passes nothing from
            // below. What they find is proved by the two places beside it; the halves are for where they fail.
            let mut gone = far;
            for _ in 0..TANGENTS {
                let part = entered(gone);
                let found = greatest(ground.low_depth, ground.grows, ground.t, &part, Some((a, up)));
                let Some(found) = found else { break };
                if found.growth == 0 {
                    break;
                }
                let next = i64::from(gone) + (-found.depth).div_euclid(found.growth);
                #[allow(clippy::cast_possible_truncation, reason = "clamped to an i32")]
                let next = next.clamp(0, i64::from(far)) as i32;
                if next == gone {
                    break;
                }
                gone = next;
            }
            if gone < hit && !reaches(gone) {
                clear = gone;
                if reaches(gone + 1) {
                    hit = gone + 1;
                }
            }
        }
        while hit - clear > 1 {
            let middle = clear + (hit - clear) / 2;
            if reaches(middle) {
                hit = middle;
            } else {
                clear = middle;
            }
        }
        // A tetrahedron that what the box has entered only touches has no say in the face: the depth is one across what
        // two share, so another, which the box does enter, meets at the same distance.
        if !shares(ground.t, &entered(hit)) {
            return;
        }
        // Met in the side that the voxel or the cell ends in, with ground right behind it, it is a cut face, whatever
        // plane lies further in.
        let side = if up { of.low[a] } else { of.high[a] };
        let cut = (if up { leads + clear } else { leads - clear }) == side && {
            let mut at_side = *clip;
            (at_side.low[a], at_side.high[a]) = (side, side);
            ground.fills(&at_side)
        };
        nearest.take(limit, clear, if cut { Face::Cut } else { Face::Facet(ground.grows) });
    }
}
