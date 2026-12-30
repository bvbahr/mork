//! What a body meets of a shape that does not fill its voxel. A post and a panel are thin boxes. A slant is solid
//! between its bottom, its back uphill and its slope, which rises a unit for each unit along, so that every place a
//! sweep stops at is a whole number of units.

use super::sweep::Face;
use super::{Aabb, VOXEL};
use crate::world::block::Facing;
use crate::world::shape::{PARTS, SolidShape};

/// How a slope's depth grows across a cell for each unit of its slant, as the ground's facets have it (`Face::Facet`).
const GROWS: i32 = 1024;

const _: () = assert!(VOXEL % PARTS == 0, "a shape's parts are whole units");

/// The thin box of a post or a panel whose voxel's low corner is `corner`; none for a slant.
pub(super) fn thin(shape: SolidShape, corner: [i32; 3]) -> Option<Aabb> {
    let [low, high] = shape.thin()?.map(|parts| std::array::from_fn(|i| corner[i] + parts[i] * (VOXEL / PARTS)));
    Some(Aabb { low, high })
}

/// How the depth under the slope of a slant that rises toward `uphill` grows.
pub(super) const fn slope(uphill: Facing) -> [i32; 3] {
    let (axis, positive) = uphill.direction();
    let mut grows = [0, -GROWS, 0];
    grows[axis] = if positive { GROWS } else { -GROWS };
    grows
}

/// Whether the solid of `shape`, in the voxel whose low corner is `corner`, shares volume with `region`.
pub(super) fn meets(shape: SolidShape, corner: [i32; 3], region: &Aabb) -> bool {
    match shape {
        SolidShape::Slant(uphill) => Slant { corner, uphill }.part(region).is_some(),
        _ => thin(shape, corner)
            .is_some_and(|thin| (0..3).all(|i| thin.low[i].max(region.low[i]) < thin.high[i].min(region.high[i]))),
    }
}

/// A slant, by its voxel's low corner and the way it rises.
#[derive(Clone, Copy, Debug)]
pub(super) struct Slant {
    pub(super) corner: [i32; 3],
    pub(super) uphill: Facing,
}

/// What a region has of a slant that it shares volume with, from the voxel's low edge at the foot of the slope.
#[derive(Clone, Copy, Debug)]
pub(super) struct Part {
    /// Its farthest point uphill, up to which the slope rises under it.
    farthest: i32,
    /// Its lowest point.
    lowest: i32,
}

impl Slant {
    /// How far uphill of the slope's foot `at` lies, a place along the axis the slope rises on.
    fn along(&self, at: i32) -> i32 {
        let (axis, positive) = self.uphill.direction();
        if positive { at - self.corner[axis] } else { self.corner[axis] + VOXEL - at }
    }

    /// The part of the slant's voxel that lies in `region`, if the slant's solid has some of it: the point farthest
    /// uphill and lowest is the one deepest under the slope.
    pub(super) fn part(&self, region: &Aabb) -> Option<Part> {
        let low: [i32; 3] = std::array::from_fn(|i| region.low[i].max(self.corner[i]));
        let high: [i32; 3] = std::array::from_fn(|i| region.high[i].min(self.corner[i] + VOXEL));
        if (0..3).any(|i| low[i] >= high[i]) {
            return None;
        }
        let (axis, positive) = self.uphill.direction();
        let farthest = self.along(if positive { high[axis] } else { low[axis] });
        let lowest = low[1] - self.corner[1];
        (lowest < farthest).then_some(Part { farthest, lowest })
    }

    /// How far a box whose leading face is at `face` gets along `axis`, toward its high end if `up`, before it enters
    /// the slant, of whose voxel the way takes `part`, and what it meets there.
    pub(super) fn contact(&self, voxel: [i32; 3], part: Part, axis: usize, up: bool, face: i32) -> (i32, Face) {
        let (rises_on, positive) = self.uphill.direction();
        let side = if up { self.corner[axis] - face } else { face - self.corner[axis] - VOXEL };
        let (distance, met) = if axis == 1 && !up {
            (face - self.corner[1] - part.farthest, self.slope())
        } else if axis == rises_on && up == positive {
            (part.lowest - self.along(face), self.slope())
        } else {
            (side, Face::Cube(voxel))
        };
        (distance.max(0), met)
    }

    fn slope(&self) -> Face {
        Face::Facet(slope(self.uphill))
    }
}
