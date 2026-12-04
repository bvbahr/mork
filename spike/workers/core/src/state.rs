//! The core's process state, living in the block the client hands to init, and the state machine
//! `pump` advances.
//!
//! The block is split in two: `MorkCore` is the API thread's alone (it is reached through a
//! mutable borrow), `Shared` is what workers reach, and the API thread touches it through a
//! pointer and interior mutability only (D-WAITJHUJJGGWCIPM).
//!
//! Memory phases (D-PSG42SGCEEZ762OS): workers start in init, in the process phase. A session
//! block is provided and the core is frozen; from then on no core thread allocates.

use std::mem::{align_of, size_of};
use std::ptr::NonNull;
use std::thread::JoinHandle;

use crate::alloc_track::{self, MorkPhase};
use crate::clock;
use crate::pool::{MorkStats, Shared};
use crate::session::{self, ApiSide, MorkSessionSpec, MorkSlotState, MorkSlotView, Session};

pub const MORK_API_VERSION: u32 = 1;

/// Block alignment the client must provide; the cache-line size covers every field.
pub(crate) const BLOCK_ALIGNMENT: usize = 64;

/// Completions delivered per pump: bounded synchronous work.
pub const EVENTS_PER_PUMP: usize = 256;

const MAX_WORKER_THREADS: usize = 8;

pub(crate) fn align_up(value: usize, alignment: usize) -> usize {
    value.next_multiple_of(alignment)
}

/// How the client sizes the core. Plain data, filled in by the client.
#[repr(C)]
pub struct MorkConfig {
    pub api_version: u32,
    /// Worker threads of the core; 1 to 8.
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
    /// The call does not fit the session's state or the slot's.
    BadState = 2,
    /// The block is too small, or not aligned as the footprint says.
    BadBlock = 3,
    /// The worker queue is full; pump, release slots and retry.
    QueueFull = 4,
}

#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MorkSessionState {
    Idle = 0,
    /// Session block provided, content loading, not yet frozen.
    Loading = 1,
    /// Frozen: requests are served.
    Active = 2,
    /// Disconnected; the session block is still the core's until the state is Closed.
    Closing = 3,
    /// No worker holds the session block: it is the client's again.
    Closed = 4,
    /// The core is shut down: the workers are joined and both blocks are the client's. Every
    /// call but `shutdown` is refused, and nothing leaves this state.
    ShutDown = 5,
}

/// A completion the last pump delivered.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MorkSlotEvent {
    pub slot: u32,
    pub state: MorkSlotState,
}

/// Read-only view of the core, borrowed: valid until the next pump.
#[repr(C)]
pub struct MorkView {
    pub state: MorkSessionState,
    pub pumps: u64,
    pub event_count: u32,
    pub events: [MorkSlotEvent; EVENTS_PER_PUMP],
    pub stats: MorkStats,
}

/// Opaque to C. Lives at the start of the client's block; the API thread's alone.
#[repr(align(64))]
pub struct MorkCore {
    shared: NonNull<Shared>,
    threads: [Option<JoinHandle<()>>; MAX_WORKER_THREADS],
    worker_count: u32,
    /// The API thread's handle on the session, which is why every use of it is a `&mut self`
    /// or `&self` call of the one API thread.
    session: Option<ApiSide>,
    view: MorkView,
    /// Test switch: report Closed without waiting for the workers, the bug the mid-write
    /// tests exist to catch.
    #[cfg(feature = "debug-api")]
    close_early: bool,
}

const _: () = assert!(align_of::<MorkCore>() == BLOCK_ALIGNMENT);
const _: () = assert!(align_of::<Shared>() <= BLOCK_ALIGNMENT);

fn shared_offset() -> usize {
    align_up(size_of::<MorkCore>(), BLOCK_ALIGNMENT)
}

pub fn footprint(config: &MorkConfig) -> Option<MorkFootprint> {
    accepts(config).then(|| MorkFootprint {
        bytes: align_up(shared_offset() + size_of::<Shared>(), BLOCK_ALIGNMENT),
        alignment: BLOCK_ALIGNMENT,
    })
}

fn accepts(config: &MorkConfig) -> bool {
    config.api_version == MORK_API_VERSION && (1..=MAX_WORKER_THREADS as u32).contains(&config.worker_threads)
}

/// A worker's handle on the shared state. Workers are joined before the block is returned.
struct SharedRef(NonNull<Shared>);

// SAFETY: `Shared` is built for concurrent use, and `shutdown` joins every worker before the
// client gets the block back.
unsafe impl Send for SharedRef {}

