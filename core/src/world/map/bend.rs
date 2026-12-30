//! Gentle bends: the arch a link's lanes are laid round in country where the land leaves the choice, and
//! what a way may do from one station to the next. A road's offset from its link's straight line is counted
//! in `OFFSET_UNIT`s; a lane lies at a whole number of lanes plus the part of one that the arch stands off
//! the lane nearest it, so that a road follows the arch smoothly and not from lane to lane.

use super::{
    LANE_UNITS, LONGEST_STAGE, OFFSET_UNIT, Q, SIDE_LANES, STATIONS, Square, WayCosts, most_bend, most_slant, noise,
};

/// An arch is flat this many stages from either end, so that a road meets its places as a straight way does.
const PAD: usize = 2;
/// A link of fewer stages has no arch; no link between two squares has.
const LEAST_STAGES: usize = 10;
/// The most a link's chord climbs, in thousandths, for its arch to be whole, and from how much on there is
/// none: a bend on a steep climb would cost the road.
const GENTLE: i64 = 80;
const STEEP: i64 = 150;
/// How large an arch is drawn, and where along it its top is, in percent.
const SIZES: [i64; 2] = [55, 100];
const APEXES: [i64; 2] = [40, 60];
/// The farthest out content may ask an arch to reach, in voxels.
pub const MAX_BEND_REACH: i64 = 192;
/// The lengths of link content may name for an arch of its full reach: the shortest and the longest link.
pub const BEND_LENGTHS: [i64; 2] = [640, 3764];
/// The pieces a link's chord is read in for its grade.
pub(super) const CHORD_PIECES: i64 = 8;

// Every offset a way can have is a lane of the corridor, or the part of one, which is held to the
// corridor; an arch stands no farther out than content's reach. Both fit a road's `i16` many times over.
const _: () = assert!(SIDE_LANES * LANE_UNITS * 4 <= i16::MAX as i64);
const _: () = assert!(MAX_BEND_REACH * Q / OFFSET_UNIT <= SIDE_LANES * LANE_UNITS);

/// The arch drawn for one link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Bend {
    /// To which side of the straight line: 1 or -1.
    pub side: i64,
    /// How large it is and where along it its top is, in percent.
    pub size: i64,
    pub apex: i64,
    /// How much of the arch, and of the price of leaving it, the link's grade leaves it, in percent; 0 is a
    /// way without bends, as content without bends asks for.
    pub keep: i64,
}

impl Bend {
    pub const NONE: Self = Self { side: 1, size: SIZES[0], apex: APEXES[0], keep: 0 };

    /// The arch of the link between the places of `ends`' squares, the lower first: two numbers are drawn,
    /// the first for the lower square and the second, seeded by the first, for the higher.
    pub fn drawn(seed: u64, ends: [Square; 2], keep: i64) -> Self {
        let lower = noise::draw(seed, noise::BEND, ends[0]);
        let drawn = noise::draw(lower, noise::BEND + 1, ends[1]);
        let within = |bits: u64, [least, most]: [i64; 2]| least + (bits % (most - least + 1) as u64) as i64;
        Self {
            side: if drawn & 1 == 0 { 1 } else { -1 },
            size: within(drawn >> 8, SIZES),
            apex: within(drawn >> 32, APEXES),
            keep,
        }
    }
}

/// How much of its arch a link keeps whose chord climbs `grade` thousandths in its steepest piece.
pub(super) fn keep(grade: i64) -> i64 {
    (STEEP - grade.clamp(GENTLE, STEEP)) * 100 / (STEEP - GENTLE)
}

/// The tallest arch a road of `stages` stages of `long` 256ths may be laid round, in offset units. A way on
/// it keeps inside the guards: an arch of this height with its top no nearer an end than 40% changes by at
/// most 9/10 of the slant and of the bend a way may have.
pub(super) fn most_height(stages: usize, long: i64) -> i64 {
    if stages < LEAST_STAGES {
        return 0;
    }
    let span = (stages - 2 * PAD) as i64;
    (MAX_BEND_REACH * Q / OFFSET_UNIT).min(most_slant(long) * span * 18 / 100).min(most_bend(long) * span * span / 28)
}

