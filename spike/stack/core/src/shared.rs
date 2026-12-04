//! What the API thread and the runtime share: two fixed rings and a wake-up. It lives in the
//! process block, so neither side allocates to talk to the other.

use std::net::SocketAddr;
use std::time::Duration;

use tokio::sync::Notify;

use crate::net::MorkFailure;
use crate::ring::Ring;

/// API thread to runtime.
#[derive(Clone, Copy)]
pub enum Command {
    Connect(SocketAddr),
    /// The session block is in place and frozen: acknowledge the capacities.
    SessionReady,
    Disconnect,
}

/// Runtime to API thread.
#[derive(Clone, Copy)]
pub enum Event {
    Announce { chunk_slots: u32, actor_slots: u32, seed: u64 },
    Refused,
    Digest { index: u32, digest: u64 },
    End,
    Closed,
    Failed(MorkFailure),
}

pub const COMMAND_SLOTS: usize = 8;
pub const EVENT_SLOTS: usize = 256;

pub struct Shared {
    commands: Ring<Command, COMMAND_SLOTS>,
    events: Ring<Event, EVENT_SLOTS>,
    wake: Notify,
}

impl Shared {
    pub fn new() -> Self {
        Self { commands: Ring::new(), events: Ring::new(), wake: Notify::new() }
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
}
