//! Throwaway: the switches a prototype run is asked for by its environment, and what it keeps of the builds.
#![allow(clippy::all, clippy::pedantic, clippy::disallowed_methods, dead_code, reason = "a prototype, never merged")]

use std::ops::Deref;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::field::CellRef;

/// What a build does about followers it has not found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stop {
    /// Today: every build runs to its end.
    Never,
    /// Section 3: six plain steps past the last follower; one it cannot find lets it run to its end.
    Followers,
    /// The same, but where another goal waits it ends six steps past the farthest found, missing ones or not.
    Yield,
    /// The same, but only a goal of someone who has no route at all makes it end so.
    Spare,
    /// The same, but it looks for a missing one only so far past the farthest found, in percent of that one's cost,
    /// and at least so many cost units.
    Bound { percent: u32, least: u32 },
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Switches {
    /// Graphs by the column, where a field asks.
    pub columns: bool,
    /// A cell's predecessors are looked for only in the layers one can rest in, not in all three.
    pub layers: bool,
    pub stop: Stop,
    pub graph_unit: u32,
    pub budget: Option<u32>,
    /// How many complete fields a class keeps.
    pub fields: Option<u32>,
    /// A change marks only the fields and builds that read the places it reaches, not all whose box holds one.
    pub asked: bool,
    /// A follower reads the build in hand as soon as its cell is settled.
    pub early: bool,
    /// Which wanted goal is built next.
    pub order: Order,
    /// What a tick has left when a build ends goes to the next one.
    pub carry: bool,
    /// The search settles the cells nearest a way to its followers first.
    pub toward: bool,
    /// Regions that cost nothing: nobody a whole field does not reach is looked for, and no goal of only such is built.
    pub regions: bool,
    /// A slot marked for longer than a hunter remembers is built before any goal, and for all its followers.
    pub owed: bool,
    /// Where one stands is looked up within the field's box alone, and never past a column that is not built.
    pub lookup: bool,
    /// A column such a lookup came to and could not read is built on the budget.
    pub asking: Asking,
    /// Waits are counted before the tick's slots and routes are settled, as they were before the last repair: what the
    /// test of whose turn it is must fail with.
    pub counts_first: bool,
}

/// When a look asks for the columns its lookups could not read. A heading always does, but for `Never`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asking {
    Never,
    /// Whenever it comes to one.
    Always,
    /// Once the build is past everyone it has found: when the answer decides whether it ends.
    Past,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Order {
    /// Today: the one wanted longest.
    Since,
    /// The one most of whose pursuers have no route.
    Routeless,
    /// The one whose pursuers without a route have together gone longest without.
    Waited,
    /// The one whose pursuers have together gone longest since they last had a route to it, one with a route to an
    /// older place counted past `past` ticks.
    Behind { past: u32 },
    /// The one of the pursuer that has gone longest without a route, the most of them on a tie.
    Oldest,
}

