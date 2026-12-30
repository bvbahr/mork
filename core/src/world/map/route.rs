//! How one link gets its road: the cheapest way by stages inside the link's corridor, the curve over it,
//! and heights for the best kind that holds its limits.

use super::bend::{self, Bend, Course, Step};
use super::road::LinkRoad;
use super::tunnel::{Sought, Tunnels};
use super::{
    Counts, LANE, LANE_UNITS, LANES, MAX_BORES, MOVES, Q, SIDE_LANES, STAGE, STATIONS, Square, Survey, TESTS, WayCosts,
};

/// The tests of the longest road.
pub(super) const HELD: usize = (STATIONS - 1) * TESTS as usize + 1;
/// A lane and move no way has come to.
const FAR: i64 = i64::MAX / 4;
/// The land under a road where it is on one of its places' level ground, which it need not be held to.
pub(super) const UNHELD: [i32; 2] = [i32::MAX, i32::MIN];

/// What one link's road is worked out in, used again for the next.
#[derive(Clone, Copy)]
pub(super) struct Routing {
    /// The land on the lanes at each station.
    pub(super) land: [[i32; LANES]; STATIONS],
    /// The move before the one a lane was reached by.
    from: [[[i8; MOVES]; LANES]; STATIONS],
    /// The lowest and highest land under the road at each test.
    pub(super) under: [[i32; 2]; HELD],
    /// The cheapest way to each lane and last move at one station, and at the next.
    cost: [[i64; MOVES]; LANES],
    next: [[i64; MOVES]; LANES],
    /// The lowest line of heights over the land that climbs no more than the road may, and the highest
    /// under it.
    up: [i32; STATIONS],
    down: [i32; STATIONS],
    /// The arch the link's lanes are laid round, at each station, in offset units.
    bow: [i16; STATIONS],
}

/// A link's straight line, from its first place to its second.
#[derive(Clone, Copy)]
pub(super) struct Line {
    pub start: [i64; 2],
    pub axis: [i64; 2],
    /// In 256ths.
    pub len: i64,
    pub stages: usize,
}

impl Line {
    pub(super) fn between(from: [i64; 2], to: [i64; 2]) -> Self {
        let axis = [to[0] - from[0], to[1] - from[1]];
        let len = ((axis[0] * axis[0] + axis[1] * axis[1]) * Q * Q).isqrt();
        let stages = ((len / Q + STAGE / 2) / STAGE).max(4) as usize;
        Self { start: from, axis, len, stages }
    }

    /// The spot `along` and `across` it, in 256ths.
    pub(super) fn spot(&self, along: i64, across: i64) -> [i64; 2] {
        let [x, z] = self.axis;
        [
            self.start[0] + (x * along - z * across).div_euclid(self.len),
            self.start[1] + (z * along + x * across).div_euclid(self.len),
        ]
    }

    /// The spot of a lane at a station.
    fn station(&self, i: usize, lane: i64) -> [i64; 2] {
        let off = lane * LANE * Q;
        let n = self.stages as i64;
        let [x, z] = self.axis;
        [
            self.start[0] + (x * i as i64).div_euclid(n) - (z * off).div_euclid(self.len),
            self.start[1] + (z * i as i64).div_euclid(n) + (x * off).div_euclid(self.len),
        ]
    }

    /// The lanes to each side a station has.
    fn most(&self, i: usize) -> i64 {
        bend::most_lanes(i, self.stages)
    }
}

/// The index of a lane in a row.
fn row(lane: i64) -> usize {
    (lane + SIDE_LANES) as usize
}

impl Routing {
    pub const fn new() -> Self {
        Self {
            land: [[0; LANES]; STATIONS],
            from: [[[0; MOVES]; LANES]; STATIONS],
            under: [UNHELD; HELD],
            cost: [[FAR; MOVES]; LANES],
            next: [[FAR; MOVES]; LANES],
            up: [0; STATIONS],
            down: [0; STATIONS],
            bow: [0; STATIONS],
        }
    }

