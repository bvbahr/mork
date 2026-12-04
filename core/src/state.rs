//! The core's process state, living entirely inside the block the client hands to init, and the
//! state machine `pump` advances.

// The state is placed in, and read back from, memory the client owns.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char};
use std::mem::{align_of, size_of};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::ptr::NonNull;
use std::sync::Arc;
use std::time::Duration;

use tokio::runtime::{Builder, Runtime};

use crate::net::client::{self, Link};
use crate::net::{LinkConditions, LinkCounters, MorkFailure, MorkLinkStats};
use crate::shared::{Command, Event, Shared};

pub const MORK_API_VERSION: u32 = 1;

/// Block alignment the client must provide; the cache-line size covers every field.
pub(crate) const BLOCK_ALIGNMENT: usize = 64;

/// Events handled per pump: bounded synchronous work.
const EVENTS_PER_PUMP: usize = 16;

/// How long shutdown waits for the runtime's tasks to stop.
const SHUTDOWN_PATIENCE: Duration = Duration::from_secs(1);

/// How the client sizes and configures the core. Plain data, filled in by the client.
#[repr(C)]
pub struct MorkConfig {
    pub api_version: u32,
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

#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MorkConnState {
    Idle = 0,
    Connecting = 1,
    Connected = 2,
    Closing = 3,
    /// The session ended in an orderly way.
    Closed = 4,
    /// The server refused the protocol version.
    Refused = 5,
    Failed = 6,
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
#[repr(align(64))]
pub struct MorkCore {
    shared: Shared,
    runtime: Option<Runtime>,
    link: Option<Arc<LinkCounters>>,
    view: MorkView,
}

const _: () = assert!(align_of::<MorkCore>() == BLOCK_ALIGNMENT);

pub fn footprint(config: &MorkConfig) -> Option<MorkFootprint> {
    conditions(config)?;
    (config.api_version == MORK_API_VERSION).then(|| MorkFootprint {
        bytes: size_of::<MorkCore>().next_multiple_of(BLOCK_ALIGNMENT),
        alignment: BLOCK_ALIGNMENT,
    })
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

/// # Safety
/// `block` must be valid for writes of `len` bytes and stay untouched by the caller until the
/// returned core is shut down.
pub unsafe fn init(block: *mut u8, len: usize, config: &MorkConfig) -> Option<NonNull<MorkCore>> {
    let needed = footprint(config)?.bytes;
    if len < needed || !(block as usize).is_multiple_of(BLOCK_ALIGNMENT) {
        return None;
    }
    let conditions = conditions(config)?;
    let runtime = Builder::new_multi_thread().worker_threads(1).thread_name("mork-net").enable_all().build().ok()?;
    let link = Arc::new(LinkCounters::default());
    let core = NonNull::new(block)?.cast::<MorkCore>();
    // SAFETY: the block is large enough and aligned, checked above.
    unsafe {
        block.write_bytes(0, needed);
        core.write(MorkCore {
            shared: Shared::new(),
            runtime: Some(runtime),
            link: Some(link.clone()),
            view: MorkView::idle(0),
        });
        // SAFETY: the block outlives the runtime, which `shutdown` ends before the client frees it.
        let shared: &'static Shared = &*core::ptr::addr_of!((*core.as_ptr()).shared);
        let handle = (*core.as_ptr()).runtime.as_ref()?.handle().clone();
        handle.spawn(client::drive(shared, Link { counters: link, conditions: Some(conditions) }));
    }
    Some(core)
}

impl MorkCore {
    pub fn view(&self) -> &MorkView {
        &self.view
    }

    /// Ends the runtime; afterwards nothing refers to the block but the client.
    pub fn shutdown(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_timeout(SHUTDOWN_PATIENCE);
        }
        self.link = None;
    }

    pub fn connect(&mut self, address: SocketAddr) -> MorkResult {
        if self.runtime.is_none()
            || !matches!(
                self.view.state,
                MorkConnState::Idle | MorkConnState::Closed | MorkConnState::Refused | MorkConnState::Failed
            )
        {
            return MorkResult::BadState;
        }
        if !self.shared.send_command(Command::Connect(address)) {
            return MorkResult::QueueFull;
        }
        self.shared.reset_ticks();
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
            Event::Refused => self.view.state = MorkConnState::Refused,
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
