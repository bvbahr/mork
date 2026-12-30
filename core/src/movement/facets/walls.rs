//! Which way a walk goes on along what stopped it. Each thing it met is a wall: a heading, on the level, that the walk
//! may not go into. What is left of the walk goes along the longest of the walls' level lines that enters none of
//! them, and nowhere where every line does: the projection of the walk onto the cone the walls leave, as
//! [`Faces::way`](super::slide::Faces::way) is a fall's.

use super::step::{away, narrow};
use super::sweep::Face;

/// The most walls a tick can meet: one for each leg, and one along each axis for each way a turn takes.
const MOST: usize = 2 + 2 * super::step::WAYS;

/// The heading that a face which stopped a move `by` along x (0) or z (1) closes, of no particular length: its own
/// where it stands across, and else the move's.
pub(super) fn across(face: Face, axis: usize, by: i32) -> [i32; 2] {
    match face {
        Face::Facet([x, _, z]) | Face::PlantSide(_, [x, z]) if x != 0 || z != 0 => [x, z],
        _ => {
            let mut heading = [0; 2];
            heading[axis] = by.signum();
            heading
        }
    }
}

/// How far `way` leads into `wall`, of no particular scale; below zero where it leads away.
fn into(way: [i32; 2], wall: [i32; 2]) -> i128 {
    i128::from(way[0]) * i128::from(wall[0]) + i128::from(way[1]) * i128::from(wall[1])
}

/// A way along a wall, or straight on where `wall` is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Line {
    pub(super) way: [i32; 2],
    /// The axis to go along first, 0 for x and 1 for z: the one that leads away from the wall, as the other is blocked
    /// until it has.
    pub(super) first: usize,
    wall: [i32; 2],
}

impl Line {
    /// The level line of `wall` that `push` goes on by, however the others stand; none where it pushes head-on.
    pub(super) fn along(push: [i32; 2], wall: [i32; 2]) -> Option<Self> {
        let [x, z] = wall;
        let along = into(push, [-z, x]);
        let square = i128::from(x) * i128::from(x) + i128::from(z) * i128::from(z);
        let whole = [-z, x].map(|c| i128::from(c) * along);
        // Told before the way is cut to whole units, as the cut can take all of what leads away. Along a wall that lies
        // on an axis nothing does, and either goes first.
        let first = usize::from(whole[0] * i128::from(x) >= 0);
        let way = whole.map(|c| narrow(c / square));
        let line = Self { way, first, wall };
        let way = line.share(way, 1, 1);
        (way != [0; 2]).then_some(Self { way, ..line })
    }

    /// The share `of / by` of a way along this line. What leads into the wall is rounded down, and what leads away is
    /// as long as that asks for: a unit less, and the wall is met again.
    pub(super) fn share(&self, way: [i32; 2], of: i32, by: i32) -> [i32; 2] {
        let mut part = way.map(|c| narrow(i128::from(c) * i128::from(of) / i128::from(by)));
        let toward = 1 - self.first;
        let deep = i128::from(part[toward]) * i128::from(self.wall[toward]);
        if deep > 0 && self.wall[self.first] != 0 {
            let wall = i128::from(self.wall[self.first]);
            part[self.first] = narrow(away(-deep, wall.abs())) * self.wall[self.first].signum();
        }
        part
    }

    /// As much of this line as takes a body that has `gone` so far no further than `most` along either axis.
    pub(super) fn within(mut self, gone: [i32; 2], most: i32) -> Self {
        for (i, gone) in gone.into_iter().enumerate() {
            let room = most.saturating_sub(gone.saturating_mul(self.way[i].signum())).max(0);
            if self.way[i].abs() > room {
                self.way = self.share(self.way, room, self.way[i].abs());
            }
        }
        self
    }