    /// Writes into `side` the offsets of the cheapest way over `line`'s land, round the arch of `bend`,
    /// leaving its lane `first` lanes a stage aside. Every road pays `lean` for arriving at its far place
    /// other than `last` lanes a stage aside, by the lane and squared: `last` is the straight line, or the
    /// bend that a main road shares there. False where the guards on a way's slant and bend leave none.
    pub(super) fn way_mode<const COUNT: bool>(
        &mut self,
        line: &Line,
        costs: &WayCosts,
        bend: &Bend,
        [first, last]: [i64; 2],
        side: &mut [i16; STATIONS],
        counts: &mut Counts,
    ) -> bool {
        let long = line.len / line.stages as i64;
        let height = bend::height(costs, bend, line.stages, long, line.len / Q);
        bend::arch(&mut self.bow, line.stages, height, bend.apex, bend.side);
        // A way without bends has no arch to keep to, and so no price for leaving one.
        let price = if costs.bend_reach == 0 { 0 } else { costs.bend * bend.keep / 100 };
        let course = Course::new(&self.bow, line.stages, long);
        let mut steps = 0u32;
        // What a way has come by is its lane and its last move beside the arch's, so that its bend is known.
        self.cost.fill([FAR; MOVES]);
        if COUNT {
            counts.way_links += 1;
            counts.way_stages += line.stages as u32;
            counts.resets += (LANES * MOVES) as u32 + STATIONS as u32;
        }
        self.cost[row(0)][(first + 2) as usize] = 0;
        for i in 0..line.stages {
            self.next.fill([FAR; MOVES]);
            if COUNT {
                counts.resets += (LANES * MOVES) as u32;
            }
            for lane in -line.most(i)..=line.most(i) {
                for m in -2..=2_i64 {
                    let so_far = self.cost[row(lane)][(m + 2) as usize];
                    if so_far == FAR {
                        continue;
                    }
                    for turn in -1..=1_i64 {
                        let to = m + turn;
                        let Some(Step { next, slant, bend }) = course.step(i, lane, m, to) else {
                            continue;
                        };
                        if COUNT {
                            steps += 1;
                        }
                        let rise = i64::from(self.land[i + 1][row(next)]) - i64::from(self.land[i][row(lane)]);
                        let off = (next - course.shift(i + 1)).abs().min(2);
                        let step = so_far
                            + STAGE
                            + costs.across * slant * slant / (LANE_UNITS * LANE_UNITS)
                            + costs.turn * bend * bend / (LANE_UNITS * LANE_UNITS)
                            + costs.steep * rise * rise / (100 * Q * Q)
                            + price * off;
                        let slot = &mut self.next[row(next)][(to + 2) as usize];
                        if step < *slot {
                            *slot = step;
                            self.from[i + 1][row(next)][(to + 2) as usize] = m as i8;
                        }
                    }
                }
            }
            std::mem::swap(&mut self.cost, &mut self.next);
        }
        let ends = |m: &i64| self.cost[row(0)][(m + 2) as usize].saturating_add(costs.lean * (m - last).pow(2));
        let mut m = (-2..=2_i64).min_by_key(ends).expect("five moves");
        side.fill(0);
        if COUNT {
            counts.resets += STATIONS as u32;
            counts.search_steps += steps;
        }
        if ends(&m) >= FAR / 2 {
            return false;
        }
        let mut at = 0;
        for i in (1..=line.stages).rev() {
            side[i] = i16::try_from(course.offset(i, at)).expect("a way keeps to its corridor");
            let before = i64::from(self.from[i][row(at)][(m + 2) as usize]);
            at -= m + course.shift(i) - course.shift(i - 1);
            m = before;
        }
        true
    }