/// The height of a link's arch: content's `reach`, for a link of content's `length`, grows and shrinks by
/// the square of the link's own `len` voxels.
pub(super) fn height(costs: &WayCosts, bend: &Bend, stages: usize, long: i64, len: i64) -> i64 {
    if costs.bend_reach == 0 || bend.keep == 0 {
        return 0;
    }
    let full = costs.bend_reach * Q / OFFSET_UNIT * len / costs.bend_length * len / costs.bend_length;
    (full * bend.size / 100 * bend.keep / 100).min(most_height(stages, long))
}

/// Writes into `bow` the arch of `height` offset units over `stages` stages with its top `apex` percent of
/// the way, to `side`: two halves of two parabolas each, level at both ends and at the top.
pub(super) fn arch(bow: &mut [i16; STATIONS], stages: usize, height: i64, apex: i64, side: i64) {
    bow.fill(0);
    if height == 0 || stages < LEAST_STAGES {
        return;
    }
    // Along the arch in hundredths of a stage.
    let span = 100 * (stages - 2 * PAD) as i64;
    let top = span * apex / 100;
    for (i, slot) in bow.iter_mut().enumerate().take(stages - PAD).skip(PAD + 1) {
        let at = 100 * (i - PAD) as i64;
        let (from, half) = if at <= top { (at, top) } else { (span - at, span - top) };
        let up = if 2 * from <= half {
            2 * height * from * from / (half * half)
        } else {
            height - 2 * height * (half - from) * (half - from) / (half * half)
        };
        // Within three quarters of the corridor, which an arch under `most_height` never reaches.
        let most = most_lanes(i, stages) * LANE_UNITS * 3 / 4;
        *slot = i16::try_from(side * up.min(most)).expect("an arch lies inside the corridor");
    }
}

/// The lanes to each side a station has: the corridor opens by two a stage from both ends.
pub(super) fn most_lanes(i: usize, stages: usize) -> i64 {
    (2 * i.min(stages - i) as i64).min(SIDE_LANES)
}

/// The lane nearest an offset.
pub(super) fn lane_at(offset: i64) -> i64 {
    (offset + LANE_UNITS / 2).div_euclid(LANE_UNITS)
}

/// What a way may do over one link: its arch, and how fast its offset may change.
#[derive(Clone, Copy)]
pub(super) struct Course<'a> {
    bow: &'a [i16; STATIONS],
    pub stages: usize,
    /// The most an offset may change over one stage, and that change over the next.
    pub slant: i64,
    pub bend: i64,
}

/// One step of a way: the lane it comes to, and its slant and bend there.
#[derive(Clone, Copy)]
pub(super) struct Step {
    pub next: i64,
    pub slant: i64,
    pub bend: i64,
}

impl<'a> Course<'a> {
    /// Of a road of `stages` stages of `long` 256ths round `bow`.
    pub fn new(bow: &'a [i16; STATIONS], stages: usize, long: i64) -> Self {
        let long = long.min(LONGEST_STAGE);
        Self { bow, stages, slant: most_slant(long), bend: most_bend(long) }
    }

    /// The lane nearest the arch at a station.
    #[inline]
    pub fn shift(&self, i: usize) -> i64 {
        lane_at(self.bow[i].into())
    }

    /// Where a way on `lane` lies at a station: as far off the lane as the arch lies off the one nearest
    /// it, within the corridor.
    #[inline]
    pub fn offset(&self, i: usize, lane: i64) -> i64 {
        let part = i64::from(self.bow[i]) - self.shift(i) * LANE_UNITS;
        let most = most_lanes(i, self.stages) * LANE_UNITS;
        (lane * LANE_UNITS + part).clamp(-most, most)
    }

