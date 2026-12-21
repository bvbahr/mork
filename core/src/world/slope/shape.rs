//! The surface of one sloped cell: two flat triangles split along a diagonal, canonical in integers
//! so that the server, a client and any later hull or body read one surface.

use super::{HEIGHT_ONE, POINT_ONE, RISE_ONE};

/// Which corners the diagonal of a sloped cell joins. Corners are named `(u, v)`, `u` across x and
/// `v` across z, each 0 at the cell's low edge and 1 at its high edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Diagonal {
    /// Joins corner (0, 0) and (1, 1).
    Main,
    /// Joins corner (0, 1) and (1, 0).
    Anti,
}

/// The slope over one cell of ground: how far each corner stands above the cell's top, as `RISE_ONE`
/// to a voxel, and the diagonal the two triangles meet along. Derived from the blocks around the
/// cell, never stored (`Ramps::slope`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slope {
    /// By corner index `2 * u + v`: (0, 0), (0, 1), (1, 0), (1, 1). Each is at most `RISE_ONE`, and
    /// at least one is above 0, or the cell is no slope.
    pub rises: [u8; 4],
    pub diagonal: Diagonal,
}

/// The surface at a point: its height, and the direction it faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plane {
    /// Above the cell's top for a `Slope`'s own query, in `HEIGHT_ONE` to a voxel; from the world's
    /// zero for `Ramps`' queries. Exact: no rounding happens after the corners.
    pub height: i32,
    /// Perpendicular to the surface and pointing up, not scaled to unit length, which would take a
    /// square root: `[-d height / d x, RISE_ONE, -d height / d z]`, each slope as a rise per voxel
    /// in `RISE_ONE` to a voxel. A caller that wants a unit vector divides by its own length, in
    /// whatever arithmetic it keeps, and the direction stays the canonical one.
    pub normal: [i32; 3],
}

/// One flat piece of the surface: `base + du * u + dv * v` for a point (`u`, `v`) across the cell in
/// `POINT_ONE` to a voxel, in `HEIGHT_ONE` to a voxel.
#[derive(Clone, Copy)]
struct Facet {
    base: i32,
    du: i32,
    dv: i32,
}

impl Facet {
    fn height(self, u: i32, v: i32) -> i32 {
        self.base + self.du * u + self.dv * v
    }
}

impl Slope {
    /// The rise of corner (`u`, `v`).
    const fn rise(self, u: usize, v: usize) -> i32 {
        self.rises[2 * u + v] as i32
    }

    /// The triangle that holds the point (`u`, `v`) in `POINT_ONE` to a voxel across the cell, from 0 to
    /// `POINT_ONE` on each axis. A point on the diagonal is held by the first triangle named below,
    /// whose height agrees there with the other's; only the facing differs, and it is this one's.
    fn facet(self, u: i32, v: i32) -> Facet {
        let (h00, h01, h10, h11) = (self.rise(0, 0), self.rise(0, 1), self.rise(1, 0), self.rise(1, 1));
        let one = POINT_ONE;
        match self.diagonal {
            Diagonal::Main if v >= u => Facet { base: h00 * one, du: h11 - h01, dv: h01 - h00 },
            Diagonal::Main => Facet { base: h00 * one, du: h10 - h00, dv: h11 - h10 },
            Diagonal::Anti if u + v <= one => Facet { base: h00 * one, du: h10 - h00, dv: h01 - h00 },
            Diagonal::Anti => Facet { base: one * (h01 + h10 - h11), du: h11 - h01, dv: h11 - h10 },
        }
    }

    /// How far the surface stands above the cell's top at (`u`, `v`), and its facing there.
    pub fn plane_at(self, u: i32, v: i32) -> Plane {
        let facet = self.facet(u, v);
        Plane { height: facet.height(u, v), normal: [-facet.du, RISE_ONE, -facet.dv] }
    }

    /// The highest the surface stands above the cell's top over the rectangle from `from` to `to`,
    /// each a point (`u`, `v`) in `POINT_ONE` to a voxel, `from` the lower. Each triangle is flat, so
    /// the highest point is a corner of the rectangle or where the diagonal crosses its edges.
    pub fn highest_over(self, from: [i32; 2], to: [i32; 2]) -> i32 {
        let ([u0, v0], [u1, v1]) = (from, to);
        let across = |t: i32| if self.diagonal == Diagonal::Anti { POINT_ONE - t } else { t };
        let inside = |u: i32, v: i32| (u0..=u1).contains(&u) && (v0..=v1).contains(&v);
        let candidates = [
            (u0, v0),
            (u0, v1),
            (u1, v0),
            (u1, v1),
            (u0, across(u0)),
            (u1, across(u1)),
            (across(v0), v0),
            (across(v1), v1),
        ];
        candidates
            .into_iter()
            .filter(|&(u, v)| inside(u, v))
            .map(|(u, v)| self.facet(u, v).height(u, v))
            .max()
            .expect("the rectangle's own corners are inside it")
    }
}

/// The height of a voxel row's top, from the world's zero, in `HEIGHT_ONE` to a voxel.
pub const fn row_top(y: i32) -> i32 {
    (y + 1) * HEIGHT_ONE
}
