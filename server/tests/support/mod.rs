//! A scripted client: the real core, driven through the same calls the C client makes, from a
//! test. It is the only unsafe code the scenario tests need, because the core lives in a
//! caller-owned block.

// Each scenario file uses some of this.
#![allow(unsafe_code, dead_code)]

use std::alloc::{Layout, alloc_zeroed, dealloc};
use std::cmp::Ordering;
use std::collections::VecDeque;
use std::ffi::CString;
use std::fmt;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mork_capi::actors::ContentFailure;
use mork_capi::beams::MorkBeams;
use mork_capi::lights::{MORK_CARRIED_LIGHT_BYTES, MorkLightSlot, MorkLightSlots};
use mork_capi::plan::{MorkSessionLimits, MorkSessionPlan, Unplanned};
use mork_capi::state::{
    self, Controls, CoreApi, MORK_NO_PAGE, MORK_QUAD_WORDS, MORK_SECTOR_CHUNKS, MorkConfig, MorkConnState, MorkCore,
    MorkDecline, MorkPlayer, MorkResult, MorkSessionState, MorkView, MorkWalkOutcome, MorkWalked,
};
use mork_capi::timings::MorkTiming;
use mork_core::actors::compose::ActorInput;
use mork_core::actors::stamp::STAMP_FILE;
use mork_core::actors::table::{MORK_FLOATS_PER_BONE, MorkActorLight};
use mork_core::announcement::MorkAnnouncement;
use mork_core::build::{Aim, Build};
use mork_core::content::{
    CacheNotes, ClientContent, Content, HerdTable, Local, MorkHabitus, MorkSessionTuning, MorkViewOffers,
    ServerContent, SharedContent,
};
use mork_core::identity::{BuildId, MorkContentIdentity};
use mork_core::metrics::{Distribution, MorkSummary};
use mork_core::movement::facets::ChunkGround;
use mork_core::movement::{MorkMovementMode, MoveInput};
use mork_core::net::LinkConditions;
use mork_core::net::server::{Listener, Pending, SessionEnd, Traffic};
use mork_core::net::trust::{Credential, Fingerprint, KNOWN_SERVERS, PLAYER_KEY, Pins};
use mork_core::panic_hook;
use mork_core::protocol::Message;
use mork_core::replica::{DrawnChecks, MorkViewDistance};
use mork_core::session::{MorkSessionSpec, PAGE_QUADS};
use mork_core::thread_cpu;
use mork_core::world::block::{AIR, Facing, MORK_SHAPE_LADDER_FIRST, MorkBlockId, MorkBlockTable};
use mork_core::world::chunk;
use mork_core::world::codec::chunk_hash;
use mork_core::world::coords::VOLUME;
use mork_core::world::day::Day;
use mork_core::world::light::sky;
use mork_core::world::sky::ColumnState;
use mork_core::world::store::ChunkState;
use mork_core::world::voxel::Voxel;
use mork_core::world::{Blocks, ChunkPos, ColumnPos, VoxelPos};
use mork_server::stats::EditCause;
use mork_server::stats::ServerStats;
use mork_server::{ServerOptions, TOPS_IN_A_ROW};
use mork_test_support::wall::{HANG_GUARD, HangGuard, Kbit, Laps, Stopwatch, Wall, report};
use mork_test_support::{Scratch, thread_live_bytes};

pub mod ground;
mod ledger;
pub mod world;

const PUMP_INTERVAL: Duration = Duration::from_millis(1);

/// Where this process's scenarios keep their crash log. The hook aborts the process after writing
/// it, so no test can read it back: a test that survives is the proof it stayed empty, and the C
/// client's crash scenario (`harness run client-test`) is the one that proves the log is written.
fn crash_log_path() -> PathBuf {
    std::env::temp_dir().join(format!("scenario-crash-{}.log", std::process::id()))
}

/// The content the scenarios run on: the set the test binary chose (`choose_content`), which wins over
/// the run's `MORK_CONTENT`; else that folder, as `scripts/world.sh` has its budgets measured on the base
/// set; else the checkout's test set (D-AMIDXHPWYNKEHYTE).
pub fn content_folder() -> PathBuf {
    CONTENT
        .get_or_init(|| {
            std::env::var_os("MORK_CONTENT").map_or_else(|| mork_test_support::content::compiled("test"), PathBuf::from)
        })
        .clone()
}

static CONTENT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Has every scenario of the process run on the compiled content set `set`, as a test binary whose
/// scenarios all need it says before anything reads the content: a second choice, or one after the
/// content was read, panics, as the content would differ between the peers of one process.
pub fn choose_content(set: &str) {
    let chosen = mork_test_support::content::compiled(set);
    assert_eq!(CONTENT.get_or_init(|| chosen.clone()), &chosen, "the process's scenarios run on one content set");
}

/// The shared content the scenarios run on.
pub fn shared() -> &'static SharedContent {
    static SHARED: std::sync::OnceLock<SharedContent> = std::sync::OnceLock::new();
    SHARED.get_or_init(|| SharedContent::load(&content_folder()).expect("the content's shared content loads"))
}

/// The number of the one kind of the content the scenarios run on that hunts walking straight; fails naming the
/// kinds that do when the content has none or several, as the scenarios' hunter is not a guess.
pub fn straight_kind() -> u8 {
    shared().actors().straight_kind().unwrap_or_else(|hunters| {
        panic!(
            "the scenarios need exactly one actor kind with sight short of all round, hunt and hearing and without \
             navigation; the content has: {hunters:?}"
        )
    })
}

/// `straight_kind` of the kinds that hunt by navigating.
pub fn navigating_kind() -> u8 {
    shared().actors().navigating_kind().unwrap_or_else(|hunters| {
        panic!(
            "exactly one actor kind with sight, hunt, navigation and hearing is needed; the content has: {hunters:?}"
        )
    })
}

/// The test set's hunter, which hunts by sight alone and walks straight, and what its content says of its hunt.
#[derive(Clone, Copy)]
pub struct Hunt {
    pub kind: u8,
    pub arrive_m: f32,
    pub reach: f32,
    pub walk_speed: f32,
    /// The ticks without sight of its target after which it forgets it.
    pub give_up_ticks: u64,
}

pub const TEST_HUNTER: &str = "mork.test:hunter";

pub fn test_hunter(tick_hz: u32) -> Hunt {
    let actors = shared().actors();
    let kind = actors.kind_number(TEST_HUNTER).expect("the test set's hunter");
    let hunt = actors.hunt_table().of(kind).expect("the hunter hunts");
    let give_up_ticks = mork_core::movement::duration_ticks(hunt.give_up_s, tick_hz);
    let habitus = actors.kinds[TEST_HUNTER].habitus;
    Hunt { kind, arrive_m: hunt.arrive_m, reach: habitus.reach, walk_speed: habitus.walk_speed, give_up_ticks }
}

/// The number and content key of the sole actor kind with `herd`, so scenarios never hard-code a kind key.
pub fn herding_kind() -> (u8, String) {
    let found: Vec<(usize, &str)> = shared()
        .actors()
        .kinds
        .iter()
        .enumerate()
        .filter_map(|(index, (key, kind))| kind.herd.is_some().then_some((index, key.as_str())))
        .collect();
    let [(index, key)] = found.as_slice() else {
        let keys: Vec<&str> = found.iter().map(|&(_, key)| key).collect();
        panic!("the scenarios need exactly one actor kind with herd; the content has: {keys:?}");
    };
    (u8::try_from(*index).expect("kind fits u8"), (*key).to_owned())
}

/// The habitus of the scenarios' players, from the content they run on.
pub fn player_habitus() -> MorkHabitus {
    shared().actors().player_habitus()
}

/// The block the content the scenarios run on has a player place.
pub fn placed_block() -> MorkBlockId {
    let client = ClientContent::load(&content_folder()).expect("the client content loads");
    client.place_block(shared().blocks()).expect("the client places a block of the world")
}

/// A block that gives light, and one that is solid and dark, of whatever world the scenarios run
/// on: the generator's own, so that no scenario names a block of the content.
pub fn lamp() -> MorkBlockId {
    shared().worldgen().lamp
}

/// The block of the content's ladders that has the one facing the movement tests build their runs for: the way the
/// core's step reads a run from the side it is grabbed from.
pub fn ladder() -> MorkBlockId {
    let table = shared().table();
    (1..table.kinds)
        .map(|id| MorkBlockId::try_from(id).expect("a block id fits"))
        .find(|&id| table.ladder(id) == Facing::of_shape(MORK_SHAPE_LADDER_FIRST))
        .expect("the content has a ladder of the first facing")
}

pub fn rock() -> MorkBlockId {
    shared().worldgen().rock
}

/// A block of memory the client lends the core, freed when dropped.
struct Lent {
    at: NonNull<u8>,
    layout: Layout,
}

impl Lent {
    fn new(bytes: usize, alignment: usize) -> Self {
        let layout = Layout::from_size_align(bytes, alignment).expect("a valid layout");
        // SAFETY: the layout has a non-zero size.
        let at = NonNull::new(unsafe { alloc_zeroed(layout) }).expect("the block can be allocated");
        Self { at, layout }
    }
}

impl Drop for Lent {
    fn drop(&mut self) {
        // SAFETY: allocated with this layout, and the core that used it has been shut down.
        unsafe { dealloc(self.at.as_ptr(), self.layout) };
    }
}

/// A player's folder: their key and the servers they trust, removed once the last client of the
/// player in the scenario is gone. Two clients of one folder are the same player.
#[derive(Clone)]
pub struct Player(Rc<Scratch>);

impl Player {
    pub fn new() -> Self {
        Self(Rc::new(Scratch::new("scenario-player")))
    }

    /// The player's key, as their client keeps it, for a client other than the core's to play as them.
    pub fn key(&self) -> Credential {
        Credential::load_or_create(&self.0.path().join(PLAYER_KEY)).expect("the player's key loads")
    }

    /// The servers the player trusts, as the core keeps them.
    pub fn pins(&self) -> Pins {
        Pins::at(self.0.path().join(KNOWN_SERVERS))
    }

    fn folder(&self) -> CString {
        CString::new(self.0.path().to_str().expect("a temporary folder's path is text")).expect("no NUL in a path")
    }
}

/// What an input chooses besides how the player moves.
#[derive(Clone, Copy, Default)]
struct Chosen {
    hand: Option<u8>,
    build: Option<Build>,
    mode: Option<MorkMovementMode>,
}

pub struct ScriptedClient {
    player: Player,
    /// The client's content cache, its own unless a scenario has two clients share one, so that no
    /// two tests' clients share one.
    cache: PathBuf,
    _own_cache: Option<Scratch>,
    core: NonNull<MorkCore>,
    block: Lent,
    session_block: Option<Lent>,
    content_block: Option<Lent>,
    /// The unpacked assets the client's content is loaded with, if any: a load for a join's
    /// content stage is made with them too.
    assets: Option<PathBuf>,
    last_input_tick: u64,
    /// Inputs given to the core to send, of every kind.
    inputs_sent: u64,
    /// The inputs sent that the server has not yet said it applied, with when each was sent.
    unapplied: VecDeque<(u32, Stopwatch)>,
    /// How long each input took from being sent to the server saying it applied it, as seen at
    /// the pump that heard it.
    applied_after: Vec<Wall>,
}

/// One client frame: predicted player state, clock, and every drawn row of the requested actor
/// kind as `((slot, generation), offset_m)`.
pub struct DrawnFrame {
    pub player: MorkPlayer,
    pub clock_tick: u64,
    pub drawn: Vec<((u32, u32), [f32; 3])>,
}

/// The view distance the client opens a session with: the session's spec, the chunk it looks from
/// first, and how far from there it sees.
pub fn client_view_distance() -> (MorkSessionSpec, ChunkPos, MorkViewDistance) {
    client_view_distance_with(|_| {})
}

/// The client's view distance as `change` leaves its content.
pub fn client_view_distance_with(
    change: impl FnOnce(&mut ClientContent),
) -> (MorkSessionSpec, ChunkPos, MorkViewDistance) {
    let mut client = ClientContent::load(&content_folder()).expect("the client content loads");
    change(&mut client);
    let view = client.world.view_distance.default_view();
    let spec = MorkSessionSpec { actors: 0, remote_actors: 0, ..client.world.session(&view) };
    let [x, y, z] = client.visit.centre;
    (spec, ChunkPos::new(x, y, z), view.in_chunks())
}

/// What the content announces: what a scripted client is, and what a scripted server says.
pub fn content_announcement() -> MorkAnnouncement {
    MorkAnnouncement::of_this_build(shared(), BuildId::UNSTAMPED)
}

impl ScriptedClient {
    /// A client of a new player with the content, which it holds the server against.
    pub fn start(link: Option<LinkConditions>) -> Self {
        Self::start_as(&Player::new(), link)
    }

    /// The same, as `player`.
    pub fn start_as(player: &Player, link: Option<LinkConditions>) -> Self {
        let mut client = Self::start_holding_nothing(player, link);
        // As the C client does, it holds its content, which it judges the server by, before it connects.
        client.load_content(None);
        client
    }

