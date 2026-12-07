//! How a client that asks to join reaches the sim, which alone decides who takes which seat. A
//! gate is claimed by the network task that holds the join, answered by the sim at a tick
//! boundary, and freed by the task that read the answer. A client that has not asked to join
//! holds no gate, and one that asks while every gate is claimed waits for one to be freed.

use std::sync::atomic::Ordering::{AcqRel, Acquire, Relaxed, Release};
use std::sync::atomic::{AtomicU8, AtomicU16, AtomicU64, AtomicUsize};
use std::sync::{Mutex, MutexGuard};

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
const ADMITTED: u8 = 3;
const FULL: u8 = 4;

pub(crate) struct Gate {
    state: AtomicU8,
    /// Who joins, written by the network task before it knocks.
    player: Mutex<Fingerprint>,
    seat: AtomicUsize,
    tick: AtomicU64,
    actor: AtomicU16,
    answered: Notify,
}

impl Gate {
    pub(crate) fn new() -> Self {
        Self {
            state: AtomicU8::new(FREE),
            player: Mutex::new(Fingerprint::default()),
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
        *self.held_player() = player;
        self.state.store(KNOCKING, Release);
        true
    }

    fn held_player(&self) -> MutexGuard<'_, Fingerprint> {
        self.player.lock().expect("a panic aborts the process, so no lock is ever poisoned")
    }

    /// Network side: waits for the sim's answer to the join the gate was claimed for, and frees the gate.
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

    /// Sim side: whether a join waits at this gate.
    pub(crate) fn is_knocking(&self) -> bool {
        self.state.load(Acquire) == KNOCKING
    }

    /// Sim side: who joins at a knocking gate.
    pub(crate) fn player(&self) -> Fingerprint {
        *self.held_player()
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
