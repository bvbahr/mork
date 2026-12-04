//! The core's process state and the state machine `pump` advances. The state the two threads
//! share lives inside the block the client hands to init; the runtime and the transport, which
//! allocate as tokio and quinn do, are owned from that block and freed by `shutdown`.

// The state is placed in, and read back from, memory the client owns.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char};
use std::mem::{align_of, size_of};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::ptr::{NonNull, addr_of, addr_of_mut};
use std::sync::Arc;
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use mork_core::content::MAX_THREADS;
use mork_core::net::client::{self, Link};
use mork_core::net::{LinkConditions, LinkCounters, MorkFailure, MorkLinkStats};
use mork_core::shared::{Command, Event, Shared};
use tokio::runtime::{Builder, Runtime};

pub const MORK_API_VERSION: u32 = 1;

/// Block alignment the client must provide; the cache-line size covers every field.
pub(crate) const BLOCK_ALIGNMENT: usize = 64;

/// Events handled per pump: bounded synchronous work.
const EVENTS_PER_PUMP: usize = 16;

/// How long shutdown waits for the server to acknowledge a goodbye, and how often it looks.
/// The client's own goodbye gives up after two seconds, so this outlasts it.
const GOODBYE_PATIENCE: Duration = Duration::from_secs(3);
const GOODBYE_POLL: Duration = Duration::from_millis(1);

/// How the client sizes and configures the core. Plain data, filled in by the client.
#[repr(C)]
pub struct MorkConfig {
    pub api_version: u32,
    /// Threads of the core's runtime, its networking; from the client's content.
    pub net_threads: u32,
    /// Latency the link conditioner adds to every datagram the client sends; 0 for none.
    pub link_latency_ms: u32,
    /// Chance, in thousandths, that the link conditioner discards a datagram the client sends.
    pub link_loss_permille: u32,
    pub link_seed: u64,
    /// Where a panic's report is appended besides stderr; null for nowhere. Read once, by init.
    pub crash_log_path: *const c_char,
}

/// What the core needs from the client's block.
#[repr(C)]
pub struct MorkFootprint {
    pub bytes: usize,
    pub alignment: usize,
}

/// What a call to the C API came to. Codes are appended, never renumbered: the client compiles
/// them in.
#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[must_use]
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
    /// A core is already live in this process; shut it down first.
    AlreadyLive = 5,
    /// The core could not start its runtime.
    StartFailed = 6,
    /// A content folder could not be read or holds a value that cannot run.
    BadContent = 7,
    /// The client was built against another version of the API than this core speaks.
    VersionMismatch = 8,
    /// The call came from a thread other than the one that initialised the core.
    WrongThread = 9,
}

#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MorkConnState {
    Idle = 0,
    Connecting = 1,
    Connected = 2,
    Closing = 3,
    /// The session ended in an orderly way.
    Closed = 4,
    Failed = 5,
}

/// Read-only view of the core, borrowed: valid until the next pump.
#[repr(C)]
pub struct MorkView {
    pub state: MorkConnState,
    pub failure: MorkFailure,
    /// The server's tick rate, from its welcome; 0 before.
    pub server_tick_hz: u32,
    /// The server's tick number when it welcomed this client.
    pub join_tick: u64,
    /// Tick datagrams received this session, and the highest tick number among them.
    pub ticks_received: u64,
    pub last_server_tick: u64,
    /// Everything the client's socket has carried since init.
    pub link: MorkLinkStats,
    pub pumps: u64,
}

/// Opaque to C. Lives at the start of the client's block.
///
/// The runtime holds a shared reference to `shared` for as long as the core lives, and the API
/// thread works on `api`. They are separate fields, and the API is only ever borrowed through
/// `CoreApi::of`, so no `&mut` ever covers what the runtime reads.
#[repr(C, align(64))]
pub struct MorkCore {
    shared: Shared,
    api: CoreApi,
}