    /// A client of a new player whose cache is `other`'s, as two clients of one user's install
    /// share it, holding the content as `start` does.
    pub fn start_sharing_cache(other: &Self) -> Self {
        let mut client = Self::start_on_cache(&Player::new(), None, Some(other.cache.clone()));
        client.load_content(None);
        client
    }

    /// A client of `player` whose core holds no content yet: what `start_as` makes before its load.
    pub fn start_holding_nothing(player: &Player, link: Option<LinkConditions>) -> Self {
        Self::start_on_cache(player, link, None)
    }

    /// `start_holding_nothing`, on the cache folder `shared` when given, else on one of its own.
    fn start_on_cache(player: &Player, link: Option<LinkConditions>, shared: Option<PathBuf>) -> Self {
        ledger::hold_the_running_test();
        // As the C client has it, a panic anywhere in the process leaves a report and aborts,
        // instead of unwinding into a test that would hang or pass. Under the suite each test has a
        // process of its own (.config/nextest.toml), so the abort ends only the test that panicked;
        // a test binary run directly, as `scripts/world.sh` runs the world's, ends at its first panic.
        panic_hook::install();
        panic_hook::set_crash_log(crash_log_path());
        let client = ClientContent::load(&content_folder()).expect("the client content loads");
        let folder = player.folder();
        let own_cache = shared.is_none().then(|| Scratch::new("scenario-cache"));
        let cache = shared.unwrap_or_else(|| own_cache.as_ref().expect("made above").path().to_path_buf());
        let cache_dir =
            CString::new(cache.to_str().expect("a temporary folder's path is text")).expect("no NUL in a path");
        let config = MorkConfig {
            net_threads: 1,
            worker_threads: 2,
            link_latency_ms: link.map_or(0, |link| u32::try_from(link.latency.as_millis()).expect("a short latency")),
            // A loss is a share, 0 to 1, so its permille is 0 to 1000.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            link_loss_permille: link.map_or(0, |link| (link.loss * 1000.0).round() as u32),
            link_seed: link.map_or(0, |link| link.seed),
            crash_log_path: std::ptr::null(),
            player_dir: folder.as_ptr(),
            cache_dir: cache_dir.as_ptr(),
            remote_easing: client.world.remote_easing,
            input_lead_margin_ticks: client.input_lead_margin_ticks,
            pump: client.pump,
            profiling: client.profiling,
            content_cache_entries: client.content_cache_entries,
            view_offers: MorkViewOffers::of(&client.world.view_distance),
            check_pixels: 0,
            check_light_exponent: 0.0,
            trust_key: std::ptr::null(),
            shade_in_step: 0,
        };
        let footprint = state::footprint(&config).expect("the config is accepted");
        let block = Lent::new(footprint.bytes, footprint.alignment);
        // SAFETY: the block is as large and aligned as the footprint says and outlives the core;
        // `Drop` shuts the core down before freeing it. The config's strings outlive the call.
        let core = unsafe { state::init(block.at.as_ptr(), block.layout.size(), &config) }.expect("the core starts");
        Self {
            player: player.clone(),
            cache,
            _own_cache: own_cache,
            core,
            block,
            session_block: None,
            content_block: None,
            assets: None,
            last_input_tick: 0,
            inputs_sent: 0,
            unapplied: VecDeque::new(),
            applied_after: Vec::new(),
        }
    }

    /// Seeds the client's cache with the content the scenarios run on, and loads it from there into a
    /// content block, with its kinds from `assets` when given, as the C client does at start.
    fn load_content(&mut self, assets: Option<&Path>) {
        let content = content_folder();
        let identity = self.core().seed_content(&content, &mut Untidy::default()).expect("the content is seeded");
        self.assets = assets.map(Path::to_path_buf);
        self.load_identity(identity).expect("the content loads");
    }

    /// Loads the content `identity` from the cache into a new content block, with the client's own
    /// files from the scenarios' content folder and its kinds from the client's assets, as the C
    /// client does: measured first, then filled.
    pub fn load_identity(&mut self, identity: MorkContentIdentity) -> Result<(), ContentFailure> {
        let content = content_folder();
        let assets = self.assets.clone();
        let footprint =
            self.core().content_footprint(identity, &content, assets.as_deref(), u64::MAX, &mut Untidy::default())?;
        let lent = Lent::new(footprint.bytes, footprint.alignment);
        // SAFETY: the block is as large and aligned as the footprint says, and is freed only after
        // the core has released it or is shut down.
        let loaded = unsafe {
            self.core().load_content(
                lent.at.as_ptr(),
                lent.layout.size(),
                identity,
                &content,
                assets.as_deref(),
                &mut Untidy::default(),
            )
        };
        loaded?;
        self.content_block = Some(lent);
        Ok(())
    }

    /// Gives the content block back, which the core must take.
    pub fn release_content(&mut self) {
        assert_eq!(self.core().release_content(), MorkResult::Ok, "no session is open");
        self.content_block = None;
    }

    /// Answers the join's content stage as the C client does: joins when the held content matches;
    /// else releases it and loads the announced content, then joins, or declines with the load's
    /// reason. The load's failure, if any.
    pub fn answer_content_stage(&mut self) -> Option<ContentFailure> {
        let view = self.view();
        assert_eq!(view.state, MorkConnState::AwaitingContent);
        let (matches, announced) = (view.held_content_matches, view.announcement.content);
        if matches == 0 {
            if self.content_block.is_some() {
                self.release_content();
            }
            if let Err(failure) = self.load_identity(announced) {
                let reason = MorkDecline::of_code(failure.decline as u32).expect("a decline's code");
                assert_eq!(self.core().decline_join(reason), MorkResult::Ok);
                return Some(failure);
            }
        }
        assert_eq!(self.core().join(), MorkResult::Ok, "the held content is the announced");
        None
    }

    /// Who the server knows this client's connection as.
    pub fn identity(&self) -> Fingerprint {
        self.player.key().fingerprint()
    }

    /// The player this client plays as, for another client of the same player.
    pub fn player_folder(&self) -> Player {
        self.player.clone()
    }

    /// Lends the core a block for the world's chunks, sized for the spec and the server's announcement.
    pub fn begin_world(&mut self, spec: &MorkSessionSpec) {
        let announcement = self.core().view().announcement;
        let spec = &self.core().with_squares(*spec);
        let footprint = self.core().session_footprint(spec, &announcement).expect("the spec is accepted");
        let lent = Lent::new(footprint.bytes, footprint.alignment);
        // SAFETY: the block is as large and aligned as the footprint says, and is freed only after
        // the core is shut down, which ends the session.
        let begun = unsafe { self.core().begin_session(lent.at.as_ptr(), lent.layout.size(), spec) };
        assert_eq!(begun, MorkResult::Ok);
        self.session_block = Some(lent);
    }

    /// Plans the session the C client would for the server joined, within `limits`, from the client content's own
    /// tuning with no actors.
    #[expect(clippy::result_large_err, reason = "the core's own result")]
    pub fn plan_session(&mut self, limits: &MorkSessionLimits) -> Result<MorkSessionPlan, Unplanned> {
        let client = ClientContent::load(&content_folder()).expect("the client content loads");
        let tuning = MorkSessionTuning { actors: 0, remote_actors: 0, ..client.world.tuning() };
        self.core().session_plan(&tuning, limits)
    }

    /// Lends the core a block for the session last planned.
    pub fn begin_planned_world(&mut self, plan: &MorkSessionPlan) {
        let lent = Lent::new(plan.footprint.bytes, plan.footprint.alignment);
        // SAFETY: the block is as large and aligned as the plan says, and is freed only after the core is shut down,
        // which ends the session.
        let begun = unsafe { self.core().begin_planned(lent.at.as_ptr(), lent.layout.size()) };
        assert_eq!(begun, MorkResult::Ok);
        self.session_block = Some(lent);
    }

    /// Loads the content again with the actor kinds from the unpacked assets of the build folder,
    /// so that the session can draw the other players; before any session is begun.
    pub fn load_actors(&mut self) {
        self.release_content();
        self.load_content(Some(&mork_test_support::assets::unpacked(STAMP_FILE)));
    }

    /// Has the client's later loads read the kinds from `assets`, or none.
    pub fn use_assets(&mut self, assets: Option<&Path>) {
        self.assets = assets.map(Path::to_path_buf);
    }

    /// The client's content cache.
    pub fn cache_folder(&self) -> &Path {
        &self.cache
    }

    /// The identity of the content the client holds, if it holds any.
    pub fn held_content(&mut self) -> Option<MorkContentIdentity> {
        self.core().content().map(|content| content.identity)
    }