    /// The step from `lane` at station `i`, come to by `arrived` lanes beside the arch's, by `by` lanes
    /// beside them: `None` where no way takes it. At the first station `arrived` is the move to be made.
    #[inline]
    pub fn step(&self, i: usize, lane: i64, arrived: i64, by: i64) -> Option<Step> {
        if by.abs() > 2 || (i == 0 && by != arrived) {
            return None;
        }
        let next = lane + by + self.shift(i + 1) - self.shift(i);
        if next.abs() > most_lanes(i + 1, self.stages) {
            return None;
        }
        let here = self.offset(i, lane);
        let slant = self.offset(i + 1, next) - here;
        let bend = if i == 0 {
            0
        } else {
            let before = lane - arrived - (self.shift(i) - self.shift(i - 1));
            slant - (here - self.offset(i - 1, before))
        };
        (slant.abs() <= self.slant && bend.abs() <= self.bend).then_some(Step { next, slant, bend })
    }
}

#[cfg(test)]
mod tests {
    use super::super::road::LinkRoad;
    use super::super::{MIN_RADIUS, STAGE};
    use super::*;

    /// The stages of the links between squares, and the shortest and longest stage a link of each has.
    fn links() -> impl Iterator<Item = (usize, [i64; 2])> {
        (LEAST_STAGES..STATIONS).map(|stages| {
            let n = stages as i64;
            let shortest = (BEND_LENGTHS[0] * Q).max((STAGE * n - STAGE / 2) * Q);
            let longest = (BEND_LENGTHS[1] * Q).min((STAGE * n + STAGE / 2) * Q - 1);
            (stages, [shortest / n, longest / n])
        })
    }

    /// Every offset is made by `Course::offset`, whatever arch and lane it is given: it lies within the
    /// corridor, a quarter of what an `i16` holds.
    #[test]
    fn every_offset_a_way_can_have_fits_its_i16() {
        let mut bow = [0i16; STATIONS];
        let mut most = 0;
        for stages in 4..STATIONS {
            for part in [i16::MIN, -3072, -129, -128, 0, 127, 128, 3072, i16::MAX] {
                bow.fill(part);
                let course = Course::new(&bow, stages, STAGE * Q);
                for i in 0..=stages {
                    for lane in -SIDE_LANES - 200..=SIDE_LANES + 200 {
                        most = most.max(course.offset(i, lane).abs());
                    }
                }
            }
        }
        assert_eq!(most, SIDE_LANES * LANE_UNITS);
        assert!(most * 4 <= i64::from(i16::MAX));
    }

    /// Whatever long a stage is, the guards hold a road's slant to 21/40 of it (27.7°) and its curve to a
    /// radius of at least `MIN_RADIUS` (116 m): the slope of its spline lies between the changes of offset
    /// from stage to stage, and its second derivative is the change of those over a stage squared.
    #[test]
    fn the_guards_hold_the_slant_and_the_radius() {
        for long in STAGE * Q * 15 / 16..=LONGEST_STAGE {
            assert!(most_slant(long) * OFFSET_UNIT * 40 <= long * 21, "{long}");
            assert!(long * long >= most_bend(long) * OFFSET_UNIT * MIN_RADIUS * Q, "{long}");
        }
    }

