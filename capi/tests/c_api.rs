//! The C API's errors, called as C calls them. The API allows one live core per process, so
//! each test needs the process to itself: the suite's runner gives every test one
//! (`.config/nextest.toml`), and a run of this binary by itself needs `--test-threads 1`.

// The calls are the C API's, and C passes raw pointers.
#![allow(unsafe_code)]

mod common;

use std::alloc::{Layout, alloc_zeroed, dealloc};
use std::ffi::{CStr, CString, c_char, c_void};
use std::mem::MaybeUninit;
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mork_capi::actors::MORK_ACTOR_KIND_MIXED;
use mork_capi::cracks::{MORK_CRACKS_SHOWN, MorkCrack};
use mork_capi::lights::{MORK_LIGHT_SLOTS, MorkLightSlot, MorkLightSlots};
use mork_capi::plan::{MorkSessionLimits, MorkSessionPlan, MorkViewBound};
use mork_capi::profile::{MorkProfileCause, PROFILES};
use mork_capi::settings::{
    MORK_BUILD_ID_BYTES, MORK_CACHE_WHY_BYTES, MORK_CRACK_STAGES, MORK_UI_SCRIPT_BYTES, MorkSettings, MorkText,
    MorkUiSettings,
};
#[cfg(feature = "test-inputs")]
use mork_capi::state::CoreApi;
use mork_capi::state::{
    MORK_API_DIGEST, MORK_COLUMN_PLANTS, MORK_MAX_PITCH, MorkAim, MorkBuild, MorkChunk, MorkConfig, MorkConnState,
    MorkCore, MorkDecline, MorkFootprint, MorkPlantInstance, MorkResult, MorkSessionState, MorkTrustVerdict, MorkView,
    MorkWalkOutcome, MorkWalked,
};
use mork_capi::timings::{MORK_TIMINGS, MorkRecent, MorkRecentHeap, MorkTiming};
use mork_capi::walk_report::{MORK_BUILDS_REPORT_BYTES, MORK_WALK_REPORT_BYTES};
use mork_capi::{
    mork_core_actor_kinds, mork_core_actor_levels, mork_core_actor_mesh, mork_core_actor_shades, mork_core_actors_pump,
    mork_core_actors_view, mork_core_aim, mork_core_build_id, mork_core_builds_report, mork_core_cache_folder,
    mork_core_check_digest, mork_core_check_light, mork_core_choose_view, mork_core_chunk, mork_core_column_plants,
    mork_core_connect, mork_core_content, mork_core_content_footprint, mork_core_content_load,
    mork_core_content_release, mork_core_content_seed, mork_core_crowd_stand, mork_core_crowd_stand_counts,
    mork_core_decline_join, mork_core_decline_join_for_actors, mork_core_decline_join_for_view_distance,
    mork_core_disconnect, mork_core_footprint, mork_core_forget_server, mork_core_init, mork_core_join,
    mork_core_keep_view_settings, mork_core_known_servers, mork_core_light_slots, mork_core_light_slots_taken,
    mork_core_load_settings, mork_core_load_ui, mork_core_look_from, mork_core_player_folder, mork_core_pump,
    mork_core_send_input, mork_core_session_begin, mork_core_session_end, mork_core_session_plan,
    mork_core_show_cracks, mork_core_shutdown, mork_core_timing_line, mork_core_timing_summary, mork_core_trust,
    mork_core_unwant_chunk, mork_core_view, mork_core_view_settings_fault, mork_core_walk, mork_core_walk_report,
    mork_core_want_chunk, mork_position_moved, mork_position_to,
};
use mork_capi::{
    mork_core_frame_begin, mork_core_frame_resident, mork_core_prediction_counts_clear, mork_core_recent_frames,
    mork_core_recent_heap, mork_core_record_timing, mork_core_timings_clear, mork_core_write_profile,
};
use mork_core::actors::manifest::MANIFEST_FILE;
use mork_core::actors::position::MorkPosition;
use mork_core::actors::stamp::{STAMP_FILE, Stamp};
use mork_core::actors::table::{MorkActorMesh, MorkActorsView, MorkFirstPersonEye};
use mork_core::announcement::MorkAnnouncement;
use mork_core::content::{
    CacheNotes, ClientContent, ContentCache, ContentOrigin, Local, MorkProfiling, MorkPumpLimits, MorkSessionTuning,
    SharedContent,
};
use mork_core::folders;
use mork_core::identity::{BuildId, MorkContentIdentity};
use mork_core::metrics::MorkSummary;
use mork_core::movement::{ActorState, MOVEMENT_MODES, MorkModeAdmission, MorkMovementMode};
use mork_core::net::MorkFailure;
use mork_core::net::server::{Input, Listener, SessionEnd, Ticker, Welcome};
use mork_core::net::trust::{Credential, Fingerprint, KNOWN_SERVERS, PLAYER_KEY};
use mork_core::protocol::{ActorWire, ActorsHeader, ExactBody, Message};
use mork_core::publication::MOST_WHOLE_PATH_BYTES;
use mork_core::replica::{
    LightCheck, MorkLightCheck, MorkLightFrame, MorkLightSample, MorkViewDistance, MorkViewDistanceMetres,
};
use mork_core::session::MorkSessionSpec;
use mork_core::thread_cpu;
use mork_core::view_choice::{MorkViewSetting, VIEW_SETTINGS, ViewChoice};
use mork_core::world::ChunkPos;
use mork_core::world::cone::MorkBounds;
use mork_core::world::worldgen::MorkSteppedGround;
use mork_test_support::Scratch;
use mork_test_support::wall::HangGuard;
use tokio::runtime::{Builder, Runtime};

use crate::common::{CHECK_PIXELS, config, content_folder};

/// What an out-param holds before a call, to see whether the call wrote it.
const SENTINEL: usize = 0x05e4_71e1;

/// The text the core wrote into an array, NUL-terminated.
fn text_of(text: &[c_char]) -> String {
    assert!(text.contains(&0), "the core ends its text with a NUL inside the array");
    // SAFETY: NUL-terminated within the array, checked above.
    unsafe { CStr::from_ptr(text.as_ptr()) }.to_str().expect("the core writes UTF-8").to_string()
}

/// The actor slots the stub servers announce: more than any actor id the tests tell of.
const ANNOUNCED_ACTORS: u32 = 256;

/// What the test content announces: what this client is, and what the stub server says.
fn announcement() -> MorkAnnouncement {
    MorkAnnouncement::of_this_build(shared(), BuildId::UNSTAMPED).with_actors(ANNOUNCED_ACTORS)
}

/// A player of their own for a test that joins a server: a key, and the pins it is asked to
/// write, in a folder removed after the test.
struct Player {
    folder: Scratch,
    dir: CString,
}

impl Player {
    fn new() -> Self {
        let folder = Scratch::new("c_api-player");
        let dir = CString::new(folder.path().to_str().expect("a temporary folder's path is text")).expect("no NUL");
        Self { folder, dir }
    }
}

/// Has the core agree this test's digest, as a client does first: the calls that take or fill a
/// struct the header lays out and take no handle are refused until it has (`digest_gate.rs`).
fn agree() {
    assert_eq!(mork_core_check_digest(MORK_API_DIGEST), MorkResult::Ok, "the test's digest is the core's");
}

/// The test content's shared content, loaded once.
fn shared() -> &'static SharedContent {
    static SHARED: std::sync::OnceLock<SharedContent> = std::sync::OnceLock::new();
    SHARED.get_or_init(|| SharedContent::load(&content_folder()).expect("the test content's shared content loads"))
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

    fn init_as(&self, player: &Player) -> (MorkResult, *mut MorkCore) {
        init(self.0, self.1.size(), &MorkConfig { player_dir: player.dir.as_ptr(), ..config() })
    }
}

impl Drop for Block {
    fn drop(&mut self) {
        // SAFETY: allocated with this layout, and every core in it has been shut down.
        unsafe { dealloc(self.0, self.1) };
    }
}

fn footprint(config: &MorkConfig) -> Result<MorkFootprint, MorkResult> {
    agree();
    let mut footprint = MorkFootprint { bytes: SENTINEL, alignment: SENTINEL };
    // SAFETY: the config and the out-param are valid.
    match unsafe { mork_core_footprint(config, &raw mut footprint) } {
        MorkResult::Ok => Ok(footprint),
        error => {
            assert_eq!((footprint.bytes, footprint.alignment), (SENTINEL, SENTINEL), "an error writes nothing");
            Err(error)
        }
    }
}

/// `mork_core_init` with whatever the caller says: the handle comes back with the result.
fn init(block: *mut u8, len: usize, config: *const MorkConfig) -> (MorkResult, *mut MorkCore) {
    agree();
    let mut core = SENTINEL as *mut MorkCore;
    // SAFETY: the block, where there is one, is a live allocation of `len` bytes; the config is
    // valid or null, and a null `why` asks for no reason.
    let result = unsafe { mork_core_init(block.cast::<c_void>(), len, config, &raw mut core, null_mut(), 0) };
    if result != MorkResult::Ok {
        assert_eq!(core as usize, SENTINEL, "an error writes no handle");
        return (result, null_mut());
    }
    (result, core)
}

/// `mork_core_init` as `player`, and the reason it gives, into a buffer of stale bytes that only
/// what the core writes ends: its handle comes back with the result.
fn init_explained(block: &Block, player: &Player) -> (MorkResult, *mut MorkCore, String) {
    let config = MorkConfig { player_dir: player.dir.as_ptr(), ..config() };
    init_saying(block.0, block.1.size(), &raw const config)
}

/// `mork_core_init` with `config`, and the reason it gives, as `init_explained` has them.
fn init_saying(block: *mut u8, len: usize, config: *const MorkConfig) -> (MorkResult, *mut MorkCore, String) {
    agree();
    let mut core = SENTINEL as *mut MorkCore;
    let mut why = [b'?'.cast_signed(); 1024];
    why[1023] = 0;
    // SAFETY: the block is a live allocation of `len` bytes, the config is valid, and `why` holds the
    // bytes it is said to.
    let result =
        unsafe { mork_core_init(block.cast::<c_void>(), len, config, &raw mut core, why.as_mut_ptr(), why.len()) };
    if result != MorkResult::Ok {
        assert_eq!(core as usize, SENTINEL, "an error writes no handle");
        return (result, null_mut(), text_of(&why));
    }
    (result, core, text_of(&why))
}

fn shutdown(core: *mut MorkCore) -> MorkResult {
    // SAFETY: a handle from `init`, whose block is still allocated; a stale one is an error,
    // unread.
    unsafe { mork_core_shutdown(core) }
}

fn pump(core: *mut MorkCore) -> MorkResult {
    // SAFETY: as `shutdown`.
    unsafe { mork_core_pump(core) }
}

/// Loads the test content, without its actor kinds, into a block of its own, which `core` holds
/// until it releases it or is shut down: a core judges a server, and holds a session's world, by it.
fn hold_content(core: *mut MorkCore) -> Block {
    let identity = seed(core, &content_dir()).expect("the test content is seeded");
    load_identity(core, identity).expect("the seeded content loads")
}

/// Loads the content `identity` from `core`'s cache, as `hold_content` loads the test content, or
/// gives the result of the measure or the load that failed.
fn load_identity(core: *mut MorkCore, identity: MorkContentIdentity) -> Result<Block, MorkResult> {
    let content = content_dir();
    let (result, measured, _, _) = measure(core, identity, &content, null());
    if result != MorkResult::Ok {
        return Err(result);
    }
    let block = Block::of(&measured);
    // SAFETY: the handle is live, and the block valid for its whole size; it outlives the core's
    // hold on it, as the core is shut down before it is freed.
    let result = unsafe {
        mork_core_content_load(
            core,
            block.0.cast(),
            measured.bytes,
            identity,
            content.as_ptr(),
            null(),
            null_mut(),
            null_mut(),
            0,
        )
    };
    if result != MorkResult::Ok {
        return Err(result);
    }
    Ok(block)
}

/// `mork_core_content_seed` of the content in `content`: the identity it placed in `core`'s cache,
/// or the result and the reason it was not, into a buffer of stale bytes that only what the core
/// writes ends.
fn seed(core: *mut MorkCore, content: &CStr) -> Result<MorkContentIdentity, (MorkResult, String)> {
    let mut identity = MorkContentIdentity { structural: 0, full: 0 };
    let mut why = [b'?'.cast_signed(); MORK_CACHE_WHY_BYTES];
    // SAFETY: the handle is live, the string NUL-terminated, the out-params valid for writes.
    let result =
        unsafe { mork_core_content_seed(core, content.as_ptr(), &raw mut identity, why.as_mut_ptr(), why.len()) };
    match result {
        MorkResult::Ok => Ok(identity),
        error => {
            assert_eq!(identity, MorkContentIdentity { structural: 0, full: 0 }, "an error writes no identity");
            Err((error, text_of(&why)))
        }
    }
}

/// `mork_core_content_footprint` of `identity`, with the client's own files in `content` and the asset packs
/// unpacked into `assets`, or none for null: the result, the footprint, unwritten on an error, the decline and the
/// reason.
fn measure(
    core: *mut MorkCore,
    identity: MorkContentIdentity,
    content: &CStr,
    assets: *const c_char,
) -> (MorkResult, MorkFootprint, MorkDecline, String) {
    measure_within(core, identity, content, assets, u64::MAX)
}

/// `measure` for a client whose memory budget leaves the content `allowance_bytes`.
fn measure_within(
    core: *mut MorkCore,
    identity: MorkContentIdentity,
    content: &CStr,
    assets: *const c_char,
    allowance_bytes: u64,
) -> (MorkResult, MorkFootprint, MorkDecline, String) {
    let mut measured = MorkFootprint { bytes: SENTINEL, alignment: SENTINEL };
    let mut why = [b'?'.cast_signed(); MORK_CACHE_WHY_BYTES];
    let mut decline = MorkDecline::ServerFull;
    // SAFETY: the handle is live, the strings NUL-terminated or null, the out-params valid for writes.
    let result = unsafe {
        mork_core_content_footprint(
            core,
            identity,
            content.as_ptr(),
            assets,
            allowance_bytes,
            &raw mut measured,
            &raw mut decline,
            why.as_mut_ptr(),
            why.len(),
        )
    };
    (result, measured, decline, text_of(&why))
}

#[test]
fn the_api_gives_an_error_for_what_it_cannot_run_and_allows_one_core_at_a_time() {
    let (first, second) = (Block::new(), Block::new());

    for (what, (result, core), expected) in [
        ("no block", init(null_mut(), 0, &config()), MorkResult::BadBlock),
        ("a block too small", init(first.0, 8, &config()), MorkResult::BadBlock),
        ("no config", init(first.0, first.1.size(), null()), MorkResult::BadArgument),
    ] {
        assert_eq!(result, expected, "{what}");
        assert!(core.is_null(), "{what} leaves no handle");
    }

    let (result, live) = first.init();
    assert_eq!(result, MorkResult::Ok);
    let (result, other) = second.init();
    assert_eq!(result, MorkResult::AlreadyLive);
    assert!(other.is_null());
    // The live core was not disturbed by the init that failed.
    assert_eq!(pump(live), MorkResult::Ok);
    // SAFETY: `live` is the live core.
    assert!(!unsafe { mork_core_view(live) }.is_null());

    assert_eq!(shutdown(live), MorkResult::Ok);
    // The block of the shut-down core is as good as freed: nothing may read it again.
    assert_eq!(pump(live), MorkResult::BadArgument, "a pump after shutdown is an error");
    // SAFETY: a stale handle is not dereferenced.
    assert!(unsafe { mork_core_view(live) }.is_null(), "so is the view");
    assert_eq!(shutdown(live), MorkResult::BadArgument, "and a second shutdown");
    let (result, next) = second.init();
    assert_eq!(result, MorkResult::Ok, "a shut-down core makes room for the next");
    // A stale handle's calls must not touch the core that took the slot.
    assert_eq!(shutdown(live), MorkResult::BadArgument);
    assert_eq!(first.init().0, MorkResult::AlreadyLive);
    assert_eq!(pump(null_mut()), MorkResult::BadArgument, "a null handle is an error");

    // The core answers its own thread only.
    let handle = next as usize;
    let from_elsewhere = std::thread::spawn(move || {
        let core = handle as *mut MorkCore;
        // SAFETY: the core is live, and the API gives this thread an error before it reads the
        // core.
        (pump(core), unsafe { mork_core_view(core) }.is_null(), shutdown(core))
    })
    .join()
    .expect("the thread ends");
    assert_eq!(from_elsewhere, (MorkResult::WrongThread, true, MorkResult::WrongThread));
    assert_eq!(shutdown(next), MorkResult::Ok);
}

/// What a server's welcome needs to be, and nothing else: it greets one client at a time and keeps it, and
/// sends the test content to a client that asks for it. A test that wants more of it sends datagrams to the
/// client welcomed last and reads the inputs that client made.
struct StubServer {
    address: CString,
    key: Fingerprint,
    /// Sends datagrams to the client welcomed last.
    ticker: Arc<Mutex<Option<Ticker>>>,
    /// Each input the clients welcomed made, in order.
    inputs: Arc<Mutex<Vec<Input>>>,
    /// The detail of each decline a client told it of, in order.
    declined: Arc<Mutex<Vec<String>>>,
    /// Whether the server reads the inputs: while it does not, the link backs up to the client's queue.
    reading: tokio::sync::watch::Sender<bool>,
    _runtime: Runtime,
}

impl StubServer {
    fn start() -> Self {
        Self::serving(shared())
    }

    /// As `start`, announcing and sending `shared` rather than the test content.
    fn serving(shared: &'static SharedContent) -> Self {
        let runtime = Builder::new_multi_thread().worker_threads(1).enable_all().build().expect("a runtime");
        let credential = Credential::generate();
        let listener = {
            let _entered = runtime.enter();
            let content = mork_core::content::ServerContent::load(&content_folder()).expect("server content");
            Listener::bind(([127, 0, 0, 1], 0).into(), &credential, None, &content.config()).expect("a port")
        };
        let address = CString::new(listener.local_addr().to_string()).expect("no NUL in an address");
        let ticker = Arc::new(Mutex::new(None));
        let inputs = Arc::new(Mutex::new(Vec::new()));
        let (reading, read) = tokio::sync::watch::channel(true);
        let (told, heard) = (ticker.clone(), inputs.clone());
        let declined = Arc::new(Mutex::new(Vec::new()));
        let record = declined.clone();
        runtime.spawn(async move {
            loop {
                // A client that has yet to trust the server leaves before its control stream, and
                // comes back once it does.
                let mut session = loop {
                    if let Ok(session) = listener.accept().await.expect("a client").establish().await {
                        break session;
                    }
                };
                session.receive_hello().await.expect("a hello");
                let announced =
                    MorkAnnouncement::of_this_build(shared, BuildId::UNSTAMPED).with_actors(ANNOUNCED_ACTORS);
                session.announce(&announced).await.expect("an announcement");
                // Close the session on `Declined` or `Bye` so the client's close-wait completes.
                loop {
                    match session.next_message().await {
                        Ok(Message::ContentWant) => {
                            let payload = bytes::Bytes::from_static(shared.payload());
                            if session.send_shared_content(payload).await.is_err() {
                                break;
                            }
                        }
                        Ok(Message::Join) => {
                            let welcome = Welcome {
                                tick_hz: 30,
                                ramp_cap: 0,
                                tick: 0,
                                terrain_seed: 1,
                                actor: 0,
                                input_lead_ticks: 8,
                                stale_after_ticks: 8,
                                expiry_ticks: 48,
                                game_time_at_start_ms: 0,
                                admissions: [MorkModeAdmission::Admitted; MOVEMENT_MODES],
                            };
                            session.welcome(welcome).await.expect("a welcome");
                            *told.lock().expect("no test thread panics holding the lock") = Some(session.ticker());
                            let (mut inputs, heard) = (session.inputs(), heard.clone());
                            let mut gate = read.clone();
                            tokio::spawn(async move {
                                while gate.wait_for(|reading| *reading).await.is_ok()
                                    && let Ok(input) = inputs.next().await
                                {
                                    heard.lock().expect("no test thread panics holding the lock").push(input);
                                }
                            });
                            while let Ok(message) = session.next_message().await {
                                if matches!(message, Message::Bye) {
                                    session.end(SessionEnd::Clean);
                                    break;
                                }
                            }
                            break;
                        }
                        Ok(Message::Declined { reason, detail }) => {
                            let detail = detail.text().to_owned();
                            record.lock().expect("no test thread panics holding the lock").push(detail);
                            session.end(SessionEnd::Declined(reason));
                            break;
                        }
                        Ok(Message::Bye) => {
                            session.end(SessionEnd::Clean);
                            break;
                        }
                        _ => break,
                    }
                }
            }
        });
        Self { address, key: credential.fingerprint(), ticker, inputs, declined, reading, _runtime: runtime }
    }

    /// Reads the inputs again, or stops reading them.
    fn read_inputs(&self, reading: bool) {
        self.reading.send_replace(reading);
    }

    /// Sends the client welcomed last an actors frame of `header` and `actors`, as the server's tick would: with the
    /// exact base of the first actor, which is the client's own.
    fn send_actors(&self, header: ActorsHeader, actors: Vec<ActorWire>) {
        let header = ActorsHeader {
            exact: actors.first().map_or_else(ExactBody::default, |own| ExactBody::of(&own.state)),
            ..header
        };
        let datagram = bytes::Bytes::from(Message::Actors { header, actors, departures: Vec::new() }.encode());
        let ticker = self.ticker.lock().expect("no test thread panics holding the lock");
        assert!(ticker.as_ref().expect("a client welcomed").send(datagram), "the connection is up");
    }

    /// The sequence number and placement of each input the clients made, in order.
    fn inputs(&self) -> Vec<(u32, u32)> {
        self.heard().iter().map(|input| (input.seq, input.placement)).collect()
    }

    /// Each input the clients made, as the server read it.
    fn heard(&self) -> Vec<Input> {
        self.inputs.lock().expect("no test thread panics holding the lock").clone()
    }

    /// Connects `core` to the server, trusts the key it is asked about, which must be the server's,
    /// and waits for the welcome.
    fn join(&self, core: *mut MorkCore) {
        // SAFETY: a live handle, and a NUL-terminated address.
        assert_eq!(unsafe { mork_core_connect(core, self.address.as_ptr()) }, MorkResult::Ok);
        pump_until(core, "the question of trust", |view| view.state == MorkConnState::Trusting);
        // SAFETY: the live core's view, read at once.
        let trust = unsafe { &*mork_core_view(core) }.trust;
        assert_eq!((trust.verdict, text_of(&trust.offered)), (MorkTrustVerdict::Asked, self.key.to_string()));
        // SAFETY: a live handle.
        assert_eq!(unsafe { mork_core_trust(core, 1) }, MorkResult::Ok);
        // SAFETY: the live core's view, read at once.
        let answered = unsafe { &*mork_core_view(core) };
        assert_eq!(
            (answered.state, answered.trust.verdict),
            (MorkConnState::Connecting, MorkTrustVerdict::None),
            "the question answered is no longer asked"
        );
        pump_until(core, "the content stage", |view| view.state == MorkConnState::AwaitingContent);
        // SAFETY: the live core's view, read at once.
        assert_eq!(unsafe { &*mork_core_view(core) }.held_content_matches, 1, "the stub announces the test content");
        // SAFETY: a live handle.
        assert_eq!(unsafe { mork_core_join(core) }, MorkResult::Ok);
        pump_until(core, "the welcome", |view| view.state == MorkConnState::Connected);
        // SAFETY: the live core's view, read at once.
        assert_eq!(unsafe { &*mork_core_view(core) }.trust.verdict, MorkTrustVerdict::None, "nor once joined");
    }
}

