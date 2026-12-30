//! How a client that asks to join reaches the sim, which alone decides who takes which seat. A
//! gate is claimed by the network task that holds the join, taken and answered by the sim at a
//! tick boundary, and freed by the task that read the answer, or by one that gave up waiting while
//! the sim was not deciding the join. A client that has not asked to join holds no gate, and one
//! that asks while every gate is claimed waits for one to be freed.
//!
//! Nothing here locks: the sim reads a gate's player, and the join's place in the order of
//! arrival, only once it has taken the gate, which the network task's knock publishes.

use std::sync::atomic::Ordering::{AcqRel, Acquire, Relaxed, Release};
use std::sync::atomic::{AtomicU8, AtomicU16, AtomicU64, AtomicUsize};

use mork_core::net::trust::Fingerprint;
use tokio::sync::Notify;

/// What the sim answered a join with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// The client has this seat and plays this actor, and hears every tick after `tick`.
    Admitted { seat: usize, tick: u64, actor: u16 },
    /// No place was left of what `Full` names.
    Full(Full),
    /// A later join of the same player took this one's place.
    Replaced,
}

/// What a full server had no place left for, so that its log can say which capacity to raise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Full {
    /// Every seat is taken (`capacity.players`).
    Seats = 0,
    /// The actor table holds no place for the player's actor (`capacity.actors`).
    Actors = 1,
    /// Every character is kept or played now, so a player new to the server has none
    /// (`capacity.characters`).
    Characters = 2,
    /// No column any vacant seat's spawn may stand in has room for a new player's box: builds wall
    /// them to the world's top (`actors::spawn_state`).
    Walled = 3,
}

impl Full {
    fn from_byte(byte: u8) -> Self {
        [Self::Seats, Self::Actors, Self::Characters, Self::Walled]
            .into_iter()
            .find(|full| *full as u8 == byte)
            .expect("only the sim writes what was full, as one of these")
    }
}

const FREE: u8 = 0;
/// Claimed, and the joining player not yet written: the sim does not look at it.
const CLAIMED: u8 = 1;
const KNOCKING: u8 = 2;
/// The sim has taken the join and is deciding it: a task giving up waits for the decision, which
/// answers the join or puts it back to `KNOCKING`, where it is given up.
const ANSWERING: u8 = 3;
const ADMITTED: u8 = 4;
const FULL: u8 = 5;
const REPLACED: u8 = 6;

/// The joins that have claimed a gate, at any gate, so that of two of them it can be told which came last. A gate's
/// place says nothing about that. It starts past zero, so that no join is as early as none.
static ARRIVALS: AtomicU64 = AtomicU64::new(1);

/// A fingerprint's bytes as words that are written and read whole.
const PLAYER_WORDS: usize = size_of::<Fingerprint>() / size_of::<u64>();
const _: () = assert!(PLAYER_WORDS * size_of::<u64>() == size_of::<Fingerprint>());

pub(crate) struct Gate {
    state: AtomicU8,
    /// Who joins, written by the network task before it knocks.
    player: [AtomicU64; PLAYER_WORDS],
    /// The join's place in the order of arrival, written as `player` is.
    arrival: AtomicU64,
    seat: AtomicUsize,
    tick: AtomicU64,
    actor: AtomicU16,
    /// What was full, for a join the sim declined.
    full: AtomicU8,
    /// Wakes the network task when the sim answers the join or puts it back.
    settled: Notify,
}

impl Gate {
    pub(crate) fn new() -> Self {
        Self {
            state: AtomicU8::new(FREE),
            player: std::array::from_fn(|_| AtomicU64::new(0)),
            arrival: AtomicU64::new(0),
            seat: AtomicUsize::new(0),
            tick: AtomicU64::new(0),
            actor: AtomicU16::new(0),
            full: AtomicU8::new(Full::Seats as u8),
            settled: Notify::new(),
        }
    }

