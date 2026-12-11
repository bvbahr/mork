//! Walking a trial's rungs, one rule for every trial (the limits slice's DESIGN.md, Walking the rungs):
//! Ascend over every other rung, Narrow each limit by bisection to two adjacent rungs, Confirm those
//! two with three runs each, alternated, and Stop on a failure or on a third void in a row, which
//! ends the trial as void, unless all three were the view not kept whole, which caps the trial there.
//! The rule is here alone and knows nothing of how a rung runs (`Rungs`), so it is tested without one.

use crate::Exit;
use crate::trial::logs::Verdict;

/// How one rung run came out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// It ran and counts: each limit's verdict, in the trial's order of limits.
    Ran(Vec<Verdict>),
    /// Its run said it is void (exit 3): run it again.
    Void,
    /// Void only because its view, whole as its window opened, was not as it closed, on a host its
    /// own gate found quiet: run it again, as any void; the third in a row is `CappedWhole`.
    VoidUnwhole,
    /// It failed or was refused: the trial ends.
    Failed,
    /// Its process tree passed the memory cap and was ended there: below this rung, bound by memory.
    CappedMemory,
    /// The view never became whole in its window's longest wait, on a host that was quiet: below this
    /// rung, bound by the time the view takes to fill.
    CappedJoin,
    /// The third `VoidUnwhole` in a row at a rung, as the walk reads it: below this rung, bound by keeping
    /// the view whole.
    CappedWhole,
}

impl Outcome {
    /// Every outcome, `Ran`'s with no verdicts.
    pub const ALL: [Outcome; 7] = [
        Self::Ran(Vec::new()),
        Self::Void,
        Self::VoidUnwhole,
        Self::Failed,
        Self::CappedMemory,
        Self::CappedJoin,
        Self::CappedWhole,
    ];

    /// Whether the run's stamp is evidence the trial's results stand on (`trial::hold`): it ran, or the
    /// view capped it on a host its own gate found quiet. A void run is run again and one ended at the
    /// memory cap was cut short, so their stamps are excused; a failed one's counts neither way.
    pub fn stamp_counted(&self) -> bool {
        match self {
            Self::Ran(_) | Self::CappedJoin | Self::CappedWhole => true,
            Self::Void | Self::VoidUnwhole | Self::CappedMemory | Self::Failed => false,
        }
    }
}

/// Runs a rung once, by its place among the trial's rungs.
pub trait Rungs {
    fn run(&mut self, rung: usize) -> Result<Outcome, Exit>;
    /// The walk reads the last run as `outcome`, not as the run said it: the third `VoidUnwhole` in a
    /// row is `CappedWhole`.
    fn reread(&mut self, outcome: &Outcome) -> Result<(), Exit>;
}

/// A limit's outcome (DESIGN.md's table of states).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// The lower rung held in all its runs and the upper broke in most.
    Settled,
    /// The two adjacent rungs did not agree with themselves.
    Unsettled,
    /// The first rung broke: the budget is missed at the least load the trial has.
    BreaksAtFloor,
    /// The last rung held.
    HoldsAtCap,
    CappedMemory,
    CappedJoin,
    CappedWhole,
    /// The upper rung broke mostly on wall-time counters alone (players).
    HostBound,
    Void,
    Failed,
}

impl State {
    pub fn word(self) -> &'static str {
        match self {
            Self::Settled => "settled",
            Self::Unsettled => "unsettled",
            Self::BreaksAtFloor => "breaks-at-floor",
            Self::HoldsAtCap => "holds-at-cap",
            Self::CappedMemory => "capped-memory",
            Self::CappedJoin => "capped-join",
            Self::CappedWhole => "capped-whole",
            Self::HostBound => "host-bound",
            Self::Void => "void",
            Self::Failed => "failed",
        }
    }
}

/// What a walk found for one limit: its state, the highest rung that held and the lowest that did
/// not, by place, where it found them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found {
    pub state: State,
    pub held: Option<usize>,
    pub broke: Option<usize>,
}