    /// The same of the road's own spline, on ways that bend and slant as hard as a step lets them.
    #[test]
    fn the_worst_lawful_ways_keep_the_slant_and_the_radius() {
        let flat = [0i16; STATIONS];
        for (stages, longs) in links() {
            for long in longs {
                let course = Course::new(&flat, stages, long);
                // Weave as far to one side and the other as `swing` stations long, each step the one that
                // bends the hardest towards the side it makes for.
                for swing in 3..=8 {
                    let mut road = LinkRoad { stages: stages as u8, ..LinkRoad::NONE };
                    let (mut lane, mut arrived, mut reached) = (0, 0, 0);
                    for i in 0..stages {
                        let towards = if (i + swing / 2) / swing % 2 == 0 { 1 } else { -1 };
                        let tries = if i == 0 { [0; 3] } else { [towards, 0, -towards] };
                        let Some((by, step)) = tries.into_iter().find_map(|turn| {
                            course.step(i, lane, arrived, arrived + turn).map(|s| (arrived + turn, s))
                        }) else {
                            break;
                        };
                        (lane, arrived) = (step.next, by);
                        road.side[i + 1] = course.offset(i + 1, lane) as i16;
                        reached = i + 1;
                    }
                    // Only as far as the walk came: the corridor's closing may leave it no step.
                    assert!(reached > stages / 2, "a walk of {reached} of {stages} stages");
                    road.stages = reached as u8;
                    let mut before = road.offset(0).1;
                    for t in (64..=road.whole()).step_by(64) {
                        // Offsets in 256ths, slopes in 256ths a stage; a 64th of a stage apart.
                        let slope = road.offset(t).1;
                        assert!(slope.abs() * 40 <= long * 21 + 40, "slant {slope} of {long}");
                        let curve = (slope - before).abs() * 64;
                        assert!(
                            curve * MIN_RADIUS * Q <= long * long + 128 * MIN_RADIUS * Q,
                            "curve {curve} of {long}"
                        );
                        before = slope;
                    }
                }
            }
        }
    }

    #[test]
    fn an_arch_lies_flat_at_both_ends_and_inside_the_guards() {
        for (stages, longs) in links() {
            for long in longs {
                let most = most_height(stages, long);
                assert!(most > 0);
                for apex in APEXES[0]..=APEXES[1] {
                    for (height, side) in [(most, 1), (most, -1), (most / 2, 1), (1, -1)] {
                        let mut bow = [0; STATIONS];
                        arch(&mut bow, stages, height, apex, side);
                        assert!((0..STATIONS).all(|i| i > PAD && i + PAD < stages || bow[i] == 0), "{bow:?}");
                        assert!(bow.iter().all(|&at| i64::from(at) * side >= 0 && i64::from(at.abs()) <= height));
                        for w in bow[..=stages].windows(2) {
                            let slant = (i64::from(w[1]) - i64::from(w[0])).abs();
                            assert!(slant * 10 <= most_slant(long) * 9 + 10, "{slant} of {stages}, {height}");
                        }
                        for w in bow[..=stages].windows(3) {
                            let bend = (i64::from(w[2]) - 2 * i64::from(w[1]) + i64::from(w[0])).abs();
                            assert!(bend * 10 <= most_bend(long) * 9 + 20, "{bend} of {stages}, {height}");
                        }
                    }
                }
            }
        }
    }

    /// Whether a way on `course` that leaves its first station `first` lanes a stage aside can reach the far
    /// place, keeping within `band` lanes of the arch: by the steps the search itself takes.
    fn reaches(course: &Course<'_>, first: i64, band: i64) -> bool {
        let bit = |lane: i64| 1u64 << (lane + SIDE_LANES);
        let mut at = [0u64; 5];
        at[(first + 2) as usize] = bit(0);
        for i in 0..course.stages {
            let mut next = [0u64; 5];
            for m in -2..=2 {
                let mut lanes = at[(m + 2) as usize];
                while lanes != 0 {
                    let lane = i64::from(lanes.trailing_zeros()) - SIDE_LANES;
                    lanes &= lanes - 1;
                    for to in (m - 1)..=(m + 1) {
                        if let Some(step) = course.step(i, lane, m, to)
                            && (step.next - course.shift(i + 1)).abs() <= band
                        {
                            next[(to + 2) as usize] |= bit(step.next);
                        }
                    }
                }
            }
            at = next;
        }
        at.iter().any(|&lanes| lanes & bit(0) != 0)
    }

    /// The plainest way: back beside the arch as soon as it may be, and as far to the other side of it.
    fn plain_way_reaches(course: &Course<'_>, first: i64) -> bool {
        let (mut lane, mut arrived, mut owed) = (0, first, 0);
        for i in 0..course.stages {
            let to = if i == 0 {
                first
            } else if arrived * first > 0 {
                arrived - first.signum()
            } else if owed != 0 {
                -first.signum()
            } else {
                0
            };
            owed += to;
            let Some(step) = course.step(i, lane, arrived, to) else { return false };
            (lane, arrived) = (step.next, to);
        }
        lane == 0
    }

