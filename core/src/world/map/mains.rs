//! The main roads: each region's centre is joined to those east and south of it by the cheapest way over
//! the links inside the two regions and one square round them. A search reads a place as it is drawn and
//! settles none, or it would settle hundreds.

use super::{Axis, COUNT_DEFAULT, PARTNERS, Q, Square, Survey, WayCosts, window, windows_holding};

/// The squares of one window: two regions and one square round them.
const WINDOW: usize = 60;
/// No square before this one.
const NONE: u8 = u8::MAX;
/// The most links that leave a place are far fewer; this holds every partner.
const ALL: usize = PARTNERS.len();

/// What a window's search holds of each of its squares: the cheapest way's cost to it, the square before
/// it on that way, and whether it is settled.
#[derive(Clone, Copy)]
pub(super) struct Search {
    cost: [i64; WINDOW],
    back: [u8; WINDOW],
    done: [bool; WINDOW],
}

impl Search {
    pub const NEW: Self = Self { cost: [i64::MAX; WINDOW], back: [NONE; WINDOW], done: [false; WINDOW] };
}

impl Survey<'_> {
    /// Whether a main road runs over the link between the places of `a` and `b`.
    pub fn is_main(&mut self, a: Square, b: Square) -> bool {
        self.is_main_mode::<COUNT_DEFAULT>(a, b)
    }

    pub(super) fn is_main_mode<const COUNT: bool>(&mut self, a: Square, b: Square) -> bool {
        if COUNT {
            self.asked.counts.is_main_calls += 1;
        }
        // Without a road that joins centres there are no main roads and nothing to seek.
        if self.places.centre.and_then(|centre| centre.joined_by).is_none() {
            return false;
        }
        let mut windows = windows_holding(a, b);
        loop {
            if self.asked.is_marked(a, b) {
                return true;
            }
            let Some((region, axis)) = windows.next() else {
                return false;
            };
            self.seek_mode::<COUNT>(region, axis);
        }
    }

    /// Finds the main road from `region`'s centre toward `axis` and marks the links it runs over; nothing
    /// is marked where its window holds no way.
    #[cfg(test)]
    pub(super) fn seek(&mut self, region: Square, axis: Axis) {
        self.seek_mode::<COUNT_DEFAULT>(region, axis);
    }

    pub(super) fn seek_mode<const COUNT: bool>(&mut self, region: Square, axis: Axis) {
        if self.asked.seek_mode::<COUNT>(region, axis == Axis::South) {
            return;
        }
        let way = self.map.way.expect("a map with roads says what their ways cost");
        let other = match axis {
            Axis::East => [region[0] + 1, region[1]],
            Axis::South => [region[0], region[1] + 1],
        };
        let rect = window(region, axis);
        let wide = rect.high[0] - rect.low[0] + 1;
        let size = (wide * (rect.high[1] - rect.low[1] + 1)) as usize;
        let slot = |s: Square| ((s[1] - rect.low[1]) * wide + s[0] - rect.low[0]) as usize;
        let square = |i: usize| [rect.low[0] + i as i64 % wide, rect.low[1] + i as i64 / wide];
        let (from, goal) = (slot(self.centre_of_mode::<COUNT>(region)), slot(self.centre_of_mode::<COUNT>(other)));
        self.asked.search = Search::NEW;
        if COUNT {
            self.asked.counts.resets += WINDOW as u32;
        }
        self.asked.search.cost[from] = 0;
        loop {
            let search = &self.asked.search;
            let open = (0..size).filter(|&i| !search.done[i] && search.cost[i] < i64::MAX);
            let next = open.min_by_key(|&i| (search.cost[i], i));
            // The look that finds nothing left is work too.
            if COUNT {
                self.asked.counts.main_road_work += size as u32;
            }
            let Some(i) = next else {
                return;
            };
            self.asked.search.done[i] = true;
            if i == goal {
                break;
            }
            let here = self.drawn_mode::<COUNT>(square(i));
            let links = self.links_mode::<COUNT>(square(i));
            for next in links.of(square(i)).filter(|&next| rect.holds(next)) {
                if COUNT {
                    self.asked.counts.main_road_work += 1;
                }
                let j = slot(next);
                let there = self.drawn_mode::<COUNT>(next);
                let step =
                    main_step(&way, here.at, there.at, [here.settled, there.settled], here.height - there.height);
                let search = &mut self.asked.search;
                if !search.done[j] && search.cost[i] + step < search.cost[j] {
                    search.cost[j] = search.cost[i] + step;
                    search.back[j] = i as u8;
                }
            }
        }
        let mut i = goal;
        while self.asked.search.back[i] != NONE {
            let before = usize::from(self.asked.search.back[i]);
            self.asked.mark_main(square(before), square(i));
            if COUNT {
                self.asked.counts.predecessors_marked += 1;
            }
            i = before;
        }
    }

    /// How a main road leaves the place of `at` toward `toward`, in lanes over its first stage: the two
    /// main roads that run most nearly straight through a place share the bend between them, and any other
    /// road leaves it straight.
    pub(super) fn lean_mode<const COUNT: bool>(&mut self, at: Square, toward: Square) -> i64 {
        if COUNT {
            self.asked.counts.lean_calls += 1;
        }
        let spot = self.spot_mode::<COUNT>(at);
        // The way to each main road's other place, by the link's place in `PARTNERS`, and which of them are.
        let mut ways = [[0_i32; 2]; ALL];
        let mut mains = 0_u16;
        for other in self.links_mode::<COUNT>(at).of(at) {
            if self.is_main_mode::<COUNT>(at, other) {
                let there = self.spot_mode::<COUNT>(other);
                let i = PARTNERS.iter().position(|off| [at[0] + off[0], at[1] + off[1]] == other);
                let i = i.expect("a link joins partners");
                ways[i] = [0, 1].map(|k| i32::try_from(there[k] - spot[k]).expect("a partner lies near"));
                mains |= 1 << i;
            }
        }
        let way = |i: usize| ways[i].map(i64::from);
        let long = |u: [i64; 2]| (u[0] * u[0] + u[1] * u[1]).isqrt();
        let dot = |u: [i64; 2], v: [i64; 2]| u[0] * v[0] + u[1] * v[1];
        let main = move |i: &usize| mains >> i & 1 != 0;
        let mut pair_count = 0u32;
        let pairs = (0..ALL).filter(main).flat_map(|i| (0..i).filter(main).map(move |j| (i, j)));
        let straightest = pairs.min_by_key(|&(i, j)| {
            if COUNT {
                pair_count += 1;
            }
            let (u, v) = (way(i), way(j));
            dot(u, v) * 4096 / (long(u) * long(v))
        });
        if COUNT {
            self.asked.counts.lean_pairs += pair_count;
        }
        let Some((i, j)) = straightest else {
            return 0;
        };
        let to = |i: usize| [at[0] + PARTNERS[i][0], at[1] + PARTNERS[i][1]];
        let (u, v) = match toward {
            t if t == to(i) => (way(i), way(j)),
            t if t == to(j) => (way(j), way(i)),
            _ => return 0,
        };
        // Onward from the other road, turned by half of the bend: the half's tangent is cross / (1 + dot).
        let onward = [-v[0], -v[1]];
        let cross = u[0] * onward[1] - u[1] * onward[0];
        let whole = long(u) * long(onward) + dot(u, onward);
        // Four lanes a stage are a tangent of one.
        (8 * cross + whole).div_euclid(2 * whole.max(1)).clamp(-2, 2)
    }
}

/// What a main road pays over the link between two places, `rise` 256ths apart in height.
fn main_step(way: &WayCosts, a: [i64; 2], b: [i64; 2], settled: [i64; 2], rise: i64) -> i64 {
    let [dx, dz] = [a[0] - b[0], a[1] - b[1]];
    let long = (dx * dx + dz * dz).isqrt();
    let most = 510 * Q;
    let wild = way.wild * (most - settled[0] - settled[1]) / most;
    long * (256 + wild) / 256 + way.climb * (rise.abs() / Q)
}

const _: () = assert!(WINDOW == ((2 * super::REGION + 2) * (super::REGION + 2)) as usize);