    /// Sets the road's heights: the middle of the lowest line over the land and the highest under it that
    /// climb no more than `percent`, level until it has left each place's ground, which reaches `radius`
    /// from it at `ends`' height. Where it is `lowered` from a `cut` in 256ths, it lies no more than three
    /// quarters of that over the lower line where the climb from its ends lets it, and so as deep as it may.
    /// False where the places' heights lie too far apart for its length.
    pub(super) fn profile_mode<const COUNT: bool>(
        &mut self,
        road: &mut LinkRoad,
        percent: i64,
        ends: [i64; 2],
        radius: [i64; 2],
        lowered: Option<i64>,
        counts: &mut Counts,
    ) -> bool {
        if COUNT {
            counts.profile_calls += 1;
        }
        let n = usize::from(road.stages);
        let len = i64::from(road.len);
        // A stage is only about `STAGE` long, so its rise is by its own length.
        let rise = STAGE * Q * percent / 100 * len / (n as i64 * STAGE * Q);
        // A point of the curve at `t` stages feels the heights up to `t + 3/2`.
        let [first, last] = radius.map(|radius| (2 * radius * Q * n as i64 + 3 * len).div_euclid(2 * len));
        let [a, b] = ends;
        if (a - b).abs() > rise * (n as i64 - first - last).max(0) {
            if COUNT {
                counts.profile_rejected += 1;
            }
            return false;
        }
        if COUNT {
            counts.profile_stations += (n + 1) as u32;
        }
        // Far under the world's height, so that the lines fit what the land does.
        let step = rise as i32;
        let (up, down) = (&mut self.up, &mut self.down);
        for i in 0..=n {
            let land = self.land[i][row(bend::lane_at(road.side[i].into()))];
            (up[i], down[i]) = (land, land);
        }
        for i in 1..=n {
            up[i] = up[i].max(up[i - 1] - step);
            down[i] = down[i].min(down[i - 1] + step);
        }
        for i in (0..n).rev() {
            up[i] = up[i].max(up[i + 1] - step);
            down[i] = down[i].min(down[i + 1] + step);
        }
        for i in 0..=n {
            let (from, to) = ((i as i64 - first).max(0) * rise, (n as i64 - last - i as i64).max(0) * rise);
            let middle = i64::from((up[i] + down[i]) >> 1);
            let middle = lowered.map_or(middle, |cut| middle.min(i64::from(down[i]) + cut * 3 / 4));
            road.height[i] = middle.clamp((a - from).max(b - to), (a + from).min(b + to)) as i32;
        }
        true
    }

    /// Whether the road is cut into the land and raised over it by no more than `cut` 256ths at any of
    /// `tests`.
    pub(super) fn within_cut_mode<const COUNT: bool>(
        &self,
        road: &LinkRoad,
        tests: usize,
        cut: i64,
        counts: &mut Counts,
    ) -> bool {
        let mut held = 0u32;
        let fits = self.under[..tests].iter().enumerate().all(|(j, &under)| {
            if under == UNHELD {
                return true;
            }
            if COUNT {
                held += 1;
            }
            let height = road.height_at(j as i64 * 4096 / TESTS);
            (i64::from(under[1]) - height).max(height - i64::from(under[0])) <= cut
        });
        if COUNT {
            counts.heights_held += held;
            if !fits {
                counts.cut_rejected += 1;
            }
        }
        fits
    }
}