/// The content stage is answered through the C API: a join only once the announced content is held,
/// a decline only with a code a decline has, and either only in `AwaitingContent`.
#[test]
fn the_content_stage_is_answered_with_a_join_or_a_decline_through_the_c_api() {
    let server = StubServer::start();
    let process_block = Block::new();
    let player = Player::new();
    let (result, core) = process_block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    let view = || {
        // SAFETY: the live core's view, read at once.
        unsafe { &*mork_core_view(core) }
    };
    let join = || {
        // SAFETY: a live handle.
        unsafe { mork_core_join(core) }
    };
    let decline = |code| {
        // SAFETY: a live handle.
        unsafe { mork_core_decline_join(core, code) }
    };
    assert_eq!(join(), MorkResult::BadState, "nothing is announced before a connect");
    assert_eq!(decline(MorkDecline::ContentUnusable as u32), MorkResult::BadState);

    let content = hold_content(core);
    // SAFETY: a live handle, and a NUL-terminated address.
    assert_eq!(unsafe { mork_core_connect(core, server.address.as_ptr()) }, MorkResult::Ok);
    pump_until(core, "the question of trust", |view| view.state == MorkConnState::Trusting);
    assert_eq!(join(), MorkResult::BadState, "the server's key is judged first");
    // SAFETY: a live handle.
    assert_eq!(unsafe { mork_core_trust(core, 1) }, MorkResult::Ok);
    pump_until(core, "the content stage", |view| view.state == MorkConnState::AwaitingContent);
    assert_eq!(view().held_content_matches, 1, "the client holds the content the stub announces");
    assert_eq!(view().announcement.content, announcement().content);

    for code in [3, 4, MorkDecline::NoViewDistanceFits as u32 + 1, u32::MAX] {
        assert_eq!(decline(code), MorkResult::BadArgument, "no decline has code {code}");
    }
    assert_eq!(view().state, MorkConnState::AwaitingContent, "an error changes nothing");
    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_content_release(core) }, MorkResult::Ok, "the stage leaves the content free");
    drop(content);
    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_pump(core) }, MorkResult::Ok);
    assert_eq!(view().held_content_matches, 0, "no content is held");
    assert_eq!(join(), MorkResult::BadState, "a join needs the announced content held");

    assert_eq!(decline(MorkDecline::ContentUnusable as u32), MorkResult::Ok);
    assert_eq!(decline(MorkDecline::ContentUnusable as u32), MorkResult::BadState, "a stage is answered once");
    pump_until(core, "the decline to be sent", |view| view.state == MorkConnState::Declined);
    assert_eq!(view().decline, MorkDecline::ContentUnusable);
    assert_eq!(join(), MorkResult::BadState);

    // A client whose machine holds no view distance offered declines for that, telling what bound it.
    let for_view = || {
        // SAFETY: a live handle.
        unsafe { mork_core_decline_join_for_view_distance(core) }
    };
    assert_eq!(for_view(), MorkResult::BadState, "a join already declined is answered");
    let _content = hold_content(core);
    // SAFETY: a live handle, and a NUL-terminated address.
    assert_eq!(unsafe { mork_core_connect(core, server.address.as_ptr()) }, MorkResult::Ok);
    // A plan asked before the server has announced itself tries no limit, so leaves no reason to decline for.
    let short = MorkSessionLimits { allowance_bytes: 1, ..LIMITS };
    assert_eq!(session_plan(core, Some(&tuning()), Some(&short)).err(), Some(MorkResult::BadState));
    pump_until(core, "the content stage", |view| view.state == MorkConnState::AwaitingContent);
    assert_eq!(for_view(), MorkResult::BadArgument, "no plan has found nothing");
    assert!(session_plan(core, Some(&tuning()), Some(&LIMITS)).is_ok());
    assert_eq!(for_view(), MorkResult::BadArgument, "a plan was found");
    assert_eq!(session_plan(core, Some(&tuning()), Some(&short)).err(), Some(MorkResult::NoRoom));
    assert_eq!(for_view(), MorkResult::Ok);
    pump_until(core, "the decline to be sent", |view| view.state == MorkConnState::Declined);
    assert_eq!(view().decline, MorkDecline::NoViewDistanceFits);
    let logged = view().decline_detail.text();
    assert!(logged.contains("past the allowance of 1"), "the detail names what bound it: {logged}");

    // The reason found is of the server that announced itself: the next announcement leaves none.
    // SAFETY: a live handle, and a NUL-terminated address.
    assert_eq!(unsafe { mork_core_connect(core, server.address.as_ptr()) }, MorkResult::Ok);
    pump_until(core, "the content stage", |view| view.state == MorkConnState::AwaitingContent);
    assert_eq!(for_view(), MorkResult::BadArgument, "nothing is found of this announcement");
    assert_eq!(shutdown(core), MorkResult::Ok);
}

/// Content of the announced identity is not enough to join on: it must be from the install's entry
/// or from this server's, never another server's, which vouched for nothing here.
#[test]
fn a_join_on_another_server_s_entry_of_the_announced_identity_is_bad_state() {
    let (vouching, other) = (StubServer::start(), StubServer::start());
    let cache = Scratch::new("c_api-servers-cache");
    let cache_dir = CString::new(cache.path().to_str().expect("a UTF-8 path")).expect("no NUL in a path");
    // The test content as the first server sent it, and no install entry: the core seeds none here.
    let mut notes = CacheNotes::default();
    ContentCache::new(cache.path(), 8)
        .place(ContentOrigin::Server(vouching.key), shared(), &mut notes)
        .expect("the entry is placed");
    let process_block = Block::new();
    let player = Player::new();
    let config = MorkConfig { cache_dir: cache_dir.as_ptr(), player_dir: player.dir.as_ptr(), ..config() };
    let (started, core) = init(process_block.0, process_block.1.size(), &raw const config);
    assert_eq!(started, MorkResult::Ok);
    let view = || {
        // SAFETY: the live core's view, read at once.
        unsafe { &*mork_core_view(core) }
    };
    let join = || {
        // SAFETY: a live handle.
        unsafe { mork_core_join(core) }
    };
    let reach_stage = |server: &StubServer| {
        // SAFETY: a live handle, and a NUL-terminated address.
        assert_eq!(unsafe { mork_core_connect(core, server.address.as_ptr()) }, MorkResult::Ok);
        pump_until(core, "the question of trust", |view| view.state == MorkConnState::Trusting);
        // SAFETY: a live handle.
        assert_eq!(unsafe { mork_core_trust(core, 1) }, MorkResult::Ok);
        pump_until(core, "the content stage", |view| view.state == MorkConnState::AwaitingContent);
    };
    let identity = announcement().content;
    assert!(load_identity(core, identity).is_err(), "no server's entry is reachable before a join reaches one");

    reach_stage(&vouching);
    let content = load_identity(core, identity).expect("the server's own entry loads at its stage");
    pump_until(core, "the view to see it", |view| view.held_content_matches == 1);
    // SAFETY: a live handle.
    assert_eq!(unsafe { mork_core_disconnect(core) }, MorkResult::Ok);
    pump_until(core, "the connection to close", |view| view.state == MorkConnState::Closed);

    // The other server's stage fetches its own entry, as the cache held none it may read.
    reach_stage(&other);
    assert_eq!(view().announcement.content, identity, "the other server announces the very identity held");
    assert_eq!(view().held_content_matches, 0, "but from the first server's entry");
    assert_eq!(join(), MorkResult::BadState);
    assert_eq!(view().state, MorkConnState::AwaitingContent, "an error changes nothing");
    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_content_release(core) }, MorkResult::Ok);
    drop(content);
    let content = load_identity(core, identity).expect("the other server's own entry loads");
    pump_until(core, "the view to see it", |view| view.held_content_matches == 1);
    assert_eq!(join(), MorkResult::Ok, "the server's own entry is joined on");
    pump_until(core, "the welcome", |view| view.state == MorkConnState::Connected);
    assert_eq!(shutdown(core), MorkResult::Ok);
    drop(content);
}

/// A content release waits only for a session: closing a connection that holds none leaves the
/// content free, and a session that is ending holds it until it is gone.
#[test]
fn a_release_is_refused_throughout_ending_and_not_while_closing_without_a_session() {
    let server = StubServer::start();
    let process_block = Block::new();
    let player = Player::new();
    let (result, core) = process_block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    let view = || {
        // SAFETY: the live core's view, read at once.
        unsafe { &*mork_core_view(core) }
    };
    let release = || {
        // SAFETY: the handle is live.
        unsafe { mork_core_content_release(core) }
    };
    let content = hold_content(core);
    server.join(core);
    let session = planned_block(core, &tuning());
    assert_eq!(begin(core, &session), MorkResult::Ok);

    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_session_end(core) }, MorkResult::Ok);
    let mut endings = 0;
    while view().session != MorkSessionState::Absent {
        assert_eq!(view().session, MorkSessionState::Ending);
        assert_eq!(release(), MorkResult::BadState, "the ending world still reads the content");
        endings += 1;
        assert!(endings < 20_000, "gave up waiting for the block to come back");
        assert_eq!(pump(core), MorkResult::Ok);
        std::thread::sleep(Duration::from_millis(1)); // wall: pace
    }
    assert!(endings >= 1, "the release was tried while the session was ending");

    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_disconnect(core) }, MorkResult::Ok);
    assert_eq!((view().state, view().session), (MorkConnState::Closing, MorkSessionState::Absent));
    assert_eq!(release(), MorkResult::Ok, "closing with no session holds no content");
    drop(content);
    pump_until(core, "the connection to close", |view| view.state == MorkConnState::Closed);
    assert_eq!(shutdown(core), MorkResult::Ok);
}

/// What is made from held content tells a load of it from the one before by its number, which a
/// load of the same content again does not share.
#[test]
fn each_content_load_is_numbered_apart_from_the_one_before() {
    let process_block = Block::new();
    let player = Player::new();
    let (result, core) = process_block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    let held = || {
        // SAFETY: the handle is live, and the content borrowed for the read alone.
        let content = unsafe { &*mork_core_content(core) };
        (content.identity, content.load)
    };
    let first_block = hold_content(core);
    let (identity, first) = held();
    assert_eq!(held().1, first, "the held content keeps its number");
    // SAFETY: the handle is live, and holds no session.
    assert_eq!(unsafe { mork_core_content_release(core) }, MorkResult::Ok);
    drop(first_block);
    let again_block = hold_content(core);
    assert_eq!(held().0, identity, "the same content");
    assert!(held().1 > first, "loaded again as load {} after {first}", held().1);
    assert_eq!(shutdown(core), MorkResult::Ok);
    drop(again_block);
}

/// What the tests' sessions are planned from: the test client's tuning, without actors.
fn tuning() -> MorkSessionTuning {
    let client = ClientContent::load(&content_folder()).expect("the test content loads");
    MorkSessionTuning { actors: 0, remote_actors: 0, ..client.world.tuning() }
}

/// Limits every offer fits, of a client that draws nothing, which a server seeing 0 m still serves.
const LIMITS: MorkSessionLimits = MorkSessionLimits {
    allowance_bytes: u64::MAX,
    client_bytes_per_page: 0,
    client_bytes_per_chunk: 0,
    client_bytes_per_actor: 0,
    client_bytes_of_kinds: 0,
    gpu_mesh_pages: u32::MAX,
    least_horizontal_m: 0,
};

fn session_plan(
    core: *mut MorkCore,
    tuning: Option<&MorkSessionTuning>,
    limits: Option<&MorkSessionLimits>,
) -> Result<MorkSessionPlan, MorkResult> {
    let unwritten = MorkFootprint { bytes: SENTINEL, alignment: SENTINEL };
    let mut out = MorkSessionPlan {
        spec: MorkSessionSpec {
            squares: 0,
            square_buildings: 0,
            square_doors: 0,
            resident_chunks: 0,
            spare_slots: 0,
            actors: 0,
            remote_actors: 0,
            columns: 0,
            mesh_pages: 0,
            predicted_builds: 0,
            predicted_slots: 0,
        },
        footprint: unwritten,
        actors_bytes: SENTINEL,
        actor_slots: 0,
        view: MorkViewDistanceMetres::default(),
        view_chunks: MorkViewDistance::cube(0),
        bound: MorkViewBound::Nothing,
    };
    let tuning = tuning.map_or(null(), std::ptr::from_ref);
    let limits = limits.map_or(null(), std::ptr::from_ref);
    // SAFETY: the handle is live or one the API gives an error for; the pointers are null or valid
    // for reads, and `out` for a write.
    match unsafe { mork_core_session_plan(core, tuning, limits, &raw mut out) } {
        MorkResult::Ok => Ok(out),
        error => {
            assert_eq!((out.footprint, out.actors_bytes), (unwritten, SENTINEL), "an error writes nothing");
            Err(error)
        }
    }
}

/// A block for the session of `tuning` planned for the server joined.
fn planned_block(core: *mut MorkCore, tuning: &MorkSessionTuning) -> Block {
    Block::of(&session_plan(core, Some(tuning), Some(&LIMITS)).expect("a session that fits").footprint)
}

/// Starts the session last planned in `block`.
fn begin(core: *mut MorkCore, block: &Block) -> MorkResult {
    // SAFETY: the handle is live, and the block valid for its size.
    unsafe { mork_core_session_begin(core, block.0.cast(), block.1.size()) }
}

#[test]
fn the_session_plan_writes_on_success_only() {
    let server = StubServer::start();
    let process_block = Block::new();
    let player = Player::new();
    let (result, core) = process_block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    let (tuning, limits) = (tuning(), LIMITS);
    let planned = || session_plan(core, Some(&tuning), Some(&limits));
    assert_eq!(
        planned().err(),
        Some(MorkResult::BadState),
        "a session's world reads the palette and worldgen from content not yet held"
    );
    let _content = hold_content(core);
    assert_eq!(planned().err(), Some(MorkResult::BadState), "no server has announced itself");
    server.join(core);
    let plan = planned().expect("a session that fits");
    assert!(plan.footprint.bytes > 0 && plan.footprint.alignment.is_power_of_two());
    assert_eq!(session_plan(core, None, Some(&limits)).err(), Some(MorkResult::BadArgument));
    assert_eq!(session_plan(core, Some(&tuning), None).err(), Some(MorkResult::BadArgument));
    assert_eq!(session_plan(null_mut(), Some(&tuning), Some(&limits)).err(), Some(MorkResult::BadArgument));
    // SAFETY: the inputs are valid, and null is allowed for the out-param.
    let no_out = unsafe { mork_core_session_plan(core, &raw const tuning, &raw const limits, null_mut()) };
    assert_eq!(no_out, MorkResult::BadArgument);
    let with_actors = MorkSessionTuning { actors: 8, ..tuning };
    assert_eq!(
        session_plan(core, Some(&with_actors), Some(&limits)).err(),
        Some(MorkResult::BadState),
        "an actor table is sized for kinds not held"
    );
    let block = Block::of(&plan.footprint);
    let short = MorkSessionLimits { allowance_bytes: 1, ..limits };
    assert_eq!(session_plan(core, Some(&tuning), Some(&short)).err(), Some(MorkResult::NoRoom));
    assert_eq!(begin(core, &block), MorkResult::BadState, "a plan that found nothing leaves none to begin");

    // A plan is of the server announced, so the next announcement leaves none, found or not.
    assert!(planned().is_ok());
    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_disconnect(core) }, MorkResult::Ok);
    pump_until(core, "the connection to close", |view| view.state == MorkConnState::Closed);
    // SAFETY: a live handle, and a NUL-terminated address.
    assert_eq!(unsafe { mork_core_connect(core, server.address.as_ptr()) }, MorkResult::Ok);
    pump_until(core, "the content stage", |view| view.state == MorkConnState::AwaitingContent);
    // SAFETY: a live handle.
    assert_eq!(unsafe { mork_core_join(core) }, MorkResult::Ok);
    pump_until(core, "the welcome", |view| view.state == MorkConnState::Connected);
    assert_eq!(begin(core, &block), MorkResult::BadState, "the plan was for the last announcement");
    assert_eq!(shutdown(core), MorkResult::Ok);
}

/// A call of the session API from where it must be an error, as `(what, result)`.
fn session_calls(core: *mut MorkCore, block: *mut u8, len: usize) -> [(&'static str, MorkResult); 7] {
    let mut chunk = MorkChunk { version: 0, hash: 0, voxels: null() };
    // SAFETY: the handle is live or one the API gives an error for; the pointers are valid or null
    // as each call allows.
    unsafe {
        [
            ("begin", mork_core_session_begin(core, block.cast(), len)),
            ("end", mork_core_session_end(core)),
            ("want", mork_core_want_chunk(core, 0, 0, 0)),
            ("unwant", mork_core_unwant_chunk(core, 0, 0, 0)),
            ("look", mork_core_look_from(core, 0, 0, 0)),
            ("choose", mork_core_choose_view(core, MorkViewSetting::Fog as u32, 0)),
            ("chunk", mork_core_chunk(core, 0, 0, 0, &raw mut chunk)),
        ]
    }
}

#[test]
fn the_session_calls_give_an_error_for_a_null_handle_another_thread_and_the_wrong_state() {
    let process_block = Block::new();
    let (result, core) = process_block.init();
    assert_eq!(result, MorkResult::Ok);
    let _content = hold_content(core);
    let session = Block::of(&MorkFootprint { bytes: 64, alignment: 64 });
    let (block, len) = (session.0, session.1.size());

    for (call, result) in session_calls(null_mut(), block, len) {
        assert_eq!(result, MorkResult::BadArgument, "{call} with a null handle");
    }

    // No connection yet: nothing to hold a world of. Ending nothing is not an error.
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
    let server = StubServer::start();
    let process_block = Block::new();
    let player = Player::new();
    let (result, core) = process_block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    let _content = hold_content(core);
    server.join(core);
    let view = || {
        assert_eq!(pump(core), MorkResult::Ok);
        // SAFETY: the live core's view, read at once.
        unsafe { &*mork_core_view(core) }
    };
    let until = |what: &str, done: &dyn Fn(&MorkView) -> bool| {
        let guard = HangGuard::start();
        while !done(view()) {
            guard.check(what);
            std::thread::sleep(Duration::from_millis(1)); // wall: pace
        }
    };

    let begin_in = |block: *mut u8, len: usize| {
        // SAFETY: the handle is live; the block is valid for `len` bytes or null.
        unsafe { mork_core_session_begin(core, block.cast(), len) }
    };
    let spare = Block::of(&MorkFootprint { bytes: 64, alignment: 64 });
    assert_eq!(begin_in(spare.0, spare.1.size()), MorkResult::BadState, "no session is planned yet");
    // The player's view distance until a session opens.
    let offers = config().view_offers;
    let default = ViewChoice::default_of(&offers).view_in(ViewChoice::default_of(&offers).distance);
    assert_eq!(view().view_distance_m, default);
    let plan = session_plan(core, Some(&tuning()), Some(&LIMITS)).expect("a session that fits");
    let session = Block::of(&plan.footprint);
    assert_eq!(view().view_distance_m, default, "a plan alone changes nothing in use");
    // A block that is not as large as planned is the block.
    assert_eq!(begin_in(null_mut(), 0), MorkResult::BadBlock);
    assert_eq!(begin_in(session.0, 8), MorkResult::BadBlock);
    assert_eq!(view().session, MorkSessionState::Absent, "a begin that failed starts nothing");

    assert_eq!(begin(core, &session), MorkResult::Ok);
    assert_eq!(view().session, MorkSessionState::Open);
    assert_eq!((view().view_distance_m, view().view_bound), (plan.view, MorkViewBound::Server));
    assert_eq!(begin(core, &session), MorkResult::BadState, "one session at a time");
    // SAFETY: the handle is live.
    let released = unsafe { mork_core_content_release(core) };
    assert_eq!(released, MorkResult::BadState, "a session without actors reads its world's palette from the content");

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
    let look = || {
        // SAFETY: the handle is live.
        unsafe { mork_core_look_from(core, 0, 0, 0) }
    };
    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_unwant_chunk(core, 0, 0, 1) }, MorkResult::Ok, "not wanted is let go already");
    assert_eq!(view().world.view_distance_chunks, 0, "it has not looked yet");
    assert_eq!(look(), MorkResult::Ok);
    let seen = view().view_chunks;
    assert_eq!(seen, plan.view_chunks);
    let reach = |chunks: u32| i32::try_from(chunks).expect("few");
    let around = ChunkPos::new(0, 0, 0).chunks_in_world_around(reach(seen.horizontal), reach(seen.vertical));
    assert_eq!(view().world.view_distance_chunks, around, "it looks as far as the view distance in use");
    let mut chunk = MorkChunk { version: 7, hash: 7, voxels: null() };
    assert_eq!(chunk_at(&raw mut chunk), MorkResult::NotHeld);
    assert_eq!((chunk.version, chunk.hash), (7, 7), "an error writes nothing");
    assert_eq!(chunk_at(null_mut()), MorkResult::BadArgument);

    // Ending returns at once; the block is the client's when the view says so.
    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_session_end(core) }, MorkResult::Ok);
    assert_eq!(want(0, 0, 1), MorkResult::BadState, "nothing is wanted while ending");
    assert_eq!(chunk_at(&raw mut chunk), MorkResult::BadState);
    until("the block to come back", &|view| view.session == MorkSessionState::Absent);
    assert_eq!(view().view_distance_m, plan.view, "the view distance in use stays after the session");
    assert_eq!(begin(core, &session), MorkResult::Ok, "the block is reusable once Absent");
    assert_eq!(shutdown(core), MorkResult::Ok);
}

/// The player's view settings file is read by init, which says of a damaged one why, and written by the keep: only
/// when the choice is not what it holds, and a write that fails is its own result with the file and the reason.
#[test]
fn the_view_settings_file_is_read_at_init_and_kept_through_the_c_api() {
    let server = StubServer::start();
    let player = Player::new();
    let file = player.folder.path().join(VIEW_SETTINGS);
    std::fs::write(&file, "nonsense\n").expect("written");
    let said = |why: &[c_char]| {
        // SAFETY: the core ends what it writes with a NUL inside the buffer.
        unsafe { CStr::from_ptr(why.as_ptr()) }.to_str().expect("text").to_owned()
    };
    let fault = |core| {
        let mut why = [c_char::from(1_i8); 512];
        // SAFETY: the buffer is as long as said.
        let result = unsafe { mork_core_view_settings_fault(core, why.as_mut_ptr(), why.len()) };
        (result, if result == MorkResult::Ok { said(&why) } else { String::new() })
    };
    let keep = |core| {
        let (mut wrote, mut why) = (7_u8, [c_char::from(1_i8); 512]);
        // SAFETY: both are valid for writes, `why` of the length said.
        let result = unsafe { mork_core_keep_view_settings(core, &raw mut wrote, why.as_mut_ptr(), why.len()) };
        (result, wrote, said(&why))
    };

    let process_block = Block::new();
    let (result, core) = process_block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    let (result, why) = fault(core);
    assert_eq!(result, MorkResult::Ok);
    assert!(why.starts_with(&format!("{}: ", file.display())), "{why}");
    assert_eq!(keep(core), (MorkResult::Ok, 1, String::new()), "a damaged file is replaced");
    assert_eq!(keep(core), (MorkResult::Ok, 0, String::new()));
    // SAFETY: the handle is live; a null pointer is an error.
    let no_wrote = unsafe { mork_core_keep_view_settings(core, null_mut(), null_mut(), 0) };
    assert_eq!(no_wrote, MorkResult::BadArgument);
    assert_eq!(keep(null_mut()), (MorkResult::BadArgument, 7, String::new()), "an error writes no `wrote`");
    assert_eq!(fault(null_mut()).0, MorkResult::BadArgument);
    assert_eq!(shutdown(core), MorkResult::Ok);

    // A choice kept: the offers' first view distance, which the next core shows before any session.
    let offers = config().view_offers;
    let nearest = offers.distances().next().expect("offered");
    let coarse = offers.coarse()[0];
    let text = format!(
        "view-distance-m {} {}\ncoarse {} {}\nfog-start {}\n",
        nearest.horizontal_m,
        nearest.vertical_m,
        coarse[0],
        coarse[1],
        offers.fog_starts()[0]
    );
    std::fs::write(&file, &text).expect("written");
    let process_block = Block::new();
    let (result, core) = process_block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    assert_eq!(fault(core), (MorkResult::Ok, String::new()));
    // SAFETY: the live core's view, read at once.
    let view = unsafe { &*mork_core_view(core) };
    assert_eq!((view.choices.distance, view.choices.coarse, view.choices.fog), (0, 0, 0));
    assert_eq!(view.view_distance_m.horizontal, nearest.horizontal_m);
    assert_eq!(view.choices.distance_count, offers.distance_count);
    assert_eq!(keep(core), (MorkResult::Ok, 0, String::new()));

    // In a session, a code no setting has and a place past a list are the caller's error.
    let _content = hold_content(core);
    server.join(core);
    let plan = session_plan(core, Some(&tuning()), Some(&LIMITS)).expect("a session that fits");
    let session = Block::of(&plan.footprint);
    assert_eq!(begin(core, &session), MorkResult::Ok);
    let choose = |setting, choice| {
        // SAFETY: the handle is live.
        unsafe { mork_core_choose_view(core, setting, choice) }
    };
    assert_eq!(choose(3, 0), MorkResult::BadArgument);
    assert_eq!(choose(MorkViewSetting::Fog as u32, offers.fog_count), MorkResult::BadArgument);
    assert_eq!(choose(MorkViewSetting::Fog as u32, 0), MorkResult::Ok);
    assert_eq!(shutdown(core), MorkResult::Ok);

    // A folder where the file belongs: it neither reads nor takes a rename.
    std::fs::remove_file(&file).expect("removed");
    std::fs::create_dir_all(file.join("in-the-way")).expect("made");
    let process_block = Block::new();
    let (result, core) = process_block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    assert_ne!(fault(core).1, "");
    let (result, wrote, why) = keep(core);
    assert_eq!((result, wrote), (MorkResult::ViewSettingsUnwritten, 7));
    assert!(why.starts_with(&format!("{}: ", file.display())), "{why}");
    assert_eq!(shutdown(core), MorkResult::Ok);
}

