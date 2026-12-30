//! A box of a piece, told by the frame of the wall it hangs on.

use super::Point;

/// A stretch of a wall between two places along each way: `u` to the right, `v` out and `y` up.
#[derive(Clone, Copy)]
pub(super) struct Slab {
    pub u: [i32; 2],
    pub v: [i32; 2],
    pub y: [i32; 2],
}

#[derive(Clone, Copy)]
pub(super) enum Side {
    Front,
    Back,
    Top,
    Under,
    Left,
    Right,
}

impl Slab {
    /// Its face on `side` as `at` places it, counter-clockwise as it is seen.
    pub fn face(self, side: Side, at: impl Fn([i32; 3]) -> Point) -> [Point; 4] {
        let Self { u: [left, right], v: [back, front], y: [low, high] } = self;
        match side {
            Side::Front => [[left, front, high], [left, front, low], [right, front, low], [right, front, high]],
            Side::Back => [[right, back, high], [right, back, low], [left, back, low], [left, back, high]],
            Side::Top => [[left, back, high], [left, front, high], [right, front, high], [right, back, high]],
            Side::Under => [[left, back, low], [right, back, low], [right, front, low], [left, front, low]],
            Side::Left => [[left, back, high], [left, back, low], [left, front, low], [left, front, high]],
            Side::Right => [[right, front, high], [right, front, low], [right, back, low], [right, back, high]],
        }
        .map(at)
    }
}
