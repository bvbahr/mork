//! The check that the sim's thread makes no square of the map (task/square-table): the makers of both
//! stores of squares call [`check_maker`], which panics on a thread marked as the sim's, with no
//! exception. Only builds for tests mark or check anything.

#[cfg(any(test, feature = "test-hooks"))]
mod mark {
    use std::cell::Cell;

    thread_local! {
        static REFUSED: Cell<bool> = const { Cell::new(false) };
    }

    /// Puts the thread back as it was when dropped.
    #[must_use = "the mark ends when this is dropped"]
    pub struct Mark(bool);

    impl Mark {
        pub(super) fn set(refused: bool) -> Self {
            Self(REFUSED.replace(refused))
        }
    }

    impl Drop for Mark {
        fn drop(&mut self) {
            REFUSED.set(self.0);
        }
    }

    pub(super) fn refused() -> bool {
        REFUSED.get()
    }
}

#[cfg(not(any(test, feature = "test-hooks")))]
mod mark {
    /// Nothing: only builds for tests mark threads.
    pub struct Mark;

    impl Mark {
        pub(super) fn set(_refused: bool) -> Self {
            Self
        }
    }

    pub(super) fn refused() -> bool {
        false
    }
}

pub use mark::Mark;

/// Marks this thread as the sim's while the mark lives.
pub fn enter() -> Mark {
    Mark::set(true)
}

/// Called by whatever makes a square of the map, before it does.
///
/// # Panics
///
/// In builds for tests, on the sim's thread.
#[track_caller]
pub fn check_maker() {
    assert!(!mark::refused(), "a square of the map is made on the sim's thread");
}

#[cfg(test)]
mod tests {
    use super::{check_maker, enter};

    /// A caller of a maker.
    fn made_up_caller() {
        check_maker();
    }

    #[test]
    #[should_panic(expected = "made on the sim's thread")]
    fn a_maker_called_on_the_sim_s_thread_panics() {
        let _sim = enter();
        made_up_caller();
    }

    #[test]
    fn a_maker_passes_off_the_sim_s_thread() {
        made_up_caller();
        drop(enter());
        made_up_caller();
    }
}