/// Every rung run made, in order, and what each limit came to.
#[derive(Debug, PartialEq, Eq)]
pub struct Walk {
    pub runs: Vec<(usize, Outcome)>,
    pub found: Vec<Found>,
}

/// Runs a void rung is given in a row before the trial ends void.
const VOIDS: usize = 3;
/// Runs each of Confirm's two rungs is given.
const CONFIRMS: usize = 3;

/// How a ran rung run stands on one limit.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    Holds,
    Breaks,
    HostBound,
    Capped(State),
}

struct Walker<'a> {
    rungs: usize,
    limits: usize,
    runner: &'a mut dyn Rungs,
    runs: Vec<(usize, Outcome)>,
    /// Void or Failed, once a run has ended the trial.
    ended: Option<State>,
}

impl Walker<'_> {
    /// Runs the rung until it counts, `VOIDS` voids in a row at most; false once the trial has ended.
    /// Where every one of them was the view not kept whole, the last is the view's cap and counts.
    fn attempt(&mut self, rung: usize) -> Result<bool, Exit> {
        let mut unwhole = 0;
        for _ in 0..VOIDS {
            let mut outcome = self.runner.run(rung)?;
            if outcome == Outcome::VoidUnwhole {
                unwhole += 1;
                if unwhole == VOIDS {
                    outcome = Outcome::CappedWhole;
                    self.runner.reread(&outcome)?;
                }
            }
            let void = matches!(outcome, Outcome::Void | Outcome::VoidUnwhole);
            let failed = outcome == Outcome::Failed;
            self.runs.push((rung, outcome));
            if failed {
                self.ended = Some(State::Failed);
                return Ok(false);
            }
            if !void {
                return Ok(true);
            }
        }
        self.ended = Some(State::Void);
        Ok(false)
    }

    fn mark(outcome: &Outcome, limit: usize) -> Option<Mark> {
        match outcome {
            Outcome::Ran(verdicts) => Some(match &verdicts[limit] {
                Verdict::Holds => Mark::Holds,
                Verdict::Breaks(_) => Mark::Breaks,
                Verdict::HostBound(_) => Mark::HostBound,
            }),
            Outcome::CappedMemory => Some(Mark::Capped(State::CappedMemory)),
            Outcome::CappedJoin => Some(Mark::Capped(State::CappedJoin)),
            Outcome::CappedWhole => Some(Mark::Capped(State::CappedWhole)),
            Outcome::Void | Outcome::VoidUnwhole | Outcome::Failed => None,
        }
    }

    /// The marks of the rung's runs that counted, on the limit, in order.
    fn marks(&self, rung: usize, limit: usize) -> Vec<Mark> {
        self.runs.iter().filter(|(at, _)| *at == rung).filter_map(|(_, outcome)| Self::mark(outcome, limit)).collect()
    }

    /// How the rung's first run that counted stands on the limit: what Ascend and Narrow go by.
    fn first(&self, rung: usize, limit: usize) -> Option<Mark> {
        self.marks(rung, limit).first().copied()
    }

    fn capped(&self, rung: usize) -> bool {
        matches!(self.first(rung, 0), Some(Mark::Capped(_)))
    }

    /// The lowest rung whose first run did not hold on the limit.
    fn lowest_not_held(&self, limit: usize) -> Option<usize> {
        (0..self.rungs).find(|&rung| self.first(rung, limit).is_some_and(|mark| mark != Mark::Holds))
    }

    /// Every other rung from the first, then the last if the stride skips it, until every limit has
    /// a rung that does not hold, or one is capped, as every rung above it would be too.
    fn ascend(&mut self) -> Result<bool, Exit> {
        let mut order: Vec<usize> = (0..self.rungs).step_by(2).collect();
        if order.last() != Some(&(self.rungs - 1)) {
            order.push(self.rungs - 1);
        }
        for rung in order {
            if !self.attempt(rung)? {
                return Ok(false);
            }
            if self.capped(rung) || (0..self.limits).all(|limit| self.lowest_not_held(limit).is_some()) {
                break;
            }
        }
        Ok(true)
    }

    /// Narrow and Confirm for one limit; `None` once the trial has ended.
    fn find(&mut self, limit: usize) -> Result<Option<Found>, Exit> {
        let (held, broke) = loop {
            let Some(broke) = self.lowest_not_held(limit) else {
                return Ok(Some(Found { state: State::HoldsAtCap, held: Some(self.rungs - 1), broke: None }));
            };
            if broke == 0 {
                // The first rung's own outcome: a budget missed only when a figure broke it; a cap or a
                // host that bound it says so, and is never reported as a budget's limit.
                let state = match self.first(0, limit) {
                    Some(Mark::Capped(state)) => state,
                    Some(Mark::HostBound) => State::HostBound,
                    _ => State::BreaksAtFloor,
                };
                return Ok(Some(Found { state, held: None, broke: Some(0) }));
            }
            // Every rung that ran below the lowest that did not hold held; Ascend ran the first.
            let held = (0..broke).rev().find(|&rung| self.first(rung, limit).is_some()).expect("the first rung ran");
            if broke - held == 1 {
                break (held, broke);
            }
            if !self.attempt(held + (broke - held) / 2)? {
                return Ok(None);
            }
        };
        let found = |state| Ok(Some(Found { state, held: Some(held), broke: Some(broke) }));
        loop {
            if let Some(Mark::Capped(state)) =
                self.marks(broke, limit).into_iter().find(|mark| matches!(mark, Mark::Capped(_)))
            {
                return found(state);
            }
            let (lower, upper) = (self.marks(held, limit).len(), self.marks(broke, limit).len());
            if lower >= CONFIRMS && upper >= CONFIRMS {
                break;
            }
            if !self.attempt(if lower <= upper { held } else { broke })? {
                return Ok(None);
            }
        }
        let (lower, upper) = (self.marks(held, limit), self.marks(broke, limit));
        let all_held = lower.iter().all(|mark| *mark == Mark::Holds);
        let count = |wanted: Mark| upper.iter().filter(|mark| **mark == wanted).count();
        let (breaks, host_bound) = (count(Mark::Breaks), count(Mark::HostBound));
        found(if all_held && 2 * breaks > upper.len() {
            State::Settled
        } else if all_held && host_bound > 0 && 2 * (breaks + host_bound) > upper.len() {
            State::HostBound
        } else {
            State::Unsettled
        })
    }
}