/// The view settings file's path is held whole or not at all: a player's folder too long for it stops the
/// start, saying so.
#[test]
fn a_player_folder_too_long_to_hold_the_view_settings_path_is_refused_at_init() {
    let folder = CString::new("a".repeat(MOST_WHOLE_PATH_BYTES)).expect("no NUL");
    let too_long = MorkConfig { player_dir: folder.as_ptr(), ..config() };
    let block = Block::of(&footprint(&too_long).expect("accepted"));
    let (result, core, why) = init_saying(block.0, block.1.size(), &raw const too_long);
    assert_eq!((result, core.is_null()), (MorkResult::BadArgument, true));
    assert!(why.contains("view settings file") && why.contains(&MOST_WHOLE_PATH_BYTES.to_string()), "{why}");
}

/// An actors frame's own word on the player's inputs is published with the own actor, and the frame of a new
/// placement bars input from its header until then, one event a pump: a pump may end just after a header. A frame
/// that lacks the own actor keeps the bar and publishes nothing, and a join afterwards starts afresh.
#[test]
fn a_new_placement_bars_input_from_its_header_until_its_own_actor_publishes_it_and_a_rejoin_starts_afresh() {
    let server = StubServer::start();
    let player = Player::new();
    let one_event =
        MorkConfig { player_dir: player.dir.as_ptr(), pump: MorkPumpLimits { events: 1, ..config().pump }, ..config() };
    let block = Block::of(&footprint(&one_event).expect("accepted"));
    let (result, core) = init(block.0, block.1.size(), &raw const one_event);
    assert_eq!(result, MorkResult::Ok);
    let _content = hold_content(core);
    server.join(core);

    let current = || {
        // SAFETY: the live core's view, read at once.
        unsafe { &*mork_core_view(core) }.player
    };
    let send = |tick| {
        let mut seq = 0;
        // SAFETY: the handle is live; the pointers are null or references.
        let sent =
            unsafe { mork_core_send_input(core, tick, 0, 0, 0, 0, 0, 0, 0, 0, null(), null(), null(), &raw mut seq) };
        (sent, seq)
    };
    let wire = |id, yaw, pitch| ActorWire {
        id,
        incarnation: 0,
        kind: 0,
        state: ActorState { yaw, pitch, ..ActorState::default() },
        last_deed: None,
        chasing: false,
        wielded: 0,
    };
    let header = |tick, placement, applied_seq| ActorsHeader {
        tick,
        applied_seq,
        applied_tick: tick,
        refused_seq: applied_seq / 2,
        placement,
        ..ActorsHeader::default()
    };

    // A frame of the placement the client is in: its word on the inputs comes with the own actor.
    server.send_actors(header(5, 0, 0), vec![wire(0, 100, 7)]);
    pump_until(core, "the first frame", |view| view.player.tick == 5);
    let first = current();
    assert_eq!((first.yaw, first.pitch, first.placement, first.resets, first.barred), (100, 7, 0, 0, 0));
    assert_eq!(send(6), (MorkResult::Ok, 1));
    let guard = HangGuard::start();
    while server.inputs().is_empty() {
        guard.check("the input to reach the server");
        std::thread::sleep(Duration::from_millis(1)); // wall: pace
    }
    assert_eq!(server.inputs(), [(1, 0)], "made for the placement the client was in");

    // The server faces the player in place: a newer placement, whose word on the inputs is not the old pose's.
    let turned = ActorsHeader { applied_tick: 9, refused_seq: 5, ..header(9, 1, 77) };
    server.send_actors(turned, vec![wire(3, 1, 1), wire(0, 40_000, -300)]);
    pump_until(core, "the new placement's header", |view| view.player.barred == 1);
    let barred = current();
    assert_eq!(
        (barred.tick, barred.applied_seq, barred.yaw, barred.placement, barred.resets),
        (5, 0, 100, 0, 0),
        "the last publication stands, inert, with no acknowledgement of the new placement"
    );
    assert_eq!(send(10), (MorkResult::BadState, 0), "an input is refused while barred");
    pump_until(core, "the own actor of the new placement", |view| {
        if view.player.resets == 0 {
            assert_eq!((view.player.tick, view.player.applied_seq), (5, 0), "nothing of the pair before both");
            assert_eq!(view.player.barred, 1);
        }
        view.player.resets == 1
    });
    let turned = current();
    assert_eq!((turned.tick, turned.applied_seq, turned.applied_tick, turned.refused_seq), (9, 77, 9, 5));
    assert_eq!((turned.yaw, turned.pitch, turned.placement, turned.resets, turned.barred), (40_000, -300, 1, 1, 0));
    assert_eq!(send(11), (MorkResult::Ok, 2), "the sequence goes on through the placement");
    let guard = HangGuard::start();
    while server.inputs().len() < 2 {
        guard.check("the second input to reach the server");
        std::thread::sleep(Duration::from_millis(1)); // wall: pace
    }
    assert_eq!(server.inputs(), [(1, 0), (2, 1)], "made for the new placement");

    // A frame of a newer placement that lacks the own actor keeps the bar and publishes nothing; the next frame's
    // own actor publishes it, once.
    server.send_actors(header(12, 2, 3), vec![wire(3, 2, 2)]);
    pump_until(core, "the header of a frame without the own actor", |view| view.player.barred == 1);
    server.send_actors(header(13, 2, 5), vec![wire(0, 10, 0)]);
    pump_until(core, "the own actor of the next frame", |view| {
        if view.player.resets == 1 {
            assert_eq!((view.player.tick, view.player.applied_seq, view.player.placement), (9, 77, 1));
        }
        view.player.resets == 2
    });
    let again = current();
    assert_eq!((again.tick, again.applied_seq, again.placement, again.barred, again.yaw), (13, 5, 2, 0, 10));

    // A join afterwards starts from nothing: no bar, no placement, no reset, and its inputs are made for the first.
    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_disconnect(core) }, MorkResult::Ok);
    pump_until(core, "the connection to close", |view| view.state == MorkConnState::Closed);
    // SAFETY: a live handle, and a NUL-terminated address.
    assert_eq!(unsafe { mork_core_connect(core, server.address.as_ptr()) }, MorkResult::Ok);
    pump_until(core, "the content stage", |view| view.state == MorkConnState::AwaitingContent);
    // SAFETY: a live handle.
    assert_eq!(unsafe { mork_core_join(core) }, MorkResult::Ok);
    pump_until(core, "the welcome", |view| view.state == MorkConnState::Connected);
    let rejoined = current();
    assert_eq!((rejoined.tick, rejoined.placement, rejoined.resets, rejoined.barred), (0, 0, 0, 0));
    assert_eq!(send(1), (MorkResult::Ok, 1), "its sequence starts afresh");
    let guard = HangGuard::start();
    while server.inputs().len() < 3 {
        guard.check("the rejoined input to reach the server");
        std::thread::sleep(Duration::from_millis(1)); // wall: pace
    }
    assert_eq!(server.inputs()[2], (1, 0), "made for the first placement of the new session");
    assert_eq!(shutdown(core), MorkResult::Ok);
}

/// Sends inputs of no use until the queue to a server that does not read stays full: how many it took. A refusal
/// is followed by a pause, so that the thread that empties the queue into the link has its turn: refusals alone,
/// however many, pass before it wakes on a loaded host.
fn send_until_the_queue_stays_full(core: *mut MorkCore) -> u32 {
    let (mut sent_count, mut refused_in_a_row) = (0u32, 0u32);
    while refused_in_a_row < 100 {
        assert!(sent_count < 5_000_000, "the link never backed up");
        let mut seq = 0;
        // SAFETY: the handle is live; the pointers are null or references.
        let sent =
            unsafe { mork_core_send_input(core, 1, 0, 0, 0, 0, 0, 0, 0, 0, null(), null(), null(), &raw mut seq) };
        if sent == MorkResult::QueueFull {
            refused_in_a_row += 1;
            std::thread::sleep(Duration::from_millis(1)); // wall: pace
        } else {
            assert_eq!(sent, MorkResult::Ok);
            (sent_count, refused_in_a_row) = (sent_count + 1, 0);
        }
    }
    sent_count
}

/// The walk is the core's: it stamps an input for the tick a round trip ahead of the clock it hears, once for each
/// clock, and sends it; a frame without an attempt, or an attempt that meets a full queue, sends nothing and spends
/// nothing but its own stamp, so that what the controls carried waits for the next input, whose facing and keys are
/// its own frame's.
#[test]
fn a_walk_is_stamped_by_the_core_once_for_each_clock_and_a_skipped_stamp_or_a_full_queue_sends_nothing() {
    let server = StubServer::start();
    let process_block = Block::new();
    let player = Player::new();
    let (result, core) = process_block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    let _content = hold_content(core);
    let current = || {
        // SAFETY: the live core's view, read at once.
        unsafe { &*mork_core_view(core) }
    };
    let untouched = MorkWalked { outcome: MorkWalkOutcome::Full, seq: 99, tick: 99 };
    let walk_with =
        |yaw: u16, jump: u8, hand: *const u8, build: *const MorkBuild, mode: *const u32, out: *mut MorkWalked| {
            // SAFETY: the handle is live; the pointers are null or references.
            unsafe { mork_core_walk(core, 127, 0, yaw, 0, jump, 0, 0, 0, hand, build, mode, out) }
        };
    let walk = |yaw: u16, hand: *const u8, build: *const MorkBuild| {
        let mut out = untouched;
        (walk_with(yaw, 0, hand, build, null(), &raw mut out), out)
    };
    let frame = |tick: u64| {
        let own = ActorWire::default();
        server.send_actors(ActorsHeader { tick, applied_tick: tick, ..ActorsHeader::default() }, vec![own]);
        pump_until(core, "the frame", |view| view.player.tick == tick && view.clock_tick >= tick);
    };
    let arrived = |count: usize| {
        let guard = HangGuard::start();
        while server.heard().len() < count {
            guard.check("the inputs to reach the server");
            std::thread::sleep(Duration::from_millis(1)); // wall: pace
        }
        server.heard()
    };

    assert_eq!(walk(0, null(), null()), (MorkResult::BadState, untouched), "no server to walk for");
    server.join(core);
    let session = planned_block(core, &tuning());
    assert_eq!(walk(0, null(), null()), (MorkResult::BadState, untouched), "the server has not said where it is");
    frame(5);
    let skipped = MorkWalked { outcome: MorkWalkOutcome::Skipped, seq: 0, tick: 0 };
    assert_eq!(walk(0, null(), null()), (MorkResult::Ok, skipped), "no world is held yet, and nothing is spent");
    let begun = begin(core, &session);
    assert_eq!(begun, MorkResult::Ok);

    let mut out = untouched;
    assert_eq!(walk_with(0, 2, null(), null(), null(), &raw mut out), MorkResult::BadArgument, "a jump is 1 or 0");
    assert_eq!(walk_with(0, 0, null(), null(), null(), null_mut()), MorkResult::BadArgument, "nowhere to write");
    let clock = current().clock_tick;
    let (result, first) = walk(100, null(), null());
    assert_eq!(result, MorkResult::Ok);
    assert_eq!((first.outcome, first.seq), (MorkWalkOutcome::Sent, 1), "the first attempt of the clock goes");
    assert!(
        first.tick > clock && first.tick <= clock + u64::from(current().input_lead_ticks),
        "a lead the server allows"
    );
    assert_eq!(pump(core), MorkResult::Ok);
    let seen = current();
    assert_eq!(first.tick, clock + u64::from(seen.prediction.lead_ticks), "the view says the lead");
    assert!(seen.prediction.rtt_ns > 0, "and the round trip it is from");
    assert_eq!(walk(100, null(), null()).1.outcome, MorkWalkOutcome::Skipped, "one attempt for a clock");

    // What the controls carry is the caller's to hold across a skipped stamp: nothing is sent for it, and the next input
    // that goes carries it whole with the facing of its own frame.
    let build = MorkBuild { at: [1, 2, 3], block: 0, place: 0, look: [0, -1, 0] };
    let hand = 2u8;
    assert_eq!(walk(1000, &raw const hand, &raw const build).1.outcome, MorkWalkOutcome::Skipped);
    // Advance each later frame to the last attempt's target tick so a shrinking round trip still
    // yields a strictly later stamp (`Schedule::claim`).
    frame(first.tick);
    let (result, second) = walk(2000, &raw const hand, &raw const build);
    assert_eq!((result, second.outcome, second.seq), (MorkResult::Ok, MorkWalkOutcome::Sent, 2));
    assert!(second.tick > first.tick, "a later tick");
    let heard = arrived(2);
    assert_eq!(heard.len(), 2, "the skipped frame sent nothing");
    assert_eq!((heard[0].tick, heard[0].input.yaw, heard[0].build, heard[0].hand), (first.tick, 100, None, None));
    assert_eq!(
        (heard[1].seq, heard[1].tick, heard[1].input.yaw, heard[1].hand),
        (2, second.tick, 2000, Some(2)),
        "the facing of the frame it goes in"
    );
    assert_eq!(heard[1].build, build.checked(), "the build as it was asked for, once");

    // A full queue: the server stops reading, the link backs up until the client's queue stays full, and the attempt
    // is spent on it. The client hears nothing while it is backed up, so the clock it walks at is heard first.
    frame(second.tick);
    server.read_inputs(false);
    let flooded = send_until_the_queue_stays_full(core);
    let (result, full) = walk(3000, &raw const hand, &raw const build);
    assert_eq!((result, full.outcome, full.seq), (MorkResult::Ok, MorkWalkOutcome::Full, 0));
    assert!(full.tick > second.tick, "the attempt was for a stamp");
    assert_eq!(walk(3000, null(), null()).1.outcome, MorkWalkOutcome::Skipped, "and is spent");
    server.read_inputs(true);
    let heard = arrived(2 + flooded as usize);
    assert!(heard.iter().all(|input| input.input.yaw != 3000), "nothing of the full frame was sent");
    frame(full.tick);
    let fly = MorkMovementMode::Fly as u32;
    let mut third = untouched;
    let result = walk_with(4000, 0, &raw const hand, &raw const build, &raw const fly, &raw mut third);
    assert_eq!((result, third.outcome, third.seq), (MorkResult::Ok, MorkWalkOutcome::Sent, 3 + flooded));
    let heard = arrived(3 + flooded as usize);
    let last = heard.last().expect("an input");
    assert_eq!((last.seq, last.input.yaw, last.hand, last.build), (3 + flooded, 4000, Some(2), build.checked()));
    assert_eq!(last.mode, Some(MorkMovementMode::Fly), "the mode is asked for");
    assert_eq!(pump(core), MorkResult::Ok);
    assert_eq!(current().player.mode, MorkMovementMode::Walk, "and is the server's to grant: the view shows no wish");
    assert_eq!(heard.iter().filter(|input| input.build.is_some()).count(), 2, "one input for each build asked for");

    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_session_end(core) }, MorkResult::Ok);
    pump_until(core, "the block to come back", |view| view.session == MorkSessionState::Absent);
    assert_eq!(shutdown(core), MorkResult::Ok);
}

/// Several actors frames queued before one pump coalesce to one replay from the newest frame, never an earlier one.
#[cfg(feature = "test-inputs")]
#[test]
fn many_actors_frames_in_one_pump_make_one_replay_from_the_newest() {
    let server = StubServer::start();
    let process_block = Block::new();
    let player = Player::new();
    let (result, core) = process_block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    let _content = hold_content(core);
    server.join(core);
    let session = planned_block(core, &tuning());
    assert_eq!(begin(core, &session), MorkResult::Ok);
    let current = || {
        // SAFETY: the live core's view, read at once.
        unsafe { &*mork_core_view(core) }
    };
    let pose = |z: f32, yaw: u16| ActorState {
        position: MorkPosition { chunk: [0, 0, 0], offset: [2.0, 4.0, z] },
        grounded: true,
        yaw,
        ..ActorState::default()
    };
    let send_frame = |tick: u64, state: ActorState| {
        let own = ActorWire { state, ..ActorWire::default() };
        server.send_actors(ActorsHeader { tick, applied_tick: tick, ..ActorsHeader::default() }, vec![own]);
    };

    // Seed the predictor with the first word.
    send_frame(5, pose(0.5, 10));
    pump_until(core, "the seed frame", |view| view.player.tick == 5);
    let before = current().prediction.counts;
    assert_eq!(before.seeds, 1, "first frame seeded prediction");

    // Queue four frames with distinct poses in order, waiting on the queue counter (no pump) after each so every
    // frame sits in Shared's event ring before the single pump below.
    let newest = pose(4.5, 400);
    let burst = [(6, pose(1.5, 100)), (7, pose(2.5, 200)), (8, pose(3.5, 300)), (9, newest)];
    for (tick, state) in burst {
        send_frame(tick, state);
        let guard = HangGuard::start();
        // SAFETY: `core` is live on this thread and only read for the test-hook counter.
        while unsafe { CoreApi::of(std::ptr::NonNull::new(core).expect("live core")) }.actors_queued_tick() < tick {
            guard.check("the frame to be queued in Shared");
            std::thread::sleep(Duration::from_millis(1)); // wall: pace
        }
    }

    assert_eq!(pump(core), MorkResult::Ok);
    let view = current();
    let replays = view.prediction.counts.eligible - before.eligible;
    assert_eq!(replays, 1, "four queued frames in one pump must coalesce to one replay, not {replays}");
    assert_eq!(view.player.tick, 9, "newest frame tick published");
    assert_eq!(view.player.position, newest.position, "newest frame pose shown");
    assert_eq!(view.player.told_position, newest.position, "newest frame pose told");
    assert_eq!(view.player.yaw, newest.yaw, "newest frame yaw published");

    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_session_end(core) }, MorkResult::Ok);
    pump_until(core, "the block to come back", |view| view.session == MorkSessionState::Absent);
    assert_eq!(shutdown(core), MorkResult::Ok);
}

/// Ending a world session while staying connected drops the world-dependent ring and sequence high-water so inputs
/// sent before opening another world session never leave a false hole or stale pending count.
#[test]
fn ending_a_world_session_clears_the_ring_so_a_later_world_starts_without_a_hole() {
    let server = StubServer::start();
    let process_block = Block::new();
    let player = Player::new();
    let (result, core) = process_block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    let _content = hold_content(core);
    server.join(core);
    let session = planned_block(core, &tuning());
    let current = || {
        // SAFETY: the live core's view, read at once.
        unsafe { &*mork_core_view(core) }
    };
    let send = |tick: u64| {
        let mut seq = 0;
        // SAFETY: the handle is live; the pointers are null or references.
        let sent =
            unsafe { mork_core_send_input(core, tick, 0, 0, 0, 0, 0, 0, 0, 0, null(), null(), null(), &raw mut seq) };
        (sent, seq)
    };

    assert_eq!(begin(core, &session), MorkResult::Ok);
    assert_eq!(send(1), (MorkResult::Ok, 1));
    assert_eq!(send(2), (MorkResult::Ok, 2));
    assert_eq!(pump(core), MorkResult::Ok);
    assert_eq!(current().prediction.pending, 2, "two inputs recorded in the first world session");

    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_session_end(core) }, MorkResult::Ok);
    pump_until(core, "the block to come back", |view| view.session == MorkSessionState::Absent);
    assert_eq!(current().prediction.pending, 0, "ending the world session clears the ring");

    // An input sent without a world is not recorded; opening a new world session afterwards starts clean.
    assert_eq!(send(3), (MorkResult::Ok, 3));
    assert_eq!(pump(core), MorkResult::Ok);
    assert_eq!(current().prediction.pending, 0);

    assert_eq!(begin(core, &session), MorkResult::Ok);
    assert_eq!(send(4), (MorkResult::Ok, 4));
    assert_eq!(pump(core), MorkResult::Ok);
    let prediction = current().prediction;
    assert_eq!(prediction.pending, 1, "new world session records its first input cleanly");
    assert_eq!((prediction.counts.holes, prediction.counts.fenced), (0, 0), "no false hole across the worldless gap");

    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_session_end(core) }, MorkResult::Ok);
    pump_until(core, "the block to come back", |view| view.session == MorkSessionState::Absent);
    assert_eq!(shutdown(core), MorkResult::Ok);
}

/// A list of cracks past the most shown, or with a stage that is none, is refused before the world is
/// asked for: a list within both bounds gets `BadState` here, where none is held.
#[test]
fn cracks_past_the_most_shown_or_of_no_stage_are_refused() {
    let process_block = Block::new();
    let player = Player::new();
    let (result, core) = process_block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    let crack = |stage| MorkCrack { voxel: [0; 3], stage };
    let show = |cracks: &[MorkCrack]| {
        let count = u32::try_from(cracks.len()).expect("a short list");
        // SAFETY: the handle is live, and `cracks` holds `count`.
        unsafe { mork_core_show_cracks(core, cracks.as_ptr(), count) }
    };
    let last = u8::try_from(MORK_CRACK_STAGES).expect("a stage is a byte");
    assert_eq!(show(&[crack(1), crack(last)]), MorkResult::BadState, "no session");
    assert_eq!(show(&[crack(1), crack(0)]), MorkResult::BadArgument, "no stage 0");
    assert_eq!(show(&[crack(last + 1)]), MorkResult::BadArgument, "a stage past the last");
    assert_eq!(show(&[crack(1); MORK_CRACKS_SHOWN]), MorkResult::BadState, "the most shown");
    assert_eq!(show(&[crack(1); MORK_CRACKS_SHOWN + 1]), MorkResult::BadArgument, "one more");
    assert_eq!(shutdown(core), MorkResult::Ok);
}

/// What `mork_core_light_slots` writes, or its error, for which it writes nothing.
fn light_slots(core: *mut MorkCore) -> Result<MorkLightSlots, MorkResult> {
    let unwritten = MorkLightSlots {
        slots: [MorkLightSlot {
            actor: 7,
            incarnation: 7,
            level: 7,
            colour: [7.0; 3],
            corner: [7; 3],
            bytes: null(),
            merges: 7,
        }; MORK_LIGHT_SLOTS as usize],
        live: 7,
        changed: 7,
        sequence: 7,
    };
    let mut out = unwritten;
    // SAFETY: the handle is live or one the API gives an error for, and `out` is valid for a write.
    match unsafe { mork_core_light_slots(core, &raw mut out) } {
        MorkResult::Ok => Ok(out),
        error => {
            assert_eq!(out, unwritten, "an error writes nothing");
            Err(error)
        }
    }
}