/// # Safety
/// `block` must be valid for writes of `len` bytes and stay untouched by the caller until
/// the returned core is shut down.
pub unsafe fn init(block: *mut u8, len: usize, config: &MorkConfig) -> Option<NonNull<MorkCore>> {
    let needed = footprint(config)?.bytes;
    if len < needed || !(block as usize).is_multiple_of(BLOCK_ALIGNMENT) {
        return None;
    }
    let core = NonNull::new(block)?.cast::<MorkCore>();
    clock::start();
    alloc_track::set_phase(MorkPhase::Process);
    // SAFETY: the block is large enough and aligned, checked above, and offset is inside it.
    let shared = unsafe { NonNull::new_unchecked(block.add(shared_offset())).cast::<Shared>() };
    // SAFETY: as above; nothing else refers to the block yet.
    unsafe {
        block.write_bytes(0, needed);
        shared.write(Shared::new());
        core.write(MorkCore {
            shared,
            threads: [const { None }; MAX_WORKER_THREADS],
            worker_count: config.worker_threads,
            session: None,
            view: MorkView::idle(0),
            #[cfg(feature = "debug-api")]
            close_early: false,
        });
    }
    for worker in 0..config.worker_threads {
        let handle = SharedRef(shared);
        let thread = std::thread::Builder::new()
            .name(format!("mork-worker-{worker}"))
            .spawn(move || {
                let handle = handle;
                // SAFETY: the shared state outlives every worker, see `SharedRef`.
                unsafe { handle.0.as_ref() }.work(worker);
            })
            .expect("a worker thread can start");
        // SAFETY: `core` was written above and no other reference to it exists yet.
        unsafe { (*core.as_ptr()).threads[worker as usize] = Some(thread) };
    }
    Some(core)
}

impl MorkCore {
    fn shared(&self) -> &Shared {
        // SAFETY: set at init to the block's shared region, which lives until shutdown.
        unsafe { self.shared.as_ref() }
    }

    fn session(&self) -> Option<&ApiSide> {
        self.session.as_ref()
    }

    pub fn view(&self) -> &MorkView {
        &self.view
    }

    /// Stops the workers, with or without a session and with jobs in flight; afterwards nothing
    /// refers to either block but the client, and the view reads ShutDown for good.
    pub fn shutdown(&mut self) {
        if let Some(session) = self.session() {
            session.cancel_all();
        }
        self.shared().stop();
        for thread in &mut self.threads {
            if let Some(thread) = thread.take() {
                thread.join().expect("a panic aborts, so a worker never unwinds");
            }
        }
        self.shared().detach();
        self.session = None;
        self.view.state = MorkSessionState::ShutDown;
        self.view.event_count = 0;
        alloc_track::set_phase(MorkPhase::Process);
    }

    pub fn session_footprint(&self, spec: &MorkSessionSpec) -> MorkFootprint {
        session::footprint(spec, self.worker_count)
    }

    /// # Safety
    /// `block` must be valid for writes of `len` bytes and stay untouched by the client until
    /// the view shows the session Closed.
    pub unsafe fn session_begin(&mut self, block: *mut u8, len: usize, spec: &MorkSessionSpec) -> MorkResult {
        if !matches!(self.view.state, MorkSessionState::Idle | MorkSessionState::Closed) {
            return MorkResult::BadState;
        }
        // SAFETY: forwarded from the caller.
        let Some(session) = (unsafe { Session::init(block, len, spec, self.worker_count) }) else {
            return MorkResult::BadBlock;
        };
        // SAFETY: just initialised, and detached from the shared state before it is returned.
        self.shared().attach(unsafe { session.as_ref() });
        // SAFETY: the block stays the core's until `close`, which drops the handle; this is the
        // only handle, and `self` is the API thread's.
        self.session = Some(unsafe { ApiSide::new(session) });
        self.view = MorkView { state: MorkSessionState::Loading, ..MorkView::idle(self.view.pumps) };
        alloc_track::set_phase(MorkPhase::Session);
        MorkResult::Ok
    }

    /// Ends loading: from here no core thread allocates.
    pub fn freeze(&mut self) -> MorkResult {
        if self.view.state != MorkSessionState::Loading {
            return MorkResult::BadState;
        }
        self.view.state = MorkSessionState::Active;
        alloc_track::set_phase(MorkPhase::Frozen);
        MorkResult::Ok
    }

    pub fn request(&mut self, slot: u32, key: u64) -> MorkResult {
        let Some(session) = self.session().filter(|_| self.view.state == MorkSessionState::Active) else {
            return MorkResult::BadState;
        };
        if slot >= session.slot_count() {
            return MorkResult::BadArgument;
        }
        if !session.request(slot, key, clock::now_ns()) {
            return MorkResult::BadState;
        }
        if !self.shared().submit(slot) {
            session.unrequest(slot);
            return MorkResult::QueueFull;
        }
        MorkResult::Ok
    }

