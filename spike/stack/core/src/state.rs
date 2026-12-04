//! The core's process state, living entirely inside the block the client hands to init, and the
//! state machine `pump` advances.
//!
//! Memory phases (D-PSG42SGCEEZ762OS): the process block exists from init; once the server has
//! announced capacities the client sizes and provides a session block; `freeze` ends loading,
//! after which core-owned code never allocates. Third-party allocation is the runtime's.

use std::ffi::c_char;
use std::mem::{align_of, size_of};
use std::net::SocketAddr;
use std::ptr::NonNull;
use std::str::FromStr;
use std::time::Duration;

use tokio::runtime::{Builder, Runtime};

use crate::alloc_track::{self, MorkPhase};
use crate::net::{MorkFailure, client};
use crate::session::{self, Capacities, Session};
use crate::shared::{Command, Event, Shared};

pub const MORK_API_VERSION: u32 = 1;

/// Block alignment the client must provide; the cache-line size covers every field.
pub(crate) const BLOCK_ALIGNMENT: usize = 64;

/// Events handled per pump: bounded synchronous work.
const EVENTS_PER_PUMP: usize = 16;

const MAX_WORKER_THREADS: u32 = 8;

pub(crate) fn align_up(value: usize, alignment: usize) -> usize {
    value.next_multiple_of(alignment)
}

/// How the client sizes the core. Plain data, filled in by the client.
#[repr(C)]
pub struct MorkConfig {
    pub api_version: u32,
    /// Threads of the core's own async runtime; 1 to 8.
    pub worker_threads: u32,
}

/// What the core needs from the client's block.
#[repr(C)]
pub struct MorkFootprint {
    pub bytes: usize,
    pub alignment: usize,
}

#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MorkResult {
    Ok = 0,
    /// A pointer or value the call cannot use.
    BadArgument = 1,
    /// The call does not fit the connection's state.
    BadState = 2,
    /// The block is too small, or not aligned as the footprint says.
    BadBlock = 3,
    /// The runtime's queue is full; pump and retry.
    QueueFull = 4,
}

#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MorkConnState {
    Idle = 0,
    Connecting = 1,
    /// Capacities announced: size, provide and freeze a session block.
    AwaitingSession = 2,
    /// Session block provided, content loading, not yet frozen.
    Loading = 3,
    /// Frozen and streaming.
    Active = 4,
    Closing = 5,
    Closed = 6,
    /// The server refused the API version.
    Refused = 7,
    Failed = 8,
}

/// Read-only view of the core, borrowed: valid until the next pump.
#[repr(C)]
pub struct MorkView {
    pub state: MorkConnState,
    pub failure: MorkFailure,
    pub announced_chunk_slots: u32,
    pub announced_actor_slots: u32,
    pub announced_seed: u64,
    pub digests_checked: u32,
    pub digests_matched: u32,
    /// Nonzero once the server's digest stream has ended.
    pub stream_ended: u32,
    pub pumps: u64,
}

/// Opaque to C. Lives at the start of the client's block.
#[repr(align(64))]
pub struct MorkCore {
    shared: Shared,
    runtime: Option<Runtime>,
    capacities: Option<Capacities>,
    session: Option<NonNull<Session>>,
    view: MorkView,
}

const _: () = assert!(align_of::<MorkCore>() == BLOCK_ALIGNMENT);

pub fn footprint(config: &MorkConfig) -> Option<MorkFootprint> {
    accepts(config).then(|| MorkFootprint {
        bytes: align_up(size_of::<MorkCore>(), BLOCK_ALIGNMENT),
        alignment: BLOCK_ALIGNMENT,
    })
}

fn accepts(config: &MorkConfig) -> bool {
    config.api_version == MORK_API_VERSION && (1..=MAX_WORKER_THREADS).contains(&config.worker_threads)
}

/// # Safety
/// `block` must be valid for writes of `len` bytes and stay untouched by the caller until
/// the returned core is shut down.
pub unsafe fn init(block: *mut u8, len: usize, config: &MorkConfig) -> Option<NonNull<MorkCore>> {
    let needed = footprint(config)?.bytes;
    if len < needed || !(block as usize).is_multiple_of(BLOCK_ALIGNMENT) {
        return None;
    }
    let core = NonNull::new(block)?.cast::<MorkCore>();
    let runtime = alloc_track::as_runtime(|| {
        Builder::new_multi_thread()
            .worker_threads(config.worker_threads as usize)
            .max_blocking_threads(1)
            .thread_name("mork-net")
            .on_thread_start(alloc_track::mark_thread_as_runtime)
            .enable_all()
            .build()
            .expect("the async runtime can start")
    });
    // SAFETY: the block is large enough and aligned, checked above.
    unsafe {
        block.write_bytes(0, needed);
        core.write(MorkCore {
            shared: Shared::new(),
            runtime: Some(runtime),
            capacities: None,
            session: None,
            view: MorkView::idle(0),
        });
        // SAFETY: the block outlives the runtime, which `shutdown` ends before the client frees it.
        let shared: &'static Shared = &*core::ptr::addr_of!((*core.as_ptr()).shared);
        let handle = (*core.as_ptr()).runtime.as_ref().expect("just set").handle().clone();
        alloc_track::as_runtime(|| handle.spawn(client::drive(shared)));
    }
    alloc_track::set_phase(MorkPhase::Process);
    Some(core)
}

impl MorkCore {
    pub fn view(&self) -> &MorkView {
        &self.view
    }