/// Checks `mork_core_actor_shades` argument validation and empty-session behaviour on a live `core`.
fn assert_actor_shades_contract(core: *mut MorkCore) {
    let camera = MorkPosition { chunk: [0; 3], offset: [0.0; 3] };
    let bounds = [MorkBounds { low: [1.0; 3], high: [2.0; 3] }];
    let endless = [MorkBounds { low: [1.0; 3], high: [f32::INFINITY; 3] }];
    let submitted = [1_u32];
    let mut words = [0_u32; 16];
    let shades = |core,
                  camera: *const MorkPosition,
                  boxes: *const MorkBounds,
                  sub: *const u32,
                  rows,
                  buf: *mut u32,
                  cap,
                  used: *mut u32,
                  walked: *mut u32| {
        // SAFETY: the handle is live or null; pointers are null or hold their declared counts.
        unsafe { mork_core_actor_shades(core, camera, boxes, sub, rows, buf, cap, used, walked) }
    };
    let (mut used, mut walked) = (u32::MAX, u32::MAX);
    assert_eq!(
        shades(
            core,
            &raw const camera,
            bounds.as_ptr(),
            submitted.as_ptr(),
            1,
            words.as_mut_ptr(),
            16,
            &raw mut used,
            &raw mut walked
        ),
        MorkResult::Ok
    );
    assert_eq!((used, walked), (0, 0), "no actors table and no beams");
    (used, walked) = (u32::MAX, u32::MAX);
    assert_eq!(
        shades(core, &raw const camera, null(), null(), 0, null_mut(), 0, &raw mut used, &raw mut walked),
        MorkResult::Ok,
        "nothing asked"
    );
    assert_eq!((used, walked), (0, 0));
    let (mut su, mut sw) = (0x5e5e_u32, 0x7a7a_u32);
    let cases: [(&str, *mut MorkCore, *const MorkPosition, *const MorkBounds, *const u32, *mut u32); 6] = [
        ("null core", null_mut(), &raw const camera, bounds.as_ptr(), submitted.as_ptr(), words.as_mut_ptr()),
        ("null camera", core, null(), bounds.as_ptr(), submitted.as_ptr(), words.as_mut_ptr()),
        ("null boxes", core, &raw const camera, null(), submitted.as_ptr(), words.as_mut_ptr()),
        ("null submitted", core, &raw const camera, bounds.as_ptr(), null(), words.as_mut_ptr()),
        ("null words", core, &raw const camera, bounds.as_ptr(), submitted.as_ptr(), null_mut()),
        ("non-finite bounds", core, &raw const camera, endless.as_ptr(), submitted.as_ptr(), words.as_mut_ptr()),
    ];
    for (why, handle, cam, bx, sub, buf) in cases {
        assert_eq!(
            shades(handle, cam, bx, sub, 1, buf, 16, &raw mut su, &raw mut sw),
            MorkResult::BadArgument,
            "{why}"
        );
        assert_eq!((su, sw), (0x5e5e, 0x7a7a), "{why} leaves out-params untouched");
    }
    assert_eq!(
        shades(
            core,
            &raw const camera,
            bounds.as_ptr(),
            submitted.as_ptr(),
            1,
            words.as_mut_ptr(),
            16,
            null_mut(),
            &raw mut sw
        ),
        MorkResult::BadArgument,
        "null out_used"
    );
    assert_eq!(
        shades(
            core,
            &raw const camera,
            bounds.as_ptr(),
            submitted.as_ptr(),
            1,
            words.as_mut_ptr(),
            16,
            &raw mut su,
            null_mut()
        ),
        MorkResult::BadArgument,
        "null out_walked"
    );
}

/// The light slots cross whole, and only while a session's world is held; a session no server has
/// told of an actor holds none, and acknowledges no change it has not made. The slots filled from a
/// server's actors are read back by the night scenarios (server/tests/night.rs).
#[test]
fn the_light_slots_are_read_and_taken_through_the_c_api_within_their_bounds() {
    let server = StubServer::start();
    let process_block = Block::new();
    let player = Player::new();
    let (result, core) = process_block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    let _content = hold_content(core);
    let taken = |through| {
        // SAFETY: the handle is live or null.
        unsafe { mork_core_light_slots_taken(core, through) }
    };
    assert_eq!(light_slots(null_mut()), Err(MorkResult::BadArgument), "no core");
    assert_eq!(light_slots(core), Err(MorkResult::BadState), "no session");
    assert_eq!(taken(0), MorkResult::BadState);
    server.join(core);
    let session = planned_block(core, &tuning());
    assert_eq!(begin(core, &session), MorkResult::Ok);
    // SAFETY: the handle is live, and a null `out` is refused before it is written.
    assert_eq!(unsafe { mork_core_light_slots(core, null_mut()) }, MorkResult::BadArgument);

    let slots = light_slots(core).expect("a session's world is held");
    assert_eq!((slots.live, slots.changed, slots.sequence), (0, 0, 0), "no actor told of");
    for slot in &slots.slots {
        assert_eq!((slot.level, slot.bytes), (0, null()), "a slot that holds no light is empty");
    }
    assert!(MORK_LIGHT_SLOTS as usize <= u64::BITS as usize, "a slot is a bit of the masks");
    assert_eq!(taken(1), MorkResult::BadArgument, "a change not made");
    assert_eq!(taken(0), MorkResult::Ok);
    assert_actor_shades_contract(core);

    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_session_end(core) }, MorkResult::Ok);
    let camera = MorkPosition { chunk: [0; 3], offset: [0.0; 3] };
    let bounds = [MorkBounds { low: [1.0; 3], high: [2.0; 3] }];
    let submitted = [1_u32];
    let mut words = [0_u32; 16];
    let (mut used, mut walked) = (u32::MAX, u32::MAX);
    // SAFETY: the handle is live and pointers hold their declared counts.
    let ending_shades = unsafe {
        mork_core_actor_shades(
            core,
            &raw const camera,
            bounds.as_ptr(),
            submitted.as_ptr(),
            1,
            words.as_mut_ptr(),
            16,
            &raw mut used,
            &raw mut walked,
        )
    };
    assert_eq!(ending_shades, MorkResult::Ok, "ending");
    assert_eq!((used, walked), (0, 0), "holds no beam while ending");
    assert_eq!(light_slots(core), Err(MorkResult::BadState), "a session ending holds no slots");
    assert_eq!(taken(0), MorkResult::BadState);
    assert_eq!(shutdown(core), MorkResult::Ok);
}

/// A frame of actors names each actor once and the light slots count them down, so a pump that ends inside a
/// frame — between the own actor (whose pose `show_own_word` shows at the end of the pump) and another actor —
/// still keeps every actor's light lit. Taking one event a pump cuts the stream after every event in the frame.
#[test]
fn a_pump_that_ends_inside_a_frame_keeps_every_actors_light_lit() {
    let server = StubServer::start();
    let player = Player::new();
    let one_event =
        MorkConfig { player_dir: player.dir.as_ptr(), pump: MorkPumpLimits { events: 1, ..config().pump }, ..config() };
    let process_block = Block::of(&footprint(&one_event).expect("accepted"));
    let (result, core) = init(process_block.0, process_block.1.size(), &raw const one_event);
    assert_eq!(result, MorkResult::Ok);
    let _content = hold_content(core);
    server.join(core);
    let session = planned_block(core, &tuning());
    assert_eq!(begin(core, &session), MorkResult::Ok);

    let items = shared().items();
    let wielded = items.spawn_kit().items()[0];
    assert!(items.wielded_light(wielded).is_some(), "the test set's first spawn-kit item gives light");
    let wire = |id, chunk_x, z| ActorWire {
        id,
        incarnation: 0,
        kind: 0,
        state: ActorState {
            position: MorkPosition { chunk: [chunk_x, 0, 0], offset: [2.0, 4.0, z] },
            grounded: true,
            ..ActorState::default()
        },
        last_deed: None,
        chasing: false,
        wielded,
    };
    let lit = || {
        let slots = light_slots(core).expect("a session's world is held");
        let live = |at: &usize| slots.live & 1 << at != 0;
        let mut told: Vec<u32> = (0..slots.slots.len()).filter(live).map(|at| slots.slots[at].actor).collect();
        told.sort_unstable();
        told
    };
    let header = |tick| ActorsHeader { tick, applied_tick: tick, ..ActorsHeader::default() };

    // First frame puts `other` before `own` so both actors publish their lights even if an extra own-light call
    // were to exhaust the frame count on `own`.
    let ids = [0u32, 1];
    server.send_actors(header(1), vec![wire(1, 3, 2.0), wire(0, 0, 2.0)]);
    let guard = HangGuard::start();
    while lit() != ids {
        assert_eq!(pump(core), MorkResult::Ok);
        guard.check("both actors' lights to be published");
        std::thread::sleep(Duration::from_millis(1)); // wall: pace
    }

    // Subsequent frames put `own` before `other`: with one event a pump, the pump taking `own` ends inside the
    // frame and runs `show_own_word` before `other` arrives. Neither light may go out on any pump.
    for tick in 2u16..=12 {
        let z = 2.0 + f32::from(tick) * 0.05;
        let tick = u64::from(tick);
        server.send_actors(header(tick), vec![wire(0, 0, z), wire(1, 3, 2.0)]);
        let guard = HangGuard::start();
        loop {
            assert_eq!(pump(core), MorkResult::Ok);
            assert_eq!(lit(), ids, "a light went out inside frame {tick}");
            // SAFETY: the live core's view, read at once.
            if unsafe { &*mork_core_view(core) }.player.tick >= tick {
                break;
            }
            guard.check("the frame's own actor to be pumped");
            std::thread::sleep(Duration::from_millis(1)); // wall: pace
        }
        // Drain the remaining event (`other`) and give workers pumps to publish any relight.
        for _ in 0..8 {
            assert_eq!(pump(core), MorkResult::Ok);
            assert_eq!(lit(), ids, "a light went out after frame {tick}");
            std::thread::sleep(Duration::from_millis(1)); // wall: pace
        }
    }

    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_session_end(core) }, MorkResult::Ok);
    pump_until(core, "the block to come back", |view| view.session == MorkSessionState::Absent);
    assert_eq!(shutdown(core), MorkResult::Ok);
}

/// What `mork_core_check_light` writes, or its error, for which it writes nothing.
fn check_light(
    core: *mut MorkCore,
    frame: Option<&MorkLightFrame>,
    samples: *const MorkLightSample,
    count: u32,
) -> Result<MorkLightCheck, MorkResult> {
    let unwritten = MorkLightCheck { settled: 7, judged: 7, worst: 7.0, ..MorkLightCheck::default() };
    let mut out = unwritten;
    let frame = frame.map_or(null(), std::ptr::from_ref);
    // SAFETY: the handle is live or one the API gives an error for, the frame a reference or null,
    // `samples` valid for `count` or null, and `out` valid for a write.
    match unsafe { mork_core_check_light(core, frame, samples, count, &raw mut out) } {
        MorkResult::Ok => Ok(out),
        error => {
            assert_eq!(out, unwritten, "an error writes nothing");
            Err(error)
        }
    }
}

/// The never-darker check judges only what the core was started to check and only while a
/// connected session's world is held, refusing what is no pixel of a picture; its judging
/// (core/src/replica/check.rs) is the replica's tests', and every shot's in the shot suite.
#[test]
fn the_check_takes_a_pictures_pixels_through_the_c_api_within_its_bounds() {
    let server = StubServer::start();
    let process_block = Block::new();
    let player = Player::new();
    let (result, core) = process_block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    let _content = hold_content(core);
    let pixel = MorkLightSample { brightness: 1.0, seen: [0.0, 0.0, 1.0], ..MorkLightSample::default() };
    let pixels = [pixel; CHECK_PIXELS as usize + 1];
    let frame = MorkLightFrame::default();
    assert_eq!(check_light(null_mut(), Some(&frame), pixels.as_ptr(), 1), Err(MorkResult::BadArgument), "no core");
    assert_eq!(check_light(core, Some(&frame), pixels.as_ptr(), 1), Err(MorkResult::BadState), "no session");
    server.join(core);
    let session = planned_block(core, &tuning());
    assert_eq!(begin(core, &session), MorkResult::Ok);
    assert_eq!(pump(core), MorkResult::Ok);

    assert_eq!(check_light(core, None, pixels.as_ptr(), 1), Err(MorkResult::BadArgument), "no frame");
    assert_eq!(check_light(core, Some(&frame), null(), 1), Err(MorkResult::BadArgument), "no pixels");
    // SAFETY: the handle is live, and a null `out` is refused before it is written.
    let no_out = unsafe { mork_core_check_light(core, &raw const frame, pixels.as_ptr(), 1, null_mut()) };
    assert_eq!(no_out, MorkResult::BadArgument);
    let past = check_light(core, Some(&frame), pixels.as_ptr(), CHECK_PIXELS + 1);
    assert_eq!(past, Err(MorkResult::BadArgument), "more pixels than it was started for");
    let unreadable = |sample: MorkLightSample| check_light(core, Some(&frame), &raw const sample, 1);
    assert_eq!(unreadable(MorkLightSample { brightness: -0.1, ..pixel }), Err(MorkResult::BadArgument));
    assert_eq!(unreadable(MorkLightSample { seen: [f32::NAN, 0.0, 0.0], ..pixel }), Err(MorkResult::BadArgument));
    let far = MorkLightSample { seen: [0.0, 0.0, f32::from(u16::MAX)], ..pixel };
    assert_eq!(unreadable(far), Err(MorkResult::BadArgument), "past the view distance");

    // SAFETY: the handle is live; the view is valid until the next pump.
    let view = unsafe { &*mork_core_view(core) };
    let drawn = MorkLightFrame { settle_epoch: view.settle_epoch, clock_tick: view.clock_tick, ..frame };
    let none = check_light(core, Some(&drawn), null(), 0).expect("no pixels is a picture of none");
    assert_eq!((none.settled, none.judged), (view.settled, 0));
    let moved = MorkLightFrame { settle_epoch: view.settle_epoch + 1, ..drawn };
    assert_eq!(check_light(core, Some(&moved), pixels.as_ptr(), 1).map(|out| out.settled), Ok(0), "another epoch");

    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_session_end(core) }, MorkResult::Ok);
    assert_eq!(check_light(core, Some(&drawn), pixels.as_ptr(), 1), Err(MorkResult::BadState));
    assert_eq!(shutdown(core), MorkResult::Ok);
    let unchecked = MorkConfig { player_dir: player.dir.as_ptr(), check_pixels: 0, ..config() };
    let unchecked_block = Block::of(&footprint(&unchecked).expect("the config is accepted"));
    let (result, core) = init(unchecked_block.0, unchecked_block.1.size(), &raw const unchecked);
    assert_eq!(result, MorkResult::Ok);
    assert_eq!(check_light(core, Some(&frame), null(), 0), Err(MorkResult::BadArgument), "not started to check");
    assert_eq!(shutdown(core), MorkResult::Ok);
}

#[test]
fn connect_leaves_the_session_to_the_client() {
    let server = StubServer::start();
    let process_block = Block::new();
    let player = Player::new();
    let (result, core) = process_block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    let _content = hold_content(core);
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
        let guard = HangGuard::start();
        while !done(view()) {
            guard.check(what);
            std::thread::sleep(Duration::from_millis(1)); // wall: pace
        }
    };
    server.join(core);
    let session = planned_block(core, &tuning());
    let begun = begin(core, &session);
    assert_eq!(begun, MorkResult::Ok);
    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_disconnect(core) }, MorkResult::Ok);
    until("the connection to close", &|view| view.state == MorkConnState::Closed);

    assert_eq!(connect(), MorkResult::BadState, "an open session is the client's to end");
    assert_eq!(view().session, MorkSessionState::Open, "a connect that failed leaves the session alone");
    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_session_end(core) }, MorkResult::Ok);
    assert_eq!(connect(), MorkResult::BadState, "nor is an ending one connected over");
    until("the block to come back", &|view| view.session == MorkSessionState::Absent);
    assert_eq!(connect(), MorkResult::Ok, "connecting waits for the session to be gone, not for the world");
    assert_eq!(shutdown(core), MorkResult::Ok);
}

#[test]
fn a_server_is_trusted_refused_and_told_apart_through_the_c_api() {
    let server = StubServer::start();
    let process_block = Block::new();
    let player = Player::new();
    let (result, core) = process_block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    let view = || {
        // SAFETY: the live core's view, read at once.
        unsafe { &*mork_core_view(core) }
    };
    let trust = |trusted| {
        // SAFETY: a live handle.
        unsafe { mork_core_trust(core, trusted) }
    };
    let connect = || {
        // SAFETY: a live handle, and a NUL-terminated address.
        unsafe { mork_core_connect(core, server.address.as_ptr()) }
    };
    assert_eq!(trust(1), MorkResult::BadState, "nothing is asked before a join");
    let _content = hold_content(core);

    assert_eq!(connect(), MorkResult::Ok);
    pump_until(core, "the question of trust", |view| view.state == MorkConnState::Trusting);
    // SAFETY: the handle is live.
    let released = unsafe { mork_core_content_release(core) };
    assert_eq!(released, MorkResult::Ok, "the join took its copy of the identity before it asked");
    let _content = hold_content(core);
    assert_eq!(trust(2), MorkResult::BadArgument, "an answer is 1 or 0");
    assert_eq!(view().state, MorkConnState::Trusting, "and the question is still open");
    assert_eq!(trust(0), MorkResult::Ok);
    assert_eq!(trust(0), MorkResult::BadState, "a question is answered once");
    assert_eq!(view().trust.verdict, MorkTrustVerdict::None, "a question answered is no longer asked");
    pump_until(core, "the refusal", |view| view.state == MorkConnState::Untrusted);
    assert_eq!(
        (view().trust.verdict, text_of(&view().trust.offered)),
        (MorkTrustVerdict::Refused, server.key.to_string())
    );
    let pins = std::path::Path::new(player.dir.to_str().expect("text")).join(KNOWN_SERVERS);
    assert!(!pins.exists(), "a key refused is not pinned");

    // A key the player once trusted at the address, and the server now proves another.
    let address = server.address.to_str().expect("text");
    std::fs::write(&pins, format!("{address} {}\n", Fingerprint([7; 32]))).expect("the pins are written");
    assert_eq!(connect(), MorkResult::Ok, "an untrusted server may be tried again");
    pump_until(core, "the changed key", |view| view.state == MorkConnState::Untrusted);
    let told = view().trust;
    assert_eq!(
        (told.verdict, text_of(&told.offered), text_of(&told.pinned)),
        (MorkTrustVerdict::Changed, server.key.to_string(), Fingerprint([7; 32]).to_string())
    );
    assert_eq!(trust(1), MorkResult::BadState, "a changed key is refused, not asked about");

    // The player forgets the server, deliberately, and is asked afresh, as on first use. The file
    // is the runtime's to change: the view says when it is done.
    let forget = |address: *const c_char| {
        // SAFETY: a live handle, and a null or NUL-terminated address.
        unsafe { mork_core_forget_server(core, address) }
    };
    assert_eq!(forget(null()), MorkResult::BadArgument);
    assert_eq!(forget(c"no address".as_ptr()), MorkResult::BadArgument);
    assert_eq!(forget(server.address.as_ptr()), MorkResult::Ok);
    assert_eq!(view().state, MorkConnState::Forgetting);
    assert_eq!(forget(server.address.as_ptr()), MorkResult::BadState, "one forgetting at a time");
    assert_eq!(connect(), MorkResult::BadState, "no join while the file changes");
    pump_until(core, "the key forgotten", |view| view.state == MorkConnState::Forgotten);
    assert_eq!(view().trust.verdict, MorkTrustVerdict::None, "the key forgotten is no longer the view's");
    assert_eq!(std::fs::read_to_string(&pins).expect("the pins stay"), "", "the server's key is forgotten");
    assert_eq!(forget(server.address.as_ptr()), MorkResult::Ok);
    pump_until(core, "a server not known forgotten already", |view| view.state == MorkConnState::Forgotten);
    assert_eq!(connect(), MorkResult::Ok);
    pump_until(core, "the question of trust", |view| view.state == MorkConnState::Trusting);
    assert_eq!(forget(server.address.as_ptr()), MorkResult::BadState, "a join in flight is not forgotten under");
    assert_eq!(trust(0), MorkResult::Ok);
    pump_until(core, "the refusal", |view| view.state == MorkConnState::Untrusted);

    // A known servers file the player cannot be judged by: the join fails for it, and the core
    // names the file to mend, whole or not at all.
    std::fs::write(&pins, format!("{address} not a key\n")).expect("the pins are written");
    assert_eq!(connect(), MorkResult::Ok);
    pump_until(core, "the failure", |view| view.state == MorkConnState::Failed);
    assert_eq!(view().failure, MorkFailure::Pins);
    assert_eq!(forget(server.address.as_ptr()), MorkResult::Ok);
    assert_eq!(view().failure, MorkFailure::None, "the forgetting starts clean");
    pump_until(core, "the forgetting to fail", |view| view.state == MorkConnState::Failed);
    assert_eq!(view().failure, MorkFailure::Pins, "a damaged file forgets nothing");
    assert_eq!(view().trust.verdict, MorkTrustVerdict::None, "nor shows a key it did not judge");
    assert_eq!(
        std::fs::read_to_string(&pins).expect("read"),
        format!("{address} not a key\n"),
        "and is left as it was"
    );
    let mut named = [0 as c_char; 4096];
    let whole = pins.to_str().expect("text").len() + 1;
    // SAFETY: a live handle, and `named` holds at least `whole` bytes.
    assert_eq!(unsafe { mork_core_known_servers(core, named.as_mut_ptr(), whole - 1) }, MorkResult::BadArgument);
    assert_eq!(named[0], 0, "an error writes nothing");
    // SAFETY: as above.
    assert_eq!(unsafe { mork_core_known_servers(core, named.as_mut_ptr(), whole) }, MorkResult::Ok);
    assert_eq!(text_of(&named), pins.to_str().expect("text"));

    std::fs::remove_file(&pins).expect("the pin is forgotten");
    server.join(core);
    let pinned = std::fs::read_to_string(&pins).expect("the key trusted is pinned");
    assert_eq!(pinned, format!("{address} {}\n", server.key));
    // SAFETY: a live handle.
    assert_eq!(unsafe { mork_core_disconnect(core) }, MorkResult::Ok);
    pump_until(core, "the session closed", |view| view.state == MorkConnState::Closed);
    assert_eq!(view().trust.verdict, MorkTrustVerdict::None, "nor once closed");
    assert_eq!(shutdown(core), MorkResult::Ok);
}

