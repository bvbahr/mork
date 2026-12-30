//! What making a map square does, counted and timed part by part for the map squares' benches
//! (task/square-table). The hooks say where the work is and change nothing: without `test-hooks` each is
//! empty, and with it each does nothing on a thread that has not called [`start`]. The clock is the
//! caller's, as the core reads none of its own.

/// The part of a square being made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    List,
    Past,
    Buildings,
}

/// What the building placement is doing. A try that is refused ends in the stage that refused it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Outside any try: choosing plots, plans, road facings and floors.
    Settle,
    /// Another spot of a lone plot being chosen, its terrain included.
    LoneSpot,
    Bounds,
    /// The footprint's ground.
    Ground,
    /// An entrance's strip: its ground, its steps and the ground past them.
    Access,
    Strips,
    FinalBounds,
    Gap,
    Road,
    Stood,
    /// Outside the placement: the list choosing its lone buildings, their terrain included.
    ListLone,
    /// `Past`: the links round the square looked through for those its list lacks.
    PastSearch,
    /// `Past`: a side square's survey started anew.
    PastStart,
    /// `Past`: its roads laid, those refused among them.
    PastLay,
}

/// One kind of work of the building placement, counted in the stage it is done in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    /// A lattice column worked out, as the column cache did not hold it.
    Column,
    /// A road query for one voxel of an entrance strip.
    RoadTread,
    /// A voxel of the building sampled along an entrance strip.
    VoxelSample,
    /// A voxel of an entrance strip whose ground was worked out to find the steps.
    StripGround,
    /// A pair compared: two entrances of one building, or a try and a building that stands.
    Comparison,
    /// A road query of the road clearance.
    RoadClear,
    /// Past: a link of the squares round this one looked at.
    PastLink,
    /// Past: a link found that this square's list has not.
    PastMissing,
    /// Past: a side square's survey started anew.
    PastStart,
    /// Past: a road laid, and one that could not be.
    PastLaid,
    PastRejected,
    /// A further spot of a lone plot asked for.
    LoneTry,
    /// A door's box compared between a try and a building that stands.
    DoorBox,
}

pub const STAGES: usize = Stage::PastLay as usize + 1;
pub const WORKS: usize = Work::DoorBox as usize + 1;
pub const PARTS: usize = Part::Buildings as usize + 1;

/// Why a spot was given up before it became a try.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    OutsidePlace,
    OutsideSquare,
    LoneSpot,
}

#[cfg(any(test, feature = "test-hooks"))]
mod on {
    use std::cell::{Cell, RefCell};
    use std::time::Duration;

    use super::{PARTS, Part, Refused, STAGES, Stage, WORKS, Work};

    /// What a thread's squares did since [`start`].
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct Tally {
        /// Time in each part.
        pub part: [Duration; PARTS],
        /// Time in each stage of the placement, and its work by kind. Empty unless detail was asked.
        pub stage: [Duration; STAGES],
        pub work: [[u64; WORKS]; STAGES],
        /// Tries by the stage they ended in.
        pub ended: [u64; STAGES],
        /// Spots given up before a try, by [`Refused`].
        pub refused: [u64; 3],
        /// Of the tries that ended at the strips, the last bounds, the gap or the road: their footprint
        /// columns, and their time on the footprint and on the entrances.
        pub late_columns: u64,
        pub late_ground: Duration,
        pub late_access: Duration,
        /// Tries whose walls alone already stood within the gap of a building, whatever ended them: how
        /// many, their footprint columns, and their time on the footprint and on the entrances.
        pub walled: u64,
        pub walled_columns: u64,
        pub walled_ground: Duration,
        pub walled_access: Duration,
    }

    pub type Clock = fn() -> Option<Duration>;

    struct State {
        tally: Tally,
        /// None for a tally that only counts.
        clock: Option<Clock>,
        detail: bool,
        part: Option<(Part, Duration)>,
        stage: Option<(Stage, Duration)>,
        /// The try in hand: its footprint columns, its footprint and entrance time, and whether its walls
        /// were already within the gap.
        columns: u64,
        ground: Duration,
        access: Duration,
        walls: bool,
    }

    thread_local! {
        static ON: Cell<bool> = const { Cell::new(false) };
        static STATE: RefCell<Option<Box<State>>> = const { RefCell::new(None) };
    }

    fn with(f: impl FnOnce(&mut State)) {
        if ON.get() {
            STATE.with_borrow_mut(|state| state.as_deref_mut().map(f));
        }
    }

    impl State {
        fn now(&self) -> Duration {
            self.clock.map_or(Duration::ZERO, |clock| clock().expect("the caller's clock tells the time"))
        }