/// The API thread's side of the core.
pub struct CoreApi {
    shared: &'static Shared,
    runtime: Option<Runtime>,
    link: Option<Arc<LinkCounters>>,
    view: MorkView,
    /// The thread that ran init: the only one the API may be called from.
    owner: ThreadId,
}

const _: () = assert!(align_of::<MorkCore>() == BLOCK_ALIGNMENT);

pub fn footprint(config: &MorkConfig) -> Result<MorkFootprint, MorkResult> {
    if config.api_version != MORK_API_VERSION {
        return Err(MorkResult::VersionMismatch);
    }
    conditions(config).ok_or(MorkResult::BadArgument)?;
    if !(1..=MAX_THREADS).contains(&config.net_threads) {
        return Err(MorkResult::BadArgument);
    }
    Ok(MorkFootprint { bytes: size_of::<MorkCore>().next_multiple_of(BLOCK_ALIGNMENT), alignment: BLOCK_ALIGNMENT })
}

/// The link conditions the config asks for, clean ones included; `None` when they are out of range.
fn conditions(config: &MorkConfig) -> Option<LinkConditions> {
    let loss = f64::from(config.link_loss_permille) / 1000.0;
    LinkConditions::new(Duration::from_millis(u64::from(config.link_latency_ms)), loss, config.link_seed)
}

/// The crash log path, when the config names a usable one.
///
/// # Safety
/// `config.crash_log_path` must be null or a NUL-terminated string.
pub unsafe fn crash_log(config: &MorkConfig) -> Option<PathBuf> {
    if config.crash_log_path.is_null() {
        return None;
    }
    // SAFETY: non-null, and the caller promises a NUL-terminated string.
    let text = unsafe { CStr::from_ptr(config.crash_log_path) };
    text.to_str().ok().map(PathBuf::from)
}

/// Starts a core in `block`. Whether one core at a time may live in the process is the C API's
/// rule (`mork_core_init`); Rust tests run many.
///
/// # Safety
/// `block` must be valid for writes of `len` bytes and stay untouched by the caller until the
/// returned core is shut down.
pub unsafe fn init(block: *mut u8, len: usize, config: &MorkConfig) -> Result<NonNull<MorkCore>, MorkResult> {
    let needed = footprint(config)?.bytes;
    let conditions = conditions(config).ok_or(MorkResult::BadArgument)?;
    let core = NonNull::new(block).ok_or(MorkResult::BadBlock)?.cast::<MorkCore>();
    if len < needed || !(block as usize).is_multiple_of(BLOCK_ALIGNMENT) {
        return Err(MorkResult::BadBlock);
    }
    let runtime = Builder::new_multi_thread()
        .worker_threads(config.net_threads as usize)
        .thread_name("mork-net")
        .enable_all()
        .build()
        .map_err(|_| MorkResult::StartFailed)?;
    let link = Arc::new(LinkCounters::default());
    let handle = runtime.handle().clone();
    let at = core.as_ptr();
    // SAFETY: the block is large enough and aligned, checked above. `shared` is written first,
    // in its place, because `api` refers to it; the block outlives the runtime, which `shutdown`
    // ends before the client frees it.
    unsafe {
        block.write_bytes(0, needed);
        addr_of_mut!((*at).shared).write(Shared::new());
        let shared: &'static Shared = &*addr_of!((*at).shared);
        let api = CoreApi {
            shared,
            runtime: Some(runtime),
            link: Some(link.clone()),
            view: MorkView::idle(0),
            owner: thread::current().id(),
        };
        addr_of_mut!((*at).api).write(api);
        handle.spawn(client::drive(shared, Link { counters: link, conditions: Some(conditions) }));
    }
    Ok(core)
}

impl CoreApi {
    /// The API side of a core, for the one thread that calls the API.
    ///
    /// # Safety
    /// `core` must be a live core from `init`, and no other reference to its API side may exist.
    pub unsafe fn of<'a>(core: NonNull<MorkCore>) -> &'a mut Self {
        // SAFETY: the caller guarantees the core is live and the borrow unique; only the `api`
        // field is borrowed, never the `shared` the runtime reads.
        unsafe { &mut *addr_of_mut!((*core.as_ptr()).api) }
    }