#[test]
fn a_build_and_an_aim_are_checked_as_they_come_from_c() {
    let server = StubServer::start();
    let process_block = Block::new();
    let player = Player::new();
    let (result, core) = process_block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    let _content = hold_content(core);

    let ahead = [0.0f32, 0.0, 1.0];
    let untouched = MorkAim {
        hits: 1,
        hit: [7; 3],
        places: 1,
        before: [7; 3],
        side: [7; 3],
        look: [7; 3],
        marks: 1,
        mark: [7; 3],
        mark_over: 1,
        hits_plant: 1,
        plant_col: [7; 2],
        plant_cell: 7,
        mark_low: [7.0; 3],
        mark_size: [7.0; 3],
        mark_lean: [7.0; 2],
    };
    let aim = |core: *mut MorkCore, direction: *const f32| {
        let mut out = untouched;
        // SAFETY: the handle is null or live; the pointers are null or references.
        (unsafe { mork_core_aim(core, direction, &raw mut out) }, out)
    };
    let send_moving = |descend: u8, mode: *const u32| {
        let mut seq = 0;
        // SAFETY: the handle is live; the pointers are null or references.
        (
            unsafe { mork_core_send_input(core, 1, 0, 0, 0, 0, 0, descend, 0, 0, null(), null(), mode, &raw mut seq) },
            seq,
        )
    };
    let send_input = |pitch: i16, jump: u8, hand: *const u8, build: *const MorkBuild| {
        let mut seq = 0;
        // SAFETY: the handle is live; the pointers are null or references.
        (
            unsafe { mork_core_send_input(core, 1, 0, 0, 0, pitch, jump, 0, 0, 0, hand, build, null(), &raw mut seq) },
            seq,
        )
    };
    let send_pitched = |pitch: i16, jump: u8, build: *const MorkBuild| send_input(pitch, jump, null(), build);
    let send_choosing = |slot: u8| send_input(0, 0, &raw const slot, null());
    let send_jumping = |jump: u8, build: *const MorkBuild| send_pitched(0, jump, build);
    let send = |build: *const MorkBuild| send_jumping(0, build);
    assert_eq!(aim(null_mut(), ahead.as_ptr()), (MorkResult::BadArgument, untouched));
    assert_eq!(aim(core, ahead.as_ptr()), (MorkResult::BadState, untouched), "no world yet");
    assert_eq!(send(null()), (MorkResult::BadState, 0), "no server to tell");

    server.join(core);
    let session = planned_block(core, &tuning());
    let begun = begin(core, &session);
    assert_eq!(begun, MorkResult::Ok);

    assert_eq!(aim(core, null()), (MorkResult::BadArgument, untouched), "no direction");
    let none = [0.0f32; 3];
    assert_eq!(aim(core, none.as_ptr()), (MorkResult::BadArgument, untouched), "a direction that is none");
    // SAFETY: the handle is live, and the direction a reference.
    let nowhere_to_write = unsafe { mork_core_aim(core, ahead.as_ptr(), null_mut()) };
    assert_eq!(nowhere_to_write, MorkResult::BadArgument);
    // The stub never says where the player is; the scripted clients aim once a server has.
    assert_eq!(aim(core, ahead.as_ptr()), (MorkResult::BadState, untouched), "no player placed");

    let place = |block, place| MorkBuild { at: [1, 2, 3], block, place, look: [0, -1, 0] };
    // SAFETY: the handle is live; the content is held until shutdown.
    let placed = unsafe { &*mork_core_content(core) }.place_block;
    for (what, build) in [
        ("a block the world has not", place(u16::MAX, 1)),
        ("air placed", place(0, 1)),
        ("neither a break, a placing nor a plant strike", place(placed, 3)),
        ("a plant strike past the column's cells", MorkBuild { at: [1, 4, 3], ..place(placed, 2) }),
        ("a look that is none", MorkBuild { look: [0; 3], ..place(placed, 0) }),
    ] {
        assert_eq!(send(&raw const build), (MorkResult::BadArgument, 0), "{what}");
    }
    assert_eq!(send_jumping(2, null()), (MorkResult::BadArgument, 0), "a jump is 1 or 0");
    // SAFETY: as above.
    let slots = unsafe { &*mork_core_content(core) }.kit_slots;
    for past in [slots, u8::MAX] {
        assert_eq!(send_choosing(past), (MorkResult::BadArgument, 0), "a hand past the kit's slots");
    }
    for past in [MORK_MAX_PITCH + 1, -MORK_MAX_PITCH - 1, i16::MIN] {
        assert_eq!(send_pitched(past, 0, null()), (MorkResult::BadArgument, 0), "a pitch past straight up or down");
    }
    assert_eq!(send(null()), (MorkResult::Ok, 1));
    let (placing, breaking) = (place(placed, 1), place(u16::MAX, 0));
    assert_eq!(send(&raw const placing), (MorkResult::Ok, 2));
    assert_eq!(send(&raw const breaking), (MorkResult::Ok, 3), "a break reads no block");
    assert_eq!(send_pitched(MORK_MAX_PITCH, 0, null()), (MorkResult::Ok, 4), "straight up");
    assert_eq!(send_pitched(-MORK_MAX_PITCH, 0, null()), (MorkResult::Ok, 5), "straight down");
    assert_eq!(send_choosing(slots - 1), (MorkResult::Ok, 6), "the kit's last slot");
    let fly = MorkMovementMode::Fly as u32;
    assert_eq!(send_moving(1, &raw const fly), (MorkResult::Ok, 7), "a mode asked for, sinking");
    let unknown = u32::try_from(MOVEMENT_MODES).expect("few");
    assert_eq!(send_moving(0, &raw const unknown), (MorkResult::BadArgument, 0), "no mode has the value");
    assert_eq!(send_moving(2, null()), (MorkResult::BadArgument, 0), "a flag is 0 or 1");
    // SAFETY: the handle is live; the pointers are references but for the null `seq`.
    let no_seq = unsafe { mork_core_send_input(core, 1, 0, 0, 0, 0, 0, 0, 0, 0, null(), null(), null(), null_mut()) };
    assert_eq!(no_seq, MorkResult::BadArgument);

    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_session_end(core) }, MorkResult::Ok);
    pump_until(core, "the block to come back", |view| view.session == MorkSessionState::Absent);
    assert_eq!(shutdown(core), MorkResult::Ok);
}

#[test]
fn an_unusable_player_folder_is_an_error_at_init() {
    let process_block = Block::new();
    let player = Player::new();
    let none = MorkConfig { player_dir: null(), ..config() };
    assert_eq!(init(process_block.0, process_block.1.size(), &raw const none).0, MorkResult::BadArgument);
    // A vouched key that is no key is refused before anything is made; one in its text form starts.
    let key = Fingerprint([0xab; 32]).to_string();
    for text in ["", "not a key", &key.to_uppercase()] {
        let text = CString::new(text).expect("no NUL");
        let vouched = MorkConfig { player_dir: player.dir.as_ptr(), trust_key: text.as_ptr(), ..config() };
        assert_eq!(init(process_block.0, process_block.1.size(), &raw const vouched).0, MorkResult::BadArgument);
    }
    let text = CString::new(key).expect("no NUL");
    let vouched = MorkConfig { player_dir: player.dir.as_ptr(), trust_key: text.as_ptr(), ..config() };
    let (result, core) = init(process_block.0, process_block.1.size(), &raw const vouched);
    assert_eq!(result, MorkResult::Ok, "a key in its text form is vouched for");
    assert_eq!(shutdown(core), MorkResult::Ok);
    let folder = std::path::Path::new(player.dir.to_str().expect("text"));
    let key = folder.join(PLAYER_KEY);
    std::fs::create_dir_all(folder).expect("the folder is made");
    std::fs::write(&key, b"not a key").expect("the key is written");
    #[cfg(not(unix))]
    assert_eq!(process_block.init_as(&player).0, MorkResult::PlayerKeyMalformed, "no reason is asked for");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o644)).expect("the mode is set");
        assert_eq!(process_block.init_as(&player).0, MorkResult::PlayerKeyExposed, "no reason is asked for");
        // The client's log is told what is wrong with which file, and what mends it.
        std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).expect("the mode is set");
        let (result, _, why) = init_explained(&process_block, &player);
        assert_eq!(result, MorkResult::PlayerKeyMalformed, "a file of no key is not an exposed one");
        assert!(why.contains(key.to_str().expect("text")) && why.contains("holds no key"), "{why}");
        std::fs::remove_file(&key).expect("the key is removed");
        std::fs::create_dir(&key).expect("a folder where the key is");
        std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o700)).expect("the mode is set");
        let (result, _, why) = init_explained(&process_block, &player);
        assert_eq!(result, MorkResult::NoPlayerKey, "a key file the system cannot read is its own cause: {why}");
        std::fs::remove_dir(&key).expect("the folder is removed");
        let (result, core, why) = init_explained(&process_block, &player);
        assert_eq!(result, MorkResult::Ok, "a key is made");
        assert_eq!(why, "", "a start has nothing to explain, and says so");
        assert_eq!(shutdown(core), MorkResult::Ok);
        std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o644)).expect("the mode is set");
        let (result, _, why) = init_explained(&process_block, &player);
        assert_eq!(result, MorkResult::PlayerKeyExposed);
        assert!(why.contains(&format!("chmod 600 {}", key.display())), "{why}");
    }
}

#[test]
fn the_player_folder_crosses_whole_or_not_at_all() {
    let mut named = [0 as c_char; 4096];
    let Some(folder) = folders::player_folder() else {
        // SAFETY: `named` holds its length.
        let result = unsafe { mork_core_player_folder(named.as_mut_ptr(), named.len()) };
        assert_eq!(result, MorkResult::NoPlayerFolder, "the system names no folder here");
        return;
    };
    let folder = folder.to_str().expect("the test's environment names its folders in text").to_owned();
    let whole = folder.len() + 1;
    // SAFETY: a null `out` is refused before anything is written.
    assert_eq!(unsafe { mork_core_player_folder(null_mut(), whole) }, MorkResult::BadArgument);
    // SAFETY: `named` holds at least `whole` bytes.
    assert_eq!(unsafe { mork_core_player_folder(named.as_mut_ptr(), whole - 1) }, MorkResult::BadArgument);
    assert_eq!(named[0], 0, "an error writes nothing");
    // SAFETY: as above.
    assert_eq!(unsafe { mork_core_player_folder(named.as_mut_ptr(), whole) }, MorkResult::Ok);
    assert_eq!(text_of(&named), folder);
}

#[test]
fn the_build_id_crosses_whole_or_not_at_all() {
    let mut named = [1 as c_char; MORK_BUILD_ID_BYTES];
    // SAFETY: a null `out` is refused before anything is written.
    assert_eq!(unsafe { mork_core_build_id(null_mut(), MORK_BUILD_ID_BYTES) }, MorkResult::BadArgument);
    // SAFETY: `named` holds at least the capacity it is given.
    assert_eq!(unsafe { mork_core_build_id(named.as_mut_ptr(), MORK_BUILD_ID_BYTES - 1) }, MorkResult::BadArgument);
    assert_eq!(named, [1 as c_char; MORK_BUILD_ID_BYTES], "an error writes nothing");
    // SAFETY: as above.
    assert_eq!(unsafe { mork_core_build_id(named.as_mut_ptr(), MORK_BUILD_ID_BYTES) }, MorkResult::Ok);
    assert_eq!(text_of(&named), BuildId::stamped(option_env!("MORK_BUILD_ID")).text());
}

#[test]
fn the_cache_folder_crosses_whole_or_not_at_all() {
    let mut named = [0 as c_char; 4096];
    let Some(folder) = folders::cache_folder() else {
        // SAFETY: `named` holds its length.
        let result = unsafe { mork_core_cache_folder(named.as_mut_ptr(), named.len()) };
        assert_eq!(result, MorkResult::NoCacheFolder, "the system names no folder here");
        return;
    };
    let folder = folder.to_str().expect("the test's environment names its folders in text").to_owned();
    let whole = folder.len() + 1;
    // SAFETY: a null `out` is refused before anything is written.
    assert_eq!(unsafe { mork_core_cache_folder(null_mut(), whole) }, MorkResult::BadArgument);
    // SAFETY: `named` holds at least `whole` bytes.
    assert_eq!(unsafe { mork_core_cache_folder(named.as_mut_ptr(), whole - 1) }, MorkResult::BadArgument);
    assert_eq!(named[0], 0, "an error writes nothing");
    // SAFETY: as above.
    assert_eq!(unsafe { mork_core_cache_folder(named.as_mut_ptr(), whole) }, MorkResult::Ok);
    assert_eq!(text_of(&named), folder);
}

/// A join no server answers can be given up, and needs no content: the held content is the client's to
/// release at any point of it, and a shutdown with a connect untaken does not hold the core up.
#[test]
fn a_join_no_server_answers_can_be_given_up() {
    // A socket that takes datagrams and answers none: a QUIC handshake to it never ends.
    let silent = std::net::UdpSocket::bind("127.0.0.1:0").expect("a local socket");
    let address = CString::new(silent.local_addr().expect("bound").to_string()).expect("no NUL in an address");
    let process_block = Block::new();
    let (result, core) = process_block.init();
    assert_eq!(result, MorkResult::Ok);
    let _content = hold_content(core);
    let connect = || {
        // SAFETY: a live handle, and a NUL-terminated address.
        unsafe { mork_core_connect(core, address.as_ptr()) }
    };
    let release = || {
        // SAFETY: the handle is live.
        unsafe { mork_core_content_release(core) }
    };
    let disconnect = || {
        // SAFETY: the handle is live.
        unsafe { mork_core_disconnect(core) }
    };
    assert_eq!(connect(), MorkResult::Ok);
    assert_eq!(release(), MorkResult::Ok, "a connect reads no content");
    assert_eq!(disconnect(), MorkResult::Ok);
    pump_until(core, "the join to be given up", |view| view.state == MorkConnState::Closed);
    assert_eq!(connect(), MorkResult::Ok, "a client with no content held connects");
    pump_until(core, "the join to be under way", |view| view.state == MorkConnState::Connecting);
    assert_eq!(disconnect(), MorkResult::Ok);
    pump_until(core, "the join to be given up", |view| view.state == MorkConnState::Closed);
    assert_eq!(connect(), MorkResult::Ok, "a closed core connects again");
    // A shutdown stops the net task, which takes the connect or never will, before it returns.
    assert_eq!(shutdown(core), MorkResult::Ok, "a connect untaken does not hold the core up");
}

#[test]
fn the_digest_check_takes_only_this_cores_digest() {
    assert_eq!(mork_core_check_digest(MORK_API_DIGEST), MorkResult::Ok);
    for other in [MORK_API_DIGEST.wrapping_add(1), !MORK_API_DIGEST] {
        assert_eq!(mork_core_check_digest(other), MorkResult::DigestMismatch, "digest {other}");
    }
}

/// A core started for checks holds the check's storage in its process block (D-PSG42SGCEEZ762OS), a full
/// picture's samples and the oracle; one started for none holds none of it.
#[test]
fn the_footprint_counts_the_checks_storage_in_the_process_block() {
    let unchecked = footprint(&MorkConfig { check_pixels: 0, check_light_exponent: 0.0, ..config() })
        .expect("a core that runs no check needs no curve");
    let full_picture = 1280 * 720;
    let checked = footprint(&MorkConfig { check_pixels: full_picture, ..config() }).expect("the config is accepted");
    assert_eq!(checked.bytes, unchecked.bytes + LightCheck::bytes(full_picture));
    assert!(LightCheck::bytes(0) > 0, "the oracle itself");
    assert!(
        LightCheck::bytes(full_picture) - LightCheck::bytes(0) >= full_picture as usize * 16,
        "per-pixel check state on top of the oracle"
    );
}

#[test]
fn the_footprint_gives_an_error_for_a_bad_config() {
    assert!(footprint(&config()).is_ok());
    assert!(
        footprint(&MorkConfig { check_pixels: 0, check_light_exponent: 0.0, shade_in_step: 0, ..config() }).is_ok(),
        "shade_in_step 0 accepted without a light check"
    );
    assert_eq!(
        footprint(&MorkConfig { shade_in_step: 2, ..config() }).err(),
        Some(MorkResult::BadArgument),
        "shade_in_step past 1 refused"
    );
    assert_eq!(footprint(&MorkConfig { net_threads: 0, ..config() }).err(), Some(MorkResult::BadArgument));
    let no_curve = MorkConfig { check_light_exponent: 0.0, ..config() };
    assert_eq!(footprint(&no_curve).err(), Some(MorkResult::BadArgument), "a check by no light curve");
    let check_async = MorkConfig { shade_in_step: 0, ..config() };
    assert_eq!(footprint(&check_async).err(), Some(MorkResult::BadArgument), "a check without shading in step");
    // SAFETY: null is allowed for both.
    assert_eq!(unsafe { mork_core_footprint(null(), null_mut()) }, MorkResult::BadArgument);
}

/// The unpacked assets in the build folder, which the suite unpacks first (`mork_test_support::assets`).
fn assets_dir() -> CString {
    let dir = mork_test_support::assets::unpacked(STAMP_FILE);
    CString::new(dir.to_str().expect("a UTF-8 path")).expect("no NUL in a path")
}

fn content_dir() -> CString {
    CString::new(content_folder().into_os_string().into_encoded_bytes()).expect("no NUL in a path")
}

/// Pumps until `done` holds of the view.
fn pump_until(core: *mut MorkCore, what: &str, done: impl Fn(&MorkView) -> bool) {
    let guard = HangGuard::start();
    loop {
        assert_eq!(pump(core), MorkResult::Ok);
        // SAFETY: the live core's view, read at once.
        if done(unsafe { &*mork_core_view(core) }) {
            return;
        }
        guard.check(what);
        std::thread::sleep(Duration::from_millis(1)); // wall: pace
    }
}

#[test]
fn the_content_footprint_explains_an_error() {
    let process_block = Block::new();
    let (started, core) = process_block.init();
    assert_eq!(started, MorkResult::Ok);
    let (content, assets) = (content_dir(), assets_dir());
    let identity = seed(core, &content).expect("the test content is seeded");
    let (result, measured, decline, why) = measure(core, identity, &content, assets.as_ptr());
    assert_eq!(result, MorkResult::Ok, "{why}");
    assert_eq!((why.as_str(), decline), ("", MorkDecline::None), "a measure has nothing to explain");
    assert!(measured.bytes > 0 && measured.bytes.is_multiple_of(measured.alignment));
    let (missing, why) = seed(core, &assets).expect_err("a folder that holds no shared file is not seeded");
    assert_eq!(missing, MorkResult::BadContent, "the client's own folder is broken");
    assert!(why.contains("blocks.json"), "the reason names the file: {why}");
    // Content the cache holds no entry of is the client's own failure, no reason to decline a join.
    let other = MorkContentIdentity { full: !identity.full, ..identity };
    let (result, measured, decline, why) = measure(core, other, &content, assets.as_ptr());
    assert_eq!((result, decline), (MorkResult::BadContent, MorkDecline::None));
    assert_eq!((measured.bytes, measured.alignment), (SENTINEL, SENTINEL), "an error writes nothing");
    assert!(why.contains(&format!("holds no entry {:016x}.", other.full)), "{why}");
    let block = Block::of(&MorkFootprint { bytes: 1 << 20, alignment: 64 });
    let mut why = [b'?'.cast_signed(); MORK_CACHE_WHY_BYTES];
    let mut decline = MorkDecline::ServerFull;
    // SAFETY: the handle is live; the block is valid for its whole size; the strings are NUL-terminated, the
    // out-params valid for writes.
    let loaded = unsafe {
        mork_core_content_load(
            core,
            block.0.cast(),
            block.1.size(),
            other,
            content.as_ptr(),
            null(),
            &raw mut decline,
            why.as_mut_ptr(),
            why.len(),
        )
    };
    assert_eq!((loaded, decline), (MorkResult::BadContent, MorkDecline::None), "nor does it load");
    assert!(text_of(&why).contains("holds no entry"), "{}", text_of(&why));
    assert_eq!(shutdown(core), MorkResult::Ok);
}

/// The client's content goes through the cache: a seed places the shared files of its own folder as its
/// `install` entry, named by the content's full digest, and the load reads that entry by the identity, with the
/// client's own files from its folder.
#[test]
fn a_seed_places_the_clients_content_where_the_load_reads_it() {
    let cache = Scratch::new("capi-cache");
    let cache_dir = CString::new(cache.path().to_str().expect("a UTF-8 path")).expect("no NUL in a path");
    let process_block = Block::new();
    let config = MorkConfig { cache_dir: cache_dir.as_ptr(), ..config() };
    let (started, core) = init(process_block.0, process_block.1.size(), &raw const config);
    assert_eq!(started, MorkResult::Ok);
    let identity = seed(core, &content_dir()).expect("the test content is seeded");
    assert_eq!(identity, announcement().content, "the identity of the folder's content");
    let install = cache.path().join("content").join("install");
    let entries: Vec<String> = std::fs::read_dir(&install)
        .expect("the install folder")
        .map(|entry| entry.expect("an entry").file_name().into_string().expect("a name"))
        .collect();
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert!(entries[0].starts_with(&format!("{:016x}.", identity.full)), "{entries:?}");
    assert_eq!(
        std::fs::read(install.join(&entries[0])).expect("the entry"),
        shared().payload(),
        "the entry holds the shared files and nothing else"
    );
    let content_block = hold_content(core);
    // SAFETY: the handle is live; the content is held until the core is shut down.
    assert_eq!(unsafe { &*mork_core_content(core) }.identity, identity);
    assert_eq!(shutdown(core), MorkResult::Ok);
    drop(content_block);
}

/// A `why` that cannot hold all the cache may say is refused before anything is read or written, so that
/// nothing the cache could not tidy is ever cut from it.
#[test]
fn a_content_call_with_a_why_short_of_the_caches_is_refused() {
    let process_block = Block::new();
    let (started, core) = process_block.init();
    assert_eq!(started, MorkResult::Ok);
    let content = content_dir();
    let mut identity = MorkContentIdentity { structural: 0, full: 0 };
    let mut why = [b'?'.cast_signed(); MORK_CACHE_WHY_BYTES - 1];
    // SAFETY: the handle is live, the string NUL-terminated, the out-params valid for writes of their sizes.
    let result =
        unsafe { mork_core_content_seed(core, content.as_ptr(), &raw mut identity, why.as_mut_ptr(), why.len()) };
    assert_eq!(result, MorkResult::BadArgument);
    assert_eq!(text_of(&why), "", "the call still writes `why`, empty");
    assert_eq!(shutdown(core), MorkResult::Ok);
}

/// A content call that fails says what the cache could not tidy as well, after its reason: here an
/// entry changed on disk, which the measure refuses, in a folder made read-only, which keeps it.
#[cfg(unix)]
#[test]
fn a_measure_that_fails_says_what_the_cache_could_not_tidy_after_its_reason() {
    use std::os::unix::fs::PermissionsExt;

    let cache = Scratch::new("capi-cache-untidy");
    let cache_dir = CString::new(cache.path().to_str().expect("a UTF-8 path")).expect("no NUL in a path");
    let process_block = Block::new();
    let config = MorkConfig { cache_dir: cache_dir.as_ptr(), ..config() };
    let (started, core) = init(process_block.0, process_block.1.size(), &raw const config);
    assert_eq!(started, MorkResult::Ok);
    let content = content_dir();
    let identity = seed(core, &content).expect("the test content is seeded");
    let install = cache.path().join("content").join("install");
    let entry = std::fs::read_dir(&install).expect("the install folder").next().expect("its entry").expect("an entry");
    std::fs::write(entry.path(), b"not content").expect("changed on disk");
    let mode = |mode| std::fs::set_permissions(&install, std::fs::Permissions::from_mode(mode)).expect("its mode set");
    mode(0o555);
    let (result, _, decline, why) = measure(core, identity, &content, null());
    mode(0o755);
    assert_eq!((result, decline), (MorkResult::BadContent, MorkDecline::None));
    let path = entry.path().display().to_string();
    let mut lines = why.lines();
    assert!(lines.next().is_some_and(|reason| reason.starts_with(&path)), "the reason first: {why}");
    assert!(lines.next().is_some_and(|note| note.starts_with(&format!("{path}: not removed: "))), "{why}");
    assert_eq!(shutdown(core), MorkResult::Ok);
}

/// A cache folder the content cannot be placed in, here a file where the folder should be, fails the seed with
/// `CacheUnusable`, the start failure the client shows, and the reason names the folder and the system's error.
#[test]
fn a_seed_into_an_unwritable_cache_is_cache_unusable_and_says_where() {
    let scratch = Scratch::new("capi-cache-unwritable");
    let not_a_folder = scratch.path().join("cache");
    std::fs::write(&not_a_folder, b"a file").expect("written");
    let cache_dir = CString::new(not_a_folder.to_str().expect("a UTF-8 path")).expect("no NUL in a path");
    let process_block = Block::new();
    let config = MorkConfig { cache_dir: cache_dir.as_ptr(), ..config() };
    let (started, core) = init(process_block.0, process_block.1.size(), &raw const config);
    assert_eq!(started, MorkResult::Ok, "the cache is first written at the seed");
    let (result, why) = seed(core, &content_dir()).expect_err("no content can be placed under a file");
    assert_eq!(result, MorkResult::CacheUnusable);
    assert!(why.starts_with(&not_a_folder.join("content").display().to_string()), "{why}");
    assert!(why.len() > not_a_folder.join("content").display().to_string().len() + 2, "the system's error: {why}");
    assert_eq!(shutdown(core), MorkResult::Ok);
    let none = MorkConfig { cache_dir: null(), ..config };
    assert_eq!(init(process_block.0, process_block.1.size(), &raw const none).0, MorkResult::BadArgument);
}

