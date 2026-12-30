//! Where the wall time of a long run goes: every stretch of it in a named phase, and what falls in none
//! counted too, so that the whole is accounted for. It reads a clock and prints, and compares nothing.
//!
//! A phase is a leaf, which measures something or sets something up, or a wrapper of further phases,
//! never both. A wrapper's own time is in no sum, as its phases' times already are; only what it spends
//! in none of them is counted, as unnamed.
//!
//! The phases of one thread go into one account: `phase` and `wrapper` open them, and `begin` and
//! `report` bound the run that is summed.

use std::cell::RefCell;
use std::cmp::Reverse;
use std::time::{Duration, Instant};

use crate::wall::{Wall, report as figure};

/// What a leaf's time is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A figure or a judged check comes from it: one is printed or checked in it, or something is read in it that a
    /// later one uses, or its ticks lie in a recording that is reported. It says nothing of whether the leaf is as
    /// short as it could be. A leaf in doubt is this kind.
    Measuring,
    /// None of that: it only brings the run somewhere, or takes something down.
    SetUp,
}

/// The time of a run, by where it went: the four sums hold all of it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Sums {
    pub measuring: Duration,
    pub set_up: Duration,
    /// Inside a wrapper and in none of its phases.
    pub unnamed: Duration,
    /// In no phase at all.
    pub outside: Duration,
    /// Every leaf, the longest first.
    pub leaves: Vec<(String, Kind, Duration)>,
}

/// An account on `clock`, which tells the time since any fixed moment.
pub struct Account<C> {
    clock: C,
    book: RefCell<Book>,
}

#[derive(Default)]
struct Book {
    open: Vec<Open>,
    /// When the last phase that lay in no other ended, or the run began.
    left: Duration,
    sums: Sums,
}

struct Open {
    name: String,
    since: Duration,
    holds: Holds,
}

enum Holds {
    Leaf(Kind),
    /// A wrapper, with the time of the phases closed inside it so far.
    Phases(Duration),
}

/// How long a phase took, and, of a wrapper, how much of that lay in none of its phases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Took {
    pub whole: Duration,
    pub unnamed: Duration,
}

impl<C: Fn() -> Duration> Account<C> {
    pub fn new(clock: C) -> Self {
        let account = Self { clock, book: RefCell::default() };
        account.begin();
        account
    }

    /// Forgets what was summed: the run begins here.
    pub fn begin(&self) {
        *self.book.borrow_mut() = Book { left: (self.clock)(), ..Book::default() };
    }

    /// Runs `run` as the leaf `name`.
    ///
    /// # Panics
    /// Inside another leaf.
    pub fn phase<T>(&self, name: &str, kind: Kind, run: impl FnOnce() -> T) -> (T, Took) {
        self.within(name, Holds::Leaf(kind), run)
    }

    /// Runs `run` as the wrapper `name`, the phases it runs inside it.
    ///
    /// # Panics
    /// Inside a leaf.
    pub fn wrapper<T>(&self, name: &str, run: impl FnOnce() -> T) -> (T, Took) {
        self.within(name, Holds::Phases(Duration::ZERO), run)
    }

    fn within<T>(&self, name: &str, holds: Holds, run: impl FnOnce() -> T) -> (T, Took) {
        let since = (self.clock)();
        {
            let book = &mut *self.book.borrow_mut();
            match book.open.last() {
                Some(Open { name: leaf, holds: Holds::Leaf(_), .. }) => {
                    panic!("the phase {name} opens inside {leaf}, which is a leaf")
                }
                Some(_) => {}
                None => book.sums.outside += since.saturating_sub(book.left),
            }
            book.open.push(Open { name: name.to_owned(), since, holds });
        }
        // Closes the phase however `run` leaves it, so that one that unwinds takes nothing after it.
        let open = CloseOnDrop(Some(self));
        let done = run();
        (done, open.close())
    }

    fn close(&self) -> Took {
        let now = (self.clock)();
        let book = &mut *self.book.borrow_mut();
        let closed = book.open.pop().expect("a phase is open");
        let whole = now.saturating_sub(closed.since);
        let mut unnamed = Duration::ZERO;
        match closed.holds {
            Holds::Leaf(kind) => {
                match kind {
                    Kind::Measuring => book.sums.measuring += whole,
                    Kind::SetUp => book.sums.set_up += whole,
                }
                book.sums.leaves.push((closed.name, kind, whole));
            }
            Holds::Phases(inside) => {
                unnamed = whole.saturating_sub(inside);
                book.sums.unnamed += unnamed;
            }
        }
        match book.open.last_mut() {
            Some(Open { holds: Holds::Phases(inside), .. }) => *inside += whole,
            Some(_) => unreachable!("nothing opens inside a leaf"),
            None => book.left = now,
        }
        Took { whole, unnamed }
    }

    /// The run's sums up to now.
    ///
    /// # Panics
    /// Inside a phase, whose time no sum has yet.
    pub fn end(&self) -> Sums {
        let now = (self.clock)();
        let mut book = self.book.borrow_mut();
        assert!(book.open.is_empty(), "the run ends inside the phase {}", book.open[0].name);
        let mut sums = std::mem::take(&mut book.sums);
        sums.outside += now.saturating_sub(book.left);
        sums.leaves.sort_by_key(|leaf| Reverse(leaf.2));
        sums
    }
}

struct CloseOnDrop<'a, C: Fn() -> Duration>(Option<&'a Account<C>>);