impl Survey<'_> {
    /// Reads the land on every lane of every station of `line` into `routing.land`.
    pub(super) fn sample_way_lands_mode<const COUNT: bool>(&mut self, line: &Line, routing: &mut Routing) {
        for i in 0..=line.stages {
            for lane in -line.most(i)..=line.most(i) {
                let [x, z] = line.station(i, lane);
                if COUNT {
                    self.asked.counts.way_lands += 1;
                }
                routing.land[i][row(lane)] = self.map.land_with(&mut self.asked.noise, self.seed, x, z) as i32;
            }
        }
    }

    /// The arch of the link between the places of `ends`' squares, whose chord `line` runs from the first
    /// place's height to the second's. Where content asks for arches, the land is read at the points that
    /// cut the chord into `CHORD_PIECES`, each the voxel at or below its point, and the arch yields to the
    /// steepest piece.
    pub(super) fn bend_mode<const COUNT: bool>(
        &mut self,
        line: &Line,
        costs: &WayCosts,
        heights: [i64; 2],
        ends: [Square; 2],
    ) -> Bend {
        if costs.bend_reach == 0 {
            return Bend::NONE;
        }
        let (mut last, mut most) = (heights[0], 0);
        for k in 1..=bend::CHORD_PIECES {
            let height = if k == bend::CHORD_PIECES {
                heights[1]
            } else {
                let [x, z] = [0, 1].map(|i| line.start[i] + (line.axis[i] * k).div_euclid(bend::CHORD_PIECES));
                if COUNT {
                    self.asked.counts.chord_lands += 1;
                }
                self.map.land_with(&mut self.asked.noise, self.seed, x, z)
            };
            most = most.max((height - last).abs());
            last = height;
        }
        Bend::drawn(self.seed, ends, bend::keep(most * 1000 / (line.len / bend::CHORD_PIECES)))
    }

    /// Reads the land under the middle and both edges of the widest tread at every test off `radius` into
    /// `routing.under`, returning the number of tests on `line`.
    pub(super) fn sample_cut_lands_mode<const COUNT: bool>(
        &mut self,
        line: &Line,
        road: &LinkRoad,
        radius: [i64; 2],
        routing: &mut Routing,
    ) -> usize {
        let tests = line.stages * TESTS as usize + 1;
        // The land under the road's middle and both edges of the widest tread, off its two places' ground.
        let half = self.map.roads.iter().map(|road| road.half_width).max().unwrap_or(0) * Q;
        for j in 0..tests {
            let t = j as i64 * 4096 / TESTS;
            let on = t * line.len / road.whole();
            routing.under[j] = UNHELD;
            if on < radius[0] * Q || line.len - on < radius[1] * Q {
                continue;
            }
            let (off, _) = road.offset(t);
            let lands = [-half, 0, half].map(|side| {
                let [x, z] = line.spot(on, off + side);
                self.map.land_with(&mut self.asked.noise, self.seed, x, z) as i32
            });
            if COUNT {
                self.asked.counts.cut_lands += 3;
            }
            routing.under[j] = [lands.into_iter().fold(i32::MAX, i32::min), lands.into_iter().fold(i32::MIN, i32::max)];
        }
        tests
    }

    /// The road of the link between the places of `ends`' squares, the lower first, or `None` where
    /// neither place asks for one or no kind holds its limits.
    pub(super) fn lay_mode<const COUNT: bool>(
        &mut self,
        routing: &mut Routing,
        tunnels: &mut Tunnels,
        ends: [Square; 2],
    ) -> Option<LinkRoad> {
        let main = self.is_main_mode::<COUNT>(ends[0], ends[1]);
        let places = ends.map(|square| self.place_mode::<COUNT>(square));
        let content = self.places;
        let wanted = if main {
            content.centre.and_then(|centre| centre.joined_by)
        } else {
            // The better of what the two ask for.
            places.iter().filter_map(|place| content.asks(place.kind)).min()
        }?;
        let [a, b] = places;
        let line = Line::between(a.at, b.at);
        let (first, last) = if main {
            // At the far end the road is met from the other side, which turns the sign once and the way once
            // more.
            (self.lean_mode::<COUNT>(ends[0], ends[1]), self.lean_mode::<COUNT>(ends[1], ends[0]))
        } else {
            (0, 0)
        };

        self.sample_way_lands_mode::<COUNT>(&line, routing);
        let corner = self.square.map(|n| n * super::SQUARE);
        let narrow = |n: i64| i32::try_from(n).expect("a road of a square's list lies near it");
        let narrow_axis = |n: i64| i16::try_from(n).expect("a link's axis fits i16");
        let mut road = LinkRoad {
            ends: ends.map(|end| end.map(narrow)),
            start: [0, 1].map(|i| narrow((a.at[i] - corner[i]) * Q)),
            axis: line.axis.map(narrow_axis),
            len: narrow(line.len),
            stages: line.stages as u8,
            main,
            ..LinkRoad::NONE
        };
        let costs = self.map.way.expect("a map with roads says what their ways cost");
        let bend = self.bend_mode::<COUNT>(&line, &costs, [a.height, b.height], ends);
        if !routing.way_mode::<COUNT>(&line, &costs, &bend, [first, last], &mut road.side, &mut self.asked.counts) {
            return None;
        }
        let mut road = road.with_line();

        let radius = places.map(|place| content.level_radius(place.kind));
        let tests = self.sample_cut_lands_mode::<COUNT>(&line, &road, radius, routing);

        // From the kind asked for down to the first that holds its limits. Each goes through a hill before it
        // becomes a lesser road.
        tunnels.start_mode::<COUNT>(&mut self.asked.counts);
        let heights = [a.height, b.height];
        let map = self.map;
        for (kind, wish) in map.roads.iter().enumerate().skip(wanted) {
            road.kind = kind as u8;
            road.clear_bores();
            if COUNT {
                self.asked.counts.resets += MAX_BORES as u32;
            }
            if routing.profile_mode::<COUNT>(&mut road, wish.rise, heights, radius, None, &mut self.asked.counts)
                && routing.within_cut_mode::<COUNT>(&road, tests, wish.cut * Q, &mut self.asked.counts)
            {
                return Some(road);
            }
            // Lower, so that it lies in the ground wherever that is deeper than a cut may be.
            if wish.tunnel != 0
                && routing.profile_mode::<COUNT>(
                    &mut road,
                    wish.rise,
                    heights,
                    radius,
                    Some(wish.cut * Q),
                    &mut self.asked.counts,
                )
            {
                let sought = Sought { line: &line, under: &routing.under[..tests], places, radius, ends };
                if tunnels.bore_mode::<COUNT>(self, &sought, &mut road) {
                    return Some(road);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::map::MAX_WAY_COST;

    const NO_COSTS: WayCosts =
        WayCosts { steep: 0, across: 0, turn: 0, lean: 0, wild: 0, climb: 0, bend_reach: 0, bend_length: 0, bend: 0 };

    /// Where the land says nothing, a way with a price on leaving its arch lies on it station by station,
    /// and one without bends lies straight.
    #[test]
    fn a_way_over_level_land_lies_on_its_arch() {
        let line = Line { start: [0; 2], axis: [1700, 0], len: 1700 * Q, stages: 27 };
        let mut routing = Routing::new();
        routing.land = [[0; LANES]; STATIONS];
        let drawn = Bend { side: -1, size: 100, apex: 45, keep: 100 };
        // The arch of 80 m is cut down to what the guards allow over this link: 68 m.
        for (reach, far) in [(0, 0), (160, 2181)] {
            let costs = WayCosts { across: 6, turn: 24, bend_reach: reach, bend_length: 1700, bend: 12, ..NO_COSTS };
            let mut side = [0i16; STATIONS];
            let mut counts = Counts::NONE;
            assert!(routing.way_mode::<false>(&line, &costs, &drawn, [0, 0], &mut side, &mut counts));
            let mut arch = [0i16; STATIONS];
            let long = line.len / line.stages as i64;
            let height = bend::height(&costs, &drawn, line.stages, long, 1700);
            bend::arch(&mut arch, line.stages, height, drawn.apex, drawn.side);
            assert_eq!((side, i64::from(*side.iter().min().expect("stations"))), (arch, -far));
        }
    }

    /// The one level way over this land climbs to the sixteenth lane, 128 m off the link's line, and comes
    /// back: a way may stand on every lane its station has.
    #[test]
    fn a_way_may_stand_as_far_out_as_its_corridor_reaches() {
        let line = Line { start: [0; 2], axis: [1920, 0], len: 1920 * Q, stages: 30 };
        let mut routing = Routing::new();
        let mut want = [0i8; STATIONS];
        let moves = [2, 2, 2, 2, 2, 2, 2, 1, 1, 0, -1, -2, -2, -2, -2, -2, -2, -2, -1];
        for i in 1..=line.stages {
            want[i] = want[i - 1] + moves.get(i - 1).copied().unwrap_or(0);
        }
        routing.land = [[1000 * Q as i32; LANES]; STATIONS];
        for (i, &lane) in want.iter().enumerate().take(line.stages + 1) {
            routing.land[i][row(lane.into())] = 0;
        }
        let costs = WayCosts { steep: MAX_WAY_COST, ..NO_COSTS };
        let mut side = [0i16; STATIONS];
        let mut counts = Counts::NONE;
        assert!(routing.way_mode::<true>(&line, &costs, &Bend::NONE, [2, 0], &mut side, &mut counts));
        assert_eq!((want.iter().max(), side), (Some(&16), want.map(|lane| i16::from(lane) * LANE_UNITS as i16)));
    }

    /// Over a dip of 100 voxels at one station, far from both ends, the lowered road stands three quarters
    /// of a cut of 32 over the line under the land.
    #[test]
    fn a_lowered_road_stands_three_quarters_of_its_cut_over_the_land_under_it() {
        let mut routing = Routing::new();
        routing.land = [[0; LANES]; STATIONS];
        routing.land[15][row(0)] = -100 * Q as i32;
        let mut road = LinkRoad { len: 1920 * Q as i32, stages: 30, ..LinkRoad::NONE }.with_line();
        let mut counts = Counts::NONE;
        assert!(routing.profile_mode::<true>(&mut road, 22, [0, 0], [0, 0], Some(32 * Q), &mut counts));
        assert_eq!(i64::from(road.height[15]), -76 * Q);
    }
}
