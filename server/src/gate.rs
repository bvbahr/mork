//! How a client that asks to join reaches the sim, which alone decides who takes which seat. A
//! gate is claimed by the network task that holds the join, taken and answered by the sim at a
//! tick boundary, and freed by the task that read the answer, or by one that gave up waiting
//! before the sim took the join. A client that has not asked to join holds no gate, and one that
//! asks while every gate is claimed waits for one to be freed.
//!
//! Nothing here locks: the sim reads a gate's player only once it has taken the gate, which the
//! network task's knock publishes.

use std::sync::atomic::Ordering::{AcqRel, Acquire, Relaxed, Release};
use std::sync::atomic::{AtomicU8, AtomicU16, AtomicU64, AtomicUsize};

use mork_core::net::trust::Fingerprint;
use tokio::sync::Notify;

/// What the sim answered a join with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// The client has this seat and plays this actor, and hears every tick after `tick`.
    Admitted { seat: usize, tick: u64, actor: u16 },
    /// No seat is free, or no place for the actor or for a player new to the server.
    Full,
}

const FREE: u8 = 0;
/// Claimed, and the joining player not yet written: the sim does not look at it.
const CLAIMED: u8 = 1;
const KNOCKING: u8 = 2;
/// The sim has taken the join and is deciding it: the join can no longer be given up.
const ANSWERING: u8 = 3;
const ADMITTED: u8 = 4;
const FULL: u8 = 5;

/// A fingerprint's bytes as words that are written and read whole.
const PLAYER_WORDS: usize = size_of::<Fingerprint>() / size_of::<u64>();
const _: () = assert!(PLAYER_WORDS * size_of::<u64>() == size_of::<Fingerprint>());

pub(crate) struct Gate {
    state: AtomicU8,
    /// Who joins, written by the network task before it knocks.
    player: [AtomicU64; PLAYER_WORDS],
    seat: AtomicUsize,
    tick: AtomicU64,
    actor: AtomicU16,
    answered: Notify,
}

impl Gate {
    pub(crate) fn new() -> Self {
        Self {
            state: AtomicU8::new(FREE),
            player: std::array::from_fn(|_| AtomicU64::new(0)),
            seat: AtomicUsize::new(0),
            tick: AtomicU64::new(0),
            actor: AtomicU16::new(0),
            answered: Notify::new(),
        }
    }

    /// Network side: takes the gate for `player`'s join, false when another join holds it.
    pub(crate) fn claim(&self, player: Fingerprint) -> bool {
        if self.state.compare_exchange(FREE, CLAIMED, AcqRel, Relaxed).is_err() {
            return false;
        }
        for (word, bytes) in self.player.iter().zip(player.0.as_chunks::<8>().0) {
            word.store(u64::from_ne_bytes(*bytes), Relaxed);
        }
        self.state.store(KNOCKING, Release);
        true
    }

    /// Network side: waits for the sim's answer to the join the gate was claimed for, and frees the
    /// gate. Dropping the wait leaves the join knocking: `withdraw` gives it up.
    pub(crate) async fn answer(&self) -> Outcome {
        loop {
            let outcome = match self.state.load(Acquire) {
                ADMITTED => Outcome::Admitted {
                    seat: self.seat.load(Relaxed),
                    tick: self.tick.load(Relaxed),
                    actor: self.actor.load(Relaxed),
                },
                FULL => Outcome::Full,
                _ => {
                    self.answered.notified().await;
                    continue;
                }
            };
            self.state.store(FREE, Release);
            return outcome;
        }
    }

    /// Network side: gives up the join, and frees the gate, unless the sim has taken it already,
    /// whose answer then stands and is near: it comes within the tick that took it.
    pub(crate) fn withdraw(&self) -> bool {
        self.state.compare_exchange(KNOCKING, FREE, AcqRel, Acquire).is_ok()
    }

    /// Sim side: takes the join waiting at this gate, if one is; the sim then answers it, or puts
    /// it back.
    pub(crate) fn take(&self) -> Option<Fingerprint> {
        self.state.compare_exchange(KNOCKING, ANSWERING, Acquire, Relaxed).ok()?;
        let mut player = Fingerprint::default();
        for (bytes, word) in player.0.as_chunks_mut::<8>().0.iter_mut().zip(&self.player) {
            *bytes = word.load(Relaxed).to_ne_bytes();
        }
        Some(player)
    }

    /// Sim side: the join taken waits on, to be taken again at a later tick.
    pub(crate) fn put_back(&self) {
        self.state.store(KNOCKING, Release);
    }

    pub(crate) fn admit(&self, seat: usize, tick: u64, actor: u16) {
        self.seat.store(seat, Relaxed);
        self.tick.store(tick, Relaxed);
        self.actor.store(actor, Relaxed);
        self.state.store(ADMITTED, Release);
        self.answered.notify_one();
    }

    pub(crate) fn refuse(&self) {
        self.state.store(FULL, Release);
        self.answered.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(byte: u8) -> Fingerprint {
        let mut key = Fingerprint([byte; 32]);
        key.0[31] = 0xa5;
        key
    }

    #[test]
    fn the_sim_reads_the_player_that_knocked() {
        let gate = Gate::new();
        assert_eq!(gate.take(), None, "a free gate has no join");
        assert!(gate.claim(player(7)));
        assert!(!gate.claim(player(8)), "a claimed gate is held");
        assert_eq!(gate.take(), Some(player(7)));
        assert_eq!(gate.take(), None, "a taken join is the sim's");
        gate.put_back();
        assert_eq!(gate.take(), Some(player(7)), "a join put back is taken again");
    }

    #[test]
    fn a_join_given_up_before_the_sim_takes_it_frees_the_gate_and_one_taken_is_answered() {
        let gate = Gate::new();
        assert!(gate.claim(player(1)));
        assert!(gate.withdraw());
        assert_eq!(gate.take(), None, "the sim never sees a join given up");
        assert!(gate.claim(player(2)), "and the gate is free for the next");

        assert_eq!(gate.take(), Some(player(2)));
        assert!(!gate.withdraw(), "a join the sim has taken is not given up");
        gate.refuse();
        assert!(!gate.withdraw());
        let answer = tokio::runtime::Builder::new_current_thread().build().expect("a runtime").block_on(gate.answer());
        assert_eq!(answer, Outcome::Full);
        assert!(gate.claim(player(3)), "a read answer frees the gate");
    }
}
