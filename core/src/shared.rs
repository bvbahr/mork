//! What the API thread and the runtime share: fixed rings for commands, inputs and events, their
//! wake-ups, the inbox that carries chunks across, and the telemetry the runtime publishes without
//! queueing. It lives in the process block, so neither side allocates to talk to the other.

use std::net::SocketAddr;
use std::sync::Mutex;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use tokio::sync::Notify;

use crate::announcement::MorkAnnouncement;
use crate::build::Build;
use crate::inbox::{Inbox, Parcel};
use crate::movement::{MOVEMENT_MODES, MorkModeAdmission, MorkMovementMode, MoveInput};
use crate::net::MorkFailure;
use crate::net::trust::{Fingerprint, Offer, Verdict};
use crate::protocol::{
    ActorWire, ActorsHeader, BuildOutcome, DamageWord, Decline, Departure, EditsRecord, MorkDeclineDetail, Part,
    Refusal,
};
use crate::ring::Ring;
use crate::world::sky::ColumnState;
use crate::world::store::ChunkState;
use crate::world::{ChunkPos, ColumnPos};

/// API thread to runtime.
#[derive(Clone, Copy)]
pub enum Command {
    /// Join the server at `address`. The versions it speaks are the core's own, not the caller's to
    /// say; the content is the server's, which the join's content stage fetches when the cache does
    /// not hold it (`Event::AwaitingContent`).
    Connect {
        address: SocketAddr,
    },
    Disconnect,
    /// The client's answer to `Event::AwaitingContent`: it holds the announced content, and asks
    /// the server for a seat.
    Join,
    /// The client's answer to `Event::AwaitingContent`: its load of the announced content failed
    /// for `reason`, which the server is told with what differed, as `Shared::told_detail` holds
    /// it when the command is sent (`Shared::record_details`).
    DeclineJoin(Decline),
    /// The player's answer to `Event::Trust(Verdict::Asked)`: whether they trust the server's key.
    Trust(bool),
    /// Forget the key pinned to an address, between sessions: `Event::Forgotten` says it is done,
    /// and `Event::Failed(MorkFailure::Pins)` that the pins could not be read or written.
    Forget(SocketAddr),
    /// Ask the server for a chunk, and its edits from then on.
    Want {
        pos: ChunkPos,
        full: bool,
    },
    /// Ask the server for a chunk column's heights, and their changes from then on.
    WantColumn(ColumnPos),
    /// Tell the server a chunk is let go.
    Unwant(ChunkPos),
    /// Tell the server a chunk column's heights are let go.
    UnwantColumn(ColumnPos),
}

/// What the player wants for a tick, made for the placement of its actor the client last heard
/// (`Message::Input`). API thread to runtime, on a queue apart from the commands, as it has a
/// stream apart too: requests that wait for the server's credit hold no input back.
#[derive(Clone, Copy)]
pub struct QueuedInput {
    pub seq: u32,
    pub placement: u32,
    pub tick: u64,
    pub input: MoveInput,
    pub hand: Option<u8>,
    pub build: Option<Build>,
    pub mode: Option<MorkMovementMode>,
}

/// The two texts of a decline or a failure: what this side logs, and what the peer is sent of it, or was to be, as a
/// send that fails is recorded nowhere (`net::client`'s `leave`). A detail sent carries nothing local
/// (D-4SQBHPR4NLSROU5T), so the two differ where the first holds what is this computer's own, and the second is empty
/// where nothing was to be sent. Each writer says which, as none is given one text for both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeclineDetails {
    pub logged: MorkDeclineDetail,
    pub told: MorkDeclineDetail,
}

impl DeclineDetails {
    /// `detail` for both readers: it is for the peer as it is, so it holds nothing local.
    pub fn alike(detail: MorkDeclineDetail) -> Self {
        Self { logged: detail, told: detail }
    }

    /// `detail` for this side's log alone: nothing of it is to be sent.
    pub fn unsent(detail: MorkDeclineDetail) -> Self {
        Self { logged: detail, told: MorkDeclineDetail::NONE }
    }
}