    /// The view of a core, borrowed for as long as the API thread leaves the core alone.
    ///
    /// # Safety
    /// `core` must be a live core from `init`, and no `&mut` to its API side may be in use.
    pub unsafe fn view_of<'a>(core: NonNull<MorkCore>) -> &'a MorkView {
        // SAFETY: the caller guarantees the core is live and unborrowed; nothing is written.
        unsafe { &*addr_of!((*core.as_ptr()).api.view) }
    }

    /// Whether the calling thread is the one that initialised `core`.
    ///
    /// # Safety
    /// `core` must be a live core from `init`, and no `&mut` to its API side may be in use.
    pub unsafe fn is_called_by_owner(core: NonNull<MorkCore>) -> bool {
        // SAFETY: the caller guarantees the core is live and unborrowed; nothing is written.
        thread::current().id() == unsafe { *addr_of!((*core.as_ptr()).api.owner) }
    }

    pub fn view(&self) -> &MorkView {
        &self.view
    }

    /// Ends the session if one is up and waits, a moment at most, for the server to have the
    /// goodbye, then stops the runtime. A goodbye already under way is waited for as well: the
    /// runtime must not be dropped in the middle of it. Afterwards nothing refers to the block but
    /// the client.
    pub fn shutdown(&mut self) {
        if self.runtime.is_none() {
            return;
        }
        if self.view.state == MorkConnState::Connected {
            // A refusal leaves the state as it was, and the wait below is then skipped.
            let _ = self.disconnect();
        }
        let deadline = Instant::now() + GOODBYE_PATIENCE;
        while self.view.state == MorkConnState::Closing && Instant::now() < deadline {
            std::thread::sleep(GOODBYE_POLL);
            self.pump();
        }
        // Dropping the runtime waits for its threads, so no task outlives the block.
        drop(self.runtime.take());
        self.link = None;
    }

    pub fn connect(&mut self, address: SocketAddr) -> MorkResult {
        if self.runtime.is_none()
            || !matches!(self.view.state, MorkConnState::Idle | MorkConnState::Closed | MorkConnState::Failed)
        {
            return MorkResult::BadState;
        }
        // Before the command, so a tick of the new session can never be wiped by it.
        self.shared.reset_ticks();
        if !self.shared.send_command(Command::Connect(address)) {
            return MorkResult::QueueFull;
        }
        self.view = MorkView { state: MorkConnState::Connecting, ..MorkView::idle(self.view.pumps) };
        MorkResult::Ok
    }

    /// Leaves the session in an orderly way; the view shows `Closed` once the server has the goodbye.
    pub fn disconnect(&mut self) -> MorkResult {
        if self.runtime.is_none() || self.view.state != MorkConnState::Connected {
            return MorkResult::BadState;
        }
        if !self.shared.send_command(Command::Disconnect) {
            return MorkResult::QueueFull;
        }
        self.view.state = MorkConnState::Closing;
        MorkResult::Ok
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
        (self.view.ticks_received, self.view.last_server_tick) = self.shared.ticks();
        if let Some(link) = &self.link {
            self.view.link = link.snapshot();
        }
    }

    fn apply(&mut self, event: Event) {
        match event {
            Event::Connected { tick_hz, tick } => {
                self.view.server_tick_hz = tick_hz;
                self.view.join_tick = tick;
                self.view.state = MorkConnState::Connected;
            }
            Event::Closed => self.view.state = MorkConnState::Closed,
            Event::Failed(failure) => {
                self.view.failure = failure;
                self.view.state = MorkConnState::Failed;
            }
        }
    }
}

impl MorkView {
    fn idle(pumps: u64) -> Self {
        Self {
            state: MorkConnState::Idle,
            failure: MorkFailure::None,
            server_tick_hz: 0,
            join_tick: 0,
            ticks_received: 0,
            last_server_tick: 0,
            link: MorkLinkStats::default(),
            pumps,
        }
    }
}