        fn close_stage(&mut self, now: Duration) {
            if let Some((stage, since)) = self.stage.take() {
                let took = now.saturating_sub(since);
                self.tally.stage[stage as usize] += took;
                match stage {
                    Stage::Ground => self.ground += took,
                    Stage::Access => self.access += took,
                    _ => {}
                }
            }
        }
    }

    /// Starts a tally on this thread. `detail` counts work and times the placement's stages as well as
    /// the parts, which costs enough that the parts are then not the game's.
    pub fn start(clock: Clock, detail: bool) {
        begin(Some(clock), detail);
    }

    /// Starts a tally on this thread that counts work and reads no clock: its times are all zero.
    pub fn start_counting() {
        begin(None, true);
    }

    fn begin(clock: Option<Clock>, detail: bool) {
        let state = State {
            tally: Tally::default(),
            clock,
            detail,
            part: None,
            stage: None,
            columns: 0,
            ground: Duration::ZERO,
            access: Duration::ZERO,
            walls: false,
        };
        STATE.set(Some(Box::new(state)));
        ON.set(true);
    }

    /// Ends this thread's tally.
    #[must_use]
    pub fn take() -> Tally {
        part(None);
        ON.set(false);
        STATE.take().map(|state| state.tally).expect("a tally was started")
    }

    pub fn part(next: Option<Part>) {
        with(|state| {
            let now = state.now();
            state.close_stage(now);
            if let Some((part, since)) = state.part.take() {
                state.tally.part[part as usize] += now.saturating_sub(since);
            }
            state.part = next.map(|part| (part, now));
            if state.detail && next == Some(Part::Buildings) {
                state.stage = Some((Stage::Settle, now));
            }
        });
    }

    /// Ends the stage in hand, so that what follows is in none.
    pub fn rest() {
        with(|state| {
            if state.detail {
                let now = state.now();
                state.close_stage(now);
            }
        });
    }

    pub fn stage(next: Stage) {
        with(|state| {
            if state.detail {
                let now = state.now();
                state.close_stage(now);
                state.stage = Some((next, now));
            }
        });
    }

    #[inline]
    pub fn count(work: Work, many: u64) {
        with(|state| {
            if state.detail {
                let stage = state.stage.map_or(Stage::Settle, |(stage, _)| stage);
                state.tally.work[stage as usize][work as usize] += many;
                if work == Work::Column && stage == Stage::Ground {
                    state.columns += many;
                }
            }
        });
    }

    pub fn refused(why: Refused) {
        with(|state| state.tally.refused[why as usize] += u64::from(state.detail));
    }

    /// One try, from here until it is dropped.
    pub struct Try;

    impl Drop for Try {
        fn drop(&mut self) {
            with(|state| {
                if !state.detail {
                    return;
                }
                let ended = state.stage.map_or(Stage::Settle, |(stage, _)| stage);
                let now = state.now();
                state.close_stage(now);
                state.stage = Some((Stage::Settle, now));
                let State { tally, columns, ground, access, walls, .. } = state;
                tally.ended[ended as usize] += 1;
                if matches!(ended, Stage::Strips | Stage::FinalBounds | Stage::Gap | Stage::Road) {
                    tally.late_columns += *columns;
                    tally.late_ground += *ground;
                    tally.late_access += *access;
                }
                if *walls {
                    tally.walled += 1;
                    tally.walled_columns += *columns;
                    tally.walled_ground += *ground;
                    tally.walled_access += *access;
                }
            });
        }
    }

    /// Starts a try. `walls_in_gap` is asked only of a detailed tally.
    pub fn begin_try(walls_in_gap: impl FnOnce() -> bool) -> Try {
        let mut walls_in_gap = Some(walls_in_gap);
        with(|state| {
            if state.detail {
                (state.columns, state.ground, state.access) = (0, Duration::ZERO, Duration::ZERO);
                state.walls = walls_in_gap.take().is_some_and(|ask| ask());
            }
        });
        stage(Stage::Bounds);
        Try
    }
}

#[cfg(any(test, feature = "test-hooks"))]
pub use on::{Clock, Tally, Try, begin_try, count, part, refused, rest, stage, start, start_counting, take};

#[cfg(not(any(test, feature = "test-hooks")))]
mod off {
    use super::{Part, Refused, Stage, Work};

    pub struct Try;

    #[inline]
    pub fn part(_next: Option<Part>) {}

    #[inline]
    pub fn stage(_next: Stage) {}

    #[inline]
    pub fn rest() {}

    #[inline]
    pub fn count(_work: Work, _many: u64) {}

    #[inline]
    pub fn refused(_why: Refused) {}

    #[inline]
    pub fn begin_try(_walls_in_gap: impl FnOnce() -> bool) -> Try {
        Try
    }
}

#[cfg(not(any(test, feature = "test-hooks")))]
pub use off::{Try, begin_try, count, part, refused, rest, stage};