fn asked(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

fn number(name: &str) -> Option<u32> {
    asked(name).map(|value| value.parse().expect("a number"))
}

/// What a run goes by: what its environment asks for, or the pair a scenario took.
pub(crate) struct Chosen;

pub(crate) static SWITCHES: Chosen = Chosen;

impl Deref for Chosen {
    type Target = Switches;

    fn deref(&self) -> &Switches {
        DESIGNS.get(TAKEN.load(Ordering::Relaxed)).unwrap_or_else(|| &ASKED)
    }
}

/// `GRAPH_UNIT` and `nav_work_per_tick`, as `take_pair` numbers them.
pub const PAIRS: [(u32, u32); 5] = [(16, 4_000), (16, 6_000), (16, 8_000), (16, 12_000), (64, 12_000)];

static DESIGNS: [Switches; PAIRS.len()] =
    [design(PAIRS[0]), design(PAIRS[1]), design(PAIRS[2]), design(PAIRS[3]), design(PAIRS[4])];
static TAKEN: AtomicUsize = AtomicUsize::new(usize::MAX);

/// The chosen design at one pair.
const fn design((graph_unit, budget): (u32, u32)) -> Switches {
    Switches {
        columns: true,
        layers: true,
        stop: Stop::Spare,
        graph_unit,
        budget: Some(budget),
        fields: None,
        asked: false,
        early: true,
        order: Order::Behind { past: 0 },
        carry: false,
        toward: true,
        regions: false,
        owed: false,
        lookup: true,
        asking: Asking::Always,
        counts_first: false,
    }
}

/// Servers started from now on go by the chosen design at `PAIRS[at]`. None may be running.
pub fn take_pair(at: usize) {
    assert!(at < PAIRS.len());
    TAKEN.store(at, Ordering::Relaxed);
}

static ASKED: LazyLock<Switches> = LazyLock::new(|| Switches {
    columns: asked("P_COLUMNS").is_some(),
    layers: asked("P_LAYERS").is_some(),
    stop: match asked("P_STOP").as_deref() {
        None | Some("never") => Stop::Never,
        Some("followers") => Stop::Followers,
        Some("yield") => Stop::Yield,
        Some("spare") => Stop::Spare,
        Some("bound") => {
            Stop::Bound { percent: number("P_PERCENT").expect("a percent"), least: number("P_LEAST").unwrap_or(60) }
        }
        Some(other) => panic!("no stop {other}"),
    },
    graph_unit: number("P_UNIT").unwrap_or(super::graph::GRAPH_UNIT),
    budget: number("P_BUDGET"),
    fields: number("P_FIELDS"),
    asked: asked("P_ASKED").is_some(),
    early: asked("P_EARLY").is_some(),
    carry: asked("P_CARRY").is_some(),
    toward: asked("P_TOWARD").is_some(),
    regions: asked("P_REGIONS").is_some(),
    owed: asked("P_OWED").is_some(),
    // A build that stops at its followers looks them up so; whole fields do where it is asked for.
    lookup: asked("P_LOOKUP").is_some() || !matches!(asked("P_STOP").as_deref(), None | Some("never")),
    asking: match asked("P_ASK").as_deref() {
        None | Some("always") => Asking::Always,
        Some("past") => Asking::Past,
        Some("never") => Asking::Never,
        Some(other) => panic!("no asking {other}"),
    },
    counts_first: asked("P_COUNTS_FIRST").is_some(),
    order: match asked("P_ORDER").as_deref() {
        None | Some("since") => Order::Since,
        Some("routeless") => Order::Routeless,
        Some("waited") => Order::Waited,
        Some("oldest") => Order::Oldest,
        Some("behind") => Order::Behind { past: 0 },
        Some("behind75") => Order::Behind { past: 75 },
        Some(other) => panic!("no order {other}"),
    },
});

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum End {
    Placed,
    Discarded,
    NoGoal,
    /// Still running when the hunt ended.
    Running,
}

/// One build, from the tick it started to its end.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Built {
    pub goal: CellRef,
    pub started: u64,
    pub ended: u64,
    pub end: End,
    pub graph_units: u64,
    pub field_units: u64,
    /// Whole graphs finished for it, and columns.
    pub graphs: u32,
    pub columns: u32,
    pub restarts: u32,
    /// Units spent on field work before the last restart.
    pub thrown_units: u64,
    /// Its cohort when it was placed, and those of them whose goal was still this one.
    pub cohort: u32,
    pub still: u32,
    /// The cost it stopped at, `u32::MAX` where it ran to its end.
    pub stopped_at: u32,
    /// The followers it has found since its last restart, and its units when it found the last of them.
    pub found: u32,
    pub found_at: u64,
    /// Whether somebody it looks for was still missing at its last look; `None` before its first since a restart.
    pub missing: Option<bool>,
}