/// The test content's shared files and its `client.json` with only `asset_packs` of its asset packs wanted and its
/// actor kinds changed by `change`, in a folder of its own, and the key `change` returns.
fn content_with(
    scratch: &mork_test_support::Scratch,
    asset_packs: &[&str],
    change: impl FnOnce(&mut serde_json::Value) -> String,
) -> (CString, String) {
    let content = content_folder();
    let read = |file: &str| -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(content.join(file)).expect("reads the file")).expect("JSON")
    };
    for file in
        ["blocks.json", "worldgen.json", "dolls.json", "client.json", "time.json", "items.json", "buildings.json"]
    {
        std::fs::write(scratch.path().join(file), read(file).to_string()).expect("writes a file");
    }
    let mut assets = read("assets.json");
    assets["asset_packs"]
        .as_object_mut()
        .expect("asset packs by name")
        .retain(|name, _| asset_packs.contains(&&**name));
    std::fs::write(scratch.path().join("assets.json"), assets.to_string()).expect("writes assets.json");
    let mut actors = read("actors.json");
    let key = change(&mut actors);
    std::fs::write(scratch.path().join("actors.json"), actors.to_string()).expect("writes actors.json");
    (CString::new(scratch.path().to_str().expect("a UTF-8 path")).expect("no NUL in a path"), key)
}

/// A crowd walking over stepped ground stands on the highest of it under its feet in every frame the client is
/// given, the one it crosses a step in too.
#[test]
fn a_crowd_walking_over_steps_stands_on_them_in_every_frame() {
    let scratch = Scratch::new("capi-crowd-steps");
    let (content, _) = content_with(&scratch, &["skelly.bestiary", "skelly.body"], |_| String::new());
    let path = scratch.path().join("worldgen.json");
    let mut worldgen: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("reads worldgen.json")).expect("JSON");
    worldgen["stepped"] = serde_json::json!({
        "x": 0, "z": 0, "reach": 128, "floor": 31, "tile": 2, "flat_x": 0, "flat_z": 0, "flat_reach": 0,
    });
    std::fs::write(&path, worldgen.to_string()).expect("writes worldgen.json");
    // The ground that was written, as the core has it.
    let ground = MorkSteppedGround { reach: 128, floor: 31, tile: 2, ..MorkSteppedGround::default() };

    let assets = assets_dir();
    let server = StubServer::serving(Box::leak(Box::new(SharedContent::load(scratch.path()).expect("it loads"))));
    let process_block = Block::new();
    let player = Player::new();
    let (result, core) = process_block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    let identity = seed(core, &content).expect("the content is seeded");
    let (result, measured, _, why) = measure(core, identity, &content, assets.as_ptr());
    assert_eq!(result, MorkResult::Ok, "{why}");
    let content_block = Block::of(&measured);
    // SAFETY: the handle is live; the block is valid for its whole size, and the strings are NUL-terminated.
    let loaded = unsafe {
        mork_core_content_load(
            core,
            content_block.0.cast(),
            measured.bytes,
            identity,
            content.as_ptr(),
            assets.as_ptr(),
            null_mut(),
            null_mut(),
            0,
        )
    };
    assert_eq!(loaded, MorkResult::Ok);
    server.join(core);
    let tuned = MorkSessionTuning { actors: 64, ..tuning() };
    let session = Block::of(&session_plan(core, Some(&tuned), Some(&LIMITS)).expect("a session that fits").footprint);
    // SAFETY: the handle is live; the block is valid for its whole size.
    assert_eq!(unsafe { mork_core_session_begin(core, session.0.cast(), session.1.size()) }, MorkResult::Ok);
    // The crowd's plane is the face between voxels 31 and 32.
    let at = MorkPosition { chunk: [0, 2, 0], offset: [0.0, 0.0, 0.0] };
    let mut side = 0.0_f32;
    // SAFETY: the handle is live; the pointers are references.
    assert_eq!(unsafe { mork_core_crowd_stand(core, 64, 0, &raw const at, &raw mut side) }, MorkResult::Ok);
    walks_on_the_ground(core, &at, &ground);
    assert_eq!(shutdown(core), MorkResult::Ok);
}

/// The actors of a session are drawn nearest the camera first within each kind and level, two as near by their slots.
#[test]
fn a_core_draws_a_session_s_actors_nearest_the_camera_first() {
    let pairs = drawn_pairs();
    assert!(pairs.iter().all(|rows| rows.is_sorted_by(|a, b| a < b)), "by distance, then slot: {pairs:?}");
    let by_slot = |rows: &Vec<(f32, u32)>| rows.is_sorted_by_key(|&(_, slot)| slot);
    assert!(!pairs.iter().all(by_slot), "the slots' order is another for this crowd");
}

/// How far from the camera, in metres squared, and in which slot each actor stands of a crowd of 64 of one kind that a
/// core drew once, row by row for each kind and level.
fn drawn_pairs() -> Vec<Vec<(f32, u32)>> {
    let (content, assets) = (content_dir(), assets_dir());
    let server = StubServer::start();
    let process_block = Block::new();
    let player = Player::new();
    let config = MorkConfig { player_dir: player.dir.as_ptr(), ..config() };
    let (result, core) = init(process_block.0, process_block.1.size(), &raw const config);
    assert_eq!(result, MorkResult::Ok);
    let identity = seed(core, &content).expect("the test content is seeded");
    let (result, measured, _, why) = measure(core, identity, &content, assets.as_ptr());
    assert_eq!(result, MorkResult::Ok, "{why}");
    let content_block = Block::of(&measured);
    // SAFETY: the handle is live; the block is valid for its whole size, and the strings are NUL-terminated.
    let loaded = unsafe {
        mork_core_content_load(
            core,
            content_block.0.cast(),
            measured.bytes,
            identity,
            content.as_ptr(),
            assets.as_ptr(),
            null_mut(),
            null_mut(),
            0,
        )
    };
    assert_eq!(loaded, MorkResult::Ok);
    server.join(core);
    let tuned = MorkSessionTuning { actors: 64, ..tuning() };
    let session = Block::of(&session_plan(core, Some(&tuned), Some(&LIMITS)).expect("a session that fits").footprint);
    // SAFETY: the handle is live; the block is valid for its whole size.
    assert_eq!(unsafe { mork_core_session_begin(core, session.0.cast(), session.1.size()) }, MorkResult::Ok);
    let at = MorkPosition { chunk: [0, 2, 0], offset: [4.0, 0.0, 4.0] };
    let mut side = 0.0_f32;
    let mut view = MaybeUninit::<MorkActorsView>::uninit();
    // SAFETY: the handle is live; the pointers are references or valid for a write, and the view's arrays hold `rows`
    // entries, and a range for each kind and level, until the next actor call, before which they are copied out.
    let pairs = unsafe {
        assert_eq!(mork_core_crowd_stand(core, 64, 0, &raw const at, &raw mut side), MorkResult::Ok);
        // From the grid's middle, so that the slots, which fill it from its corner, are not in the distance's order.
        let camera = at.moved([side / 2.0, 1.6, side / 2.0]).expect("in the world");
        assert_eq!(mork_core_actors_pump(core, 1.0 / 60.0, &raw const camera, null()), MorkResult::Ok);
        assert_eq!(mork_core_actors_view(core, view.as_mut_ptr()), MorkResult::Ok);
        let view = view.assume_init();
        assert_eq!(view.rows, 64);
        let placements = std::slice::from_raw_parts(view.placements, view.rows as usize);
        let handles = std::slice::from_raw_parts(view.handles, view.rows as usize);
        let ranges = std::slice::from_raw_parts(view.ranges, (view.kind_count * view.level_count) as usize);
        let away = |row: usize| placements[row].offset.iter().map(|metres| metres * metres).sum::<f32>();
        ranges
            .iter()
            .map(|range| range.first_row as usize..(range.first_row + range.rows) as usize)
            .map(|rows| rows.map(|row| (away(row), handles[row].slot)).collect())
            .collect()
    };
    assert_eq!(shutdown(core), MorkResult::Ok);
    pairs
}

/// Pumps ten seconds of the crowd of 64 standing from `at`, and holds each frame's actors to `ground`.
fn walks_on_the_ground(core: *mut MorkCore, at: &MorkPosition, ground: &MorkSteppedGround) {
    let (mut low, mut high, mut steps) = (0, 0, 0);
    let mut was = std::collections::HashMap::new();
    for frame in 0..600 {
        let mut view = MaybeUninit::<MorkActorsView>::uninit();
        // SAFETY: the handle is live; the camera is a reference and `view` valid for a write; the view's arrays hold
        // `rows` entries until the next actor call, and are read before it.
        let (placements, handles) = unsafe {
            assert_eq!(mork_core_actors_pump(core, 1.0 / 60.0, at, null()), MorkResult::Ok);
            assert_eq!(mork_core_actors_view(core, view.as_mut_ptr()), MorkResult::Ok);
            let view = view.assume_init();
            (
                std::slice::from_raw_parts(view.placements, view.rows as usize),
                std::slice::from_raw_parts(view.handles, view.rows as usize),
            )
        };
        assert_eq!(placements.len(), 64);
        for (placement, handle) in placements.iter().zip(handles) {
            let feet = at.moved(placement.offset).expect("in the world");
            let top = [-0.25, 0.25]
                .into_iter()
                .flat_map(|x| [-0.25, 0.25].map(|z| [x, 0.0, z]))
                .filter_map(|foot| feet.moved(foot))
                .filter_map(|foot| ground.top(foot.voxel()[0], foot.voxel()[2]))
                .max()
                .expect("the ground reaches past the crowd");
            let stands = feet.voxel()[1];
            assert_eq!(stands, top + 1, "frame {frame}: {handle:?} at {placement:?}");
            (low, high) = (low + i32::from(top == 31), high + i32::from(top == 32));
            steps += i32::from(was.insert(handle.slot, stands).is_some_and(|was| was != stands));
        }
    }
    assert!(low > 0 && high > 0 && steps > 0, "{low} low, {high} raised, {steps} steps crossed");
}

/// Why the client's content measure and load refuse `content` with the test's assets, and whether that declines a
/// join.
fn refused(content: &CString) -> (MorkDecline, String) {
    refused_with(content, assets_dir().as_ptr())
}

/// Why `core` refuses to seed `content`, or to measure it with the asset packs unpacked into `assets`, or with no
/// asset folder for null, and whether that declines a join: content that breaks its own rules is not seeded, and
/// declines nothing.
fn refused_at_measure(core: *mut MorkCore, content: &CString, assets: *const c_char) -> (MorkDecline, String) {
    let identity = match seed(core, content) {
        Ok(identity) => identity,
        Err((result, why)) => {
            assert_eq!(result, MorkResult::BadContent);
            return (MorkDecline::None, why);
        }
    };
    let (result, _, decline, why) = measure(core, identity, content, assets);
    assert_eq!(result, MorkResult::BadContent);
    (decline, why)
}

/// Why a core refuses `content` with the asset packs unpacked into `assets`, or with no asset folder for null, at
/// its seed or its measure, and whether that declines a join; its load, into a block with room for the test's
/// content and kinds twice over, must say what the measure did.
fn refused_with(content: &CString, assets: *const c_char) -> (MorkDecline, String) {
    let process_block = Block::new();
    let (started, core) = process_block.init();
    assert_eq!(started, MorkResult::Ok);
    let at_measure = refused_at_measure(core, content, assets);
    if let Ok(identity) = seed(core, content) {
        let test_content = content_dir();
        let test_identity = seed(core, &test_content).expect("the test content is seeded");
        let (sized, room, _, _) = measure(core, test_identity, &test_content, assets_dir().as_ptr());
        assert_eq!(sized, MorkResult::Ok);
        let block = Block::of(&MorkFootprint { bytes: 2 * room.bytes, alignment: room.alignment });
        let mut why = [b'?'.cast_signed(); MORK_CACHE_WHY_BYTES];
        let mut decline = MorkDecline::ServerFull;
        // SAFETY: the handle is live; the block is valid for its whole size; the strings are NUL-terminated or
        // null, the out-params valid for writes.
        let result = unsafe {
            mork_core_content_load(
                core,
                block.0.cast(),
                block.1.size(),
                identity,
                content.as_ptr(),
                assets,
                &raw mut decline,
                why.as_mut_ptr(),
                why.len(),
            )
        };
        assert_eq!(result, MorkResult::BadContent);
        assert_eq!((decline, text_of(&why)), at_measure, "the load says what the measure did");
    }
    assert_eq!(shutdown(core), MorkResult::Ok);
    at_measure
}

/// A manifest that lists a model as both a mob and a doll is the install's fault, not the content's: the
/// measure and the load refuse it, and decline nothing.
#[test]
fn a_model_the_manifest_lists_twice_is_no_reason_to_decline() {
    let scratch = mork_test_support::Scratch::new("capi-twin-model");
    let unpacked = mork_test_support::assets::unpacked(STAMP_FILE);
    std::fs::copy(unpacked.join(STAMP_FILE), scratch.path().join(STAMP_FILE)).expect("copies the stamp");
    let mut manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(unpacked.join(MANIFEST_FILE)).expect("reads the manifest"))
            .expect("JSON");
    // Every model is a mob and a doll alike: each mob gains a doll of its name, each doll a mob of its own.
    let (mob, doll) = (manifest["models"][0].clone(), manifest["dolls"][0].clone());
    let twin = |entry: &serde_json::Value, like: &serde_json::Value| {
        let mut twin = like.clone();
        twin["id"] = entry["id"].clone();
        twin["pack"] = entry["pack"].clone();
        twin
    };
    let mobs: Vec<_> =
        manifest["models"].as_array().expect("models").iter().filter(|m| m["kind"] == "mob").cloned().collect();
    let dolls: Vec<_> = manifest["dolls"].as_array().expect("dolls").clone();
    for entry in &mobs {
        manifest["dolls"].as_array_mut().expect("dolls").push(twin(entry, &doll));
    }
    for entry in &dolls {
        manifest["models"].as_array_mut().expect("models").push(twin(entry, &mob));
    }
    std::fs::write(scratch.path().join(MANIFEST_FILE), manifest.to_string()).expect("writes the manifest");
    let assets = CString::new(scratch.path().to_str().expect("a UTF-8 path")).expect("no NUL in a path");

    let (decline, why) = refused_with(&content_dir(), assets.as_ptr());
    assert_eq!(decline, MorkDecline::None, "{why}");
    assert!(
        why.contains("manifest.json: model ") && why.ends_with(" is both a mob and a doll of the release"),
        "{why}"
    );
}

/// An asset folder that lacks a wanted asset pack, holds one at another digest or another manifest fails the
/// content's measure and its load, each `BadContent` naming the asset pack and the digest content wants, and the
/// failed load holds no content. The stamp is read before the manifest or any asset file, so a folder of the stamp
/// alone shows it.
#[test]
fn an_asset_folder_short_of_the_content_fails_at_measure_and_load_naming_the_asset_pack_and_its_digest() {
    let (content, assets) = (content_dir(), assets_dir());
    let (process_block, player) = (Block::new(), Player::new());
    let (result, core) = process_block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    let identity = seed(core, &content).expect("the test content is seeded");
    let (result, measured, _, _) = measure(core, identity, &content, assets.as_ptr());
    assert_eq!(result, MorkResult::Ok);
    let content_block = Block::of(&measured);
    let loaded_with = |assets: &CString| {
        let mut why = [b'?'.cast_signed(); MORK_CACHE_WHY_BYTES];
        let mut decline = MorkDecline::ServerFull;
        // SAFETY: the handle is live; the block is valid for its whole size.
        let result = unsafe {
            mork_core_content_load(
                core,
                content_block.0.cast(),
                measured.bytes,
                identity,
                content.as_ptr(),
                assets.as_ptr(),
                &raw mut decline,
                why.as_mut_ptr(),
                why.len(),
            )
        };
        let mut kinds = 0;
        // SAFETY: the handle is live and `kinds` valid for a write.
        let held = unsafe { mork_core_actor_kinds(core, &raw mut kinds) };
        (result, decline, text_of(&why), held)
    };

    let wanted = shared().assets();
    let unpacked =
        Stamp::load(&mork_test_support::assets::unpacked(STAMP_FILE)).expect("the unpacked assets are stamped");
    let refused_by = |change: &dyn Fn(&mut Stamp), why: &dyn Fn(&str) -> String| {
        let scratch = Scratch::new("capi-asset-stamp");
        let mut stamp = unpacked.clone();
        change(&mut stamp);
        std::fs::write(scratch.path().join(STAMP_FILE), stamp.text()).expect("writes the stamp");
        let assets = CString::new(scratch.path().to_str().expect("a UTF-8 path")).expect("no NUL in a path");
        let why = why(&scratch.path().display().to_string());
        assert_eq!(
            refused_at_measure(core, &content, assets.as_ptr()),
            (MorkDecline::AssetPackMissing, why.clone()),
            "the measure"
        );
        assert_eq!(
            loaded_with(&assets),
            (MorkResult::BadContent, MorkDecline::AssetPackMissing, why, MorkResult::BadState),
            "the load holds nothing"
        );
    };
    let (name, digest) = wanted.asset_packs.iter().next().expect("the test content wants an asset pack");
    let other = "0".repeat(64);
    refused_by(
        &|stamp| {
            stamp.asset_packs.remove(name);
        },
        &|folder| format!("{folder}: asset pack {name} at {digest} is not unpacked"),
    );
    refused_by(
        &|stamp| {
            stamp.asset_packs.insert(name.clone(), other.clone());
        },
        &|folder| format!("{folder}: asset pack {name} is unpacked at {other}, not at {digest}"),
    );
    refused_by(&|stamp| stamp.manifest.clone_from(&other), &|folder| {
        format!("{folder}: the manifest is unpacked at {other}, not at {}", wanted.manifest)
    });
    assert_eq!(
        loaded_with(&assets),
        (MorkResult::Ok, MorkDecline::None, String::new(), MorkResult::Ok),
        "the unpacked assets load"
    );
    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_content_release(core) }, MorkResult::Ok);
    assert_eq!(shutdown(core), MorkResult::Ok);
}

#[test]
fn a_kind_whose_model_cannot_be_drawn_fails_at_load_naming_the_kind_and_the_model() {
    let reason_with = |model: &str, asset_packs: &[&str]| {
        let scratch = mork_test_support::Scratch::new("capi-kind-model");
        let (content, key) = content_with(&scratch, asset_packs, |actors| {
            let (key, kind) = actors["kinds"].as_object_mut().expect("kinds").iter_mut().next().expect("a kind");
            kind["model"] = serde_json::json!(model);
            key.clone()
        });
        let (decline, why) = refused(&content);
        (key, decline, why)
    };
    let reason = |model: &str| reason_with(model, &["skelly.bestiary", "skelly.body"]);
    // Content naming what the release does not hold is content this client cannot run.
    let (key, decline, why) = reason("skelly.bestiary/nobody");
    assert_eq!(
        (decline, why),
        (
            MorkDecline::ContentUnusable,
            format!(
                "actor kind {key}: manifest.json: model skelly.bestiary/nobody is none of a mob, a figure or a doll of the release"
            )
        )
    );
    let (key, decline, why) = reason("skelly.body/bogling");
    assert_eq!(decline, MorkDecline::ContentUnusable);
    assert!(
        why.starts_with(&format!("actor kind {key}: model skelly.body/bogling is in asset pack skelly.bestiary")),
        "{why}"
    );
    // A rule between shared files, which the one load holds, naming the file.
    let (key, decline, why) = reason_with("skelly.body/player", &["skelly.bestiary"]);
    assert_eq!(decline, MorkDecline::None, "content that breaks its own rules is not to be run, nor a server's doing");
    assert!(
        why.ends_with(&format!(
            "actors.json: actor kind {key}: model skelly.body/player is in asset pack skelly.body, which the assets do \
             not list"
        )),
        "{why}"
    );
}

/// A kind's eye height off its doll's standing eye reaches the caller in `why`, naming the kind and both heights.
#[test]
fn a_kind_whose_eye_is_off_its_dolls_fails_at_load_naming_both_heights() {
    let scratch = mork_test_support::Scratch::new("capi-kind-eye");
    let (content, key) = content_with(&scratch, &["skelly.bestiary", "skelly.body"], |actors| {
        let key = actors["player"].as_str().expect("the player kind").to_owned();
        // The test content draws its player as a mob, so it is drawn as the doll here.
        actors["kinds"][&key]["model"] = serde_json::json!("skelly.body/player");
        actors["kinds"][&key]["habitus"]["eye_height"] = serde_json::json!(1.6);
        key
    });
    let base = mork_test_support::content::compiled("base");
    let dolls: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(base.join("dolls.json")).expect("base dolls")).expect("JSON");
    let doll = dolls["kinds"].as_object().expect("kinds").values().next().expect("a doll entry");
    std::fs::write(scratch.path().join("dolls.json"), serde_json::json!({"kinds": {&key: doll}}).to_string())
        .expect("writes the test dolls");
    let (decline, why) = refused(&content);
    assert_eq!(decline, MorkDecline::ContentUnusable, "an eye the doll cannot have is the content's to answer for");
    assert!(
        why.starts_with(&format!("actor kind {key}: its eye_height 1.6000 m is 0.1079 m from doll player's")),
        "{why}"
    );
}

#[test]
fn doll_clip_content_is_validated_through_the_content_footprint() {
    let scratch = mork_test_support::Scratch::new("capi-doll-clips");
    let base = mork_test_support::content::compiled("base");
    for file in [
        "blocks.json",
        "worldgen.json",
        "actors.json",
        "assets.json",
        "client.json",
        "time.json",
        "items.json",
        "buildings.json",
    ] {
        std::fs::copy(base.join(file), scratch.path().join(file)).expect("copy the content");
    }
    let actors: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(base.join("actors.json")).expect("actors")).expect("JSON");
    let player = actors["player"].as_str().expect("player kind");
    let original: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(base.join("dolls.json")).expect("dolls")).expect("JSON");
    let content = CString::new(scratch.path().to_str().expect("UTF-8 path")).expect("no NUL");
    let mut missing = original.clone();
    missing["kinds"][player]["clips"].as_object_mut().expect("clips").remove("rising");
    std::fs::write(scratch.path().join("dolls.json"), missing.to_string()).expect("dolls");
    let (decline, why) = refused(&content);
    assert_eq!(decline, MorkDecline::None, "content that breaks its own rules is not to be run, nor a server's doing");
    assert!(why.contains("dolls.json") && why.contains("rising"), "{why}");
    let mut unknown = original;
    unknown["kinds"][player]["clips"]["placing"] = serde_json::json!("doll_melee/no_such_clip");
    std::fs::write(scratch.path().join("dolls.json"), unknown.to_string()).expect("dolls");
    let (decline, why) = refused(&content);
    assert_eq!(decline, MorkDecline::ContentUnusable, "a clip the assets have not is the content's to answer for");
    assert!(why.contains("placing") && why.contains("no_such_clip") && why.contains("no such clip"), "{why}");
}