/// Runtime to API thread.
#[derive(Clone, Copy)]
pub enum Event {
    Connected {
        tick_hz: u32,
        tick: u64,
        terrain_seed: u64,
        /// The longest run a ramp has, in cells (`Message::Welcome`).
        ramp_cap: u8,
        /// The actor the player is, among those the server tells of.
        actor: u16,
        /// How many ticks past the server's an input may be stamped.
        input_lead_ticks: u32,
        /// How many steps with no input an intent lasts (`Message::Welcome`).
        stale_after_ticks: u32,
        /// The ticks a told actor may go unheard before it is expired (`Message::Welcome`).
        expiry_ticks: u8,
        /// The game time at the sim's tick 0 (`Message::Welcome`).
        game_time_at_start_ms: u64,
        /// Seconds after the last strike until plant damage wears off (`Message::Welcome`); 0 where none.
        /// Whether the server admits each movement mode for the player (`Message::Welcome`).
        admissions: [MorkModeAdmission; MOVEMENT_MODES],
    },
    /// A part of a tick's actors arrived, whole: `actors` `Actor` events and then `departures` `Departure` events,
    /// which follow at once, belong to it. Part 0 carries the client's own state in `header`; a later part carries
    /// none. A part of a tick older than one already delivered is dropped, and so is a part heard twice, so
    /// the ticks only go forward; the parts of one tick come in any order.
    ActorsPart {
        tick: u64,
        part: Part,
        header: Option<ActorsHeader>,
        actors: u8,
        departures: u8,
    },
    Actor(ActorWire),
    /// A departure of the part just announced: the slot left the client's told set as of `tick`.
    Departure(Departure),
    /// One outcome of the player's own builds from a `Builds` datagram.
    BuildOutcome(BuildOutcome),
    /// The content the server announced is in the content cache, fetched or verified there, under
    /// the server's fingerprint (`Shared::server`) or `install`: the join waits for a
    /// `Command::Join` or `Command::DeclineJoin` once the client holds it, or a disconnect.
    AwaitingContent,
    /// The join is declined: by the server's `Declined`, or by the client's own judgement of what
    /// the server announced. What it announced is in `Shared::announced`, which is the default when
    /// the server declined at the hello, and what differed in `Shared::decline_detail`. The session
    /// is over.
    Declined(Decline),
    /// The keys it is about are in `Shared::offered`. `Asked` waits for a `Command::Trust`; the
    /// others end the join, before the client has said anything to the server.
    Trust(Verdict),
    /// The session ended in an orderly way, by either side.
    Closed,
    /// The server ended the session, or the join still waiting, for a later join of the same player, from another
    /// client.
    Replaced,
    /// The key pinned to the address a `Command::Forget` named is forgotten, if there was one.
    Forgotten,
    Failed(MorkFailure),
    /// The server's answer to a `Want`: the chunk's state, and the whole chunk when it sent one.
    ChunkState {
        pos: ChunkPos,
        state: ChunkState,
        parcel: Option<Parcel>,
    },
    /// A piece of an `Edits` datagram: a section's head, then its entries, each a record.
    Edits(EditsRecord),
    /// What a `Cracks` datagram says of one block or plant, said as of the server tick `tick`.
    Crack {
        tick: u64,
        word: DamageWord,
    },
    /// What the server says a chunk is now, to be compared with what the client holds.
    Digest {
        pos: ChunkPos,
        state: ChunkState,
    },
    /// The server will not serve the chunk the client wanted.
    Refused {
        pos: ChunkPos,
        reason: Refusal,
    },
    /// The server's answer to a `WantColumn`: the column's state, and its heights when an edit
    /// has changed any.
    ColumnState {
        column: ColumnPos,
        state: ColumnState,
        parcel: Option<Parcel>,
    },
    ColumnDigest {
        column: ColumnPos,
        state: ColumnState,
    },
    ColumnRefused {
        column: ColumnPos,
        reason: Refusal,
    },
}

impl Event {
    /// The inbox buffer the event holds, which whoever takes the event must free or hand on.
    pub fn parcel(&self) -> Option<Parcel> {
        match self {
            Self::ChunkState { parcel, .. } | Self::ColumnState { parcel, .. } => *parcel,
            _ => None,
        }
    }
}

/// Room for a burst of wants and of events between two pumps. A want that finds the ring full is
/// refused to the caller, who pumps and asks again; an event waits for room, so none is lost.
pub const COMMAND_SLOTS: usize = 256;
pub const EVENT_SLOTS: usize = 512;
/// A second of inputs at 60 a second: an older one would be of no use. One that finds the ring full
/// is refused to the caller.
pub const INPUT_SLOTS: usize = 64;