/// Walks `rungs` rungs for `limits` limits. A trial that ends void or failed leaves every limit so.
pub fn walk(rungs: usize, limits: usize, runner: &mut dyn Rungs) -> Result<Walk, Exit> {
    assert!(rungs > 0 && limits > 0, "a trial has rungs and limits (plan.rs)");
    let mut walker = Walker { rungs, limits, runner, runs: Vec::new(), ended: None };
    let mut found = Vec::new();
    if walker.ascend()? {
        for limit in 0..limits {
            match walker.find(limit)? {
                Some(limit) => found.push(limit),
                None => break,
            }
        }
    }
    if let Some(state) = walker.ended {
        found = vec![Found { state, held: None, broke: None }; limits];
    }
    Ok(Walk { runs: walker.runs, found })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trial::logs::Broke;

    /// A machine that holds each limit up to a rung and breaks above it, with exceptions given per run.
    struct Machine {
        /// Per limit, the highest rung that holds.
        holds_to: Vec<usize>,
        /// Outcomes given in place of the rule, by run number, counted from 0 over all runs.
        given: Vec<(usize, Outcome)>,
        made: usize,
        /// What the walk read the runs as where it did not read them as they said, by run number.
        reread: Vec<(usize, Outcome)>,
    }

    fn breaks() -> Verdict {
        Verdict::Breaks(vec![Broke { kpi: "gpu.p99".into(), said: String::new() }])
    }

    impl Rungs for Machine {
        fn run(&mut self, rung: usize) -> Result<Outcome, Exit> {
            let made = self.made;
            self.made += 1;
            if let Some((_, outcome)) = self.given.iter().find(|(run, _)| *run == made) {
                return Ok(outcome.clone());
            }
            Ok(Outcome::Ran(
                self.holds_to.iter().map(|&top| if rung <= top { Verdict::Holds } else { breaks() }).collect(),
            ))
        }

        fn reread(&mut self, outcome: &Outcome) -> Result<(), Exit> {
            self.reread.push((self.made - 1, outcome.clone()));
            Ok(())
        }
    }

    fn machine(holds_to: &[usize], given: Vec<(usize, Outcome)>) -> Machine {
        Machine { holds_to: holds_to.to_vec(), given, made: 0, reread: Vec::new() }
    }

    fn walked(rungs: usize, holds_to: &[usize], given: Vec<(usize, Outcome)>) -> Walk {
        walk(rungs, holds_to.len(), &mut machine(holds_to, given)).unwrap()
    }

    /// The runs given, by number, each as the view not kept whole.
    fn unwhole(runs: &[usize]) -> Vec<(usize, Outcome)> {
        runs.iter().map(|&run| (run, Outcome::VoidUnwhole)).collect()
    }

    fn order(walk: &Walk) -> Vec<usize> {
        walk.runs.iter().map(|(rung, _)| *rung).collect()
    }

    #[test]
    fn ascend_skips_every_other_rung_then_narrow_and_confirm_settle_the_limit() {
        // Nine rungs, holding up to the fourth (place 3): Ascend runs 0, 2, 4, where it breaks; Narrow
        // runs 3, adjacent to 4; Confirm alternates 3 and 4 until each has three runs.
        let walk = walked(9, &[3], vec![]);
        assert_eq!(order(&walk), [0, 2, 4, 3, 3, 4, 3, 4]);
        assert_eq!(walk.found, [Found { state: State::Settled, held: Some(3), broke: Some(4) }]);
    }

    #[test]
    fn ascend_runs_the_last_rung_the_stride_skips_and_a_held_last_rung_is_the_cap() {
        let walk = walked(4, &[3], vec![]);
        assert_eq!(order(&walk), [0, 2, 3]);
        assert_eq!(walk.found, [Found { state: State::HoldsAtCap, held: Some(3), broke: None }]);
    }

    #[test]
    fn a_first_rung_that_breaks_is_the_floor() {
        let walk = walked(5, &[0, 4], vec![(0, Outcome::Ran(vec![breaks(), Verdict::Holds]))]);
        assert_eq!(walk.found[0], Found { state: State::BreaksAtFloor, held: None, broke: Some(0) });
        assert_eq!(walk.found[1].state, State::HoldsAtCap);
    }

    /// A first rung bound by memory, by the join, by keeping the view whole or by the host is that, not
    /// a budget missed.
    #[test]
    fn a_first_rung_that_does_not_hold_without_breaking_keeps_its_own_state() {
        let host_bound = Outcome::Ran(vec![Verdict::HostBound("missed_ticks 1".into())]);
        for (first, state) in [
            (Outcome::CappedMemory, State::CappedMemory),
            (Outcome::CappedJoin, State::CappedJoin),
            (host_bound, State::HostBound),
        ] {
            let walk = walked(5, &[4], vec![(0, first)]);
            assert_eq!(walk.found, [Found { state, held: None, broke: Some(0) }], "{state:?}");
        }
        let whole = walked(5, &[4], unwhole(&[0, 1, 2]));
        assert_eq!(whole.found, [Found { state: State::CappedWhole, held: None, broke: Some(0) }]);
    }

    #[test]
    fn each_limit_narrows_on_the_runs_already_made() {
        // The two limits break above places 1 and 5 of eight; Ascend stops once both have broken.
        let walk = walked(8, &[1, 5], vec![]);
        assert_eq!(&order(&walk)[..4], [0, 2, 4, 6], "ascend, until both limits broke");
        assert_eq!(walk.found[0], Found { state: State::Settled, held: Some(1), broke: Some(2) });
        assert_eq!(walk.found[1], Found { state: State::Settled, held: Some(5), broke: Some(6) });
        for rung in [1, 2, 5, 6] {
            assert!(order(&walk).iter().filter(|at| **at == rung).count() >= CONFIRMS, "rung {rung} confirmed");
        }
    }

    #[test]
    fn a_boundary_that_disagrees_with_itself_is_unsettled() {
        // Five rungs, holding to place 1: Ascend runs 0 and 2, where it breaks; Narrow runs 1; Confirm
        // alternates 1 and 2. Two of rung 2's three runs hold, so it breaks in fewer than two.
        let holds = || Outcome::Ran(vec![Verdict::Holds]);
        let walk = walked(5, &[1], vec![(4, holds()), (6, holds())]);
        assert_eq!(order(&walk), [0, 2, 1, 1, 2, 1, 2]);
        assert_eq!(walk.found[0], Found { state: State::Unsettled, held: Some(1), broke: Some(2) });
        // One of the three holding is still settled: the upper rung breaks in at least two.
        let once = walked(5, &[1], vec![(6, holds())]);
        assert_eq!(once.found[0].state, State::Settled);
    }

    #[test]
    fn a_void_rung_is_run_again_and_a_third_void_ends_the_trial_void() {
        let once = walked(3, &[2], vec![(1, Outcome::Void)]);
        assert_eq!(order(&once), [0, 2, 2]);
        assert_eq!(once.found[0].state, State::HoldsAtCap);
        let thrice = walked(3, &[2], vec![(1, Outcome::Void), (2, Outcome::Void), (3, Outcome::Void)]);
        assert_eq!(order(&thrice), [0, 2, 2, 2]);
        assert_eq!(thrice.found, [Found { state: State::Void, held: None, broke: None }]);
    }

    #[test]
    fn a_failed_rung_ends_the_trial_failed() {
        let walk = walked(5, &[1], vec![(1, Outcome::Failed)]);
        assert_eq!(order(&walk), [0, 2]);
        assert_eq!(walk.found[0].state, State::Failed);
    }

    #[test]
    fn a_capped_rung_stops_the_ascent_and_bounds_every_limit_without_confirming() {
        let walk = walked(9, &[8, 8], vec![(2, Outcome::CappedMemory)]);
        assert_eq!(order(&walk), [0, 2, 4, 3], "no rung above the cap, and Narrow below it");
        let found = Found { state: State::CappedMemory, held: Some(3), broke: Some(4) };
        assert_eq!(walk.found, [found, found]);
        // Narrow still runs below a cap, so the limit is the highest rung that held.
        let join = walked(3, &[2], vec![(1, Outcome::CappedJoin)]);
        assert_eq!(order(&join), [0, 2, 1]);
        assert_eq!(join.found[0], Found { state: State::CappedJoin, held: Some(1), broke: Some(2) });
    }

    /// A view not kept whole is void and run again, as any void; the third in a row at a rung is the
    /// view's cap, which bounds every limit there where three voids would have ended the trial, and the
    /// runner is told so of that run alone.
    #[test]
    fn the_third_view_not_kept_whole_in_a_row_caps_the_trial_there() {
        // Once or twice, then a whole run: as before, the rung holds and the walk goes on.
        for given in [unwhole(&[1]), unwhole(&[1, 2])] {
            let mut machine = machine(&[2], given.clone());
            let walk = walk(3, 1, &mut machine).unwrap();
            assert_eq!(walk.found[0].state, State::HoldsAtCap, "{given:?}");
            assert!(machine.reread.is_empty(), "{given:?}");
        }
        // Three in a row at the top of nine rungs: capped there, the run below it narrowed.
        let mut machine = machine(&[8, 8], unwhole(&[4, 5, 6]));
        let walk = walk(9, 2, &mut machine).unwrap();
        assert_eq!(order(&walk), [0, 2, 4, 6, 8, 8, 8, 7]);
        assert_eq!(walk.runs[6], (8, Outcome::CappedWhole));
        assert_eq!(machine.reread, [(6, Outcome::CappedWhole)]);
        let found = Found { state: State::CappedWhole, held: Some(7), broke: Some(8) };
        assert_eq!(walk.found, [found, found]);
        // Not all three the view's: the third void ends the trial void.
        let mixed = walked(3, &[2], vec![(1, Outcome::VoidUnwhole), (2, Outcome::Void), (3, Outcome::VoidUnwhole)]);
        assert_eq!(mixed.found[0].state, State::Void);
    }

    /// Among a boundary rung's Confirm runs, a view not kept whole is a void run again and leaves a
    /// settled budget limit settled; three in a row there cap it.
    #[test]
    fn a_view_not_kept_whole_among_the_confirm_runs_caps_only_as_the_third_in_a_row() {
        // Nine rungs holding to place 3: runs 0 to 3 are Ascend and Narrow (0, 2, 4, 3); Confirm's
        // runs of the upper rung, 4, begin at run 5.
        let once = walked(9, &[3], unwhole(&[5]));
        assert_eq!(order(&once), [0, 2, 4, 3, 3, 4, 4, 3, 4]);
        assert_eq!(once.found, [Found { state: State::Settled, held: Some(3), broke: Some(4) }]);
        let thrice = walked(9, &[3], unwhole(&[5, 6, 7]));
        assert_eq!(thrice.found, [Found { state: State::CappedWhole, held: Some(3), broke: Some(4) }]);
    }

    /// Today's rule, unstated elsewhere (B-WE6BMSOP6SZZ4XLC): a cap at the lower boundary rung
    /// among Confirm's runs is not read as a cap, as only the upper rung is asked for one; the lower
    /// rung did not hold in all its runs, so the limit is unsettled, for every kind of cap.
    #[test]
    fn a_cap_at_the_lower_boundary_rung_in_confirm_leaves_the_limit_unsettled() {
        // Nine rungs holding to place 3: runs 0 to 3 are Ascend and Narrow (0, 2, 4, 3); Confirm's
        // first run, of the lower rung, 3, is run 4.
        let unsettled = Found { state: State::Unsettled, held: Some(3), broke: Some(4) };
        for cap in [Outcome::CappedMemory, Outcome::CappedJoin] {
            let walk = walked(9, &[3], vec![(4, cap.clone())]);
            assert_eq!(order(&walk), [0, 2, 4, 3, 3, 4, 3, 4], "{cap:?}");
            assert_eq!(walk.found, [unsettled], "{cap:?}");
        }
        let whole = walked(9, &[3], unwhole(&[4, 5, 6]));
        assert_eq!(order(&whole), [0, 2, 4, 3, 3, 3, 3, 4, 3, 4]);
        assert_eq!(whole.runs[6], (3, Outcome::CappedWhole));
        assert_eq!(whole.found, [unsettled]);
    }

    #[test]
    fn each_state_has_its_word() {
        assert_eq!(State::CappedWhole.word(), "capped-whole");
        assert_eq!(State::CappedJoin.word(), "capped-join");
    }

    #[test]
    fn an_upper_rung_that_breaks_on_wall_time_alone_is_host_bound() {
        let host_bound = || Outcome::Ran(vec![Verdict::HostBound("missed_ticks 1".into())]);
        let walk = walked(2, &[0], vec![(1, host_bound()), (3, host_bound()), (5, host_bound())]);
        assert_eq!(order(&walk), [0, 1, 0, 1, 0, 1]);
        assert_eq!(walk.found[0], Found { state: State::HostBound, held: Some(0), broke: Some(1) });
    }
}