    /// Network side: takes the gate for `player`'s join, false when another join holds it.
    pub(crate) fn claim(&self, player: Fingerprint) -> bool {
        let claimed = self.hold(player);
        if claimed {
            self.knock();
        }
        claimed
    }

    /// `claim` up to the knock: the gate is `player`'s join's, which has its place in the order of arrival, and the
    /// sim does not see it yet.
    pub(crate) fn hold(&self, player: Fingerprint) -> bool {
        if self.state.compare_exchange(FREE, CLAIMED, AcqRel, Relaxed).is_err() {
            return false;
        }
        for (word, bytes) in self.player.iter().zip(player.0.as_chunks::<8>().0) {
            word.store(u64::from_ne_bytes(*bytes), Relaxed);
        }
        // Relaxed: one counter's numbers are in one order, and the knock publishes this one.
        self.arrival.store(ARRIVALS.fetch_add(1, Relaxed), Relaxed);
        true
    }

    pub(crate) fn knock(&self) {
        self.state.store(KNOCKING, Release);
    }

    /// Network side: waits for the sim's answer to the join the gate was claimed for, and frees the
    /// gate. Dropping the wait leaves the join knocking: `give_up` ends it.
    pub(crate) async fn answer(&self) -> Outcome {
        loop {
            if let Some(outcome) = self.answered() {
                return outcome;
            }
            self.settled.notified().await;
        }
    }

    /// Network side: ends the join without waiting for it to be answered. A join the sim has not
    /// taken is given up and its gate freed at once, and gives `None`. One the sim is deciding is
    /// waited for, which is within the tick that took it: its answer stands if the sim gave one,
    /// and a join the sim put back is given up then, rather than waiting on at the gate.
    pub(crate) async fn give_up(&self) -> Option<Outcome> {
        loop {
            if self.state.compare_exchange(KNOCKING, FREE, AcqRel, Acquire).is_ok() {
                return None;
            }
            if let Some(outcome) = self.answered() {
                return Some(outcome);
            }
            self.settled.notified().await;
        }
    }

