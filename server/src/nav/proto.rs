//! Throwaway: the switches a prototype run is asked for by its environment, and what it keeps of the builds.
#![allow(clippy::all, clippy::pedantic, clippy::disallowed_methods, dead_code, reason = "a prototype, never merged")]

use std::sync::LazyLock;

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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Order {
    /// Today: the one wanted longest.
    Since,
    /// The one most of whose pursuers have no route.
    Routeless,
    /// The one whose pursuers without a route have together gone longest without.
    Waited,
    /// The one of the pursuer that has gone longest without a route, the most of them on a tie.
    Oldest,
}

fn asked(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

fn number(name: &str) -> Option<u32> {
    asked(name).map(|value| value.parse().expect("a number"))
}

pub(crate) static SWITCHES: LazyLock<Switches> = LazyLock::new(|| Switches {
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
    order: match asked("P_ORDER").as_deref() {
        None | Some("since") => Order::Since,
        Some("routeless") => Order::Routeless,
        Some("waited") => Order::Waited,
        Some("oldest") => Order::Oldest,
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
}

pub(crate) const LOST: [&str; 5] = ["no_field", "no_cell", "outside_box", "not_reached", "no_edge"];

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

    /// The slot that holds `goal`'s field is marked no more, if it was.
    pub(crate) fn unmark(&mut self, goal: CellRef, tick: u64, end: Unmarked) {
        if let Some(at) = self.marked.iter().position(|mark| mark.goal == goal) {
            let mark = self.marked.swap_remove(at);
            self.marks.push(Mark { ended: tick, end, ..mark });
        }
    }
}