    /// The bytes this thread's heap holds after each of the content calls, a seed, a footprint, a
    /// fill and a release, less what it held before it, each measured alone: the block is lent
    /// before the fill's measure and freed after the release's. The core must hold no content, and
    /// holds none after.
    pub fn content_calls_heap(&mut self, assets: Option<&Path>) -> [(&'static str, i64); 4] {
        assert!(self.content_block.is_none(), "the core holds no content");
        let content = content_folder();
        let before = thread_live_bytes();
        let identity = self.core().seed_content(&content, &mut Untidy::default()).expect("the content is seeded");
        let seeded = thread_live_bytes() - before;
        let before = thread_live_bytes();
        let footprint = self
            .core()
            .content_footprint(identity, &content, assets, u64::MAX, &mut Untidy::default())
            .expect("the content is usable");
        let measured = thread_live_bytes() - before;
        let lent = Lent::new(footprint.bytes, footprint.alignment);
        let before = thread_live_bytes();
        // SAFETY: the block is as large and aligned as the footprint says, and is freed only after
        // the core has released it.
        let loaded = unsafe {
            self.core().load_content(
                lent.at.as_ptr(),
                lent.layout.size(),
                identity,
                &content,
                assets,
                &mut Untidy::default(),
            )
        };
        let filled = thread_live_bytes() - before;
        loaded.expect("the content loads");
        let before = thread_live_bytes();
        let released = self.core().release_content();
        let let_go = thread_live_bytes() - before;
        assert_eq!(released, MorkResult::Ok, "no session is open");
        drop(lent);
        [("seed", seeded), ("footprint", measured), ("fill", filled), ("release", let_go)]
    }

    /// Tells the server what the player wants for the tick after the last one heard; its sequence number.
    pub fn walk(&mut self, input: MoveInput) -> u32 {
        let tick = self.view().clock_tick + 1;
        self.send_input(tick, input)
    }

    /// What the player wants this frame, offered to the core as the C client's walk offers it: the core stamps it
    /// from the clock and the round trip and sends it, or spends the frame's attempt. The client must hold a world,
    /// which a walk is predicted over.
    pub fn play(&mut self, input: MoveInput) -> MorkWalked {
        self.play_controls(Controls { input, hand: None, build: None, mode: None })
    }

    /// Offers `input` with `build` through `CoreApi::walk`, claiming a schedule tick and predicting the build.
    pub fn play_build(&mut self, input: MoveInput, build: Build) -> MorkWalked {
        self.play_controls(Controls { input, hand: None, build: Some(build), mode: None })
    }

    fn play_controls(&mut self, controls: Controls) -> MorkWalked {
        let walked = self.core().walk(controls);
        let walked = walked.expect("a player the server has placed is walked");
        if walked.outcome == MorkWalkOutcome::Sent {
            self.unapplied.push_back((walked.seq, Stopwatch::start()));
        }
        walked
    }

    /// The player once the sim steps it: a new player stands from the first word of it and steps
    /// once the chunks around it are held, which an input applied says. The input stands still.
    pub fn stepping(&mut self) -> MorkPlayer {
        self.pump_until("the first word of the player", |view| view.player.tick > 0);
        let tick = self.tick_ahead();
        let still = self.send_input(tick, MoveInput::default());
        self.pump_until("the player to step", |view| view.player.applied_seq >= still);
        self.player()
    }

    /// Stands still and asks to move in `mode`; the player once the sim has applied the ask.
    pub fn choose_mode(&mut self, mode: MorkMovementMode) -> MorkPlayer {
        let tick = self.tick_ahead();
        let chosen = self.send(tick, MoveInput::default(), Chosen { mode: Some(mode), ..Chosen::default() });
        self.pump_until("the mode asked for to be applied", |view| view.player.applied_seq >= chosen);
        self.player()
    }

    /// A tick a few past the last heard, inside the lead, for an input that must not be late even on
    /// a busy machine.
    fn tick_ahead(&mut self) -> u64 {
        const AHEAD_TICKS: u64 = 4;
        self.view().last_server_tick + AHEAD_TICKS.min(u64::from(self.view().input_lead_ticks))
    }

    /// `walk`, unless an input for the next tick has been sent already; whether it sent one.
    pub fn walk_once_a_tick(&mut self, input: MoveInput) -> bool {
        self.walk_next_tick(input).is_some()
    }

    /// `walk_once_a_tick`, giving the sequence number of the input sent.
    fn walk_next_tick(&mut self, input: MoveInput) -> Option<u32> {
        let tick = self.view().clock_tick + 1;
        (tick > self.last_input_tick).then(|| {
            self.last_input_tick = tick;
            self.send_input(tick, input)
        })
    }

    /// Tells the server what the player wants for `tick`; the input's sequence number.
    pub fn send_input(&mut self, tick: u64, input: MoveInput) -> u32 {
        self.send(tick, input, Chosen::default())
    }

    /// Stands still and takes the kit's `slot` into the hand, at the tick after the last one heard;
    /// the input's sequence number.
    pub fn choose_hand(&mut self, slot: u8) -> u32 {
        let tick = self.view().clock_tick + 1;
        self.send(tick, MoveInput::default(), Chosen { hand: Some(slot), ..Chosen::default() })
    }

    /// Stands still and builds, at the tick after the last one heard; the input's sequence number.
    pub fn build(&mut self, build: Build) -> u32 {
        let tick = self.view().clock_tick + 1;
        self.send(tick, MoveInput::default(), Chosen { build: Some(build), ..Chosen::default() })
    }

    /// Stands still and builds at `tick`; the input's sequence number.
    pub fn build_at(&mut self, tick: u64, build: Build) -> u32 {
        self.send(tick, MoveInput::default(), Chosen { build: Some(build), ..Chosen::default() })
    }

    /// Stands still and makes the build `choose` picks, unless an input for the next tick has been
    /// sent already; whether it built.
    pub fn build_once_a_tick(&mut self, choose: impl FnOnce(&mut Self, u64) -> Option<Build>) -> bool {
        let tick = self.view().clock_tick + 1;
        if tick <= self.last_input_tick {
            return false;
        }
        self.last_input_tick = tick;
        let build = choose(self, tick);
        self.send(tick, MoveInput::default(), Chosen { build, ..Chosen::default() });
        build.is_some()
    }

    /// What the player aims at from its eyes along `direction`, in the chunks the client holds.
    pub fn aim(&mut self, direction: [f32; 3]) -> Option<Aim> {
        self.core().aim(direction).expect("a session is held and the player placed")
    }

    fn send(&mut self, tick: u64, input: MoveInput, Chosen { hand, build, mode }: Chosen) -> u32 {
        loop {
            match self.core().send_input(tick, input, hand, build, mode) {
                Ok(seq) => {
                    self.unapplied.push_back((seq, Stopwatch::start()));
                    self.inputs_sent += 1;
                    return seq;
                }
                Err(MorkResult::QueueFull) => self.core().pump(),
                Err(other) => panic!("the core gave an error for an input: {other:?}"),
            }
        }
    }

    /// How many inputs the player has sent.
    pub fn inputs_sent(&self) -> u64 {
        self.inputs_sent
    }

    /// What the server last said of the player's own actor.
    pub fn player(&mut self) -> MorkPlayer {
        self.view().player
    }

    /// The told set as the server last said (after pumping), with the newest tick: each actor with the tick of the
    /// word its record is from, which is the newest tick less its silence. The server tells the actors it ranks best
    /// every tick and each other in its class's turn, so an actor's word may be older than the newest tick.
    pub fn told_actors(&mut self) -> (u64, Vec<(u64, mork_core::protocol::ActorWire)>) {
        let _ = self.view();
        let (tick, told) = self.core().told_actors();
        (tick, told.iter().map(|told| (tick - told.silent, told.wire)).collect())
    }

    /// Pumps one actor frame of `dt_s` seconds and returns the player state, clock, and every drawn row
    /// of actor `kind` (excluding the client's own actor).
    pub fn drawn_zombies_frame(&mut self, dt_s: f32, kind: u8) -> DrawnFrame {
        let view = self.view();
        let (player, clock_tick) = (view.player, view.clock_tick);
        assert_eq!(self.core().pump_actors(dt_s, player.position, None), MorkResult::Ok);
        let actors = self.core().actors().expect("the core runs");
        let av = actors.view().expect("a session holds actors");
        let own = actors.own();
        // SAFETY: av is valid until the next actors call, and all slices are read at once.
        let (placements, handles, ranges) = unsafe {
            let rows = av.rows as usize;
            (
                std::slice::from_raw_parts(av.placements, rows),
                std::slice::from_raw_parts(av.handles, rows),
                std::slice::from_raw_parts(av.ranges, (av.kind_count * av.level_count) as usize),
            )
        };
        let levels = av.level_count as usize;
        let kind_idx = usize::from(kind);
        let mut drawn = Vec::new();
        if kind_idx < av.kind_count as usize {
            for range in &ranges[kind_idx * levels..(kind_idx + 1) * levels] {
                let first = range.first_row as usize;
                let end = first + range.rows as usize;
                for (&handle, placement) in handles[first..end].iter().zip(&placements[first..end]) {
                    if Some(handle) != own {
                        drawn.push(((handle.slot, handle.generation), placement.offset));
                    }
                }
            }
        }
        DrawnFrame { player, clock_tick, drawn }
    }

    /// The wire record of actor `id` in the told set (after pumping), with the tick of the word it is from.
    pub fn told_actor(&mut self, id: u16) -> Option<(u64, mork_core::protocol::ActorWire)> {
        let (_, actors) = self.told_actors();
        actors.into_iter().find(|(_, actor)| actor.id == id)
    }

    /// Where the other players are drawn, in metres from the player's own position, after a frame
    /// of the actors: each call is a sixtieth of a second on, in which they ease toward the server's.
    pub fn others(&mut self) -> Vec<[f32; 3]> {
        let at = self.player().position;
        assert_eq!(self.core().pump_actors(1.0 / 60.0, at, None), MorkResult::Ok);
        let actors = self.core().actors().expect("the core runs");
        let view = actors.view().expect("a session holds actors");
        // SAFETY: the view is valid until the next actors call, and this reads it at once.
        let (placements, handles) = unsafe {
            let rows = view.rows as usize;
            (std::slice::from_raw_parts(view.placements, rows), std::slice::from_raw_parts(view.handles, rows))
        };
        let own = actors.own();
        placements.iter().zip(handles).filter(|(_, handle)| Some(**handle) != own).map(|(at, _)| at.offset).collect()
    }

    /// The item each other player's figure wields after a frame of the actors, as `others` steps it, as the
    /// C client reads it from the view's rows.
    pub fn others_wielded(&mut self) -> Vec<u8> {
        let at = self.player().position;
        assert_eq!(self.core().pump_actors(1.0 / 60.0, at, None), MorkResult::Ok);
        let actors = self.core().actors().expect("the core runs");
        let view = actors.view().expect("a session holds actors");
        // SAFETY: the view is valid until the next actors call, and this reads it at once.
        let (wielded, handles) = unsafe {
            let rows = view.rows as usize;
            (std::slice::from_raw_parts(view.wielded, rows), std::slice::from_raw_parts(view.handles, rows))
        };
        let own = actors.own();
        wielded.iter().zip(handles).filter(|(_, handle)| Some(**handle) != own).map(|(item, _)| *item).collect()
    }

    /// The light each figure drawn is drawn by after a frame of the actors, as `others` steps it, as the C
    /// client reads it from the view's rows: the player's own, if it is drawn, and each other player's.
    pub fn figures_lit(&mut self) -> (Option<MorkActorLight>, Vec<MorkActorLight>) {
        let at = self.player().position;
        assert_eq!(self.core().pump_actors(1.0 / 60.0, at, None), MorkResult::Ok);
        let actors = self.core().actors().expect("the core runs");
        let view = actors.view().expect("a session holds actors");
        // SAFETY: the view is valid until the next actors call, and this reads it at once.
        let (lights, handles) = unsafe {
            let rows = view.rows as usize;
            (std::slice::from_raw_parts(view.lights, rows), std::slice::from_raw_parts(view.handles, rows))
        };
        let own = actors.own();
        let mut lit = (None, Vec::new());
        for (light, handle) in lights.iter().zip(handles) {
            if Some(*handle) == own { lit.0 = Some(*light) } else { lit.1.push(*light) }
        }
        lit
    }

    /// The light slots as the C client reads them (`mork_core_light_slots`), after a pump; borrowed
    /// until the next.
    pub fn light_slots(&mut self) -> MorkLightSlots {
        self.view();
        self.core().light_slots().expect("a session's world is held")
    }

    /// The beams as the C client reads them (`mork_core_beams`), after a pump; borrowed until the next.
    pub fn beams(&mut self) -> MorkBeams {
        self.view();
        self.core().beams().expect("a session's world is held")
    }

    /// A frame of the C client's (`client/src/window_main.c`) as the slots see it: a pump, a frame
    /// of the actors and their view read, and the light slots read and taken as their mirror copies them. The slots as
    /// read, borrowed until the next pump.
    pub fn light_frame(&mut self) -> MorkLightSlots {
        let at = self.player().position;
        assert_eq!(self.core().pump_actors(1.0 / 60.0, at, None), MorkResult::Ok);
        // The actors' view, which the client reads every frame to draw them.
        std::hint::black_box(self.core().actors().expect("the core runs").view().expect("a session holds actors"));
        let slots = self.core().light_slots().expect("a session's world is held");
        assert_eq!(self.core().light_slots_taken(slots.sequence), MorkResult::Ok);
        slots
    }

    /// Says the client has copied the light slots' changes through `through`.
    pub fn light_slots_taken(&mut self, through: u64) -> MorkResult {
        self.core().light_slots_taken(through)
    }

    /// How each other player's figure is drawn after a frame of the actors, as `others` steps it: the lowest
    /// and highest point of its posed mesh, in metres above the player's own position, each vertex placed as
    /// the actor shader places it (`client/src/actors_render.c`), by its bone's palette transform and the row's
    /// placement. A yaw turns about the vertical, so it moves neither.
    pub fn others_heights(&mut self) -> Vec<[f32; 2]> {
        let at = self.player().position;
        assert_eq!(self.core().pump_actors(1.0 / 60.0, at, None), MorkResult::Ok);
        let actors = &*self.core().actors().expect("the core runs");
        let view = actors.view().expect("a session holds actors");
        let (rows, row_floats) = (view.rows as usize, view.row_floats as usize);
        let own = actors.own();
        // SAFETY: the view is valid until the next actors call, and this reads it at once; its kind ranges
        // and its rows' placements and palette rows are as long as it says.
        let (kinds, placements, palette, handles) = unsafe {
            (
                std::slice::from_raw_parts(view.ranges, (view.kind_count * view.level_count) as usize),
                std::slice::from_raw_parts(view.placements, rows),
                std::slice::from_raw_parts(view.palette, rows * row_floats),
                std::slice::from_raw_parts(view.handles, rows),
            )
        };
        let mut heights = vec![None; rows];
        for (at, range) in kinds.iter().enumerate() {
            let levels = view.level_count as usize;
            let (kind, level) = (u32::try_from(at / levels), u32::try_from(at % levels));
            let mesh =
                actors.mesh(kind.expect("a kind number"), level.expect("a level number")).expect("a loaded level");
            // SAFETY: the mesh is valid while the content is held, which it is until the session ends.
            let vertices = unsafe { std::slice::from_raw_parts(mesh.vertices, mesh.vertex_count as usize) };
            for row in range.first_row as usize..(range.first_row + range.rows) as usize {
                if Some(handles[row]) == own {
                    continue;
                }
                let bones = &palette[row * row_floats..(row + 1) * row_floats];
                let lift = placements[row].offset[1];
                let [low, high] = vertices.iter().fold([f32::MAX, f32::MIN], |[low, high], vertex| {
                    let r1 = &bones[vertex.bone as usize * MORK_FLOATS_PER_BONE as usize + 4..][..4];
                    let [x, y, z] = vertex.position;
                    let up = r1[0] * x + r1[1] * y + r1[2] * z + r1[3] + lift;
                    [low.min(up), high.max(up)]
                });
                heights[row] = Some([low, high]);
            }
        }
        heights.into_iter().flatten().collect()
    }

    /// What the player's own figure is composed from after a frame of the actors, seen from outside.
    pub fn own_input(&mut self) -> ActorInput {
        let at = self.player().position;
        assert_eq!(self.core().pump_actors(1.0 / 60.0, at, None), MorkResult::Ok);
        self.own_input_now()
    }

    /// Reads the own actor's current figure input without advancing the actor animation clock.
    pub fn own_input_now(&mut self) -> ActorInput {
        let actors = self.core().actors().expect("the core runs");
        let view = actors.view().expect("a session holds actors");
        // SAFETY: the view is valid until the next actors call, and this reads it at once.
        let handles = unsafe { std::slice::from_raw_parts(view.handles, view.rows as usize) };
        let row = handles.iter().position(|handle| Some(*handle) == actors.own()).expect("the own actor is drawn");
        actors.input_at(row).expect("a drawn row")
    }

    /// What each other player's figure is composed from after a frame of the actors, as `others` steps it.
    pub fn others_inputs(&mut self) -> Vec<ActorInput> {
        self.others_inputs_told().0
    }

    /// `others_inputs`, with the tick of the snapshot they were last told, heard in the same pump: a later pump
    /// may hear a newer one.
    pub fn others_inputs_told(&mut self) -> (Vec<ActorInput>, u64) {
        let MorkPlayer { position: at, tick, .. } = self.player();
        assert_eq!(self.core().pump_actors(1.0 / 60.0, at, None), MorkResult::Ok);
        let actors = self.core().actors().expect("the core runs");
        let view = actors.view().expect("a session holds actors");
        // SAFETY: the view is valid until the next actors call, and this reads it at once.
        let handles = unsafe { std::slice::from_raw_parts(view.handles, view.rows as usize) };
        let own = actors.own();
        let others = handles.iter().enumerate().filter(|(_, handle)| Some(**handle) != own);
        (others.map(|(row, _)| actors.input_at(row).expect("a drawn row")).collect(), tick)
    }

    /// Ends the world session without waiting, and pumps until the core has given the block back.
    pub fn end_world(&mut self) {
        self.core().end_session();
        self.pump_until("the session block to come back", |view| view.session == MorkSessionState::Absent);
        self.session_block = None;
    }

    /// Asks for a chunk, pumping while the core's queue is full.
    pub fn want(&mut self, pos: ChunkPos) {
        loop {
            match self.core().want_chunk(pos) {
                MorkResult::Ok => return,
                MorkResult::QueueFull => self.core().pump(),
                other => panic!("the core gave an error for a want: {other:?}"),
            }
        }
    }

    /// Lets a chunk go, pumping while the core's queue is full.
    pub fn unwant(&mut self, pos: ChunkPos) {
        loop {
            match self.core().unwant_chunk(pos) {
                MorkResult::Ok => return,
                MorkResult::QueueFull => self.core().pump(),
                other => panic!("the core gave an error when asked to let a chunk go: {other:?}"),
            }
        }
    }

    /// Says where the client looks from and how far.
    pub fn look_from(&mut self, centre: ChunkPos, view_distance: MorkViewDistance) {
        assert_eq!(self.core().look_from(centre, view_distance), MorkResult::Ok, "the view distance fits the session");
    }

    /// The chunk as the client holds it: its state, and the hash of the voxels it really holds.
    pub fn held(&mut self, pos: ChunkPos) -> Option<(ChunkState, u64)> {
        let view = self.core().chunk(pos).ok()?;
        // SAFETY: the view is valid until the next pump, and this reads it at once.
        let bytes = unsafe { std::slice::from_raw_parts(view.data, chunk::SLOT_BYTES) };
        Some((view.state, chunk_hash(chunk::voxels(bytes))))
    }

    /// The voxels of the chunk as the client holds it.
    pub fn held_blocks(&mut self, pos: ChunkPos) -> Option<Box<Blocks>> {
        let view = self.core().chunk(pos).ok()?;
        // SAFETY: the view is valid until the next pump, and this reads it at once.
        let bytes = unsafe { std::slice::from_raw_parts(view.data, chunk::SLOT_BYTES) };
        let mut blocks = Box::new([Voxel::CLEARED; VOLUME]);
        for (index, voxel) in blocks.iter_mut().enumerate() {
            *voxel = chunk::voxel(bytes, index);
        }
        Some(blocks)
    }

    /// The faceted ground the client draws the chunk from, if it holds one.
    pub fn drawn_ground(&mut self, pos: ChunkPos) -> Option<ChunkGround> {
        self.core().drawn_ground(pos).cloned()
    }

    /// The voxel at `at` as the client holds it, block and ramp mode.
    pub fn held_voxel(&mut self, at: VoxelPos) -> Option<Voxel> {
        let view = self.core().chunk(at.chunk()).ok()?;
        // SAFETY: the view is valid until the next pump, and this reads it at once.
        let bytes = unsafe { std::slice::from_raw_parts(view.data, chunk::SLOT_BYTES) };
        Some(chunk::voxel(bytes, at.index()))
    }

    /// The version of the chunk its drawn mesh was made of, if it has one.
    pub fn mesh_version(&mut self, pos: ChunkPos) -> Option<u32> {
        self.core().mesh_version(pos)
    }

    /// The mesh pages the client would draw, after taking what changed as the C client does.
    pub fn live_pages(&mut self) -> u32 {
        let terrain = self.core().terrain().expect("a session is held");
        assert_eq!(self.core().terrain_taken(), MorkResult::Ok);
        terrain.live_count
    }

    /// Whether the client has nothing under way that would change what it draws.
    pub fn is_at_rest(&mut self) -> bool {
        self.core().is_at_rest()
    }

    /// Test-only snapshot of the replica's drawn-terrain invariant counters.
    pub fn drawn_checks(&mut self) -> Option<DrawnChecks> {
        self.core().drawn_checks()
    }

    /// The state the client holds a column's heights in, once the server has answered for them.
    pub fn column_state(&mut self, column: ColumnPos) -> Option<ColumnState> {
        self.core().column_state(column)
    }

    /// The sky light the client would draw: the sum of the sky levels at every corner of its live
    /// quads, and how many quads there are. It walks the live pages as the client's cull does, by
    /// sector, and asserts the contract the cull rests on (`MorkTerrain`) on the view the C API
    /// hands out: each page's chunk lies in its sector's box, each chain is as long as its count,
    /// and the counts add up to the live pages.
    pub fn sky_light(&mut self) -> (u64, usize) {
        let terrain = self.core().terrain().expect("a session is held");
        assert_eq!(self.core().terrain_taken(), MorkResult::Ok);
        let page_count = terrain.page_count as usize;
        // SAFETY: the pointers are valid until the next pump, which this does not make, and the
        // lists and regions are as long as the terrain says.
        let (sectors, next_live, headers, pages) = unsafe {
            (
                std::slice::from_raw_parts(terrain.sectors, terrain.sector_count as usize),
                std::slice::from_raw_parts(terrain.next_live, page_count),
                std::slice::from_raw_parts(terrain.page_headers, 4 * page_count),
                std::slice::from_raw_parts(terrain.pages, MORK_QUAD_WORDS * PAGE_QUADS * page_count),
            )
        };
        let (mut sum, mut quads, mut live) = (0, 0, 0);
        for sector in sectors {
            let (mut page, mut walked) = (sector.first, 0);
            while page != MORK_NO_PAGE {
                assert!(walked < sector.pages, "a sector's chain is no longer than its {} pages", sector.pages);
                let page_at = page as usize;
                let header = &headers[4 * page_at..4 * page_at + 4];
                let within = (0..3)
                    .all(|axis| (sector.low[axis]..sector.low[axis] + MORK_SECTOR_CHUNKS).contains(&header[axis]));
                assert!(within, "page {page}'s chunk {:?} lies in the sector from {:?}", &header[..3], sector.low);
                let count = mork_core::session::page_count(header.try_into().expect("four words"));
                quads += count;
                let words =
                    &pages[MORK_QUAD_WORDS * PAGE_QUADS * page_at..MORK_QUAD_WORDS * PAGE_QUADS * (page_at + 1)];
                for quad in words.as_chunks::<MORK_QUAD_WORDS>().0.iter().take(count) {
                    sum += quad[2].to_le_bytes().map(|light| u64::from(sky(light))).iter().sum::<u64>();
                }
                walked += 1;
                page = next_live[page_at];
            }
            assert_eq!(walked, sector.pages, "a sector's chain holds its count");
            live += walked;
        }
        assert_eq!(live, terrain.live_count, "the sectors' counts add up to the live pages");
        (sum, quads)
    }

    /// The bytes of the block lent for the world's session.
    pub fn session_bytes(&self) -> usize {
        self.session_block.as_ref().map_or(0, |lent| lent.layout.size())
    }

    /// The CPU the client's pumps used on the thread that calls them.
    pub fn pump_timing(&mut self) -> MorkSummary {
        self.core().timing_summary(MorkTiming::Pump as u32).expect("a timing the core keeps")
    }

    /// The CPU the workers' mesh jobs used on their threads.
    pub fn mesh_timing(&mut self) -> MorkSummary {
        self.core().timing_summary(MorkTiming::MeshJob as u32).expect("a timing the core keeps")
    }

    /// The CPU the workers' column jobs used on their threads.
    pub fn column_timing(&mut self) -> MorkSummary {
        self.core().timing_summary(MorkTiming::ColumnJob as u32).expect("a timing the core keeps")
    }

    /// How long the edits the client heard took to show in its replica.
    pub fn edit_timing(&mut self) -> MorkSummary {
        self.core().timing_summary(MorkTiming::EditShown as u32).expect("a timing the core keeps")
    }

    pub fn worker_timings(&mut self) -> (Distribution, Distribution) {
        self.core().worker_timings()
    }

    /// Drops every `Tick` datagram the core hears from now on, or no more of them, as if each were lost.
    pub fn ignore_ticks(&mut self, ignore: bool) {
        self.core().ignore_ticks(ignore);
    }

    /// Drops every `Actors` datagram the core hears from now on, or no more of them, as if each were lost.
    pub fn ignore_actors(&mut self, ignore: bool) {
        self.core().ignore_actors(ignore);
    }

    /// Clears the predictor's counters and high-waters at the start of a measured leg, keeping its ring and horizon.
    pub fn clear_prediction_counts(&mut self) {
        self.core().clear_prediction_counts();
    }

    pub fn core(&mut self) -> &mut CoreApi {
        // SAFETY: the core lives in our block until `drop`, and `&mut self` makes this the only borrow.
        unsafe { CoreApi::of(self.core) }
    }

    pub fn view(&mut self) -> &MorkView {
        self.core().pump();
        let applied = self.core().view().player.applied_seq;
        while let Some((_, sent)) = self.unapplied.pop_front_if(|(seq, _)| *seq <= applied) {
            self.applied_after.push(sent.wall());
        }
        self.core().view()
    }

    /// How long the inputs the server has applied since the last call took to apply, from being
    /// sent to the pump that heard so.
    pub fn take_input_latency(&mut self) -> Vec<Wall> {
        std::mem::take(&mut self.applied_after)
    }

    /// `pump_until`, saying at every tick that the player stands still, as a player's client does
    /// whatever else it is doing.
    pub fn stand_until(&mut self, what: &str, done: impl Fn(&MorkView) -> bool) -> Wall {
        self.pump_doing(what, Self::stand, |_| None, done)
    }

    /// Says that the player stands still at the next tick, unless it was said already.
    pub fn stand(&mut self) {
        self.walk_once_a_tick(MoveInput::default());
    }

    /// `stand`, giving the sequence number of the input, for who waits to hear it applied; `None`
    /// if this tick's was said already.
    pub fn stand_numbered(&mut self) -> Option<u32> {
        self.walk_next_tick(MoveInput::default())
    }

    /// `stand`, once the server has told the client of its player, as the C client sends its input
    /// each tick from then on, while its view distance is still opening too.
    pub fn stand_if_placed(&mut self) {
        if self.view().player.tick > 0 {
            self.stand();
        }
    }

    pub fn connect(&mut self, address: SocketAddr) {
        assert_eq!(self.core().connect(address), MorkResult::Ok);
    }

    /// Answers the question of whether to trust the server's key.
    pub fn trust(&mut self, trusted: bool) {
        assert_eq!(self.core().trust(trusted), MorkResult::Ok);
    }

    /// Joins the server at `address` as a player who trusts a server new to them, holds the
    /// content it announces (`answer_content_stage`), and waits for the server's answer, a welcome
    /// or a decline; how long each step took: `connect` to the server's key, or to its content or
    /// answer, `handshake` from the trust to the content, `content` holding it, and `answer` to the
    /// server's answer. `handshake` and `content` are laps only of a join that passes through them:
    /// only a server new to the player asks for trust, and a join answered first has no content.
    pub fn join(&mut self, address: SocketAddr) -> Laps {
        let mut laps = Laps::start();
        self.connect(address);
        self.pump_until("the server's key, its content or its answer", |view| {
            answered(view) || matches!(view.state, MorkConnState::Trusting | MorkConnState::AwaitingContent)
        });
        laps.lap("connect");
        if self.view().state == MorkConnState::Trusting {
            self.trust(true);
            self.pump_until("the server's content or its answer", |view| {
                answered(view) || view.state == MorkConnState::AwaitingContent
            });
            laps.lap("handshake");
        }
        if self.view().state == MorkConnState::AwaitingContent {
            self.answer_content_stage();
            laps.lap("content");
        }
        self.pump_until("the answer to the join", answered);
        laps.lap("answer");
        laps
    }

    /// Goes on with a join under way, the player's trust answered: holds the content the server
    /// announces once the join reaches its content stage, and waits for the server's answer.
    pub fn finish_join(&mut self) {
        self.pump_until("the server's content or its answer", |view| {
            answered(view) || view.state == MorkConnState::AwaitingContent
        });
        if self.view().state == MorkConnState::AwaitingContent {
            self.answer_content_stage();
        }
        self.pump_until("the answer to the join", answered);
    }

    /// Connects to `address` as a player who trusts a server new to them, and waits for the join's
    /// content stage, or for the join to end before it.
    pub fn reach_content_stage(&mut self, address: SocketAddr) {
        self.connect(address);
        let stage = |view: &MorkView| answered(view) || view.state == MorkConnState::AwaitingContent;
        self.pump_until("the server's key or its content", |view| stage(view) || view.state == MorkConnState::Trusting);
        if self.view().state == MorkConnState::Trusting {
            self.trust(true);
            self.pump_until("the server's content", stage);
        }
    }

    /// Pumps until the view shows `state`, a failure among them, which `pump_until` takes for an error.
    pub fn pump_to(&mut self, state: MorkConnState) -> &MorkView {
        let guard = HangGuard::start();
        loop {
            let now = self.view().state;
            if now == state {
                return self.view();
            }
            guard.check(format_args!("{state:?}, at {now:?}"));
            std::thread::sleep(PUMP_INTERVAL); // wall: pace
        }
    }

    /// `join`, for a scenario that needs the server to welcome the player.
    pub fn enter(&mut self, address: SocketAddr) -> Laps {
        let took = self.join(address);
        let view = self.view();
        assert_eq!(view.state, MorkConnState::Connected, "the server declined the join: {:?}", view.decline);
        took
    }

    pub fn disconnect(&mut self) {
        assert_eq!(self.core().disconnect(), MorkResult::Ok);
    }

    /// Pumps until `done` holds of the view, and returns how long that took.
    pub fn pump_until(&mut self, what: &str, done: impl Fn(&MorkView) -> bool) -> Wall {
        self.pump_doing(what, |_| {}, |_| None, done)
    }

    /// Whether the told set is complete as of its newest tick, as the last pump left it.
    pub fn told_complete(&mut self) -> bool {
        self.core().told_complete()
    }

    /// Pumps until the told set is complete and as new as `tick`, so that it holds that tick's actors, which the
    /// server sends after it announces the tick.
    pub fn pump_until_actors_of(&mut self, tick: u64) {
        let guard = HangGuard::start();
        loop {
            let _ = self.view();
            if self.core().told_actors().0 >= tick && self.told_complete() {
                return;
            }
            guard.check(format_args!("the actors of tick {tick}"));
            std::thread::sleep(PUMP_INTERVAL); // wall: pace
        }
    }

    /// Pumps until the told set is complete as of its newest tick (after pumping), the window after the session's
    /// start in which a build is judged among the actors there rather than conservatively (D-PLHL4VJV6T22U665).
    pub fn pump_until_told_complete(&mut self) -> Wall {
        let guard = HangGuard::start();
        loop {
            let _ = self.view();
            if self.told_complete() {
                return guard.wall();
            }
            guard.check("the told set to be complete");
            std::thread::sleep(PUMP_INTERVAL); // wall: pace
        }
    }

    /// `pump_until`, for a long wait: `progress` says how far it has come, as done of all, so that
    /// a wait that gives up says where it stood and for how long.
    pub fn pump_until_with(
        &mut self,
        what: &str,
        progress: impl Fn(&MorkView) -> (u64, u64),
        done: impl Fn(&MorkView) -> bool,
    ) -> Wall {
        self.pump_doing(what, |_| {}, |view| Some(progress(view)), done)
    }

    /// Pumps a frame of `frame` at a time until `done`, and says how many frames that took.
    pub fn frames_until(&mut self, frame: Duration, limit: u32, mut done: impl FnMut(&mut Self) -> bool) -> u32 {
        for count in 1..=limit {
            self.view();
            if done(self) {
                return count;
            }
            std::thread::sleep(frame); // wall: pace
        }
        panic!("not done within {limit} frames");
    }

    /// `pump_until`, doing `each` before every pump, noting the wait's `progress` if it has one.
    fn pump_doing(
        &mut self,
        what: &str,
        mut each: impl FnMut(&mut Self),
        progress: impl Fn(&MorkView) -> Option<(u64, u64)>,
        done: impl Fn(&MorkView) -> bool,
    ) -> Wall {
        let mut guard = HangGuard::start();
        loop {
            each(self);
            let view = self.view();
            assert!(
                view.state != MorkConnState::Failed,
                "the session failed ({:?}) while waiting for {what}",
                view.failure
            );
            if done(view) {
                return guard.wall();
            }
            if let Some(progress) = progress(view) {
                guard.saw(progress);
            }
            guard.check(what);
            std::thread::sleep(PUMP_INTERVAL); // wall: pace
        }
    }
}

/// A copy of the bytes of the carried light a live slot of `light_slots` holds, read before the next pump.
pub fn carried_bytes(slot: &MorkLightSlot) -> Vec<u8> {
    assert!(!slot.bytes.is_null(), "a live slot");
    // SAFETY: a live slot's bytes are a carried light's, borrowed until the next pump, which has not come.
    unsafe { std::slice::from_raw_parts(slot.bytes, MORK_CARRIED_LIGHT_BYTES as usize) }.to_vec()
}

/// Whether the server has answered the join: welcomed or declined it.
fn answered(view: &MorkView) -> bool {
    matches!(view.state, MorkConnState::Connected | MorkConnState::Declined)
}

/// The notes of a scenario's cache, its client's own and tidied by it alone, which never has a file it
/// could not tidy: checked when they are dropped, at the end of the call's statement.
#[derive(Default)]
struct Untidy(CacheNotes);

impl std::ops::Deref for Untidy {
    type Target = CacheNotes;
    fn deref(&self) -> &CacheNotes {
        &self.0
    }
}

impl std::ops::DerefMut for Untidy {
    fn deref_mut(&mut self) -> &mut CacheNotes {
        &mut self.0
    }
}

impl Drop for Untidy {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            assert!(self.0.is_empty(), "the client's cache noted {}", self.0);
        }
    }
}