    pub fn cancel(&mut self, slot: u32) -> MorkResult {
        let Some(session) = self.session().filter(|_| self.view.state == MorkSessionState::Active) else {
            return MorkResult::BadState;
        };
        if slot >= session.slot_count() {
            return MorkResult::BadArgument;
        }
        if session.cancel(slot) { MorkResult::Ok } else { MorkResult::BadState }
    }

    /// Gives a slot whose completion was delivered back to the client's free slots.
    pub fn release(&mut self, slot: u32) -> MorkResult {
        let Some(session) = self.session().filter(|_| self.view.state == MorkSessionState::Active) else {
            return MorkResult::BadState;
        };
        if slot >= session.slot_count() {
            return MorkResult::BadArgument;
        }
        if session.release(slot) { MorkResult::Ok } else { MorkResult::BadState }
    }

    /// The slot's state and, once Ready, its bytes; a Free slot when `slot` is not one.
    pub fn slot(&self, slot: u32) -> MorkSlotView {
        match self.session().filter(|session| slot < session.slot_count()) {
            Some(session) => session.view(slot),
            None => MorkSlotView {
                state: MorkSlotState::Free,
                len: 0,
                needed: 0,
                key: 0,
                digest: 0,
                data: std::ptr::null(),
                queued_ns: 0,
                service_ns: 0,
            },
        }
    }

    /// See `Session::debug_payload`; null without a session.
    #[cfg(feature = "debug-api")]
    pub fn debug_payload(&self, slot: u32) -> *const u8 {
        self.session().map_or(std::ptr::null(), |session| session.debug_payload(slot))
    }

    /// Writes one byte past the end of the session block, from the core's side.
    #[cfg(feature = "debug-api")]
    pub fn debug_overrun(&self) {
        if let Some(session) = self.session() {
            // SAFETY: deliberately not: this is the out-of-bounds write the sanitizer must report.
            unsafe { session.debug_past_the_end().write_volatile(1) };
        }
    }

    /// Leaves the session. The block is the client's again only once the view shows Closed:
    /// workers in the middle of a write notice within a block and stop.
    pub fn disconnect(&mut self) -> MorkResult {
        if !matches!(self.view.state, MorkSessionState::Loading | MorkSessionState::Active) {
            return MorkResult::BadState;
        }
        if let Some(session) = self.session() {
            session.cancel_all();
        }
        self.view.state = MorkSessionState::Closing;
        MorkResult::Ok
    }

    /// Advances the core: delivers what the workers have finished. Bounded, never blocks.
    pub fn pump(&mut self) {
        self.view.pumps += 1;
        self.view.event_count = 0;
        match self.view.state {
            MorkSessionState::Active => self.deliver_completions(),
            MorkSessionState::Closing if self.shared().is_quiet() || self.closes_early() => self.close(),
            _ => {}
        }
        self.view.stats = self.shared().stats();
    }

    #[cfg(feature = "debug-api")]
    fn closes_early(&self) -> bool {
        self.close_early
    }

    #[cfg(not(feature = "debug-api"))]
    fn closes_early(&self) -> bool {
        false
    }

    /// Makes the next close report Closed without waiting for the workers.
    #[cfg(feature = "debug-api")]
    pub fn debug_close_early(&mut self) {
        self.close_early = true;
    }

    fn deliver_completions(&mut self) {
        // Fields, not methods, so the view can be written while the session is borrowed.
        let Some(session) = self.session.as_mut() else {
            return;
        };
        let workers = session.worker_count();
        let mut count = 0;
        // Start at a different worker each pump so a busy one cannot starve the rest.
        let first = (self.view.pumps % u64::from(workers)) as u32;
        for turn in 0..workers {
            let worker = (first + turn) % workers;
            while count < EVENTS_PER_PUMP {
                let Some(slot) = session.pop_completion(worker) else {
                    break;
                };
                self.view.events[count] = MorkSlotEvent { slot, state: session.state(slot) };
                count += 1;
            }
        }
        self.view.event_count = count as u32;
    }

    fn close(&mut self) {
        self.shared().detach();
        self.session = None;
        self.view.state = MorkSessionState::Closed;
        alloc_track::set_phase(MorkPhase::Process);
    }
}

impl MorkView {
    fn idle(pumps: u64) -> Self {
        Self {
            state: MorkSessionState::Idle,
            pumps,
            event_count: 0,
            events: [MorkSlotEvent { slot: 0, state: MorkSlotState::Free }; EVENTS_PER_PUMP],
            stats: MorkStats::default(),
        }
    }
}
