//! The C API's refusals, called as C calls them. One test touches a live core: the API allows
//! one per process, so those steps must not run beside each other.

// The calls are the C API's, and C passes raw pointers.
#![allow(unsafe_code)]

use std::alloc::{Layout, alloc_zeroed, dealloc};
use std::ffi::{CString, c_void};
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use mork_capi::state::{
    MORK_API_VERSION, MorkChunk, MorkConfig, MorkConnState, MorkCore, MorkFootprint, MorkResult, MorkSessionState,
    MorkView,
};
use mork_capi::{
    mork_core_chunk, mork_core_connect, mork_core_disconnect, mork_core_footprint, mork_core_init, mork_core_pump,
    mork_core_session_begin, mork_core_session_end, mork_core_session_footprint, mork_core_shutdown, mork_core_view,
    mork_core_want_chunk,
};
use mork_core::announcement::MorkAnnouncement;
use mork_core::net::server::Listener;
use mork_core::session::MorkSessionSpec;
use tokio::runtime::{Builder, Runtime};

/// What an out-param holds before a call, to see whether the call wrote it.
const SENTINEL: usize = 0x05e4_71e1;

/// What the shipped content announces: what this client is, and what the stub server says.
fn announcement() -> MorkAnnouncement {
    MorkAnnouncement::of_this_build(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../content"))
        .expect("the shipped content announces")
}

fn config() -> MorkConfig {
    MorkConfig {
        api_version: MORK_API_VERSION,
        net_threads: 1,
        worker_threads: 1,
        link_latency_ms: 0,
        link_loss_permille: 0,
        link_seed: 0,
        local: announcement(),
        crash_log_path: null(),
    }
}

/// A zeroed block the size and alignment the core asks for.
struct Block(*mut u8, Layout);

impl Block {
    fn new() -> Self {
        Self::of(&footprint(&config()).expect("the config is accepted"))
    }

    fn of(footprint: &MorkFootprint) -> Self {
        let layout = Layout::from_size_align(footprint.bytes, footprint.alignment).expect("a valid layout");
        // SAFETY: the layout has a non-zero size.
        Self(unsafe { alloc_zeroed(layout) }, layout)
    }

    fn init(&self) -> (MorkResult, *mut MorkCore) {
        init(self.0, self.1.size(), &config())
    }
}

impl Drop for Block {
    fn drop(&mut self) {
        // SAFETY: allocated with this layout, and every core in it has been shut down.
        unsafe { dealloc(self.0, self.1) };
    }
}

fn footprint(config: &MorkConfig) -> Result<MorkFootprint, MorkResult> {
    let mut footprint = MorkFootprint { bytes: SENTINEL, alignment: SENTINEL };
    // SAFETY: the config and the out-param are valid.
    match unsafe { mork_core_footprint(config, &raw mut footprint) } {
        MorkResult::Ok => Ok(footprint),
        refusal => {
            assert_eq!((footprint.bytes, footprint.alignment), (SENTINEL, SENTINEL), "a refusal writes nothing");
            Err(refusal)
        }
    }
}

/// `mork_core_init` with whatever the caller says: the handle comes back with the result.
fn init(block: *mut u8, len: usize, config: *const MorkConfig) -> (MorkResult, *mut MorkCore) {
    let mut core = SENTINEL as *mut MorkCore;
    // SAFETY: the block, where there is one, is a live allocation of `len` bytes; the config is valid or null.
    let result = unsafe { mork_core_init(block.cast::<c_void>(), len, config, &raw mut core) };
    if result != MorkResult::Ok {
        assert_eq!(core as usize, SENTINEL, "a refusal writes no handle");
        return (result, null_mut());
    }
    (result, core)
}

fn shutdown(core: *mut MorkCore) -> MorkResult {
    // SAFETY: a handle from `init`, whose block is still allocated; a stale one is refused unread.
    unsafe { mork_core_shutdown(core) }
}

fn pump(core: *mut MorkCore) -> MorkResult {
    // SAFETY: as `shutdown`.
    unsafe { mork_core_pump(core) }
}

#[test]
fn the_api_refuses_what_it_cannot_run_and_allows_one_core_at_a_time() {
    let _turn = one_core_at_a_time();
    let (first, second) = (Block::new(), Block::new());

    for (what, (result, core), expected) in [
        ("no block", init(null_mut(), 0, &config()), MorkResult::BadBlock),
        ("a block too small", init(first.0, 8, &config()), MorkResult::BadBlock),
        ("no config", init(first.0, first.1.size(), null()), MorkResult::BadArgument),
        (
            "another API version",
            init(first.0, first.1.size(), &MorkConfig { api_version: MORK_API_VERSION + 1, ..config() }),
            MorkResult::VersionMismatch,
        ),
    ] {
        assert_eq!(result, expected, "{what}");
        assert!(core.is_null(), "{what} leaves no handle");
    }

    let (result, live) = first.init();
    assert_eq!(result, MorkResult::Ok);
    let (result, other) = second.init();
    assert_eq!(result, MorkResult::AlreadyLive);
    assert!(other.is_null());
    // The live core was not disturbed by the refused init.
    assert_eq!(pump(live), MorkResult::Ok);
    // SAFETY: `live` is the live core.
    assert!(!unsafe { mork_core_view(live) }.is_null());

    assert_eq!(shutdown(live), MorkResult::Ok);
    // The block of the shut-down core is as good as freed: nothing may read it again.
    assert_eq!(pump(live), MorkResult::BadArgument, "a pump after shutdown is refused");
    // SAFETY: a refused handle is not dereferenced.
    assert!(unsafe { mork_core_view(live) }.is_null(), "so is the view");
    assert_eq!(shutdown(live), MorkResult::BadArgument, "and a second shutdown");
    let (result, next) = second.init();
    assert_eq!(result, MorkResult::Ok, "a shut-down core makes room for the next");
    // A stale handle's calls must not touch the core that took the slot.
    assert_eq!(shutdown(live), MorkResult::BadArgument);
    assert_eq!(first.init().0, MorkResult::AlreadyLive);
    assert_eq!(pump(null_mut()), MorkResult::BadArgument, "a null handle is refused");

    // The core answers its own thread only.
    let handle = next as usize;
    let from_elsewhere = std::thread::spawn(move || {
        let core = handle as *mut MorkCore;
        // SAFETY: the core is live, and the API refuses this thread before it reads the core.
        (pump(core), unsafe { mork_core_view(core) }.is_null(), shutdown(core))
    })
    .join()
    .expect("the thread ends");
    assert_eq!(from_elsewhere, (MorkResult::WrongThread, true, MorkResult::WrongThread));
    assert_eq!(shutdown(next), MorkResult::Ok);
}

/// Takes the process's one live core for a test, so tests that need one run one at a time.
fn one_core_at_a_time() -> std::sync::MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What a server's welcome needs to be, and nothing else: it greets one client and keeps it.
struct StubServer {
    address: CString,
    _runtime: Runtime,
}

impl StubServer {
    fn start() -> Self {
        let runtime = Builder::new_multi_thread().worker_threads(1).enable_all().build().expect("a runtime");
        let listener = {
            let _entered = runtime.enter();
            Listener::bind(([127, 0, 0, 1], 0).into(), None, Duration::from_secs(10)).expect("a port")
        };
        let address = CString::new(listener.local_addr().to_string()).expect("no NUL in an address");
        runtime.spawn(async move {
            let mut session = listener.accept().await.expect("a client").establish().await.expect("a session");
            session.receive_hello().await.expect("a hello");
            session.welcome(30, 0, 1, &announcement()).await.expect("a welcome");
            while session.next_message().await.is_ok() {}
        });
        Self { address, _runtime: runtime }
    }
}

/// A spec whose block `session_footprint` sizes.
const SPEC: MorkSessionSpec = MorkSessionSpec { resident_chunks: 4, spare_slots: 2 };

fn session_footprint(
    spec: Option<&MorkSessionSpec>,
    announcement: Option<&MorkAnnouncement>,
) -> Result<MorkFootprint, MorkResult> {
    let mut out = MorkFootprint { bytes: SENTINEL, alignment: SENTINEL };
    let spec = spec.map_or(null(), std::ptr::from_ref);
    let announcement = announcement.map_or(null(), std::ptr::from_ref);
    // SAFETY: the pointers are null or valid for reads, and `out` for a write.
    match unsafe { mork_core_session_footprint(spec, announcement, &raw mut out) } {
        MorkResult::Ok => Ok(out),
        refusal => {
            assert_eq!((out.bytes, out.alignment), (SENTINEL, SENTINEL), "a refusal writes nothing");
            Err(refusal)
        }
    }
}

#[test]
fn the_session_footprint_writes_on_success_only() {
    let announcement = announcement();
    let footprint = session_footprint(Some(&SPEC), Some(&announcement)).expect("the spec is accepted");
    assert!(footprint.bytes > 0 && footprint.alignment.is_power_of_two());
    assert_eq!(session_footprint(None, Some(&announcement)).err(), Some(MorkResult::BadArgument));
    assert_eq!(session_footprint(Some(&SPEC), None).err(), Some(MorkResult::BadArgument));
    let spec: *const MorkSessionSpec = &SPEC;
    // SAFETY: the inputs are valid, and null is allowed for the out-param.
    let no_out = unsafe { mork_core_session_footprint(spec, &raw const announcement, null_mut()) };
    assert_eq!(no_out, MorkResult::BadArgument);
    for refused in [
        MorkSessionSpec { resident_chunks: 0, ..SPEC },
        MorkSessionSpec { spare_slots: 0, ..SPEC },
        MorkSessionSpec { resident_chunks: u32::MAX, ..SPEC },
    ] {
        assert_eq!(session_footprint(Some(&refused), Some(&announcement)).err(), Some(MorkResult::BadArgument));
    }
}

/// A call of the session API from where it must be refused, as `(what, result)`.
fn session_calls(core: *mut MorkCore, block: *mut u8, len: usize) -> [(&'static str, MorkResult); 4] {
    let (spec, announcement) = (SPEC, announcement());
    let mut chunk = MorkChunk { version: 0, hash: 0, voxel_bytes: 0, voxels: null() };
    // SAFETY: the handle is refused or live; the pointers are valid or null as each call allows.
    unsafe {
        [
            ("begin", mork_core_session_begin(core, block.cast(), len, &raw const spec, &raw const announcement)),
            ("end", mork_core_session_end(core)),
            ("want", mork_core_want_chunk(core, 0, 0, 0)),
            ("chunk", mork_core_chunk(core, 0, 0, 0, &raw mut chunk)),
        ]
    }
}

#[test]
fn the_session_calls_refuse_a_null_handle_another_thread_and_the_wrong_state() {
    let _turn = one_core_at_a_time();
    let announcement = announcement();
    let session = Block::of(&session_footprint(Some(&SPEC), Some(&announcement)).expect("accepted"));
    let (block, len) = (session.0, session.1.size());

    for (call, result) in session_calls(null_mut(), block, len) {
        assert_eq!(result, MorkResult::BadArgument, "{call} with a null handle");
    }

    let core_block = Block::new();
    let (result, core) = core_block.init();
    assert_eq!(result, MorkResult::Ok);
    // No connection yet: nothing to hold a world of. Ending nothing is not a refusal.
    for (call, result) in session_calls(core, block, len) {
        let expected = if call == "end" { MorkResult::Ok } else { MorkResult::BadState };
        assert_eq!(result, expected, "{call} before connecting");
    }

    let handle = core as usize;
    let (block_address, len_copy) = (block as usize, len);
    let from_elsewhere =
        std::thread::spawn(move || session_calls(handle as *mut MorkCore, block_address as *mut u8, len_copy))
            .join()
            .expect("the thread ends");
    for (call, result) in from_elsewhere {
        assert_eq!(result, MorkResult::WrongThread, "{call} from another thread");
    }
    assert_eq!(shutdown(core), MorkResult::Ok);
}

#[test]
fn a_session_is_begun_held_and_ended_through_the_c_api() {
    let _turn = one_core_at_a_time();
    let server = StubServer::start();
    let announcement = announcement();
    let session = Block::of(&session_footprint(Some(&SPEC), Some(&announcement)).expect("accepted"));
    let core_block = Block::new();
    let (result, core) = core_block.init();
    assert_eq!(result, MorkResult::Ok);
    // SAFETY: a live handle, and a NUL-terminated address.
    assert_eq!(unsafe { mork_core_connect(core, server.address.as_ptr()) }, MorkResult::Ok);
    let view = || {
        assert_eq!(pump(core), MorkResult::Ok);
        // SAFETY: the live core's view, read at once.
        unsafe { &*mork_core_view(core) }
    };
    let until = |what: &str, done: &dyn Fn(&MorkView) -> bool| {
        let started = Instant::now();
        while !done(view()) {
            assert!(started.elapsed() < Duration::from_secs(20), "gave up waiting for {what}");
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    until("the welcome", &|view| view.state == MorkConnState::Connected);

    let begin = |block: *mut u8, len: usize, spec: &MorkSessionSpec| {
        // SAFETY: the handle is live; the block is valid for `len` bytes or null; the pointers are references.
        unsafe { mork_core_session_begin(core, block.cast(), len, spec, &raw const announcement) }
    };
    // A spec that cannot work is the caller's argument, not a bad block; a block that is not
    // as large as asked is the block.
    assert_eq!(
        begin(session.0, session.1.size(), &MorkSessionSpec { spare_slots: 0, ..SPEC }),
        MorkResult::BadArgument
    );
    let another_world = MorkAnnouncement { block_kinds: announcement.block_kinds + 1, ..announcement };
    // SAFETY: the handle is live; the block is valid for its size; the pointers are references.
    let sized_for_another =
        unsafe { mork_core_session_begin(core, session.0.cast(), session.1.size(), &SPEC, &raw const another_world) };
    assert_eq!(sized_for_another, MorkResult::BadArgument, "a session is the world the server announced");
    assert_eq!(begin(null_mut(), 0, &SPEC), MorkResult::BadBlock);
    assert_eq!(begin(session.0, 8, &SPEC), MorkResult::BadBlock);
    assert_eq!(view().session, MorkSessionState::Absent, "a refused begin starts nothing");

    assert_eq!(begin(session.0, session.1.size(), &SPEC), MorkResult::Ok);
    assert_eq!(view().session, MorkSessionState::Open);
    assert_eq!(begin(session.0, session.1.size(), &SPEC), MorkResult::BadState, "one session at a time");

    let want = |x, y, z| {
        // SAFETY: the handle is live.
        unsafe { mork_core_want_chunk(core, x, y, z) }
    };
    let chunk_at = |out: *mut MorkChunk| {
        // SAFETY: the handle is live, and `out` is null or valid for a write.
        unsafe { mork_core_chunk(core, 0, 0, 0, out) }
    };
    assert_eq!(want(0, 1 << 20, 0), MorkResult::BadArgument, "outside the world");
    assert_eq!(want(0, 0, 0), MorkResult::Ok);
    let mut chunk = MorkChunk { version: 7, hash: 7, voxel_bytes: 7, voxels: null() };
    assert_eq!(chunk_at(&raw mut chunk), MorkResult::NotHeld);
    assert_eq!((chunk.version, chunk.hash, chunk.voxel_bytes), (7, 7, 7), "a refusal writes nothing");
    assert_eq!(chunk_at(null_mut()), MorkResult::BadArgument);

    // Ending returns at once; the block is the client's when the view says so.
    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_session_end(core) }, MorkResult::Ok);
    assert_eq!(want(0, 0, 1), MorkResult::BadState, "nothing is wanted while ending");
    assert_eq!(chunk_at(&raw mut chunk), MorkResult::BadState);
    until("the block to come back", &|view| view.session == MorkSessionState::Absent);
    assert_eq!(begin(session.0, session.1.size(), &SPEC), MorkResult::Ok, "the block is reusable once Absent");
    assert_eq!(shutdown(core), MorkResult::Ok);
}

#[test]
fn connect_leaves_the_session_to_the_client() {
    let _turn = one_core_at_a_time();
    let server = StubServer::start();
    let announcement = announcement();
    let session = Block::of(&session_footprint(Some(&SPEC), Some(&announcement)).expect("accepted"));
    let core_block = Block::new();
    let (result, core) = core_block.init();
    assert_eq!(result, MorkResult::Ok);
    let connect = || {
        // SAFETY: a live handle, and a NUL-terminated address.
        unsafe { mork_core_connect(core, server.address.as_ptr()) }
    };
    let view = || {
        assert_eq!(pump(core), MorkResult::Ok);
        // SAFETY: the live core's view, read at once.
        unsafe { &*mork_core_view(core) }
    };
    let until = |what: &str, done: &dyn Fn(&MorkView) -> bool| {
        let started = Instant::now();
        while !done(view()) {
            assert!(started.elapsed() < Duration::from_secs(20), "gave up waiting for {what}");
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    assert_eq!(connect(), MorkResult::Ok);
    until("the welcome", &|view| view.state == MorkConnState::Connected);
    // SAFETY: the handle is live; the block is valid for its size; the pointers are references.
    let begun =
        unsafe { mork_core_session_begin(core, session.0.cast(), session.1.size(), &SPEC, &raw const announcement) };
    assert_eq!(begun, MorkResult::Ok);
    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_disconnect(core) }, MorkResult::Ok);
    until("the connection to close", &|view| view.state == MorkConnState::Closed);

    assert_eq!(connect(), MorkResult::BadState, "an open session is the client's to end");
    assert_eq!(view().session, MorkSessionState::Open, "a refused connect leaves the session alone");
    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_session_end(core) }, MorkResult::Ok);
    assert_eq!(connect(), MorkResult::BadState, "nor is an ending one connected over");
    until("the block to come back", &|view| view.session == MorkSessionState::Absent);
    assert_eq!(connect(), MorkResult::Ok, "connecting waits for the session to be gone, not for the world");
    assert_eq!(shutdown(core), MorkResult::Ok);
}

#[test]
fn the_footprint_tells_a_version_mismatch_from_a_bad_config() {
    assert!(footprint(&config()).is_ok());
    assert_eq!(footprint(&MorkConfig { api_version: 0, ..config() }).err(), Some(MorkResult::VersionMismatch));
    assert_eq!(footprint(&MorkConfig { net_threads: 0, ..config() }).err(), Some(MorkResult::BadArgument));
    let unnamed = MorkAnnouncement { block_kinds: 0, ..announcement() };
    assert_eq!(footprint(&MorkConfig { local: unnamed, ..config() }).err(), Some(MorkResult::BadArgument));
    // SAFETY: null is allowed for both.
    assert_eq!(unsafe { mork_core_footprint(null(), null_mut()) }, MorkResult::BadArgument);
}