impl<C: Fn() -> Duration> CloseOnDrop<'_, C> {
    fn close(mut self) -> Took {
        self.0.take().expect("open until closed").close()
    }
}

impl<C: Fn() -> Duration> Drop for CloseOnDrop<'_, C> {
    fn drop(&mut self) {
        if let Some(account) = self.0 {
            account.close();
        }
    }
}

type Clock = Box<dyn Fn() -> Duration>;

thread_local! {
    static RUN: Account<Clock> = Account::new(wall_clock());
}

fn wall_clock() -> Clock {
    let started = Instant::now();
    Box::new(move || started.elapsed())
}

/// Forgets what this thread's phases summed: its run begins here.
pub fn begin() {
    RUN.with(Account::begin);
}

/// Runs `run` as the leaf `name` and reports its seconds, `phase.<name>.seconds`.
pub fn phase<T>(name: &str, kind: Kind, run: impl FnOnce() -> T) -> T {
    let (done, took) = RUN.with(|account| account.phase(name, kind, run));
    seconds(&format!("phase.{name}.seconds"), took.whole);
    done
}

/// Runs `run` as the wrapper `name` and reports its seconds, `phase.<name>.seconds`, and what lay in
/// none of its phases, `<name>.unnamed.seconds`.
pub fn wrapper<T>(name: &str, run: impl FnOnce() -> T) -> T {
    let (done, took) = RUN.with(|account| account.wrapper(name, run));
    seconds(&format!("phase.{name}.seconds"), took.whole);
    seconds(&format!("{name}.unnamed.seconds"), took.unnamed);
    done
}

/// Ends this thread's run and prints where its time went, beside `whole`, which the caller timed by a
/// clock of its own from the run's beginning, so that the sums can be held to it.
pub fn report(whole: Wall) {
    let sums = RUN.with(Account::end);
    seconds("run.time.measured", sums.measuring);
    seconds("run.time.set_up", sums.set_up);
    seconds("run.time.unnamed", sums.unnamed);
    seconds("run.time.outside", sums.outside);
    whole.report("run.time.whole");
    println!("leaf phases, the longest first:");
    for (name, kind, took) in sums.leaves {
        let kind = match kind {
            Kind::Measuring => "measuring",
            Kind::SetUp => "set up",
        };
        println!("  {:8.2} s  {kind:9}  {name}", took.as_secs_f64());
    }
}

fn seconds(name: &str, took: Duration) {
    figure(name, took.as_secs_f64(), "s");
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::time::Duration;

    use super::{Account, Kind, Sums, Took};

    const fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn every_second_is_in_one_sum() {
        let now = Cell::new(100);
        let pass = |n| now.set(now.get() + n);
        let account = Account::new(|| secs(now.get()));
        pass(1);
        account.phase("before", Kind::SetUp, || pass(2));
        pass(4);
        let ((), wrapped) = account.wrapper("outer", || {
            pass(8);
            account.phase("measured", Kind::Measuring, || pass(16));
            pass(32);
            account.wrapper("inner", || {
                pass(64);
                account.phase("raise", Kind::SetUp, || pass(128));
            });
        });
        assert_eq!(wrapped, Took { whole: secs(248), unnamed: secs(40) });
        account.phase("after", Kind::Measuring, || pass(256));
        pass(512);

        let sums = account.end();
        assert_eq!(
            sums,
            Sums {
                measuring: secs(16 + 256),
                set_up: secs(2 + 128),
                unnamed: secs(8 + 32 + 64),
                outside: secs(1 + 4 + 512),
                leaves: vec![
                    ("after".to_owned(), Kind::Measuring, secs(256)),
                    ("raise".to_owned(), Kind::SetUp, secs(128)),
                    ("measured".to_owned(), Kind::Measuring, secs(16)),
                    ("before".to_owned(), Kind::SetUp, secs(2)),
                ],
            }
        );
        assert_eq!(sums.measuring + sums.set_up + sums.unnamed + sums.outside, secs(now.get() - 100));
    }

    #[test]
    fn a_phase_that_unwinds_is_closed() {
        let now = Cell::new(0);
        let pass = |n| now.set(now.get() + n);
        let account = Account::new(|| secs(now.get()));
        account.wrapper("outer", || {
            for (name, kind, lasts) in [("set up", Kind::SetUp, 1), ("measured", Kind::Measuring, 2)] {
                let unwound = catch_unwind(AssertUnwindSafe(|| {
                    account.wrapper("inner", || {
                        account.phase(name, kind, || {
                            pass(lasts);
                            panic!("the phase fails");
                        });
                    });
                }));
                assert!(unwound.is_err());
            }
            pass(4);
            account.phase("next", Kind::Measuring, || pass(8));
        });
        pass(16);

        assert_eq!(
            account.end(),
            Sums {
                measuring: secs(2 + 8),
                set_up: secs(1),
                unnamed: secs(4),
                outside: secs(16),
                leaves: vec![
                    ("next".to_owned(), Kind::Measuring, secs(8)),
                    ("measured".to_owned(), Kind::Measuring, secs(2)),
                    ("set up".to_owned(), Kind::SetUp, secs(1)),
                ],
            }
        );
    }

    #[test]
    #[should_panic(expected = "inside first, which is a leaf")]
    fn a_leaf_holds_no_phase() {
        let account = Account::new(|| Duration::ZERO);
        account.phase("first", Kind::SetUp, || account.phase("second", Kind::SetUp, || {}));
    }
}