impl Drop for ScriptedClient {
    fn drop(&mut self) {
        self.core().shutdown();
    }
}

/// The secret seed the scenarios' servers run on; no scenario depends on its value.
const TEST_SECRET_SEED: u64 = 0x5eed;

pub fn server_content() -> ServerContent {
    load_server_content(&content_folder())
}

/// How long a test server waits for a join's seat, and for a silent session, before it gives up on
/// the client: half of `HANG_GUARD`, so that a client starved on a loaded host is not let go by a
/// timer, and a wait the timer decides still ends before the guard gives up.
fn test_patience_ms() -> u32 {
    u32::try_from(HANG_GUARD.as_millis() / 2).expect("a patience of milliseconds a u32 holds")
}

/// The server content in `folder`, with the test's patience: a test that is about a patience sets
/// its own over it.
fn load_server_content(folder: &Path) -> ServerContent {
    let content = ServerContent::load(folder).expect("the server content loads");
    ServerContent { join_patience_ms: test_patience_ms(), idle_timeout_ms: test_patience_ms(), ..content }
}

/// How many of the operators' requests the content has a server take in a tick.
pub fn desk_requests_per_tick() -> u32 {
    server_content().world.desk_requests_per_tick
}

/// What a mob spawn weighs against the requests the content has a server take in a tick.
pub fn desk_spawn_weight() -> u32 {
    server_content().world.desk_spawn_weight
}

