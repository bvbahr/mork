//! What the API thread and the runtime share: two fixed rings, a wake-up, and the telemetry the
//! runtime publishes without queueing. It lives in the process block, so neither side allocates
//! to talk to the other.

use std::net::SocketAddr;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use tokio::sync::Notify;

use crate::net::MorkFailure;
use crate::ring::Ring;

/// API thread to runtime.
#[derive(Clone, Copy)]
pub enum Command {
    Connect(SocketAddr),
    Disconnect,
}

/// Runtime to API thread.
#[derive(Clone, Copy)]
pub enum Event {
    Connected {
        tick_hz: u32,
        tick: u64,
    },
    /// The session ended in an orderly way, by either side.
    Closed,
    Failed(MorkFailure),
}

pub const COMMAND_SLOTS: usize = 8;
pub const EVENT_SLOTS: usize = 16;

pub struct Shared {
    commands: Ring<Command, COMMAND_SLOTS>,
    events: Ring<Event, EVENT_SLOTS>,
    wake: Notify,
    ticks_received: AtomicU64,
    last_tick: AtomicU64,
}

impl Default for Shared {
    fn default() -> Self {
        Self::new()
    }
}

impl Shared {
    pub fn new() -> Self {
        Self {
            commands: Ring::new(),
            events: Ring::new(),
            wake: Notify::new(),
            ticks_received: AtomicU64::new(0),
            last_tick: AtomicU64::new(0),
        }
    }

    /// API thread: false when the ring is full. Wakes the runtime without allocating.
    pub fn send_command(&self, command: Command) -> bool {
        let sent = self.commands.push(command);
        self.wake.notify_one();
        sent
    }

    /// API thread.
    pub fn poll_event(&self) -> Option<Event> {
        self.events.pop()
    }

    /// API thread: how many tick datagrams arrived and the highest tick among them.
    pub fn ticks(&self) -> (u64, u64) {
        (self.ticks_received.load(Relaxed), self.last_tick.load(Relaxed))
    }

    /// API thread: a new session starts counting afresh.
    pub fn reset_ticks(&self) {
        self.ticks_received.store(0, Relaxed);
        self.last_tick.store(0, Relaxed);
    }

    /// Runtime: the next command, waiting for one.
    pub async fn next_command(&self) -> Command {
        loop {
            if let Some(command) = self.commands.pop() {
                return command;
            }
            self.wake.notified().await;
        }
    }

    /// Runtime: queues an event, waiting while the API thread has not drained the ring.
    pub async fn emit(&self, event: Event) {
        while !self.events.push(event) {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    }

    /// Runtime.
    pub fn record_tick(&self, tick: u64) {
        self.ticks_received.fetch_add(1, Relaxed);
        self.last_tick.fetch_max(tick, Relaxed);
    }
}