impl Built {
    pub(crate) fn started(goal: CellRef, tick: u64) -> Self {
        Self {
            goal,
            started: tick,
            ended: tick,
            end: End::Running,
            graph_units: 0,
            field_units: 0,
            graphs: 0,
            columns: 0,
            restarts: 0,
            thrown_units: 0,
            cohort: 0,
            still: 0,
            stopped_at: u32::MAX,
            found: 0,
            found_at: 0,
            missing: None,
        }
    }

    pub(crate) fn units(&self) -> u64 {
        self.graph_units + self.field_units
    }
}

/// How a slot that a change of ground had marked came to be marked no more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unmarked {
    /// A newer field of its goal took its place.
    Replaced,
    /// Another goal's field took its slot.
    Evicted,
    Unfollowed,
    /// Its goal was no cell any more.
    NoGoal,
    /// Still marked when the hunt ended.
    Open,
}

/// One slot's time under a mark.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mark {
    pub goal: CellRef,
    pub since: u64,
    pub ended: u64,
    pub end: Unmarked,
}

/// What a run keeps of routing.
#[derive(Default)]
pub(crate) struct Trace {
    pub builds: Vec<Built>,
    pub open: Option<Built>,
    /// Units on graphs a change made stale while a field covered them, and those graphs finished.
    pub mend_units: u64,
    pub mended: u32,
    /// Ticks in which the budget was not spent, and the units left over.
    pub idle_ticks: u64,
    pub idle_units: u64,
    /// Headings asked and not given, by why.
    pub lost: [u64; LOST.len()],
    /// Headings given that led to the place now wanted, and to an older one.
    pub to_goal: u64,
    pub to_old: u64,
    /// Ticks on which a mark or a restart came from a change of ground.
    pub changes: u64,
    /// The marks that ended, those that last yet, and the ticks followers spent on a slot, marked and any.
    pub marks: Vec<Mark>,
    pub marked: Vec<Mark>,
    pub marked_ticks: u64,
    pub followed_ticks: u64,
    /// The same of the marks a follower left whom a stopped field gave no way.
    pub misses: Vec<Mark>,
    pub missed: Vec<Mark>,
    /// Headings not given for an unbuilt column where a cell past it had a way.
    pub past_unbuilt: u64,
    /// The columns, or whole graphs, headings asked for, and the units they cost; and the columns looks asked for.
    pub heading_asks: u64,
    pub heading_units: u64,
    pub look_asks: u64,
}

pub(crate) const LOST: [&str; 5] = ["no_field", "no_cell", "unbuilt", "not_reached", "no_edge"];

impl Trace {
    pub(crate) fn close(&mut self, tick: u64, end: End, stopped_at: u32) {
        if let Some(mut built) = self.open.take() {
            (built.ended, built.end, built.stopped_at) = (tick, end, stopped_at);
            self.builds.push(built);
        }
    }

    pub(crate) fn mark(&mut self, goal: CellRef, tick: u64) {
        self.marked.push(Mark { goal, since: tick, ended: tick, end: Unmarked::Open });
    }

    pub(crate) fn miss(&mut self, goal: CellRef, tick: u64) {
        self.missed.push(Mark { goal, since: tick, ended: tick, end: Unmarked::Open });
    }

    pub(crate) fn unmiss(&mut self, goal: CellRef, tick: u64, end: Unmarked) {
        if let Some(at) = self.missed.iter().position(|mark| mark.goal == goal) {
            let mark = self.missed.swap_remove(at);
            self.misses.push(Mark { ended: tick, end, ..mark });
        }
    }

    /// The slot that holds `goal`'s field is marked no more, if it was.
    pub(crate) fn unmark(&mut self, goal: CellRef, tick: u64, end: Unmarked) {
        if let Some(at) = self.marked.iter().position(|mark| mark.goal == goal) {
            let mark = self.marked.swap_remove(at);
            self.marks.push(Mark { ended: tick, end, ..mark });
        }
    }
}