    /// The cases of one number of stages and one height: every apex, side and first move. Returns how many,
    /// and panics on one that has no way.
    fn every_start_reaches(stages: usize, long: i64, height: i64, apexes: &[i64]) -> u64 {
        let mut cases = 0;
        for &apex in apexes {
            for side in [1, -1] {
                let mut bow = [0; STATIONS];
                arch(&mut bow, stages, height, apex, side);
                let course = Course::new(&bow, stages, long);
                for first in -2..=2 {
                    cases += 1;
                    assert!(
                        plain_way_reaches(&course, first)
                            || reaches(&course, first, 3)
                            || reaches(&course, first, 2 * SIDE_LANES),
                        "no way: {stages} stages of {long}, height {height}, apex {apex}, side {side}, first {first}"
                    );
                }
            }
        }
        cases
    }

    /// The tallest arch at the shortest stage it is allowed on, where the guards are tightest.
    #[test]
    fn a_way_reaches_its_far_place_round_the_tallest_arches() {
        for (stages, [shortest, longest]) in links() {
            for long in [shortest, longest] {
                every_start_reaches(stages, long, most_height(stages, long), &[APEXES[0], APEXES[1]]);
            }
        }
    }

    /// Every height that every number of stages can have, at the shortest stage that allows it. By hand:
    /// `cargo test --release -p mork-core every_arch_leaves_a_way -- --ignored --nocapture`.
    #[test]
    #[ignore = "minutes: run by hand, in release"]
    fn every_arch_leaves_a_way() {
        let apexes: Vec<i64> = (APEXES[0]..=APEXES[1]).collect();
        let cases: u64 = std::thread::scope(|scope| {
            let runs: Vec<_> = links()
                .map(|(stages, [shortest, longest])| {
                    let apexes = &apexes;
                    scope.spawn(move || {
                        let mut cases = 0;
                        let mut long = shortest;
                        for height in 0..=most_height(stages, longest) {
                            while most_height(stages, long) < height {
                                long += 1;
                            }
                            cases += every_start_reaches(stages, long, height, apexes);
                        }
                        cases
                    })
                })
                .collect();
            runs.into_iter().map(|run| run.join().expect("no case fails")).sum()
        });
        println!("{cases} cases, every one with a way");
    }

    #[test]
    fn an_arch_yields_to_the_grade_and_is_drawn_within_its_bounds() {
        assert_eq!([0, 80, 115, 149, 150, 9000].map(keep), [100, 100, 50, 1, 0, 0]);
        let mut sides = [0; 2];
        for x in 0..200 {
            let bend = Bend::drawn(5, [[x, 0], [x + 3, 1]], 40);
            assert_eq!(bend.keep, 40);
            assert!((SIZES[0]..=SIZES[1]).contains(&bend.size) && (APEXES[0]..=APEXES[1]).contains(&bend.apex));
            sides[usize::from(bend.side > 0)] += 1;
        }
        assert!(sides.iter().all(|&n| n > 60), "{sides:?}");
        let [a, b] = [[[0, 0], [3, 1]], [[0, 0], [3, 2]]].map(|ends| Bend::drawn(5, ends, 100));
        assert_ne!(a, b);
    }

    #[test]
    fn content_without_bends_and_a_steep_chord_lay_no_arch() {
        let costs = WayCosts {
            steep: 0,
            across: 0,
            turn: 0,
            lean: 0,
            wild: 0,
            climb: 0,
            bend_reach: 160,
            bend_length: 1700,
            bend: 12,
        };
        let drawn = Bend::drawn(5, [[0, 0], [3, 0]], 100);
        let long = STAGE * Q;
        assert!(height(&costs, &drawn, 27, long, 1700) > 0);
        assert_eq!(height(&WayCosts { bend_reach: 0, ..costs }, &drawn, 27, long, 1700), 0);
        assert_eq!(height(&costs, &Bend { keep: 0, ..drawn }, 27, long, 1700), 0);
    }
}