    /// Ends the runtime; afterwards nothing refers to the block but the client.
    pub fn shutdown(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            alloc_track::as_runtime(|| runtime.shutdown_timeout(Duration::from_secs(1)));
        }
        self.session = None;
        alloc_track::set_phase(MorkPhase::Process);
    }

    pub fn connect(&mut self, address: *const c_char) -> MorkResult {
        if !matches!(
            self.view.state,
            MorkConnState::Idle | MorkConnState::Closed | MorkConnState::Refused | MorkConnState::Failed
        ) {
            return MorkResult::BadState;
        }
        if address.is_null() {
            return MorkResult::BadArgument;
        }
        // SAFETY: non-null, and the caller promises a NUL-terminated string.
        let text = unsafe { std::ffi::CStr::from_ptr(address) };
        let Some(address) = text.to_str().ok().and_then(|text| SocketAddr::from_str(text).ok()) else {
            return MorkResult::BadArgument;
        };
        if !self.shared.send_command(Command::Connect(address)) {
            return MorkResult::QueueFull;
        }
        self.capacities = None;
        self.view = MorkView { state: MorkConnState::Connecting, ..MorkView::idle(self.view.pumps) };
        alloc_track::set_phase(MorkPhase::Handshake);
        MorkResult::Ok
    }

    /// The session block the announced capacities need; zero until they are announced.
    pub fn session_footprint(&self) -> MorkFootprint {
        match (self.view.state, &self.capacities) {
            (MorkConnState::AwaitingSession, Some(capacities)) => session::footprint(capacities),
            _ => MorkFootprint { bytes: 0, alignment: 0 },
        }
    }

    /// # Safety
    /// `block` must be valid for writes of `len` bytes and stay untouched by the client until
    /// `disconnect` returns or the connection ends (state Closed, Failed or Refused).
    pub unsafe fn session_begin(&mut self, block: *mut u8, len: usize) -> MorkResult {
        let (MorkConnState::AwaitingSession, Some(capacities)) = (self.view.state, self.capacities) else {
            return MorkResult::BadState;
        };
        // SAFETY: forwarded from the caller.
        let Some(session) = (unsafe { Session::init(block, len, &capacities) }) else {
            return MorkResult::BadBlock;
        };
        self.session = Some(session);
        self.view.state = MorkConnState::Loading;
        alloc_track::set_phase(MorkPhase::Session);
        MorkResult::Ok
    }

    /// Ends loading: from here core-owned code must not allocate. Tells the server to stream.
    pub fn freeze(&mut self) -> MorkResult {
        if self.view.state != MorkConnState::Loading {
            return MorkResult::BadState;
        }
        if !self.shared.send_command(Command::SessionReady) {
            return MorkResult::QueueFull;
        }
        self.view.state = MorkConnState::Active;
        alloc_track::set_phase(MorkPhase::Frozen);
        MorkResult::Ok
    }

    /// Leaves the session. The session block is the client's again as soon as this returns.
    pub fn disconnect(&mut self) -> MorkResult {
        if !matches!(
            self.view.state,
            MorkConnState::Connecting | MorkConnState::AwaitingSession | MorkConnState::Loading | MorkConnState::Active
        ) {
            return MorkResult::BadState;
        }
        if !self.shared.send_command(Command::Disconnect) {
            return MorkResult::QueueFull;
        }
        self.detach_session();
        self.view.state = MorkConnState::Closing;
        MorkResult::Ok
    }

    fn detach_session(&mut self) {
        self.session = None;
        alloc_track::set_phase(MorkPhase::Process);
    }

    /// Advances the core: merges what the runtime has produced. Bounded, never blocks.
    pub fn pump(&mut self) {
        self.view.pumps += 1;
        for _ in 0..EVENTS_PER_PUMP {
            let Some(event) = self.shared.poll_event() else {
                break;
            };
            self.apply(event);
        }
    }

    fn apply(&mut self, event: Event) {
        match event {
            Event::Announce { chunk_slots, actor_slots, seed } => {
                let capacities = Capacities { chunk_slots, actor_slots, seed };
                if self.view.state != MorkConnState::Connecting || !capacities.are_acceptable() {
                    return self.fail(MorkFailure::Protocol);
                }
                self.capacities = Some(capacities);
                self.view.announced_chunk_slots = chunk_slots;
                self.view.announced_actor_slots = actor_slots;
                self.view.announced_seed = seed;
                self.view.state = MorkConnState::AwaitingSession;
            }
            Event::Refused => self.end(MorkConnState::Refused),
            Event::Digest { index, digest } => {
                if let Some(mut session) = self.session {
                    // SAFETY: the session block is the client's, untouched until detach.
                    let matched = unsafe { session.as_mut() }.digest_matches(index, digest);
                    self.view.digests_checked += 1;
                    self.view.digests_matched += u32::from(matched);
                }
            }
            Event::End => self.view.stream_ended = 1,
            // The answer to our own disconnect; after a failure it is stale.
            Event::Closed if self.view.state == MorkConnState::Closing => self.end(MorkConnState::Closed),
            Event::Closed => {}
            Event::Failed(failure) => self.fail(failure),
        }
    }

    fn end(&mut self, state: MorkConnState) {
        self.detach_session();
        self.view.state = state;
    }

    fn fail(&mut self, failure: MorkFailure) {
        self.shared.send_command(Command::Disconnect);
        self.end(MorkConnState::Failed);
        self.view.failure = failure;
    }
}

impl MorkView {
    fn idle(pumps: u64) -> Self {
        Self {
            state: MorkConnState::Idle,
            failure: MorkFailure::None,
            announced_chunk_slots: 0,
            announced_actor_slots: 0,
            announced_seed: 0,
            digests_checked: 0,
            digests_matched: 0,
            stream_ended: 0,
            pumps,
        }
    }
}
