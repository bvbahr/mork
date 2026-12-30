//! Which way a fall goes along the faces it has met: the way down that enters none of them and sinks the most, the
//! projection of a fall onto the cone they leave. One face turns a fall along itself, two along the line they share,
//! and three that close a corner stop it. Turned along one face at a time, a fall loses at each turn what the other
//! face had stopped, and two slopes that differ by a degree sink alike between steep sides.
//!
//! All in whole numbers: what two faces share is a cross product, not a rounded walk from one to the other.

/// A face's way out of the ground, of no particular length: minus the growth of a facet's depth, or an axis.
pub(super) type Normal = [i32; 3];

/// The faces a slide holds at once. A fourth takes the oldest's place.
const MOST: usize = 3;

#[derive(Clone, Copy, Default)]
pub(super) struct Faces {
    held: [Normal; MOST],
    len: usize,
    next: usize,
}

fn dot(a: [i64; 3], b: [i64; 3]) -> i128 {
    (0..3).map(|i| i128::from(a[i]) * i128::from(b[i])).sum()
}

fn wide(n: Normal) -> [i64; 3] {
    n.map(i64::from)
}

impl Faces {
    pub(super) fn add(&mut self, normal: Normal) {
        if self.held[..self.len].contains(&normal) {
            return;
        }
        self.held[self.next] = normal;
        self.next = (self.next + 1) % MOST;
        self.len = (self.len + 1).min(MOST);
    }

    pub(super) fn held(&self) -> &[Normal] {
        &self.held[..self.len]
    }

    /// Whether going `way` enters none of the faces.
    fn clear(&self, way: [i64; 3]) -> bool {
        self.held().iter().all(|&n| dot(wide(n), way) >= 0)
    }

    /// The way the fall goes, downwards or level, of no particular length; none where the faces stop it.
    pub(super) fn way(&self) -> Option<[i64; 3]> {
        // Where no face looks up, nothing turns the fall.
        if self.clear([0, -1, 0]) {
            return Some([0, -1, 0]);
        }
        // Along one face alone: it pushes back only if it looks up.
        let held = self.held();
        for &n in held {
            let [x, y, z] = wide(n);
            let along = [y * x, -(x * x + z * z), y * z];
            if y > 0 && along != [0; 3] && self.clear(along) {
                return Some(along);
            }
        }
        // Along the line two share, where both push back.
        for (i, &a) in held.iter().enumerate() {
            for &b in &held[i + 1..] {
                let (a, b) = (wide(a), wide(b));
                let (aa, bb, ab) = (dot(a, a), dot(b, b), dot(a, b));
                let (push_a, push_b) =
                    (bb * i128::from(a[1]) - ab * i128::from(b[1]), aa * i128::from(b[1]) - ab * i128::from(a[1]));
                if push_a < 0 || push_b < 0 {
                    continue;
                }
                let mut line = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
                if line[1] > 0 {
                    line = line.map(|c| -c);
                }
                if line[1] < 0 && self.clear(line) {
                    return Some(line);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn faces(of: &[Normal]) -> Faces {
        let mut faces = Faces::default();
        for &n in of {
            faces.add(n);
        }
        faces
    }

    /// The squared sine of the way's slope, in ten thousandths.
    fn sinks(way: [i64; 3]) -> i128 {
        dot([0, way[1], 0], [0, way[1], 0]) * 10_000 / dot(way, way)
    }

    #[test]
    fn a_fall_goes_along_the_line_of_two_faces_that_both_push_back() {
        // Sides of a gully along x, 60 degrees each, the gully running down toward -x at about 45.
        let (side, down) = (173, 100);
        let gully = faces(&[[-down, 100, -side], [-down, 100, side]]);
        let way = gully.way().expect("the gully runs down");
        assert!(way[0] < 0 && way[2] == 0, "{way:?}");
        assert_eq!(sinks(way), 5000);
        // A level one closes: nothing runs down it.
        assert_eq!(faces(&[[0, 100, -side], [0, 100, side]]).way(), None);
        // A slope that falls away from a wall is slid down as if the wall were not there.
        let way = faces(&[[0, 100, side], [1, 0, 0]]).way().expect("down the slope");
        assert!(way[0] == 0 && way[2] > 0, "{way:?}");
        // One that falls into the wall is slid along it, on the line the two share.
        let way = faces(&[[100, 100, 100], [-1, 0, 0]]).way().expect("down along the wall");
        assert!(way[0] == 0 && way[2] > 0, "{way:?}");
        // A roof turns nothing.
        assert_eq!(faces(&[[0, -1, 0]]).way(), Some([0, -1, 0]));
        assert_eq!(faces(&[[0, 1, 0]]).way(), None);
    }
}