pub struct Shared {
    /// Each ring has one producer and one consumer. The API thread alone pushes commands and inputs,
    /// and the runtime's driver task (`net::client::drive`) alone pops them, in the sessions it runs
    /// too; that task alone pushes events, and the API thread pops them.
    commands: Ring<Command, COMMAND_SLOTS>,
    inputs: Ring<QueuedInput, INPUT_SLOTS>,
    events: Ring<Event, EVENT_SLOTS>,
    /// Wakes the driver for a command.
    wake: Notify,
    /// Wakes the driver for an input.
    input_wake: Notify,
    /// How many tick datagrams arrived and the highest tick among them, one value so that a read
    /// never takes the count of one moment and the tick of a later one.
    ticks: Mutex<(u64, u64)>,
    /// The connection's smoothed round trip in nanoseconds, which the runtime publishes as the session
    /// runs; zero where there is no sample, as before a welcome and after a session. A round trip is
    /// never zero, so no sample is not mistaken for a fast one.
    rtt_ns: AtomicU64,
    /// Whether `Tick` datagrams are dropped as they arrive, so a test loses them alone.
    #[cfg(feature = "test-hooks")]
    ignore_ticks: std::sync::atomic::AtomicBool,
    /// Whether `Actors` datagrams are dropped as they arrive, so a test loses them alone.
    #[cfg(feature = "test-hooks")]
    ignore_actors: std::sync::atomic::AtomicBool,
    /// The highest `Actors` frame tick whose events are all queued in `events`, so a test can wait for a burst of
    /// frames to sit in the queue before one pump takes them.
    #[cfg(feature = "test-hooks")]
    actors_queued_tick: AtomicU64,
    /// What the server last announced, for the event that follows it: the ring's slots are small,
    /// and an announcement is read once per join.
    announcement: Mutex<MorkAnnouncement>,
    /// The keys of the last trust verdict, for the event that follows it, as the announcement is.
    offer: Mutex<Offer>,
    /// The key of the server the join's content stage is with, for the event that follows it, as
    /// the announcement is: the one server whose cache entries the client may load for this join.
    server: Mutex<Option<Fingerprint>>,
    /// What differed when the join was last declined, or what failed when it last failed for the
    /// cache, for the event that follows it, as the announcement is; and what the API thread says
    /// differed for a `Command::DeclineJoin`.
    decline_detail: Mutex<DeclineDetails>,
    pub inbox: Inbox,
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
            inputs: Ring::new(),
            events: Ring::new(),
            wake: Notify::new(),
            input_wake: Notify::new(),
            ticks: Mutex::new((0, 0)),
            rtt_ns: AtomicU64::new(0),
            #[cfg(feature = "test-hooks")]
            ignore_ticks: std::sync::atomic::AtomicBool::new(false),
            #[cfg(feature = "test-hooks")]
            ignore_actors: std::sync::atomic::AtomicBool::new(false),
            #[cfg(feature = "test-hooks")]
            actors_queued_tick: AtomicU64::new(0),
            announcement: Mutex::new(MorkAnnouncement::default()),
            offer: Mutex::new(Offer::default()),
            server: Mutex::new(None),
            decline_detail: Mutex::new(DeclineDetails::alike(MorkDeclineDetail::NONE)),
            inbox: Inbox::new(),
        }
    }

    /// Runtime: records what the server announced, before the event that says so.
    pub fn announce(&self, announcement: MorkAnnouncement) {
        *self.announcement.lock().expect("no thread panics while holding the lock") = announcement;
    }

    /// API thread: what the server announced, as of the last `Connected` or `Declined`.
    pub fn announced(&self) -> MorkAnnouncement {
        *self.announcement.lock().expect("no thread panics while holding the lock")
    }

    /// Runtime: records the keys a trust verdict is about, before the event that gives it.
    pub fn offer(&self, offer: Offer) {
        *self.offer.lock().expect("no thread panics while holding the lock") = offer;
    }

    /// API thread: the keys of the last `Trust` event.
    pub fn offered(&self) -> Offer {
        *self.offer.lock().expect("no thread panics while holding the lock")
    }

    /// Runtime: records the key of the server a join is with, or none before it proved one, before
    /// the event that follows.
    pub fn serve_with(&self, server: Option<Fingerprint>) {
        *self.server.lock().expect("no thread panics while holding the lock") = server;
    }

    /// API thread: the key of the server of the last `AwaitingContent` event.
    pub fn server(&self) -> Option<Fingerprint> {
        *self.server.lock().expect("no thread panics while holding the lock")
    }

    /// Runtime: records what differed, then says the join is declined for `reason`.
    pub async fn decline(&self, reason: Decline, details: DeclineDetails) {
        self.record_details(&details);
        self.emit(Event::Declined(reason)).await;
    }

    /// Either side: records what differed or failed, before the event or command that tells of it. It sends
    /// nothing, so `told` says what is for the peer, not what reached it.
    pub fn record_details(&self, details: &DeclineDetails) {
        *self.decline_detail.lock().expect("no thread panics while holding the lock") = *details;
    }

    /// Either side: what differed or failed, as of the last `Declined` or `Failed` event, or the
    /// last `Command::DeclineJoin`, as this side logs it.
    pub fn decline_detail(&self) -> MorkDeclineDetail {
        self.decline_detail.lock().expect("no thread panics while holding the lock").logged
    }

    /// Runtime: what the peer is sent of the same, or was to be; empty where nothing was to be sent.
    pub fn told_detail(&self) -> MorkDeclineDetail {
        self.decline_detail.lock().expect("no thread panics while holding the lock").told
    }

    /// API thread: false when the ring is full. Wakes the runtime without allocating.
    pub fn send_command(&self, command: Command) -> bool {
        let sent = self.commands.push(command);
        self.wake.notify_one();
        sent
    }

    /// API thread: false when the ring is full. Wakes the runtime without allocating.
    pub fn send_input(&self, input: QueuedInput) -> bool {
        let sent = self.inputs.push(input);
        self.input_wake.notify_one();
        sent
    }

    /// API thread.
    pub fn poll_event(&self) -> Option<Event> {
        self.events.pop()
    }

    /// API thread: how many tick datagrams arrived and the highest tick among them.
    pub fn ticks(&self) -> (u64, u64) {
        *self.ticks.lock().expect("no thread panics while holding the lock")
    }

    /// API thread: a new session starts counting afresh.
    pub fn reset_ticks(&self) {
        *self.ticks.lock().expect("no thread panics while holding the lock") = (0, 0);
        #[cfg(feature = "test-hooks")]
        self.actors_queued_tick.store(0, Relaxed);
    }

    /// Runtime: the connection's smoothed round trip, as the transport has it.
    pub fn publish_rtt(&self, rtt: Duration) {
        let nanos = u64::try_from(rtt.as_nanos()).unwrap_or(u64::MAX).max(1);
        self.rtt_ns.store(nanos, Relaxed);
    }

    /// Runtime: the session is over, and its round trip with it.
    pub fn clear_rtt(&self) {
        self.rtt_ns.store(0, Relaxed);
    }

    /// API thread: the session's smoothed round trip in nanoseconds, if the transport has a sample.
    pub fn rtt_ns(&self) -> Option<u64> {
        Some(self.rtt_ns.load(Relaxed)).filter(|&nanos| nanos > 0)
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

    /// Runtime: the next queued command, if one is already waiting.
    pub fn try_next_command(&self) -> Option<Command> {
        self.commands.pop()
    }

    /// Runtime: the next input, waiting for one.
    pub async fn next_input(&self) -> QueuedInput {
        loop {
            if let Some(input) = self.inputs.pop() {
                return input;
            }
            self.input_wake.notified().await;
        }
    }

    /// Runtime: the next queued input, if one is already waiting.
    pub fn try_next_input(&self) -> Option<QueuedInput> {
        self.inputs.pop()
    }

    /// Runtime, the session task alone (the ring has one producer): queues an event, waiting while
    /// the API thread has not drained the ring.
    pub async fn emit(&self, event: Event) {
        while !self.events.push(event) {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    }

    /// Runtime: copies a chunk or a column's heights into the inbox, waiting while the API thread
    /// has no buffer to give.
    pub async fn park(&self, bytes: &[u8]) -> Option<Parcel> {
        loop {
            if bytes.len() > crate::world::codec::MAX_ENCODED_BYTES {
                return None;
            }
            if let Some(parcel) = self.inbox.put(bytes) {
                return Some(parcel);
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    }

    /// Runtime.
    pub fn record_tick(&self, tick: u64) {
        if self.ignores_ticks() {
            return;
        }
        let mut ticks = self.ticks.lock().expect("no thread panics while holding the lock");
        ticks.0 += 1;
        ticks.1 = ticks.1.max(tick);
    }

    /// Runtime: whether a `Tick` datagram is dropped as it arrives, as if lost; only a test asks for it.
    #[cfg_attr(not(feature = "test-hooks"), allow(clippy::unused_self))] // the flag is a test build's
    fn ignores_ticks(&self) -> bool {
        #[cfg(feature = "test-hooks")]
        let ignores = self.ignore_ticks.load(Relaxed);
        #[cfg(not(feature = "test-hooks"))]
        let ignores = false;
        ignores
    }

    /// API thread: drops every `Tick` datagram from now on, or no more of them, so that a test of
    /// a client's clock loses them and nothing else; no shipped build has it.
    #[cfg(feature = "test-hooks")]
    pub fn ignore_ticks(&self, ignore: bool) {
        self.ignore_ticks.store(ignore, Relaxed);
    }

    /// Runtime: whether an `Actors` datagram is dropped as it arrives, as if lost; only a test asks for it.
    #[cfg_attr(not(feature = "test-hooks"), allow(clippy::unused_self))] // the flag is a test build's
    pub fn ignores_actors(&self) -> bool {
        #[cfg(feature = "test-hooks")]
        let ignores = self.ignore_actors.load(Relaxed);
        #[cfg(not(feature = "test-hooks"))]
        let ignores = false;
        ignores
    }

    /// API thread: drops every `Actors` datagram from now on, or no more of them, so that a test of
    /// a client's walk loses the server's word and nothing else; no shipped build has it.
    #[cfg(feature = "test-hooks")]
    pub fn ignore_actors(&self, ignore: bool) {
        self.ignore_actors.store(ignore, Relaxed);
    }

    /// Runtime: notes that every event of every part of the actors of `tick` is now queued in `events`.
    #[cfg_attr(not(feature = "test-hooks"), allow(clippy::unused_self))] // the counter is a test build's
    pub fn record_actors_queued(&self, tick: u64) {
        #[cfg(feature = "test-hooks")]
        self.actors_queued_tick.fetch_max(tick, std::sync::atomic::Ordering::Release);
        #[cfg(not(feature = "test-hooks"))]
        let _ = tick;
    }

    /// API thread: the highest tick of actors whose parts' events are all queued in `events`.
    #[cfg(feature = "test-hooks")]
    pub fn actors_queued_tick(&self) -> u64 {
        self.actors_queued_tick.load(std::sync::atomic::Ordering::Acquire)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;

    /// A round trip is a sample from the first one published to the end of the session, and a quick
    /// one is not told apart from none.
    #[test]
    fn a_round_trip_is_a_sample_until_the_session_ends() {
        let shared = Shared::new();
        assert_eq!(shared.rtt_ns(), None, "no sample before the transport has one");
        shared.publish_rtt(Duration::from_micros(2_500));
        assert_eq!(shared.rtt_ns(), Some(2_500_000));
        shared.publish_rtt(Duration::ZERO);
        assert_eq!(shared.rtt_ns(), Some(1), "a sample of nothing is still a sample");
        shared.publish_rtt(Duration::MAX);
        assert_eq!(shared.rtt_ns(), Some(u64::MAX), "one longer than a u64 holds is the longest");
        shared.clear_rtt();
        assert_eq!(shared.rtt_ns(), None);
    }

    /// Parts of the ticks complete out of order, and the highest tick queued never moves backwards.
    #[cfg(feature = "test-hooks")]
    #[test]
    fn the_highest_tick_queued_does_not_move_backwards_when_a_tick_completes_late() {
        let shared = Shared::new();
        shared.record_actors_queued(102);
        shared.record_actors_queued(101);
        assert_eq!(shared.actors_queued_tick(), 102);
        shared.record_actors_queued(103);
        assert_eq!(shared.actors_queued_tick(), 103);
        shared.reset_ticks();
        assert_eq!(shared.actors_queued_tick(), 0, "a new session starts again");
    }

    /// The count and the highest tick are read as one moment: a link that loses no tick has them
    /// equal at every read, however the runtime and the API thread interleave.
    #[test]
    fn the_ticks_counted_and_the_highest_tick_are_read_together() {
        const TICKS: u64 = 200_000;
        let shared = Shared::new();
        let done = AtomicBool::new(false);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                (1..=TICKS).for_each(|tick| shared.record_tick(tick));
                done.store(true, Ordering::Release);
            });
            while !done.load(Ordering::Acquire) {
                let (received, last) = shared.ticks();
                assert_eq!(received, last, "a read took the count and the tick of two moments");
            }
        });
        assert_eq!(shared.ticks(), (TICKS, TICKS));
    }
}