/// What `ask` answers for each of `items`, in their order, asked of the desk by `callers` threads at
/// once, each asking its share in turn. A request is answered at the sim's next tick, so a caller
/// waits a tick for each; as many callers as the desk takes in a tick fill each tick it has.
fn ask_together<T: Sync, R: Send>(callers: u32, items: &[T], ask: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let share = items.len().div_ceil(callers as usize).max(1);
    let ask = &ask;
    std::thread::scope(|scope| {
        let callers: Vec<_> =
            items.chunks(share).map(|part| scope.spawn(move || part.iter().map(ask).collect::<Vec<_>>())).collect();
        callers.into_iter().flat_map(|caller| caller.join().expect("a caller does not panic")).collect()
    })
}

/// Sets every voxel of `voxels` to `block` on `server`, and returns once all of them are set, at
/// the content's `desk_requests_per_tick` a tick.
pub fn fill(server: &Server, voxels: &[VoxelPos], block: MorkBlockId) {
    ask_together(desk_requests_per_tick(), voxels, |&at| server.edit(at, block).expect("the edit is allowed"));
}

/// How many times the content's requests a tick the desk of a server started on `laying_desk`
/// takes. A scenario that lays more voxels than what it judges needs paced at the content's desk,
/// as a floor laid before a walk or a roof between the reads of the light under it, lays them in
/// that fraction of the ticks; its ticks take as many more edits each, so the tick budget it holds
/// is held under more work, not less. Twice, not more: more outran the clean roof's column
/// deltas, which its client then fetched again as whole columns (the clean roof now reports those repairs).
const LAYING_DESK_FACTOR: u32 = 2;

/// `content` with a desk that takes `LAYING_DESK_FACTOR` times its requests a tick, and room for
/// them, for a server whose voxels are laid with `lay`.
pub fn laying_desk(mut content: ServerContent) -> ServerContent {
    content.world.desk_requests_per_tick *= LAYING_DESK_FACTOR;
    content.capacity.operator_requests = content.capacity.operator_requests.max(content.world.desk_requests_per_tick);
    content
}

/// The requests a tick the desk of a server started on `laying_desk` takes.
pub fn laying_desk_requests_per_tick() -> u32 {
    desk_requests_per_tick() * LAYING_DESK_FACTOR
}

/// `fill` on a server started on `laying_desk`, at the requests a tick its desk takes.
pub fn lay(server: &Server, voxels: &[VoxelPos], block: MorkBlockId) {
    ask_together(laying_desk_requests_per_tick(), voxels, |&at| server.edit(at, block).expect("the edit is allowed"));
}

/// What `read` says of each of `items`, in their order, read as `fill` edits: a read of the
/// server's state is a desk request too, so one read after another would cost a tick each.
pub fn read_together<T: Sync, R: Send>(items: &[T], read: impl Fn(&T) -> R + Sync) -> Vec<R> {
    ask_together(desk_requests_per_tick(), items, read)
}

/// Makes the ground of the voxel columns `xs` by `zs` flat at `floor` on `server`, whose world no
/// edit has touched there: solid at `floor` and clear for `headroom` voxels above it. The scenarios'
/// world is nowhere flat for long, and a walk that a slope or a rock ahead changes is not the one
/// a scenario means; only the voxels the terrain has otherwise are edited.
pub fn level(
    server: &Server,
    xs: std::ops::RangeInclusive<i32>,
    zs: std::ops::RangeInclusive<i32>,
    floor: i32,
    headroom: i32,
) {
    let columns: Vec<(i32, i32)> = xs.flat_map(|x| zs.clone().map(move |z| (x, z))).collect();
    level_columns_with(server, &columns, (floor, 1), headroom, None, desk_requests_per_tick());
}

/// `level` on a server started on `laying_desk`, at the requests a tick its desk takes.
pub fn lay_level(
    server: &Server,
    xs: std::ops::RangeInclusive<i32>,
    zs: std::ops::RangeInclusive<i32>,
    floor: i32,
    headroom: i32,
) {
    let columns: Vec<(i32, i32)> = xs.flat_map(|x| zs.clone().map(move |z| (x, z))).collect();
    lay_level_columns(server, &columns, floor, headroom);
}

/// `lay_level` over an explicit list of unedited `(x, z)` columns, so a later phase can widen a
/// levelled area without re-editing columns an earlier phase already touched.
pub fn lay_level_columns(server: &Server, columns: &[(i32, i32)], floor: i32, headroom: i32) {
    let callers = desk_requests_per_tick() * LAYING_DESK_FACTOR;
    level_columns_with(server, columns, (floor, 1), headroom, None, callers);
}

/// The layers about a floor's, lowest and highest against it, that the first laying asks for voxel by voxel on the new
/// ground. A build there also writes the natural block under the voxel it names, and the one aimed at, as player's work
/// (`core::build`, `made_whole`): a floor left partly as generated would have one build change two voxels, and a burst
/// on it cost more than its builds. The layer over the floor's holds its slivers.
const FLOOR_WORKED: (i32, i32) = (-1, 1);

/// The same about a floor laid where earlier phases have dug and built: as deep as a hole of theirs shows in a column's
/// top, and as high as what a body on such a floor places.
const FLOOR_DUG: (i32, i32) = (-3, 4);

/// `level` over an explicit list of unedited `(x, z)` columns, with rock `depth` voxels deep from the floor's layer
/// down, so that whoever digs into it finds ground under each hole.
pub fn level_deep(server: &Server, columns: &[(i32, i32)], floor: i32, depth: i32, headroom: i32) {
    let worked = shared().worldgen().is_faceted().then_some(FLOOR_WORKED);
    level_columns_with(server, columns, (floor, depth), headroom, worked, desk_requests_per_tick());
}

/// `level_deep` over columns that may have been dug and built on since they were generated.
pub fn level_dug(server: &Server, columns: &[(i32, i32)], floor: i32, depth: i32, headroom: i32) {
    level_columns_with(server, columns, (floor, depth), headroom, Some(FLOOR_DUG), desk_requests_per_tick());
}

/// What a floor holds at `at`: air over it, and from its layer down the block the ground has there, or rock where it
/// has nothing solid.
fn floor_voxel(ground: &ground::Ground, table: &MorkBlockTable, at: VoxelPos, floor: i32) -> MorkBlockId {
    if at.y > floor {
        return AIR;
    }
    let generated = ground.block(at);
    if table.solid(generated) { generated } else { rock() }
}

/// The most times `relevel` lays again the columns that hits broke under it.
const RELAY_ROUNDS: u64 = 10;

/// The times `relevel` has laid columns again in this process.
static FLOOR_RELAID_ROUNDS: AtomicU64 = AtomicU64::new(0);