    /// What of `speed` along x and z runs along this line, and nothing where it runs back.
    #[allow(clippy::cast_precision_loss, reason = "rounded once, in a fixed order")]
    pub(super) fn held(&self, speed: [f32; 2]) -> [f32; 2] {
        let way = self.way.map(|c| c as f32);
        let dot = |a: [f32; 2], b: [f32; 2]| a[0] * b[0] + a[1] * b[1];
        let share = (dot(speed, way) / dot(way, way)).max(0.0);
        way.map(|c| c * share)
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Walls {
    held: [[i32; 2]; MOST],
    len: usize,
}

impl Walls {
    /// Holds `wall` from here on. Says whether it is a new one.
    pub(super) fn add(&mut self, wall: [i32; 2]) -> bool {
        if self.len == MOST || self.held().contains(&wall) {
            return false;
        }
        self.held[self.len] = wall;
        self.len += 1;
        true
    }

    pub(super) fn held(&self) -> &[[i32; 2]] {
        &self.held[..self.len]
    }

    /// The way that `push` goes on by; none where the walls shut it in.
    pub(super) fn line(&self, push: [i32; 2]) -> Option<Line> {
        let clear = |way: [i32; 2]| self.held().iter().all(|&wall| into(way, wall) <= 0);
        if clear(push) {
            let leaves_by_z = self.held().iter().any(|wall| i64::from(push[1]) * i64::from(wall[1]) < 0);
            return Some(Line { way: push, first: usize::from(leaves_by_z), wall: [0; 2] });
        }
        let long = |way: [i32; 2]| way.map(|c| i64::from(c) * i64::from(c)).iter().sum::<i64>();
        let lines = self.held().iter().filter(|&&wall| into(push, wall) > 0);
        let lines = lines.filter_map(|&wall| Line::along(push, wall).filter(|line| clear(line.way)));
        lines.reduce(|best, line| if long(line.way) > long(best.way) { line } else { best })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walls(of: &[[i32; 2]]) -> Walls {
        let mut walls = Walls::default();
        for &wall in of {
            assert!(walls.add(wall), "{wall:?} twice");
        }
        walls
    }

    #[test]
    fn a_push_goes_on_along_what_it_met_and_nowhere_in_a_corner() {
        // Along one wall, the leg that leads away first.
        let line = walls(&[[1, 1]]).line([1000, 200]).expect("along the wall");
        assert_eq!((line.way, line.first), ([400, -400], 1));
        // Along an axis where a cube stopped the other.
        assert_eq!(walls(&[[1, 0]]).line([1000, 200]).expect("along the cube").way, [0, 200]);
        // Of two walls, along the one whose line leaves the other.
        let line = walls(&[[1, 1], [0, 1]]).line([1000, 200]).expect("along the first");
        assert_eq!(line.way, [400, -400]);
        let line = walls(&[[1, 1], [0, -1]]).line([1000, 200]);
        assert_eq!(line, None, "each line enters the other");
        // What it only touched, or was named beside what it met, turns nothing.
        assert_eq!(walls(&[[-1, 3]]).line([1000, 200]).expect("straight on").way, [1000, 200]);
        // Head-on there is no side to go to.
        assert_eq!(walls(&[[5, 1]]).line([1000, 200]), None);
    }

    #[test]
    fn a_line_goes_no_further_than_it_may() {
        let line = walls(&[[1, 1]]).line([1000, 200]).expect("along the wall");
        assert_eq!(line.within([0, 0], 400).way, [400, -400]);
        assert_eq!(line.within([100, 0], 400).way, [300, -300]);
        assert_eq!(line.within([-100, 100], 400).way, [400, -400], "it goes back past where it began");
        assert_eq!(line.within([400, 0], 400).way, [0, 0]);
    }

    #[test]
    fn no_share_of_a_line_enters_its_wall() {
        for wall in [[764, 996], [-54, 1328], [2264, -1533], [1, 1024], [1024, 1], [-1024, 1]] {
            for push in [[27_415, 172_599], [-90_001, 33_333], [5, 7], [0, 1000], [1000, 0], [0, -1000]] {
                let line = walls(&[wall]).line(push);
                // Head-on, and only there, less than a unit of the push runs along the wall.
                let (on, square) = (into(push, [-wall[1], wall[0]]).abs(), into(wall, wall));
                let runs = into(push, wall) <= 0 || on * i128::from(wall[0].abs().max(wall[1].abs())) >= square;
                assert_eq!(line.is_some(), runs, "{push:?} at {wall:?}: {line:?}");
                let Some(line) = line else { continue };
                for of in 0..=40 {
                    let part = line.share(line.way, of, 40);
                    assert!(line.wall == [0; 2] || into(part, wall) <= 0, "{part:?} of {line:?}");
                }
            }
        }
    }
}