/// The levels `client.json` states for an actor's mesh are placed in the content block by the measure and the
/// load alike, so the block of the measured size is exactly full and one alignment unit less is not enough;
/// levels that do not fall are the client's own content failing, no reason to decline a join.
#[test]
fn the_actor_levels_of_client_json_are_in_the_content_block_the_measure_sizes() {
    let with_levels = |levels: &serde_json::Value| {
        let scratch = Scratch::new("capi-actor-lod");
        let base = mork_test_support::content::compiled("base");
        for entry in std::fs::read_dir(&base).expect("the base content folder") {
            let entry = entry.expect("an entry");
            if entry.file_type().expect("a file type").is_file() {
                std::fs::copy(entry.path(), scratch.path().join(entry.file_name())).expect("copies the content");
            }
        }
        let content = CString::new(scratch.path().to_str().expect("a UTF-8 path")).expect("no NUL in a path");
        let path = scratch.path().join("client.json");
        let mut client: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("reads client.json")).expect("JSON");
        client["world"]["actor_lod"] = levels.clone();
        std::fs::write(&path, client.to_string()).expect("writes client.json");
        (scratch, content)
    };
    let block_bytes = |levels: serde_json::Value| {
        let (_scratch, content) = with_levels(&levels);
        let assets = assets_dir();
        let process_block = Block::new();
        let (started, core) = process_block.init();
        assert_eq!(started, MorkResult::Ok);
        let identity = seed(core, &content).expect("the content is seeded");
        let (result, measured, _, why) = measure(core, identity, &content, assets.as_ptr());
        assert_eq!(result, MorkResult::Ok, "{why}");
        let block = Block::of(&measured);
        let load = |len: usize| {
            let mut why = [b'?'.cast_signed(); MORK_CACHE_WHY_BYTES];
            // SAFETY: the handle is live; the block is valid for `measured.bytes`, and `len` is no more; the strings
            // are NUL-terminated.
            let loaded = unsafe {
                mork_core_content_load(
                    core,
                    block.0.cast(),
                    len,
                    identity,
                    content.as_ptr(),
                    assets.as_ptr(),
                    null_mut(),
                    why.as_mut_ptr(),
                    why.len(),
                )
            };
            (loaded, text_of(&why))
        };
        let (loaded, why) = load(measured.bytes - measured.alignment);
        assert_ne!(loaded, MorkResult::Ok, "a block one alignment unit short holds the content: {why}");
        let (loaded, why) = load(measured.bytes);
        assert_eq!(loaded, MorkResult::Ok, "the block of the measured size holds the content: {why}");
        assert_eq!(shutdown(core), MorkResult::Ok);
        measured.bytes
    };
    let (none, one, two) = (
        block_bytes(serde_json::json!([])),
        block_bytes(serde_json::json!([{"from_m": 20, "keeps": 0.5}])),
        block_bytes(serde_json::json!([{"from_m": 20, "keeps": 0.5}, {"from_m": 35, "keeps": 0.25}])),
    );
    println!("the base content's block: {none} bytes without levels, {one} with one, {two} with two");
    assert!(none < one && one < two, "each level adds its meshes: {none} {one} {two}");
    let (_scratch, content) =
        with_levels(&serde_json::json!([{"from_m": 20, "keeps": 0.25}, {"from_m": 35, "keeps": 0.5}]));
    let (decline, why) = refused_with(&content, null());
    assert_eq!(decline, MorkDecline::None);
    assert!(why.contains("world.actor_lod[1].keeps 0.5 does not fall"), "{why}");
}

/// Content this client cannot run declines the join at hand: a block past what the client's memory budget leaves
/// it, or a reference of the client's own content it lacks.
#[test]
fn content_the_client_cannot_run_is_said_to_decline_a_join() {
    let process_block = Block::new();
    let (started, core) = process_block.init();
    assert_eq!(started, MorkResult::Ok);
    let content = content_dir();
    let identity = seed(core, &content).expect("the test content is seeded");
    let (result, whole, _, why) = measure(core, identity, &content, null());
    assert_eq!(result, MorkResult::Ok, "{why}");
    let (result, _, _, why) = measure_within(core, identity, &content, null(), whole.bytes as u64);
    assert_eq!(result, MorkResult::Ok, "a block of exactly the allowance is held: {why}");
    let short = whole.bytes as u64 - 1;
    let (result, measured, decline, why) = measure_within(core, identity, &content, null(), short);
    assert_eq!((result, decline), (MorkResult::BadContent, MorkDecline::ContentUnusable));
    assert_eq!(measured.bytes, SENTINEL, "an error writes nothing");
    assert!(why.contains(&format!("past the {short} the client's memory budget leaves it")), "{why}");
    assert_eq!(shutdown(core), MorkResult::Ok);

    let unusable = |change: &dyn Fn(&mut serde_json::Value)| {
        let scratch = Scratch::new("capi-content-unusable");
        let (content, _) = content_with(&scratch, &["skelly.bestiary", "skelly.body"], |_| String::new());
        let path = scratch.path().join("client.json");
        let mut client: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("reads client.json")).expect("JSON");
        change(&mut client);
        std::fs::write(&path, client.to_string()).expect("writes client.json");
        refused_with(&content, null())
    };
    let (decline, why) = unusable(&|client| client["controls"]["place_block"] = serde_json::json!("mork.test:gold"));
    assert_eq!(decline, MorkDecline::ContentUnusable);
    assert!(why.ends_with("controls.place_block mork.test:gold is no block a player can place"), "{why}");
}

/// A decline tells the server its detail as the failure built it, which names no folder of the
/// client's: under the C client's default folder name, `content`, the detail's own words stay whole
/// (D-WKXBE4UQWRSC7MZS).
#[test]
fn a_decline_under_the_default_content_folder_name_tells_its_detail_whole() {
    let scratch = Scratch::new("capi-content-default-name");
    let folder = scratch.path().join("content");
    std::fs::create_dir(&folder).expect("the folder is made");
    for entry in std::fs::read_dir(content_folder()).expect("the test content") {
        let path = entry.expect("an entry").path();
        if path.is_file() {
            std::fs::copy(&path, folder.join(path.file_name().expect("a name"))).expect("the file is copied");
        }
    }
    // The folder by the relative name the C client passes by default; the test has its process to
    // itself (.config/nextest.toml).
    std::env::set_current_dir(scratch.path()).expect("into the scratch folder");
    let content = CString::new("content").expect("no NUL");

    let server = StubServer::start();
    let process_block = Block::new();
    let player = Player::new();
    let (started, core) = process_block.init_as(&player);
    assert_eq!(started, MorkResult::Ok);
    // SAFETY: a live handle, and a NUL-terminated address.
    assert_eq!(unsafe { mork_core_connect(core, server.address.as_ptr()) }, MorkResult::Ok);
    pump_until(core, "the question of trust", |view| view.state == MorkConnState::Trusting);
    // SAFETY: a live handle.
    assert_eq!(unsafe { mork_core_trust(core, 1) }, MorkResult::Ok);
    pump_until(core, "the content stage", |view| view.state == MorkConnState::AwaitingContent);
    let identity = seed(core, &content).expect("the content is seeded");
    let (result, whole, _, why) = measure(core, identity, &content, null());
    assert_eq!(result, MorkResult::Ok, "{why}");
    // One byte short, so that the allowance's digits are not the need's.
    let allowance = whole.bytes as u64 - 1;
    let (result, _, decline, _) = measure_within(core, identity, &content, null(), allowance);
    assert_eq!((result, decline), (MorkResult::BadContent, MorkDecline::ContentUnusable));
    // SAFETY: a live handle.
    assert_eq!(unsafe { mork_core_decline_join(core, decline as u32) }, MorkResult::Ok);
    pump_until(core, "the decline to be sent", |view| view.state == MorkConnState::Declined);
    // SAFETY: the live core's view, read at once.
    let logged = unsafe { &*mork_core_view(core) }.decline_detail.text().to_owned();
    let amount = format!("past the {allowance} the client's memory budget leaves it");
    assert!(logged.contains(&amount), "{logged}");
    let told = server.declined.lock().expect("no test thread panics holding the lock").clone();
    let said = logged.replace(&amount, "more than this client's memory budget leaves it");
    assert_eq!(told, [said], "the server is told the need and the limit's name");
    assert!(!told[0].contains(&allowance.to_string()), "the server is told the allowance: {told:?}");
    assert_eq!(shutdown(core), MorkResult::Ok);
}

/// A server announcing more actor slots than the client draws is declined for it, with the slots and the client's most
/// said; a client whose most holds them, or draws none, has no such decline.
#[test]
fn a_server_announcing_more_actors_than_the_client_draws_is_declined_for_it() {
    let server = StubServer::start();
    let process_block = Block::new();
    let player = Player::new();
    let (started, core) = process_block.init_as(&player);
    assert_eq!(started, MorkResult::Ok);
    let for_actors = |most| {
        // SAFETY: a live handle.
        unsafe { mork_core_decline_join_for_actors(core, most) }
    };
    assert_eq!(for_actors(16), MorkResult::BadState, "nothing is announced before a connect");
    // SAFETY: a live handle, and a NUL-terminated address.
    assert_eq!(unsafe { mork_core_connect(core, server.address.as_ptr()) }, MorkResult::Ok);
    pump_until(core, "the question of trust", |view| view.state == MorkConnState::Trusting);
    assert_eq!(for_actors(16), MorkResult::BadState, "the server's key is judged first");
    // SAFETY: a live handle.
    assert_eq!(unsafe { mork_core_trust(core, 1) }, MorkResult::Ok);
    pump_until(core, "the content stage", |view| view.state == MorkConnState::AwaitingContent);
    for most in [0, ANNOUNCED_ACTORS, ANNOUNCED_ACTORS + 1, u32::MAX] {
        assert_eq!(for_actors(most), MorkResult::BadArgument, "{ANNOUNCED_ACTORS} slots fit {most}");
    }
    assert_eq!(for_actors(ANNOUNCED_ACTORS - 1), MorkResult::Ok);
    assert_eq!(for_actors(ANNOUNCED_ACTORS - 1), MorkResult::BadState, "a stage is answered once");
    pump_until(core, "the decline to be sent", |view| view.state == MorkConnState::Declined);
    // SAFETY: the live core's view, read at once.
    let view = unsafe { &*mork_core_view(core) };
    assert_eq!(view.decline, MorkDecline::TooManyActors);
    let logged = view.decline_detail.text();
    assert!(logged.contains("256") && logged.contains("255"), "the detail names the slots and the most: {logged}");
    let slots = logged.to_owned();

    // The next join is declined with no content call of its own: it has nothing of the one before to tell.
    // SAFETY: a live handle, and a NUL-terminated address.
    assert_eq!(unsafe { mork_core_connect(core, server.address.as_ptr()) }, MorkResult::Ok);
    pump_until(core, "the content stage", |view| view.state == MorkConnState::AwaitingContent);
    // SAFETY: a live handle.
    let declined = unsafe { mork_core_decline_join(core, MorkDecline::ContentUnusable as u32) };
    assert_eq!(declined, MorkResult::Ok);
    pump_until(core, "the decline to be sent", |view| view.state == MorkConnState::Declined);
    // SAFETY: the live core's view, read at once.
    assert_eq!(unsafe { &*mork_core_view(core) }.decline_detail.text(), "");
    let told = server.declined.lock().expect("no test thread panics holding the lock").clone();
    assert_eq!(told, [slots, String::new()], "each join is declined with its own detail");
    assert_eq!(shutdown(core), MorkResult::Ok);
}

/// A load with no asset folder holds the content C reads, and no kinds: a session may hold a world, not actors.
#[test]
fn a_load_without_an_asset_folder_holds_the_content_and_no_kinds() {
    let server = StubServer::start();
    let process_block = Block::new();
    let player = Player::new();
    let (result, core) = process_block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    // SAFETY: the handle is live.
    assert!(unsafe { mork_core_content(core) }.is_null(), "nothing is held yet");
    let content_block = hold_content(core);
    // SAFETY: the handle is live; the content is held until it is released below.
    let content = unsafe { &*mork_core_content(core) };
    let shared = shared();
    let client = ClientContent::load(&content_folder()).expect("the test content loads");
    let references = client.resolve(shared).expect("the test client's references are the test content's");
    assert_eq!(content.identity, announcement().content);
    assert_eq!((content.blocks, content.worldgen), (shared.table(), shared.worldgen()));
    assert_eq!(content.habitus, shared.actors().habitus_table());
    assert_eq!(content.place_block, references.place_block);
    assert_eq!(content.actor_kind, references.actor_kind.map_or(MORK_ACTOR_KIND_MIXED, u32::from));
    assert_eq!(content.actor_counts, references.actor_counts);
    let colour = shared.blocks().in_id_order().next().expect("a block").1.block.colour;
    let [r, g, b] = colour.map(|channel| f32::from(channel) / 255.0);
    assert_eq!(content.block_colours[1], [r, g, b, 1.0], "block 1's colour, opaque");
    let ladder =
        shared.blocks().in_id_order().find(|(name, _)| name.starts_with("mork.test:ladder_")).expect("a ladder").1;
    let [r, g, b] = ladder.block.colour.map(|channel| f32::from(channel) / 255.0);
    for facing in 0..4 {
        let id = shared.blocks().facing_id("mork.test:ladder", facing).expect("a facing has an id");
        assert_eq!(content.block_colours[usize::from(id)], [r, g, b, 1.0], "facing {facing}'s colour");
    }

    let mut kinds = 0;
    // SAFETY: the handle is live and `kinds` valid for a write.
    assert_eq!(unsafe { mork_core_actor_kinds(core, &raw mut kinds) }, MorkResult::BadState, "no kinds are held");
    server.join(core);
    let with_actors = MorkSessionTuning { actors: 2, ..tuning() };
    assert_eq!(session_plan(core, Some(&with_actors), Some(&LIMITS)).err(), Some(MorkResult::BadState));
    assert!(session_plan(core, Some(&tuning()), Some(&LIMITS)).is_ok(), "a world needs no kinds");
    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_content_release(core) }, MorkResult::Ok);
    // SAFETY: the handle is live.
    assert!(unsafe { mork_core_content(core) }.is_null(), "nothing is held once released");
    drop(content_block);
    assert_eq!(shutdown(core), MorkResult::Ok);
}

#[test]
fn the_settings_are_loaded_or_explained() {
    let load = |dir: &CString| {
        agree();
        let mut settings = MaybeUninit::<MorkSettings>::zeroed();
        let mut why = [b'?'.cast_signed(); 256];
        why[255] = 0;
        // SAFETY: the string is NUL-terminated, the out-params valid for writes of their sizes.
        let result =
            unsafe { mork_core_load_settings(dir.as_ptr(), settings.as_mut_ptr(), why.as_mut_ptr(), why.len()) };
        (result, text_of(&why))
    };
    assert_eq!(
        load(&content_dir()),
        (MorkResult::Ok, String::new()),
        "the test content's settings, with nothing to explain"
    );
    let elsewhere = CString::new(env!("CARGO_MANIFEST_DIR")).expect("no NUL in a path");
    let (result, reason) = load(&elsewhere);
    assert_eq!(result, MorkResult::BadContent);
    assert!(!reason.is_empty(), "an error says why");
}

/// What `mork_core_timing_line` says of the timing of `timing`, a code, and its result.
fn timing_line(core: *mut MorkCore, timing: u32) -> (MorkResult, String) {
    let mut out = MaybeUninit::<MorkText>::zeroed();
    // SAFETY: the handle is the caller's, and `out` is valid for a write.
    let result = unsafe { mork_core_timing_line(core, timing, out.as_mut_ptr()) };
    // SAFETY: zeroed, and written only whole.
    (result, text_of(&unsafe { out.assume_init() }.chars))
}

#[test]
fn a_timings_line_is_its_summary_named_and_empty_until_it_counts() {
    let block = Block::new();
    let (result, core) = block.init();
    assert_eq!(result, MorkResult::Ok);
    let line = |code: u32| timing_line(core, code);
    assert_eq!(line(MorkTiming::Frame as u32), (MorkResult::Ok, String::new()), "nothing counted yet");
    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_record_timing(core, MorkTiming::Frame as u32, 1_500_000) }, MorkResult::Ok);
    let (result, frame) = line(MorkTiming::Frame as u32);
    assert_eq!(result, MorkResult::Ok);
    assert_eq!(frame, format!("timing frame [{}]: {}", thread_cpu::CLOCK, timing_summary(core, MorkTiming::Frame)));
    let codes = u32::try_from(MORK_TIMINGS).expect("a few timings");
    assert_eq!(line(codes), (MorkResult::BadArgument, String::new()), "a code that names no timing");
    // SAFETY: a null `out` is the error under test.
    assert_eq!(unsafe { mork_core_timing_line(core, 0, null_mut()) }, MorkResult::BadArgument, "nowhere to write");

    // Walk and builds reports follow the same buffer-length contract and write nothing on error.
    let mut small = [b'x'.cast_signed(); 8];
    // SAFETY: testing null and undersized output buffers on a live handle.
    assert_eq!(unsafe { mork_core_walk_report(core, null_mut(), MORK_WALK_REPORT_BYTES) }, MorkResult::BadArgument);
    // SAFETY: `small` is valid for writes of `small.len()` bytes on a live handle.
    assert_eq!(unsafe { mork_core_walk_report(core, small.as_mut_ptr(), small.len()) }, MorkResult::BadArgument);
    // SAFETY: null `out` is the error under test on a live handle.
    assert_eq!(unsafe { mork_core_builds_report(core, null_mut(), MORK_BUILDS_REPORT_BYTES) }, MorkResult::BadArgument);
    // SAFETY: `small` is valid for writes of `small.len()` bytes on a live handle.
    assert_eq!(unsafe { mork_core_builds_report(core, small.as_mut_ptr(), small.len()) }, MorkResult::BadArgument);
    assert!(small.iter().all(|&b| b == b'x'.cast_signed()), "failed report calls write nothing");

    let mut walk_buf = [0 as c_char; MORK_WALK_REPORT_BYTES];
    let mut builds_buf = [0 as c_char; MORK_BUILDS_REPORT_BYTES];
    // SAFETY: `walk_buf` is sized to the exported bound on a live handle.
    assert_eq!(unsafe { mork_core_walk_report(core, walk_buf.as_mut_ptr(), walk_buf.len()) }, MorkResult::Ok);
    // SAFETY: `builds_buf` is sized to the exported bound on a live handle.
    assert_eq!(unsafe { mork_core_builds_report(core, builds_buf.as_mut_ptr(), builds_buf.len()) }, MorkResult::Ok);
    let walk_text = text_of(&walk_buf);
    let builds_text = text_of(&builds_buf);
    assert!(walk_text.starts_with("walk moving: path 0.000 m ") && walk_text.contains("\nwalk stationary: "));
    assert!(builds_text.starts_with("builds predicted: sent 0, "));
    assert_eq!(shutdown(core), MorkResult::Ok);
}

#[test]
fn the_process_block_holds_the_frames_kept_and_each_workers_scratch() {
    let kept = |frames_kept: u32| {
        let profiling = MorkProfiling { frames_kept, ..config().profiling };
        footprint(&MorkConfig { profiling, ..config() })
    };
    let (two, more) = (kept(2).expect("accepted"), kept(1002).expect("accepted"));
    // A row's start more than makes up for the block's rounding.
    assert!(more.bytes - two.bytes >= 1000 * 2 * 4 * MORK_TIMINGS, "a row holds a sum and a count per timing");
    assert_eq!(kept(1).err(), Some(MorkResult::BadArgument), "a row for the frame under way alone");

    let workers = |worker_threads| footprint(&MorkConfig { worker_threads, ..config() }).expect("accepted").bytes;
    assert_eq!(workers(3) - workers(1), 2 * mork_core::workers::scratch_bytes());
}

/// What `mork_core_recent_frames` says of the timings of `codes` over `window_ms`, and its result;
/// a figure it did not write has 7 frames.
fn recent_of(core: *mut MorkCore, codes: &[u32], window_ms: u32) -> (MorkResult, Vec<MorkRecent>) {
    let mut out = vec![MorkRecent { frames: 7, ..MorkRecent::default() }; codes.len()];
    // SAFETY: the handle is the caller's, and the arrays are as long as said.
    let result = unsafe { mork_core_recent_frames(core, codes.as_ptr(), codes.len(), window_ms, out.as_mut_ptr()) };
    (result, out)
}

/// What `mork_core_recent_frames` says of `timing` over `window_ms`, and its result.
fn recent(core: *mut MorkCore, timing: MorkTiming, window_ms: u32) -> (MorkResult, MorkRecent) {
    let (result, out) = recent_of(core, &[timing as u32], window_ms);
    (result, out[0])
}

#[test]
fn the_frames_are_counted_a_row_each_and_summed_up_over_a_recent_window() {
    let block = Block::new();
    let (result, core) = block.init();
    assert_eq!(result, MorkResult::Ok);
    // Frames begun 10 ms apart on the client's clock.
    for frame in 1..=3_u64 {
        // SAFETY: the handle is live.
        assert_eq!(unsafe { mork_core_frame_begin(core, frame * 10_000_000) }, MorkResult::Ok);
        // SAFETY: the handle is live.
        assert_eq!(unsafe { mork_core_record_timing(core, MorkTiming::Frame as u32, frame * 1000) }, MorkResult::Ok);
    }
    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_frame_begin(core, 40_000_000) }, MorkResult::Ok);
    let (result, frames) = recent(core, MorkTiming::Frame, 60_000);
    assert_eq!(result, MorkResult::Ok);
    assert_eq!((frames.frames, frames.counted, frames.mean_us, frames.worst_us), (3, 3, 2, 3));
    assert_eq!(frames.span_us, 30_000, "the frames' starts are those the client gave");
    assert_eq!(recent(core, MorkTiming::Gpu, 60_000).1.counted, 0, "nothing was timed on the GPU");
    let (result, untouched) = recent(core, MorkTiming::Frame, 60_000);
    assert_eq!(result, MorkResult::Ok);
    assert_eq!(untouched, frames, "reading writes nothing");
    let (result, both) = recent_of(core, &[MorkTiming::Gpu as u32, MorkTiming::Frame as u32], 60_000);
    assert_eq!((result, both[1]), (MorkResult::Ok, frames), "each by its place");
    assert_eq!(both[0].counted, 0);
    let past = u32::try_from(MORK_TIMINGS).expect("a few timings");
    let (result, out) = recent_of(core, &[MorkTiming::Frame as u32, past], 1000);
    assert_eq!((result, out[0].frames), (MorkResult::BadArgument, 7), "an error writes nothing");
    assert_eq!(recent_of(core, &[0; MORK_TIMINGS + 1], 1000).0, MorkResult::BadArgument, "more than there are");
    assert_eq!(recent_of(core, &[], 1000).0, MorkResult::BadArgument, "none");
    let asked = MorkTiming::Frame as u32;
    // SAFETY: a null `out` is the error under test.
    let unwritable = unsafe { mork_core_recent_frames(core, &raw const asked, 1, 1000, null_mut()) };
    assert_eq!(unwritable, MorkResult::BadArgument);
    let mut heap = MorkRecentHeap { resident_bytes: 7, ..MorkRecentHeap::default() };
    // SAFETY: the handle is live and `heap` is valid for a write.
    assert_eq!(unsafe { mork_core_recent_heap(core, 60_000, &raw mut heap) }, MorkResult::Ok);
    assert_eq!(heap.resident_bytes, 0, "written: the client handed over no resident bytes");
    // SAFETY: a null `out` is the error under test.
    assert_eq!(unsafe { mork_core_recent_heap(core, 1000, null_mut()) }, MorkResult::BadArgument);
    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_timings_clear(core) }, MorkResult::Ok);
    assert_eq!(recent(core, MorkTiming::Frame, 60_000).1, MorkRecent::default(), "cleared with the timings");
    assert_eq!(shutdown(core), MorkResult::Ok);
    assert_eq!(recent(core, MorkTiming::Frame, 1000).0, MorkResult::BadArgument, "a core shut down");
    // SAFETY: a handle shut down is the error under test.
    assert_eq!(unsafe { mork_core_frame_begin(core, 50_000_000) }, MorkResult::BadArgument);
    // SAFETY: as above.
    assert_eq!(unsafe { mork_core_frame_resident(core, 1) }, MorkResult::BadArgument);
    // SAFETY: as above; `heap` is valid for a write.
    assert_eq!(unsafe { mork_core_recent_heap(core, 1000, &raw mut heap) }, MorkResult::BadArgument);
}