/// How often a floor had to be laid again for what hits broke of it while it was laid.
pub fn floor_relaid_rounds() -> u64 {
    FLOOR_RELAID_ROUNDS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Makes a floor of `level_deep` whole again where it was dug into or built on, up to `headroom` layers over it:
/// each voxel holds again the block `level_deep` left there. It asks for every voxel, those that stand as they were
/// among them: one that the desk laid changes nothing, and one left as generated takes the desk's mode, which
/// changes it once. A horde beside the floor may break it while it is laid: columns that the server's hits can
/// account for are laid again until one reading finds the whole floor.
pub fn relevel(server: &Server, columns: &[(i32, i32)], floor: i32, depth: i32, headroom: i32) {
    let (table, ground) = (shared().table(), ground::here(server.terrain_seed()));
    let lay = |columns: &[(i32, i32)]| {
        let edits: Vec<(VoxelPos, MorkBlockId)> = columns
            .iter()
            .flat_map(|&(x, z)| (floor - depth + 1..=floor + headroom).map(move |y| VoxelPos::new(x, y, z)))
            .map(|at| (at, floor_voxel(&ground, &table, at, floor)))
            .collect();
        ask_together(desk_requests_per_tick(), &edits, |&(at, block)| {
            server.edit(at, block).expect("the edit is allowed")
        });
    };
    let hits = || server.stats().edits_by_cause[EditCause::Bash as usize];
    let before = hits();
    lay(columns);
    let mut rounds = 0;
    loop {
        let wrong = wrong_columns(server, columns, floor, headroom);
        if wrong.is_empty() {
            return;
        }
        let bashes = hits() - before;
        assert!(
            rounds < RELAY_ROUNDS && wrong.len() as u64 <= bashes,
            "the floor at {floor} is not whole after {rounds} more layings, with {bashes} blocks broken by hits: {} of \
             its {} columns have another top, (column, top) {wrong:?}",
            wrong.len(),
            columns.len(),
        );
        rounds += 1;
        FLOOR_RELAID_ROUNDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        lay(&wrong.iter().map(|&(column, _)| column).collect::<Vec<_>>());
    }
}

/// Lays a floor over `columns`: asks for each voxel that the ground has otherwise, and for every voxel of the layers
/// `whole` names, lowest and highest against the floor's.
fn level_columns_with(
    server: &Server,
    columns: &[(i32, i32)],
    (floor, depth): (i32, i32),
    headroom: i32,
    whole: Option<(i32, i32)>,
    callers: u32,
) {
    let (table, ground) = (shared().table(), ground::here(server.terrain_seed()));
    let asked = |at: VoxelPos| {
        let in_whole = whole.is_some_and(|(low, high)| (floor + low..=floor + high).contains(&at.y));
        in_whole || ground.solid(at) != (at.y <= floor)
    };
    let edits: Vec<(VoxelPos, MorkBlockId)> = columns
        .iter()
        .flat_map(|&(x, z)| (floor - depth + 1..=floor + headroom).map(move |y| VoxelPos::new(x, y, z)))
        .filter(|&at| asked(at))
        .map(|at| (at, floor_voxel(&ground, &table, at, floor)))
        .collect();
    if !edits.is_empty() {
        ask_together(callers, &edits, |&(at, block)| server.edit(at, block).expect("the edit is allowed"));
    }
    check_floor(server, columns, floor, headroom);
}

/// How far under a floor its columns are read: a column with nothing solid this far down has a hole in it.
const FLOOR_SEEN_UNDER: i32 = 4;

/// The ticks the reads of floors have taken in this process (`wrong_columns`).
static FLOOR_READ_TICKS: AtomicU64 = AtomicU64::new(0);

/// What the floors read back so far have cost in ticks of their servers.
pub fn floor_read_ticks() -> u64 {
    FLOOR_READ_TICKS.load(std::sync::atomic::Ordering::Relaxed)
}

/// The columns of `columns` whose topmost solid voxel, up to `headroom` layers over `floor`, is not the floor's, each
/// with the one it has: read from the server's chunks, a row of columns a request.
pub fn wrong_columns(
    server: &Server,
    columns: &[(i32, i32)],
    floor: i32,
    headroom: i32,
) -> Vec<((i32, i32), Option<i32>)> {
    let row = i32::try_from(TOPS_IN_A_ROW).expect("a row is short");
    let of = |&(x, z): &(i32, i32)| (x.div_euclid(row) * row, z);
    let mut rows: Vec<(i32, i32)> = columns.iter().map(of).collect();
    rows.sort_unstable();
    rows.dedup();
    let before = server.stats().last_tick();
    let tops = read_together(&rows, |&(x, z)| server.column_tops([x, z], floor + headroom, floor - FLOOR_SEEN_UNDER));
    FLOOR_READ_TICKS.fetch_add(server.stats().last_tick() - before, std::sync::atomic::Ordering::Relaxed);
    let wrong = columns.iter().filter_map(|column| {
        let found = rows.binary_search(&of(column)).expect("its row was read");
        let top = tops[found][usize::try_from(column.0.rem_euclid(row)).expect("within its row")];
        (top != Some(floor)).then_some((*column, top))
    });
    wrong.collect()
}

/// Fails if a column's top is not the floor's: a floor that the edits did not leave would make its phase cheaper than
/// the one it means.
pub fn check_floor(server: &Server, columns: &[(i32, i32)], floor: i32, headroom: i32) {
    let wrong = wrong_columns(server, columns, floor, headroom);
    assert!(
        wrong.is_empty(),
        "the floor at {floor} is not whole: {} of its {} columns have another top, the first (column, top) {:?}",
        wrong.len(),
        columns.len(),
        wrong[0]
    );
}

/// The p99 the suite holds the ticks of a server ticking at `tick_hz` to, on the sim thread's CPU:
/// its period, which is what keeping its rate means, in any build. A coarse empirical guard against a
/// gross regression, not a portable guarantee, as thread CPU follows the host's speed too; it stays
/// at least three times the worst debug p99 recorded at any call site (D-XZPKTZAKR3B25SHE), which
/// leaves it at the period. The tick budget itself (`tick_budget`) is the measured run's to judge.
pub fn tick_p99_limit(tick_hz: u32) -> Duration {
    Duration::from_secs(1) / tick_hz
}

/// The limit of the game's budget `kpi` (D-CBCY4M2MH23FPM7A) as the harness's trials.json gives it,
/// the one place the budgets are written, under `limit`, the key of the unit the caller reads it in
/// (`limit_us`, `limit_kbit`): the measured run judges its figures by them, and a test that judges a
/// run of its own, as the players trial does its rungs, reads them here.
pub fn budget(kpi: &str, limit: &str) -> u64 {
    let trials: serde_json::Value =
        serde_json::from_str(include_str!("../../../tools/harness/trials.json")).expect("trials.json is JSON");
    let budget = trials["budgets"]
        .as_array()
        .and_then(|budgets| budgets.iter().find(|budget| budget["kpi"] == kpi))
        .unwrap_or_else(|| panic!("trials.json has no budget {kpi}"));
    budget[limit].as_u64().unwrap_or_else(|| panic!("trials.json's budget {kpi} gives no {limit}"))
}

/// The tick budget's p99 on the sim thread's CPU (D-CBCY4M2MH23FPM7A).
pub fn tick_budget() -> Duration {
    Duration::from_micros(budget("world.tick", "limit_us"))
}

/// A player's steady downstream budget, in kbit/s (D-CBCY4M2MH23FPM7A).
pub fn steady_budget() -> u64 {
    budget("world.steady", "limit_kbit")
}

/// A player's steady upstream budget, in kbit/s (D-CBCY4M2MH23FPM7A).
pub fn uplink_budget() -> u64 {
    budget("world.uplink", "limit_kbit")
}

/// What says a player of `inputs`, each player's over `ticks`, sent under one input in two ticks, if
/// one did. A player sends one input a tick; the scripted ones read about 1.0, and down to 0.77 over
/// a lossy link, so half is far under what loss takes, and over a client whose input clock runs slow.
/// It is a floor on what was measured being a player, which only a measured run holds: how often a
/// scripted player gets to send follows the host too (D-XZPKTZAKR3B25SHE).
pub fn under_cadence(inputs: &[u64], ticks: u64) -> Option<String> {
    let under = inputs.iter().any(|&inputs| 2 * inputs < ticks);
    under.then(|| format!("a player sent under an input in two ticks over the window ({inputs:?} over {ticks} ticks)"))
}

/// What the server received of one player between two readings, and what that player sent over them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Received {
    pub bytes: u64,
    pub inputs: u64,
    /// The connection's own age between the two readings.
    pub over: Duration,
}

/// What each connection of `after` had received since `before`, with the inputs its own player sent,
/// in `after`'s order. `sent` is each player's inputs, in the caller's order: the seats' order is the
/// server's, by which join it answered first, so the two are paired by who holds the connection
/// (`ServerStats::players`), and every player must have one.
pub fn received_by_player(before: &ServerStats, after: &ServerStats, sent: &[(Fingerprint, u64)]) -> Vec<Received> {
    assert_eq!(after.players.len(), sent.len(), "a connection for each player, and no more");
    after
        .players
        .iter()
        .zip(&after.connections)
        .map(|(player, after)| {
            let &(_, inputs) = sent.iter().find(|(of, _)| of == player).expect("the connection is a player's");
            let at = before.players.iter().position(|of| of == player).expect("the player was seated throughout");
            let before = before.connections[at];
            Received {
                bytes: after.received_bytes.saturating_sub(before.received_bytes),
                inputs,
                // wall: measure
                over: after.age.saturating_sub(before.age),
            }
        })
        .collect()
}

/// A rate as the exact fraction of bytes over nanoseconds. Two are compared as fractions, and one is
/// rounded only for its figure: rounding on the way to either misjudges rates that lie close.
#[derive(Clone, Copy, Debug)]
struct Rate {
    bytes: u128,
    nanos: u128,
}

impl Rate {
    fn of(bytes: u64, over: Duration) -> Self {
        Self { bytes: u128::from(bytes), nanos: over.as_nanos().max(1) }
    }

    /// The player's uplink as it would be at most at one input a tick: what is received of a player
    /// grows no faster than its inputs, so a rate within a budget as raised is within it at the full
    /// cadence. It is raised by the player's own inputs, over its own connection's span.
    fn raised(player: &Received, ticks: u64) -> Self {
        let read = Self::of(player.bytes, player.over);
        Self {
            bytes: read.bytes * u128::from(ticks.max(player.inputs)),
            nanos: read.nanos * u128::from(player.inputs.max(1)),
        }
    }

    fn compare(&self, other: &Self) -> Ordering {
        (self.bytes * other.nanos).cmp(&(other.bytes * self.nanos))
    }

    /// In whole kilobits a second, rounded up: a rate over a budget never passes for the fraction it
    /// lost, and one within a whole budget never breaks it.
    fn kbit_rounded_up(&self) -> u64 {
        // Bits per millisecond are kilobits per second.
        u64::try_from((self.bytes * 8 * 1_000_000).div_ceil(self.nanos)).unwrap_or(u64::MAX)
    }
}

/// `bytes` carried over `over`, in whole kilobits a second, rounded up (`Rate`).
pub fn kbit_rounded_up(bytes: u64, over: Duration) -> u64 {
    Rate::of(bytes, over).kbit_rounded_up()
}

/// The player whose uplink raised to one input a tick is the highest: its place in `received`, and
/// that rate in kbit/s. The one rule both judges of the uplink read by.
pub fn busiest_uplink(received: &[Received], ticks: u64) -> (usize, u64) {
    let (place, rate) = received
        .iter()
        .map(|player| Rate::raised(player, ticks))
        .enumerate()
        .max_by(|(_, one), (_, other)| one.compare(other))
        .expect("a player");
    (place, rate.kbit_rounded_up())
}

/// Reports, as `<name>.up`, the busiest player's uplink between two readings of the server's stats,
/// `before` and `after`, raised to one input a tick (`busiest_uplink`), and says which connection it
/// was. `sent` is what each player sent between them (`received_by_player`). A measured run's
/// `checks` hold each player to the cadence (`under_cadence`).
pub fn report_uplink(
    name: &str,
    before: &ServerStats,
    after: &ServerStats,
    sent: &[(Fingerprint, u64)],
    checks: &mut world::Checks,
) {
    let ticks = after.ticks - before.ticks;
    let received = received_by_player(before, after, sent);
    let (place, raised) = busiest_uplink(&received, ticks);
    let busiest = received[place];
    let inputs: Vec<u64> = received.iter().map(|player| player.inputs).collect();
    let each: Vec<u64> = received.iter().map(|player| Rate::raised(player, ticks).kbit_rounded_up()).collect();
    println!(
        "{name}: the busiest uplink at an input a tick is connection {} of {}, in seat order: {raised} kbit/s ({} \
         read, {} B over {:?}, {} inputs over {ticks} ticks); raised from each {each:?} kbit/s; inputs sent by each \
         {inputs:?}",
        place + 1,
        received.len(),
        kbit_rounded_up(busiest.bytes, busiest.over),
        busiest.bytes,
        busiest.over,
        busiest.inputs,
    );
    report(&format!("{name}.up"), raised, "kbit/s");
    let fewest = inputs.iter().copied().min().expect("a player");
    #[allow(clippy::cast_precision_loss)] // a few thousand
    let cadence = fewest as f64 / ticks.max(1) as f64;
    report(&format!("{name}.up.inputs_per_tick.fewest"), cadence, "inputs");
    if let Some(under) = under_cadence(&inputs, ticks) {
        println!("{name}: {under}");
        checks.check_measured(name, false, || under);
    }
}