    /// Network side: the sim's answer, if it has given one, which frees the gate.
    fn answered(&self) -> Option<Outcome> {
        let outcome = match self.state.load(Acquire) {
            ADMITTED => Outcome::Admitted {
                seat: self.seat.load(Relaxed),
                tick: self.tick.load(Relaxed),
                actor: self.actor.load(Relaxed),
            },
            FULL => Outcome::Full(Full::from_byte(self.full.load(Relaxed))),
            REPLACED => Outcome::Replaced,
            _ => return None,
        };
        self.state.store(FREE, Release);
        Some(outcome)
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

    /// Sim side: the taken join's place in the order of arrival: the later it came, the greater.
    pub(crate) fn arrival(&self) -> u64 {
        self.arrival.load(Relaxed)
    }

    /// Sim side: the join taken waits on, to be taken again at a later tick, unless its network
    /// task gives it up first, which it is woken to do if it is past waiting.
    pub(crate) fn put_back(&self) {
        self.state.store(KNOCKING, Release);
        self.settled.notify_one();
    }

    pub(crate) fn admit(&self, seat: usize, tick: u64, actor: u16) {
        self.seat.store(seat, Relaxed);
        self.tick.store(tick, Relaxed);
        self.actor.store(actor, Relaxed);
        self.state.store(ADMITTED, Release);
        self.settled.notify_one();
    }

    /// Sim side: declines the join, for want of a place of `full`.
    pub(crate) fn decline(&self, full: Full) {
        self.full.store(full as u8, Relaxed);
        self.state.store(FULL, Release);
        self.settled.notify_one();
    }

    /// Sim side: ends the join, for a later one of the same player.
    pub(crate) fn replace(&self) {
        self.state.store(REPLACED, Release);
        self.settled.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use std::pin::{Pin, pin};
    use std::task::{Context, Poll, Waker};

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

    /// Polls `future` once, as a task woken by nothing would be.
    fn poll_once<F: Future>(future: Pin<&mut F>) -> Poll<F::Output> {
        future.poll(&mut Context::from_waker(Waker::noop()))
    }

    #[test]
    fn a_join_given_up_before_the_sim_takes_it_frees_the_gate_and_one_taken_is_answered() {
        let gate = Gate::new();
        assert!(gate.claim(player(1)));
        assert_eq!(poll_once(pin!(gate.give_up())), Poll::Ready(None));
        assert_eq!(gate.take(), None, "the sim never sees a join given up");
        assert!(gate.claim(player(2)), "and the gate is free for the next");

        assert_eq!(gate.take(), Some(player(2)));
        let mut giving_up = pin!(gate.give_up());
        assert_eq!(poll_once(giving_up.as_mut()), Poll::Pending, "a join the sim is deciding waits for it");
        gate.decline(Full::Characters);
        assert_eq!(poll_once(giving_up), Poll::Ready(Some(Outcome::Full(Full::Characters))), "and its answer stands");
        assert!(gate.claim(player(3)), "a read answer frees the gate");
    }

    /// The sim puts back the join of a player whose character an earlier session still plays, at
    /// every tick until that session has gone. A join given up while one of those ticks has it
    /// ends when it is put back, and does not wait for the earlier session.
    #[test]
    fn a_join_given_up_while_the_sim_decides_it_ends_when_the_sim_puts_it_back() {
        let gate = Gate::new();
        assert!(gate.claim(player(4)));
        assert_eq!(gate.take(), Some(player(4)));
        let mut giving_up = pin!(gate.give_up());
        assert_eq!(poll_once(giving_up.as_mut()), Poll::Pending);
        gate.put_back();
        assert_eq!(poll_once(giving_up), Poll::Ready(None), "the join is given up at the put-back");
        assert_eq!(gate.take(), None, "and the sim does not take it again");
        assert!(gate.claim(player(5)), "and the gate is free for the next");
    }

    #[test]
    fn a_replaced_join_is_answered_so_also_to_one_giving_it_up_and_frees_the_gate() {
        let gate = Gate::new();
        assert!(gate.claim(player(1)));
        assert_eq!(gate.take(), Some(player(1)));
        let mut answering = pin!(gate.answer());
        assert_eq!(poll_once(answering.as_mut()), Poll::Pending);
        gate.replace();
        assert_eq!(poll_once(answering), Poll::Ready(Outcome::Replaced));

        assert!(gate.claim(player(2)), "the gate is free for the next");
        assert_eq!(gate.take(), Some(player(2)));
        let mut giving_up = pin!(gate.give_up());
        assert_eq!(poll_once(giving_up.as_mut()), Poll::Pending);
        gate.replace();
        assert_eq!(poll_once(giving_up), Poll::Ready(Some(Outcome::Replaced)));
        assert_eq!(gate.take(), None);
        assert!(gate.claim(player(3)), "and free again");
    }

    #[test]
    fn of_two_joins_the_one_that_claimed_its_gate_later_has_the_later_place() {
        let [first, second] = [Gate::new(), Gate::new()];
        assert!(second.claim(player(1)) && first.claim(player(1)));
        assert_eq!((first.take(), second.take()), (Some(player(1)), Some(player(1))));
        assert!(first.arrival() > second.arrival(), "by when each claimed, not by its gate");
    }

    #[test]
    fn a_join_put_back_is_still_waited_for_by_one_not_giving_up() {
        let gate = Gate::new();
        assert!(gate.claim(player(6)));
        let mut answering = pin!(gate.answer());
        assert_eq!(poll_once(answering.as_mut()), Poll::Pending);
        assert_eq!(gate.take(), Some(player(6)));
        gate.put_back();
        assert_eq!(poll_once(answering.as_mut()), Poll::Pending, "a join put back waits on");
        assert_eq!(gate.take(), Some(player(6)));
        gate.admit(2, 40, 9);
        assert_eq!(poll_once(answering), Poll::Ready(Outcome::Admitted { seat: 2, tick: 40, actor: 9 }));
    }
}