/// `mork_core_write_profile` for `cause` into a path buffer of `capacity`, drawn by the GPU named
/// `gpu`: its result, the path and the reason.
fn write_profile_by(core: *mut MorkCore, cause: u32, capacity: usize, gpu: &[u8]) -> (MorkResult, String, String) {
    let gpu = CString::new(gpu).expect("no NUL");
    let mut path = vec![b'?'.cast_signed(); 4096];
    path[4095] = 0;
    let mut why = [b'?'.cast_signed(); 1024];
    why[1023] = 0;
    // SAFETY: the handle is the caller's, the string NUL-terminated, the buffers as large as said.
    let result = unsafe {
        mork_core_write_profile(
            core,
            cause,
            gpu.as_ptr(),
            4,
            path.as_mut_ptr(),
            capacity.min(path.len()),
            why.as_mut_ptr(),
            why.len(),
        )
    };
    (result, text_of(&path), text_of(&why))
}

/// `write_profile_by` a test's GPU.
fn write_profile(core: *mut MorkCore, cause: u32, capacity: usize) -> (MorkResult, String, String) {
    write_profile_by(core, cause, capacity, b"a test's GPU")
}

#[test]
fn a_profile_is_written_to_the_players_folder_with_a_row_a_frame_that_sum_to_the_summary() {
    let player = Player::new();
    let block = Block::new();
    let (result, core) = block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    let profiles = std::path::Path::new(player.dir.to_str().expect("text")).join(PROFILES);
    let frames = 5_u64;
    for frame in 1..=frames {
        // SAFETY: the handle is live.
        assert_eq!(unsafe { mork_core_frame_begin(core, frame * 16_666_667) }, MorkResult::Ok);
        // SAFETY: the handle is live.
        let recorded = unsafe { mork_core_record_timing(core, MorkTiming::Frame as u32, frame * 1_234_000) };
        assert_eq!(recorded, MorkResult::Ok);
    }
    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_frame_resident(core, 123_456_789) }, MorkResult::Ok);
    let (result, path, why) = write_profile(core, 7, 4096);
    assert_eq!((result, path.starts_with('?')), (MorkResult::BadArgument, true), "no cause has code 7");
    assert_eq!(why, "");
    let (result, path, _) = write_profile(core, MorkProfileCause::Key as u32, 8);
    assert_eq!((result, path.starts_with('?')), (MorkResult::BadArgument, true), "no room for the path");
    assert!(!profiles.exists(), "and nothing written");
    let (result, path, why) = write_profile(core, MorkProfileCause::Key as u32, 4096);
    assert_eq!((result, why.as_str()), (MorkResult::Ok, ""));
    let path = std::path::PathBuf::from(path);
    assert_eq!(path.parent(), Some(profiles.as_path()));
    let text = std::fs::read_to_string(&path).expect("the profile is written");
    for part in ["cause key", "gpu a test's GPU", "gpu-trail 4"] {
        assert!(text.lines().any(|line| line == part), "no {part:?} in {text}");
    }
    let columns: Vec<&str> =
        text.lines().find_map(|line| line.strip_prefix("columns: ")).expect("the rows' columns").split(' ').collect();
    assert_eq!(columns[..2], ["start-us", "capture"]);
    assert_eq!(columns[2 + MORK_TIMINGS..], ["allocations", "frees", "bytes", "live-bytes", "resident-bytes"]);
    assert_eq!(columns.len(), 2 + MORK_TIMINGS + 5, "a column for every timing, the core's and the workers' too");
    let at = columns.iter().position(|column| *column == "frame").expect("a column of the frame's CPU");
    let rows: Vec<&str> =
        text.lines().filter(|line| line.starts_with("whole ") || line.starts_with("under-way ")).collect();
    assert!(rows.last().is_some_and(|row| row.starts_with("under-way ")), "the last frame is under way: {text}");
    let marked: Vec<&str> = rows.iter().filter_map(|row| row.split(' ').nth(2)).collect();
    assert_eq!(marked.last(), Some(&"yes"), "the frame the profile is written in is the capture's: {text}");
    assert!(marked[..marked.len() - 1].iter().all(|mark| *mark == "no"), "{text}");
    assert!(rows.last().is_some_and(|row| row.ends_with(" 123456789")), "the resident bytes read: {text}");
    let cells: Vec<(u64, u64)> = rows
        .iter()
        .filter_map(|line| line.split_once(' ').map(|(_, row)| row))
        .map(|row| {
            let cell = row.split(' ').nth(at).expect("a cell a column");
            let (micros, count) = cell.split_once('/').expect("micros/count");
            (micros.parse().expect("a number"), count.parse().expect("a number"))
        })
        .collect();
    assert_eq!(cells.len(), usize::try_from(frames).expect("a few"), "a row a frame");
    let summary = timing_summary(core, MorkTiming::Frame);
    let (micros, count) = cells.iter().fold((0, 0), |(micros, count), cell| (micros + cell.0, count + cell.1));
    assert_eq!(count, summary.count);
    // Whole microseconds a frame, so the summary's mean is exact.
    assert_eq!(micros, summary.mean_us * summary.count, "the rows sum to what the summary counted");
    let (_, line) = timing_line(core, MorkTiming::Frame as u32);
    assert!(text.lines().any(|held| held == line), "the summary is the line the client's log prints: {text}");
    assert_eq!(shutdown(core), MorkResult::Ok);
}

#[test]
fn a_gpus_name_that_is_not_utf8_is_still_its_name() {
    let player = Player::new();
    let block = Block::new();
    let (result, core) = block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    let (result, path, _) = write_profile_by(core, MorkProfileCause::Quit as u32, 4096, b"Radeon \xe9 \xe2\x82");
    assert_eq!(result, MorkResult::Ok);
    let text = std::fs::read_to_string(&path).expect("the profile is written");
    assert!(text.lines().any(|line| line == "gpu Radeon \u{fffd} \u{fffd}"), "{text}");
    assert_eq!(shutdown(core), MorkResult::Ok);
}

/// What `mork_core_timing_summary` says of `timing`.
fn timing_summary(core: *mut MorkCore, timing: MorkTiming) -> MorkSummary {
    let mut summary = MorkSummary::default();
    // SAFETY: the handle is the caller's, and `summary` is valid for a write.
    assert_eq!(unsafe { mork_core_timing_summary(core, timing as u32, &raw mut summary) }, MorkResult::Ok);
    summary
}

#[test]
fn the_ui_mod_is_handed_over_into_the_clients_memory_on_success_only() {
    fn load(
        dir: &CString,
        settings: &mut MaybeUninit<MorkUiSettings>,
        script: &mut [u8],
        capacity: usize,
    ) -> MorkResult {
        agree();
        let mut why = [b'?'.cast_signed(); 256];
        why[255] = 0;
        // SAFETY: the strings are NUL-terminated, the buffers valid for at least the lengths given.
        let result = unsafe {
            mork_core_load_ui(
                dir.as_ptr(),
                settings.as_mut_ptr(),
                script.as_mut_ptr(),
                capacity.min(script.len()),
                why.as_mut_ptr(),
                why.len(),
            )
        };
        let reason = text_of(&why);
        assert_eq!(result == MorkResult::BadContent, !reason.is_empty(), "a reason for bad content alone: {reason}");
        result
    }
    let content = content_dir();
    let elsewhere = CString::new(env!("CARGO_MANIFEST_DIR")).expect("no NUL in a path");
    let mut settings = MaybeUninit::<MorkUiSettings>::zeroed();
    let mut script = vec![0xAA_u8; MORK_UI_SCRIPT_BYTES];
    let short = MORK_UI_SCRIPT_BYTES - 1;
    assert_eq!(load(&content, &mut settings, &mut script, short), MorkResult::BadArgument, "short of the largest");
    assert_eq!(load(&elsewhere, &mut settings, &mut script, MORK_UI_SCRIPT_BYTES), MorkResult::BadContent);
    assert!(script.iter().all(|byte| *byte == 0xAA), "an error writes nothing");
    assert_eq!(load(&content, &mut settings, &mut script, MORK_UI_SCRIPT_BYTES), MorkResult::Ok);
    // SAFETY: written on success.
    let settings = unsafe { settings.assume_init() };
    let source = &script[..settings.script_bytes as usize];
    assert!(std::str::from_utf8(source).is_ok_and(|text| text.contains("ui")), "the script's text came over");
}

#[test]
#[allow(clippy::too_many_lines)] // one story: load, open, act, end, release
fn actors_live_in_the_content_and_session_blocks_through_the_c_api() {
    let (content, assets) = (content_dir(), assets_dir());
    let server = StubServer::start();
    let process_block = Block::new();
    let player = Player::new();
    let (result, core) = process_block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    let identity = seed(core, &content).expect("the test content is seeded");
    let (result, measured, _, _) = measure(core, identity, &content, assets.as_ptr());
    assert_eq!(result, MorkResult::Ok);
    let content_block = Block::of(&measured);
    let load = |len: usize| {
        let mut why = [b'?'.cast_signed(); MORK_CACHE_WHY_BYTES];
        why[MORK_CACHE_WHY_BYTES - 1] = 0;
        // SAFETY: the handle is live; the block is valid for its whole size, and so for `len`.
        let result = unsafe {
            mork_core_content_load(
                core,
                content_block.0.cast(),
                len,
                identity,
                content.as_ptr(),
                assets.as_ptr(),
                null_mut(),
                why.as_mut_ptr(),
                why.len(),
            )
        };
        (result, text_of(&why).is_empty())
    };
    assert_eq!(load(measured.bytes - 64), (MorkResult::BadContent, false), "a block short of the footprint, said");
    assert_eq!(load(measured.bytes), (MorkResult::Ok, true), "the footprint is exactly enough, with nothing to say");
    assert_eq!(load(measured.bytes).0, MorkResult::BadState, "one load until a release");

    let mut kinds = 0;
    // SAFETY: the handle is live and `kinds` valid for a write.
    assert_eq!(unsafe { mork_core_actor_kinds(core, &raw mut kinds) }, MorkResult::Ok);
    let shared = shared();
    assert_eq!(kinds as usize, shared.actors().kinds.len());
    let mut mesh =
        MorkActorMesh { vertices: null(), vertex_count: 0, indices: null(), index_count: 0, bones: 0, depth_first: 0 };
    // SAFETY: as above.
    assert_eq!(unsafe { mork_core_actor_mesh(core, 0, 0, &raw mut mesh) }, MorkResult::Ok);
    assert!(mesh.vertex_count > 0 && mesh.index_count.is_multiple_of(3) && mesh.bones > 0);
    // SAFETY: as above.
    assert_eq!(unsafe { mork_core_actor_mesh(core, kinds, 0, &raw mut mesh) }, MorkResult::BadArgument);
    let mut levels = 0;
    // SAFETY: as above.
    assert_eq!(unsafe { mork_core_actor_levels(core, &raw mut levels) }, MorkResult::Ok);
    assert_eq!(levels, 3, "the base client's whole mesh and its two levels");
    // SAFETY: as above.
    assert_eq!(unsafe { mork_core_actor_mesh(core, 0, levels - 1, &raw mut mesh) }, MorkResult::Ok);
    let coarsest = mesh.index_count;
    // SAFETY: as above.
    assert_eq!(unsafe { mork_core_actor_mesh(core, 0, 0, &raw mut mesh) }, MorkResult::Ok);
    assert!(coarsest < mesh.index_count, "the last level is coarser than the whole mesh");
    // SAFETY: as above.
    assert_eq!(unsafe { mork_core_actor_mesh(core, 0, levels, &raw mut mesh) }, MorkResult::BadArgument);

    server.join(core);
    let without = session_plan(core, Some(&tuning()), Some(&LIMITS)).expect("a session that fits");
    let crowd = MorkSessionTuning { actors: 2, ..tuning() };
    let plan = session_plan(core, Some(&crowd), Some(&LIMITS)).expect("a session that fits");
    assert!(plan.footprint.bytes > without.footprint.bytes, "the table takes room after the world");
    assert!(plan.actors_bytes > 0 && without.actors_bytes == 0, "the plan says what the table takes");
    let session = Block::of(&plan.footprint);

    let at = MorkPosition { chunk: [0, 2, 0], offset: [4.0, 0.0, 4.0] };
    let stand = |count: u32, kind: u32, corner: *const MorkPosition, side: *mut f32| {
        // SAFETY: the handle is live; the pointers are null or references.
        unsafe { mork_core_crowd_stand(core, count, kind, corner, side) }
    };
    let mut side = 0.0_f32;
    assert_eq!(stand(1, 0, &raw const at, &raw mut side), MorkResult::BadState, "no table before the session");
    let begin = |len: usize| {
        // SAFETY: the handle is live; the block is valid for its whole size.
        unsafe { mork_core_session_begin(core, session.0.cast(), len) }
    };
    assert_eq!(begin(without.footprint.bytes), MorkResult::BadBlock, "a block with no room for the table");
    assert_eq!(begin(session.1.size()), MorkResult::Ok);
    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_content_release(core) }, MorkResult::BadState, "a session is open on it");

    assert_eq!(stand(1, kinds, &raw const at, &raw mut side), MorkResult::BadArgument, "an unknown kind");
    assert_eq!(stand(0, kinds, &raw const at, &raw mut side), MorkResult::BadArgument, "an unknown kind of none");
    assert_eq!(stand(u32::MAX, 0, &raw const at, &raw mut side), MorkResult::NoRoom, "more than any table holds");
    assert_eq!(stand(1, 0, null(), &raw mut side), MorkResult::BadArgument, "no corner");
    assert_eq!(stand(1, 0, &raw const at, null_mut()), MorkResult::BadArgument, "nowhere to say the side");
    assert_eq!(stand(3, 1, &raw const at, &raw mut side), MorkResult::NoRoom, "the table holds two");
    let stand_counts = |counts: *const u32, kinds: u32, corner: *const MorkPosition, side: *mut f32| {
        // SAFETY: the handle is live; the counts are a slice or null, and the other pointers references or null.
        unsafe { mork_core_crowd_stand_counts(core, counts, kinds, corner, side) }
    };
    let counted = |counts: &[u32], corner: *const MorkPosition, side: *mut f32| {
        stand_counts(counts.as_ptr(), u32::try_from(counts.len()).expect("a few"), corner, side)
    };
    assert_eq!(counted(&[1, 1, 1], &raw const at, &raw mut side), MorkResult::NoRoom, "counted, the table holds two");
    assert_eq!(counted(&[1, 1], null(), &raw mut side), MorkResult::BadArgument, "no corner");
    assert_eq!(counted(&[1, 1], &raw const at, null_mut()), MorkResult::BadArgument, "nowhere to say the side");
    assert_eq!(stand_counts(null(), 0, &raw const at, &raw mut side), MorkResult::BadArgument, "no counts");
    let mut past_the_kinds = vec![0; kinds as usize + 1];
    past_the_kinds[kinds as usize] = 1;
    assert_eq!(
        counted(&past_the_kinds, &raw const at, &raw mut side),
        MorkResult::BadArgument,
        "a count of an unknown kind"
    );
    assert_eq!(
        stand(2, MORK_ACTOR_KIND_MIXED, &raw const at, &raw mut side),
        MorkResult::Ok,
        "a refused crowd left none"
    );
    assert!(side > 0.0, "the grid has a side");
    assert_eq!(stand(1, 0, &raw const at, &raw mut side), MorkResult::BadState, "one crowd a session");
    // SAFETY: the handle is live; the camera is a reference or null.
    unsafe {
        // With no player of its own told of, an eye draws every actor whole; an eye that is not finite is an error.
        let eye = MorkFirstPersonEye { position: at, yaw: 0.5, pitch: -0.3 };
        assert_eq!(mork_core_actors_pump(core, 0.0, &raw const at, &raw const eye), MorkResult::Ok);
        for bad in [
            MorkFirstPersonEye { yaw: f32::NAN, ..eye },
            MorkFirstPersonEye { pitch: f32::INFINITY, ..eye },
            MorkFirstPersonEye { pitch: 1.6, ..eye },
            MorkFirstPersonEye { position: MorkPosition { offset: [f32::NAN, 0.0, 0.0], ..at }, ..eye },
        ] {
            assert_eq!(mork_core_actors_pump(core, 0.0, &raw const at, &raw const bad), MorkResult::BadArgument);
        }
        assert_eq!(mork_core_actors_pump(core, 1.0 / 60.0, &raw const at, null()), MorkResult::Ok);
        assert_eq!(mork_core_actors_pump(core, 1.0 / 60.0, null(), null()), MorkResult::BadArgument);
    }
    let mut view = std::mem::MaybeUninit::<MorkActorsView>::uninit();
    // SAFETY: the handle is live and `view` valid for a write.
    assert_eq!(unsafe { mork_core_actors_view(core, view.as_mut_ptr()) }, MorkResult::Ok);
    // SAFETY: written on Ok.
    let view = unsafe { view.assume_init() };
    assert_eq!((view.rows, view.kind_count, view.pumps), (2, kinds, 2));
    assert_eq!(
        timing_summary(core, MorkTiming::ActorsPump).count,
        view.pumps,
        "the actors' pump done is the one timed"
    );
    assert_eq!(
        timing_summary(core, MorkTiming::ActorsScript).count,
        view.pumps,
        "the core scripts its crowd in each pump done, and the client's own systems record none here"
    );
    // SAFETY: the view's arrays hold `rows` entries until the next actor call.
    let placement = unsafe { *view.placements };
    let on_the_grid = |metres: f32| (-1.0..=side + 1.0).contains(&metres);
    assert!(
        on_the_grid(placement.offset[0]) && on_the_grid(placement.offset[2]) && placement.offset[1].abs() < 1.0,
        "stood on the grid from the camera: {placement:?}"
    );
    // The crowd walks by the core's script alone: no call here steers an actor, yet a row moves in half a second.
    let placements_after = |dt: f32| {
        // SAFETY: the handle is live; the camera is a reference; the view's arrays hold `rows` entries until the
        // next actor call, and are copied out before it.
        unsafe {
            assert_eq!(mork_core_actors_pump(core, dt, &raw const at, null()), MorkResult::Ok);
            let mut view = std::mem::MaybeUninit::<MorkActorsView>::uninit();
            assert_eq!(mork_core_actors_view(core, view.as_mut_ptr()), MorkResult::Ok);
            let view = view.assume_init();
            std::slice::from_raw_parts(view.placements, view.rows as usize).to_vec()
        }
    };
    let (before, later) = (placements_after(0.5), placements_after(0.5));
    assert!(
        before.iter().zip(&later).any(|(before, later)| {
            before.offset.iter().zip(later.offset).any(|(before, later)| (later - before).abs() > 0.01)
        }),
        "a scripted crowd member walked between two pumps: {before:?} then {later:?}"
    );
    // SAFETY: the handle is live; the camera is a reference.
    unsafe {
        assert_eq!(mork_core_session_end(core), MorkResult::Ok);
        let after = mork_core_actors_pump(core, 0.0, &raw const at, null());
        assert_eq!(after, MorkResult::BadState, "the table went with the session");
    }
    pump_until(core, "the block to come back", |view| view.session == MorkSessionState::Absent);
    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_content_release(core) }, MorkResult::Ok);
    assert_eq!(load(measured.bytes), (MorkResult::Ok, true), "a released block can be loaded again");
    assert_eq!(shutdown(core), MorkResult::Ok);
}

#[test]
fn a_position_moves_across_chunks_through_the_c_api() {
    agree();
    let at = MorkPosition { chunk: [0, 0, 0], offset: [7.5, 0.0, 0.25] };
    let mut out = MorkPosition { chunk: [9; 3], offset: [1.0; 3] };
    // SAFETY: the pointers are references.
    assert_eq!(unsafe { mork_position_moved(&raw const at, 1.0, -0.5, 0.0, &raw mut out) }, MorkResult::Ok);
    assert_eq!(out.chunk, [1, -1, 0]);
    assert_eq!(out.offset, [0.5, 7.5, 0.25]);
    let before = out;
    // SAFETY: as above.
    let refused = unsafe { mork_position_moved(&raw const at, f32::INFINITY, 0.0, 0.0, &raw mut out) };
    assert_eq!(refused, MorkResult::BadArgument);
    assert_eq!(out, before, "an error writes nothing");
    let mut metres = [0.0f32; 3];
    // SAFETY: the pointers are references, and `metres` holds three floats.
    assert_eq!(unsafe { mork_position_to(&raw const at, &raw const out, metres.as_mut_ptr()) }, MorkResult::Ok);
    assert_eq!(metres, [1.0, -0.5, 0.0]);
}

#[test]
fn prediction_counts_clear_checks_handle_and_zeroes_counts() {
    // SAFETY: null handle must be rejected with BadArgument.
    assert_eq!(unsafe { mork_core_prediction_counts_clear(null_mut()) }, MorkResult::BadArgument);

    let server = StubServer::start();
    let process_block = Block::new();
    let player = Player::new();
    let (result, core) = process_block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    let _content = hold_content(core);

    server.join(core);
    let session = planned_block(core, &tuning());
    assert_eq!(begin(core, &session), MorkResult::Ok);

    // Send an Actors frame so the predictor records at least one count (e.g. a stall/seed).
    let own = ActorWire::default();
    server.send_actors(ActorsHeader { tick: 5, applied_tick: 5, ..ActorsHeader::default() }, vec![own]);
    pump_until(core, "the frame", |view| view.player.tick == 5 && view.clock_tick >= 5);

    // SAFETY: the live core's view, read at once.
    let before = unsafe { &*mork_core_view(core) }.prediction.counts;
    assert_ne!(before, mork_core::predict::MorkPredictionCounts::default(), "counts should be non-zero before clear");

    // SAFETY: the handle is live.
    assert_eq!(unsafe { mork_core_prediction_counts_clear(core) }, MorkResult::Ok);
    // SAFETY: the live core's view, read at once.
    let after = unsafe { &*mork_core_view(core) }.prediction.counts;
    assert_eq!(after, mork_core::predict::MorkPredictionCounts::default(), "counts must be zeroed after clear");

    assert_eq!(shutdown(core), MorkResult::Ok);
}

#[test]
fn column_plants_checks_arguments_session_state_and_non_faceted_noop() {
    let mut out = [MorkPlantInstance::default(); MORK_COLUMN_PLANTS];
    let mut count = 99_u32;
    let mut ready = 99_u8;
    // SAFETY: null handle or null out-pointer must be rejected with BadArgument without writing.
    unsafe {
        assert_eq!(
            mork_core_column_plants(null_mut(), 0, 0, out.as_mut_ptr(), &raw mut count, &raw mut ready),
            MorkResult::BadArgument
        );
    }

    let server = StubServer::start();
    let process_block = Block::new();
    let player = Player::new();
    let (result, core) = process_block.init_as(&player);
    assert_eq!(result, MorkResult::Ok);
    let _content = hold_content(core);

    // SAFETY: live core, valid or intentionally null out pointers; no session yet.
    unsafe {
        assert_eq!(
            mork_core_column_plants(core, 0, 0, null_mut(), &raw mut count, &raw mut ready),
            MorkResult::BadArgument
        );
        assert_eq!(
            mork_core_column_plants(core, 0, 0, out.as_mut_ptr(), null_mut(), &raw mut ready),
            MorkResult::BadArgument
        );
        assert_eq!(
            mork_core_column_plants(core, 0, 0, out.as_mut_ptr(), &raw mut count, null_mut()),
            MorkResult::BadArgument
        );
        assert_eq!(
            mork_core_column_plants(core, 0, 0, out.as_mut_ptr(), &raw mut count, &raw mut ready),
            MorkResult::BadState
        );
    }
    assert_eq!((count, ready), (99, 99), "errors must not write out params");

    server.join(core);
    let session = planned_block(core, &tuning());
    assert_eq!(begin(core, &session), MorkResult::Ok);

    // SAFETY: live core with open non-faceted session and valid out-params.
    unsafe {
        assert_eq!(
            mork_core_column_plants(core, 0, 0, out.as_mut_ptr(), &raw mut count, &raw mut ready),
            MorkResult::Ok
        );
    }
    assert_eq!((count, ready), (0, 1), "non-faceted world returns zero plants and ready=1");
    assert_eq!(shutdown(core), MorkResult::Ok);
}