/// The ticks' work as a report gives it: the sim thread's CPU, which the budget is judged on. Its wall
/// clock is the measured run's figure (`scenario::world`).
pub fn tick_busy(stats: &ServerStats) -> String {
    format!("tick busy [{}] {}", thread_cpu::CLOCK, stats.busy_cpu)
}

/// The rate the busiest connection sent at between two readings of the server's connections,
/// `before` and `after`, taken `over` apart; a connection that has ended since is left out.
pub fn busiest(before: &[Traffic], after: &[Traffic], over: Wall) -> Kbit {
    before
        .iter()
        .zip(after)
        .map(|(before, after)| Kbit::of(after.sent_bytes.saturating_sub(before.sent_bytes), over))
        .fold(Kbit::default(), Kbit::peak)
}

/// What a client's told set may be held to of the floor interval (D-PLHL4VJV6T22U665). The sender serves a
/// class once in each `floor` ticks it issues, but the client's silence counts numbered periods, the skipped ones
/// too, which the decision leaves out of its timing guarantee. So a sample is held to the floor only when its
/// window is whole: the client judges the set complete, and the server skipped no period since a reading taken
/// before the window began. Every other sample is counted by what kept it from qualifying, not dropped.
pub struct FloorWindows {
    floor: u64,
    /// The newest tick of each distinct sample from the one the window reaches back to, with the server's skipped
    /// periods read after it.
    readings: VecDeque<(u64, u64)>,
    /// The samples held to the floor, and the most ticks any of them held a word unheard.
    pub qualifying: u64,
    pub oldest: u64,
    /// The samples that were not: the client judged the set incomplete, the server skipped a period within the
    /// window, or the samples did not yet reach back before it.
    pub incomplete: u64,
    pub skipped: u64,
    pub unobserved: u64,
}

/// What a sample of the told set came to for the floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    /// Held to the floor, and within it.
    Within,
    /// Held to the floor, and past it: the sender fell behind, whatever the clock did.
    Past,
    Incomplete,
    Skipped,
    Unobserved,
}

impl FloorWindows {
    pub fn new(floor: u64) -> Self {
        Self { floor, readings: VecDeque::new(), qualifying: 0, oldest: 0, incomplete: 0, skipped: 0, unobserved: 0 }
    }

    /// `note`, the skipped periods read from `server`'s counters, which are taken after the sample.
    pub fn note_under(&mut self, newest: u64, silence: u64, complete: bool, server: &Server) -> Window {
        // wall: count
        let missed = server.stats().missed_ticks;
        self.note(newest, silence, complete, missed)
    }

    /// Notes a sample: the set's `newest` tick, the ticks its stalest word is behind it (`silence`), whether the client judges
    /// the set `complete`, and the server's `missed` periods read after the sample was taken.
    ///
    /// A tick is counted once: a sample of the `newest` tick already sampled is judged again, since more of its words
    /// may have come, but is no new window, so a receiver that stops hearing adds none.
    pub fn note(&mut self, newest: u64, silence: u64, complete: bool, missed: u64) -> Window {
        let fresh = u64::from(self.readings.back().is_none_or(|&(last, _)| last < newest));
        if fresh == 1 {
            self.readings.push_back((newest, missed));
        }
        // Keep the newest reading that lies before the window, and those after it.
        while self.readings.get(1).is_some_and(|&(tick, _)| tick + self.floor < newest) {
            self.readings.pop_front();
        }
        let before = self.readings.front().filter(|&&(tick, _)| tick + self.floor < newest);
        let Some(&(_, then)) = before else {
            self.unobserved += fresh;
            return Window::Unobserved;
        };
        if !complete {
            self.incomplete += fresh;
            return Window::Incomplete;
        }
        if missed > then {
            self.skipped += fresh;
            return Window::Skipped;
        }
        self.qualifying += fresh;
        self.oldest = self.oldest.max(silence);
        if silence <= self.floor { Window::Within } else { Window::Past }
    }

    /// The count of each kind of sample as figures under `name`, so a run's comparison shows them.
    pub fn report(&self, name: &str) {
        let Self { qualifying, incomplete, skipped, unobserved, oldest, .. } = self;
        report(&format!("{name}.qualifying"), *qualifying, "samples");
        report(&format!("{name}.incomplete"), *incomplete, "samples");
        report(&format!("{name}.skipped"), *skipped, "samples");
        report(&format!("{name}.unobserved"), *unobserved, "samples");
        report(&format!("{name}.oldest"), *oldest, "ticks");
    }

    /// The count of each kind of sample, to say where a run is judged.
    pub fn counts(&self) -> String {
        let Self { qualifying, incomplete, skipped, unobserved, oldest, .. } = self;
        format!(
            "{qualifying} held to the floor (oldest {oldest}), {incomplete} incomplete, {skipped} over skipped periods, {unobserved} before a window"
        )
    }
}

/// The peak rate any one connection of a server sent at, over windows of a number of a test's
/// frames: the burst a stream reached, as the test's output gives it.
pub struct PeakRate {
    frames: u32,
    seen: u32,
    window: (Stopwatch, Vec<Traffic>),
    peak: Kbit,
}

impl PeakRate {
    /// Starts the first window, of `frames` frames, on `server`'s connections now.
    pub fn start(server: &Server, frames: u32) -> Self {
        Self { frames, seen: 0, window: (Stopwatch::start(), server.stats().connections), peak: Kbit::default() }
    }

    /// A frame went by; the window that ends with it is read.
    pub fn frame(&mut self, server: &Server) {
        self.seen += 1;
        if self.seen.is_multiple_of(self.frames) {
            let now = server.stats().connections;
            self.peak = self.peak.peak(busiest(&self.window.1, &now, self.window.0.wall()));
            self.window = (Stopwatch::start(), now);
        }
    }

    pub fn peak(&self) -> Kbit {
        self.peak
    }
}

/// The generation threads' jobs as a report gives them: each one's CPU, of how many built.
pub fn generation_work(stats: &ServerStats) -> String {
    format!("generation work [{}] jobs {} {}", thread_cpu::CLOCK, stats.generation_jobs, stats.generation_work)
}

/// Holds the ticks of a server ticking at `tick_hz` to the budget (D-CBCY4M2MH23FPM7A) on the sim
/// thread's CPU, which must have been read on every tick, as an instrument that went quiet fails the
/// run (D-NBONQOCRU2UWE2FN). The budget is judged on the reference machine's Linux, where the thread
/// CPU clock is fine; Windows counts it only at each scheduler tick.
///
/// That clock leaves out the sim's own waits, a load the generation threads had not finished when
/// it fell due (`load_overruns`) and a tick skipped (`missed_ticks`). Both are wall-time bounds by
/// nature, the load's deadline running on threads that share the cores with the scenario's own
/// clients, so the measured run judges them, held to none (trials.json), and the suite does not
/// (D-XZPKTZAKR3B25SHE). So is the wall clock of the tick's work: beside the
/// scenario's own clients it counts their turns on the CPU too (L-2F3F3OPZ7SQ2PKS6).
pub fn assert_tick_budget(stats: &ServerStats, tick_hz: u32) {
    let broken = tick_budget_broken(stats, tick_hz);
    assert!(broken.is_empty(), "{}", broken.join("; "));
}

/// What of the tick budget (`assert_tick_budget`) the ticks of a server ticking at `tick_hz` broke,
/// each said whole.
pub fn tick_budget_broken(stats: &ServerStats, tick_hz: u32) -> Vec<String> {
    let mut broken = Vec::new();
    if stats.busy_cpu.count() != stats.ticks {
        broken.push(format!("the sim thread's CPU went unread on some ticks: {}", tick_busy(stats)));
    }
    let (p99, limit) = (stats.busy_cpu.percentile(0.99), tick_p99_limit(tick_hz));
    if p99 > limit {
        broken.push(format!("tick p99 is {p99:?}, over {limit:?}: {}", tick_busy(stats)));
    }
    broken
}

/// Keep the isolated world alive through the writer join, including tests that drop the server.
pub struct Server {
    live: Option<mork_server::Server>,
    terrain_seed: u64,
    data: Arc<Scratch>,
}

impl std::ops::Deref for Server {
    type Target = mork_server::Server;
    fn deref(&self) -> &Self::Target {
        self.live.as_ref().expect("running")
    }
}

impl Server {
    /// The terrain seed this server's world runs on.
    pub fn terrain_seed(&self) -> u64 {
        self.terrain_seed
    }

    /// The data folder this server keeps its world file in.
    pub fn data_dir(&self) -> &Path {
        self.data.path()
    }

    pub fn stop(mut self) -> ServerStats {
        self.live.take().expect("running").stop().expect("final checkpoint")
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if let Some(server) = self.live.take() {
            server.stop().expect("final checkpoint");
        }
    }
}

/// What holds of a client's drawing at every step: no mesh made of a chunk a guess writes, and none older than
/// what a build landed at drawn over its shown slot.
pub fn check_drawn(client: &mut ScriptedClient, phase: &str) {
    if let Some(checks) = client.drawn_checks() {
        assert_eq!(checks.resident_source_while_writing, 0, "{phase}: meshed writing chunk from resident: {checks:?}");
        assert_eq!(checks.resident_drawn_below_landed, 0, "{phase}: drew resident below landed version: {checks:?}");
    }
}

/// Pumps until every client has its builds answered and holds and draws each of `chunks` as the server has it.
pub fn settle_chunks(server: &Server, clients: &mut [&mut ScriptedClient], chunks: &[ChunkPos], what: &str) {
    let guard = HangGuard::start();
    loop {
        let mut ready = true;
        for client in clients.iter_mut() {
            let view = client.view();
            let settled = view.settled != 0 && view.prediction.pending_builds == 0;
            check_drawn(client, what);
            if !settled || !chunks.iter().all(|&pos| client.held(pos).is_some() && client.mesh_version(pos).is_some()) {
                ready = false;
            }
        }
        if ready {
            let truth = read_together(chunks, |&pos| (pos, server.chunk_state(pos)));
            let mut all_ok = true;
            for client in clients.iter_mut() {
                let view = client.view();
                let settled = view.settled != 0 && view.prediction.pending_builds == 0;
                check_drawn(client, what);
                let chunks_match = truth.iter().all(|&(pos, state)| {
                    client.held(pos) == Some((state, state.hash)) && client.mesh_version(pos) == Some(state.version)
                });
                if !settled || !chunks_match {
                    all_ok = false;
                }
            }
            if all_ok {
                break;
            }
        }
        guard.check(what);
        std::thread::sleep(Duration::from_millis(2)); // wall: pace
    }
}

/// A server of the scenarios' content on the world in `data`, which it creates where there is
/// none, with room for the stages of `stage_ticks` ticks.
pub fn start_server_in_world(
    data: Arc<Scratch>,
    stage_ticks: u32,
    change: impl FnOnce(ServerContent) -> ServerContent,
) -> Server {
    let content = change(server_content());
    serve_under(
        shared().time().day(),
        &content,
        None,
        shared(),
        &content_announcement(),
        &Credential::generate(),
        ANY_PORT,
        data,
        stage_ticks,
        &shared().actors().herd_table(),
    )
}

pub fn restartable(tick_hz: u32, key: &Credential, data: Arc<Scratch>) -> Server {
    restartable_with(tick_hz, key, data, |content| content)
}

/// The same, with the content changed by `change`, which every start on the folder has to be given.
pub fn restartable_with(
    tick_hz: u32,
    key: &Credential,
    data: Arc<Scratch>,
    change: impl FnOnce(ServerContent) -> ServerContent,
) -> Server {
    let content = change(ServerContent { tick_hz, ..server_content() });
    serve(&content, None, shared(), &content_announcement(), key, ANY_PORT, data)
}

/// A server on a free local port with the given tick rate and link conditions.
pub fn start_server(tick_hz: u32, link: Option<LinkConditions>) -> Server {
    start_server_with(tick_hz, link, |content| content)
}

/// The same, with the content changed by `change` for what the scenario is about.
pub fn start_server_with(
    tick_hz: u32,
    link: Option<LinkConditions>,
    change: impl FnOnce(ServerContent) -> ServerContent,
) -> Server {
    let content = change(ServerContent { tick_hz, ..server_content() });
    start_server_on(&content, link, shared(), &content_announcement(), &Credential::generate(), ANY_PORT)
}

/// A server on the content that announces `announcement` instead of what it is, to be
/// joined by clients it does not agree with; it sends its own content to a client that asks.
pub fn start_server_announcing(announcement: &MorkAnnouncement) -> Server {
    start_server_on(&server_content(), None, shared(), announcement, &Credential::generate(), ANY_PORT)
}

/// A server that proves it holds `key`, at `listen`: a server started again where it
/// was, with the key it kept or with another.
pub fn start_server_keyed(tick_hz: u32, key: &Credential, listen: SocketAddr) -> Server {
    start_server_on(
        &ServerContent { tick_hz, ..server_content() },
        None,
        shared(),
        &content_announcement(),
        key,
        listen,
    )
}

/// A server of a compiled content set other than the scenarios' own: what it sends, and the key it
/// proves, which names its folder in a client's cache.
pub struct SetServer {
    pub server: Server,
    pub served: &'static SharedContent,
    pub key: Fingerprint,
}

impl SetServer {
    pub fn local_addr(&self) -> SocketAddr {
        self.server.local_addr()
    }

    /// What the server announces of its content.
    pub fn identity(&self) -> MorkContentIdentity {
        MorkContentIdentity::of(self.served)
    }
}

/// A server of the compiled content set `set`, its `server.json` as `change` leaves it, which
/// announces and sends the set's shared content.
pub fn start_server_of(set: &str, change: impl FnOnce(ServerContent) -> ServerContent) -> SetServer {
    start_server_in(&mork_test_support::content::compiled(set), change)
}

/// A server of the compiled content in `folder`, as `start_server_of` starts one of a set.
pub fn start_server_in(folder: &Path, change: impl FnOnce(ServerContent) -> ServerContent) -> SetServer {
    // Loaded for each server and kept as long as the process, as the server's own `main` keeps it.
    let shared_files: &'static SharedContent =
        Box::leak(Box::new(SharedContent::load(folder).expect("the set's shared content loads")));
    let content = change(load_server_content(folder));
    let credential = Credential::generate();
    let announcement = MorkAnnouncement::of_this_build(shared_files, BuildId::UNSTAMPED);
    let server = start_server_on(&content, None, shared_files, &announcement, &credential, ANY_PORT);
    SetServer { server, served: shared_files, key: credential.fingerprint() }
}

/// A server scripted to announce `announcement` and to answer each `ContentWant` with `payload`,
/// whatever it holds, as no server of this build would; it never welcomes anyone. It takes one
/// connection after another, and keeps what each client said after its hello but a `ContentWant`.
pub struct ScriptedServer {
    pub address: SocketAddr,
    pub key: Fingerprint,
    said: Arc<Mutex<Vec<Message>>>,
    _runtime: tokio::runtime::Runtime,
}

impl ScriptedServer {
    pub fn start(announcement: MorkAnnouncement, payload: Vec<u8>) -> Self {
        Self::start_answering(announcement, payload, None)
    }

    /// The same, serving each connection at once, and answering no `ContentWant` until `together`
    /// of them have come: so that as many clients ask, and are answered, at the same time.
    pub fn start_answering_together(announcement: MorkAnnouncement, payload: Vec<u8>, together: usize) -> Self {
        Self::start_answering(announcement, payload, Some(together))
    }

    fn start_answering(announcement: MorkAnnouncement, payload: Vec<u8>, together: Option<usize>) -> Self {
        ledger::hold_the_running_test();
        let runtime =
            tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().expect("a runtime");
        let credential = Credential::generate();
        let listener = {
            let _entered = runtime.enter();
            Listener::bind((Ipv4Addr::LOCALHOST, 0).into(), &credential, None, &server_content().config())
                .expect("a port")
        };
        let address = listener.local_addr();
        let said = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&said);
        let payload = bytes::Bytes::from(payload);
        let barrier = together.map(|count| Arc::new(tokio::sync::Barrier::new(count)));
        runtime.spawn(async move {
            // A client yet to trust the server leaves before its control stream, and comes back.
            while let Some(pending) = listener.accept().await {
                let serve = serve_scripted(pending, announcement, payload.clone(), Arc::clone(&kept), barrier.clone());
                if barrier.is_some() {
                    tokio::spawn(serve);
                } else {
                    serve.await;
                }
            }
        });
        Self { address, key: credential.fingerprint(), said, _runtime: runtime }
    }

    /// What the clients said after their hellos, `ContentWant` aside, so far.
    pub fn said(&self) -> Vec<Message> {
        self.said.lock().expect("no test panics while holding the lock").clone()
    }
}

/// A scripted server's session: the announcement, the payload for a `ContentWant` once `barrier`
/// lets it through, and every other message kept in `kept`.
async fn serve_scripted(
    pending: Pending,
    announcement: MorkAnnouncement,
    payload: bytes::Bytes,
    kept: Arc<Mutex<Vec<Message>>>,
    barrier: Option<Arc<tokio::sync::Barrier>>,
) {
    let Ok(mut session) = pending.establish().await else { return };
    if session.receive_hello().await.is_err() || session.announce(&announcement).await.is_err() {
        return;
    }
    while let Ok(message) = session.next_message().await {
        match message {
            Message::ContentWant => {
                if let Some(barrier) = &barrier {
                    barrier.wait().await;
                }
                if session.send_shared_content(payload.clone()).await.is_err() {
                    break;
                }
            }
            Message::Declined { reason, detail } => {
                kept.lock().expect("no test panics while holding the lock").push(Message::Declined { reason, detail });
                session.end(SessionEnd::Declined(reason));
                break;
            }
            Message::Bye => {
                kept.lock().expect("no test panics while holding the lock").push(Message::Bye);
                session.end(SessionEnd::Clean);
                break;
            }
            other => {
                kept.lock().expect("no test panics while holding the lock").push(other);
            }
        }
    }
}

/// The test set's shared files as a payload, each after its length, with the text of the file
/// `file` changed by `change`: a payload a server of this build would never send when the change
/// breaks a rule.
pub fn payload_changing(file: &str, change: impl FnOnce(&str) -> String) -> Vec<u8> {
    let mut texts = payload_texts(shared().payload());
    let at = texts.iter().position(|(name, _)| *name == file).expect("a shared file");
    texts[at].1 = change(&texts[at].1);
    texts
        .iter()
        .flat_map(|(_, text)| {
            u32::try_from(text.len()).expect("a short text").to_le_bytes().into_iter().chain(text.bytes())
        })
        .collect()
}

/// The shared files of `payload`, in its order, each by its name: its text after its length.
pub fn payload_texts(payload: &[u8]) -> Vec<(&'static str, String)> {
    const NAMES: [&str; 8] = [
        "blocks.json",
        "worldgen.json",
        "actors.json",
        "assets.json",
        "dolls.json",
        "time.json",
        "items.json",
        "buildings.json",
    ];
    let mut rest = payload;
    let texts = NAMES
        .iter()
        .map(|name| {
            let (length, after) = rest.split_at(size_of::<u32>());
            let length = u32::from_le_bytes(length.try_into().expect("four bytes")) as usize;
            let (text, after) = after.split_at(length);
            rest = after;
            (*name, String::from_utf8(text.to_vec()).expect("a shared file is text"))
        })
        .collect();
    assert!(rest.is_empty(), "the payload is its eight shared files and nothing else");
    texts
}

/// A free local port, for a server whose clients need not find it at an address they know.
pub const ANY_PORT: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST), 0);

/// A server of `content` that runs on, and sends, the shared content `served`, and announces
/// `announcement`.
fn start_server_on(
    content: &ServerContent,
    link: Option<LinkConditions>,
    served: &SharedContent,
    announcement: &MorkAnnouncement,
    key: &Credential,
    listen: SocketAddr,
) -> Server {
    serve(content, link, served, announcement, key, listen, Arc::new(Scratch::new("scenario-world")))
}

fn serve(
    content: &ServerContent,
    link: Option<LinkConditions>,
    served: &SharedContent,
    announcement: &MorkAnnouncement,
    key: &Credential,
    listen: SocketAddr,
    data: Arc<Scratch>,
) -> Server {
    serve_under(
        served.time().day(),
        content,
        link,
        served,
        announcement,
        key,
        listen,
        data,
        0,
        &served.actors().herd_table(),
    )
}

/// Overrides for a staged test server beyond its `ServerContent` mutation.
#[derive(Default)]
pub struct StagedOverrides {
    pub link: Option<LinkConditions>,
    pub data: Option<Arc<Scratch>>,
    pub herd_table: Option<HerdTable>,
}

/// Starts a test server with `stage_ticks` stage room, `overrides`, and `change` applied to content.
pub fn start_server_staged_custom(
    tick_hz: u32,
    stage_ticks: u32,
    overrides: StagedOverrides,
    change: impl FnOnce(ServerContent) -> ServerContent,
) -> Server {
    let content = change(ServerContent { tick_hz, ..server_content() });
    let data = overrides.data.unwrap_or_else(|| Arc::new(Scratch::new("scenario-world")));
    let herd_table = overrides.herd_table.unwrap_or_else(|| shared().actors().herd_table());
    serve_under(
        shared().time().day(),
        &content,
        overrides.link,
        shared(),
        &content_announcement(),
        &Credential::generate(),
        ANY_PORT,
        data,
        stage_ticks,
        &herd_table,
    )
}

/// `start_server_with`, its server with room for the stages of `stage_ticks` ticks.
pub fn start_server_staged(
    tick_hz: u32,
    link: Option<LinkConditions>,
    stage_ticks: u32,
    change: impl FnOnce(ServerContent) -> ServerContent,
) -> Server {
    start_server_staged_custom(tick_hz, stage_ticks, StagedOverrides { link, ..StagedOverrides::default() }, change)
}

/// A server of the scenarios' content whose sim keeps `day` in place of the content's own, as a
/// scenario that needs a sky the content's day does not give it. Its clients take the day from the
/// content, so they draw by it, and are told nothing of this one.
pub fn start_server_under(tick_hz: u32, day: Day) -> Server {
    let content = ServerContent { tick_hz, ..server_content() };
    serve_under(
        day,
        &content,
        None,
        shared(),
        &content_announcement(),
        &Credential::generate(),
        ANY_PORT,
        Arc::new(Scratch::new("scenario-world")),
        0,
        &shared().actors().herd_table(),
    )
}

#[allow(clippy::too_many_arguments)] // the whole of what a scenario's server is started from
fn serve_under(
    day: Day,
    content: &ServerContent,
    link: Option<LinkConditions>,
    served: &SharedContent,
    announcement: &MorkAnnouncement,
    key: &Credential,
    listen: SocketAddr,
    data: Arc<Scratch>,
    stage_ticks: u32,
    herd_table: &HerdTable,
) -> Server {
    ledger::hold_the_running_test();
    content.validate().expect("a scenario runs on content a server would load");
    let (spawns, herd_seeds) = content
        .resolve_against_actors(served.actors(), served.has_plants())
        .expect("a scenario runs on content a server would load");
    let options = ServerOptions {
        listen,
        content: content.config(),
        blocks: served.table(),
        toughness: served.toughness(),
        worldgen: served.worldgen(),
        map: served.map().map(Arc::new),
        plants: served.plants().map(Arc::new),
        habitus_table: served.actors().habitus_table(),
        sight_table: served.actors().sight_table(),
        hunt_table: served.actors().hunt_table(),
        wander_table: served.actors().wander_table(),
        hearing_table: served.actors().hearing_table(),
        herd_table: *herd_table,
        player_strike: served.actors().player_strike(),
        game_time_at_start_ms: u64::from(day.start_ms()),
        day,
        item_lights: served.items().wielded_lights(),
        ramp_cap: served.actors().ramp_cap(content.tick_hz).cells,
        stage_ticks,
        spawn_kit: served.items().spawn_kit(),
        link,
        stop_after_sessions: None,
        secret_seed: TEST_SECRET_SEED,
        announcement: *announcement,
        log: keep_server_log_line,
    };
    let live =
        mork_server::Server::start(options, served, &spawns, &herd_seeds, key, data.path()).expect("the server starts");
    Server { live: Some(live), terrain_seed: content.world.terrain_seed, data }
}

/// Every line the process's servers wrote to their log, in order. Each scenario finds its own by
/// what they name, as the servers of tests run side by side share it.
static SERVER_LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn keep_server_log_line(line: fmt::Arguments<'_>) {
    SERVER_LOG.lock().expect("no test panics while holding the lock").push(line.to_string());
}

/// Every line the servers of the process have logged so far.
pub fn server_log() -> Vec<String> {
    SERVER_LOG.lock().expect("no test panics while holding the lock").clone()
}

/// Waits for a server to log the line that holds all of `words`, and gives it.
pub fn server_log_line(words: &[&str]) -> String {
    let lines = || SERVER_LOG.lock().expect("no test panics while holding the lock").clone();
    let holds = |line: &String| words.iter().all(|word| line.contains(word));
    let logged = wait_for("the server to log the line", lines, |lines| lines.iter().any(holds));
    logged.into_iter().find(holds).expect("the line was waited for")
}

/// Polls `read` until `done` holds of it, for the server's side of a step.
pub fn wait_for<T>(what: &str, mut read: impl FnMut() -> T, done: impl Fn(&T) -> bool) -> T {
    let guard = HangGuard::start();
    loop {
        let value = read();
        if done(&value) {
            return value;
        }
        guard.check(what);
        std::thread::sleep(PUMP_INTERVAL); // wall: pace
    }
}
