//! A scripted client: the real core, driven through the same calls the C client makes, from a
//! test. It is the only unsafe code the scenario tests need, because the core lives in a
//! caller-owned block.

// Each scenario file uses some of this.
#![allow(unsafe_code, dead_code)]

use std::alloc::{Layout, alloc_zeroed, dealloc};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::time::{Duration, Instant};

use mork_capi::state::{
    self, CoreApi, MORK_API_VERSION, MorkConfig, MorkConnState, MorkCore, MorkResult, MorkSessionState, MorkView,
};
use mork_capi::timings::MorkTiming;
use mork_core::announcement::MorkAnnouncement;
use mork_core::content::{BlocksContent, Content, ServerContent};
use mork_core::metrics::{Distribution, MorkSummary};
use mork_core::net::LinkConditions;
use mork_core::panic_hook;
use mork_core::session::{MorkSessionSpec, PAGE_QUADS};
use mork_core::world::hash::chunk_hash;
use mork_core::world::light::sky;
use mork_core::world::sky::ColumnState;
use mork_core::world::store::ChunkState;
use mork_core::world::{ChunkPos, ColumnPos};
use mork_server::{Server, ServerOptions};

/// Longest any scenario step may take; a step that needs more is a hang, not a slow link.
pub const STEP_LIMIT: Duration = Duration::from_secs(20);
const PUMP_INTERVAL: Duration = Duration::from_millis(1);

/// Where this process's scenarios keep their crash log. The hook aborts the process after writing
/// it, so no test can read it back: a test that survives is the proof it stayed empty, and the C
/// client's crash scenario (`scripts/client-test.sh`) is the one that proves the log is written.
fn crash_log_path() -> PathBuf {
    std::env::temp_dir().join(format!("scenario-crash-{}.log", std::process::id()))
}

/// The content the scenarios run on: the checkout's, unless the run says where it lives, as a
/// binary built on one machine and run on another does.
fn content_folder() -> PathBuf {
    std::env::var_os("MORK_CONTENT")
        .map_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../content"), PathBuf::from)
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

pub struct ScriptedClient {
    core: NonNull<MorkCore>,
    block: Lent,
    session_block: Option<Lent>,
}

/// What the shipped content announces: what a scripted client is, and what a scripted server says.
pub fn shipped_announcement() -> MorkAnnouncement {
    MorkAnnouncement::of_this_build(&content_folder()).expect("the shipped content announces")
}

impl ScriptedClient {
    /// A client with the shipped content, which it holds the server against.
    pub fn start(link: Option<LinkConditions>) -> Self {
        // As the C client has it, a panic anywhere in the process leaves a report and aborts,
        // instead of unwinding into a test that would hang or pass.
        panic_hook::install();
        panic_hook::set_crash_log(crash_log_path());
        let config = MorkConfig {
            api_version: MORK_API_VERSION,
            net_threads: 1,
            worker_threads: 2,
            link_latency_ms: link.map_or(0, |link| u32::try_from(link.latency.as_millis()).expect("a short latency")),
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            link_loss_permille: link.map_or(0, |link| (link.loss * 1000.0).round() as u32),
            link_seed: link.map_or(0, |link| link.seed),
            local: shipped_announcement().content,
            crash_log_path: std::ptr::null(),
            blocks: BlocksContent::load(&content_folder()).expect("the shipped content loads").table(),
        };
        let footprint = state::footprint(&config).expect("the config is accepted");
        let block = Lent::new(footprint.bytes, footprint.alignment);
        // SAFETY: the block is as large and aligned as the footprint says and outlives the core;
        // `Drop` shuts the core down before freeing it. The config holds no string.
        let core = unsafe { state::init(block.at.as_ptr(), block.layout.size(), &config) }.expect("the core starts");
        Self { core, block, session_block: None }
    }

    /// Lends the core a block for the world's chunks, sized for the spec and the server's announcement.
    pub fn begin_world(&mut self, spec: &MorkSessionSpec) {
        let announcement = self.core().view().announcement;
        let footprint = self.core().session_footprint(spec, &announcement).expect("the spec is accepted");
        let lent = Lent::new(footprint.bytes, footprint.alignment);
        // SAFETY: the block is as large and aligned as the footprint says, and is freed only after
        // the core is shut down, which ends the session.
        let begun = unsafe { self.core().begin_session(lent.at.as_ptr(), lent.layout.size(), spec) };
        assert_eq!(begun, MorkResult::Ok);
        self.session_block = Some(lent);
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
                other => panic!("the core refused a want: {other:?}"),
            }
        }
    }

    /// The chunk as the client holds it: its state, and the hash of the voxels it really holds.
    pub fn held(&mut self, pos: ChunkPos) -> Option<(ChunkState, u64)> {
        let view = self.core().chunk(pos).ok()?;
        // SAFETY: the view is valid until the next pump, and this reads it at once.
        let bytes = unsafe { std::slice::from_raw_parts(view.data, view.width.chunk_bytes()) };
        Some((view.state, chunk_hash(view.width.blocks(bytes))))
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

    /// The state the client holds a column's heights in, once the server has answered for them.
    pub fn column_state(&mut self, column: ColumnPos) -> Option<ColumnState> {
        self.core().column_state(column)
    }

    /// The sky light the client would draw: the sum of the sky levels at every corner of its live
    /// quads, and how many quads there are.
    pub fn sky_light(&mut self) -> (u64, usize) {
        let terrain = self.core().terrain().expect("a session is held");
        assert_eq!(self.core().terrain_taken(), MorkResult::Ok);
        let (mut sum, mut quads) = (0, 0);
        for at in 0..terrain.live_count as usize {
            // SAFETY: the pointers are valid until the next pump, which this does not make, and
            // the lists and regions are as long as the terrain says.
            let (header, words) = unsafe {
                let page = *terrain.live.add(at) as usize;
                (
                    std::slice::from_raw_parts(terrain.page_headers.add(4 * page), 4),
                    std::slice::from_raw_parts(terrain.pages.add(3 * PAGE_QUADS * page), 3 * PAGE_QUADS),
                )
            };
            let count = usize::try_from(header[3]).expect("a count");
            quads += count;
            for quad in words.as_chunks::<3>().0.iter().take(count) {
                sum += quad[2].to_le_bytes().map(|light| u64::from(sky(light))).iter().sum::<u64>();
            }
        }
        (sum, quads)
    }

    /// How long the workers' mesh jobs took.
    pub fn mesh_timing(&mut self) -> MorkSummary {
        self.core().timing_summary(MorkTiming::MeshJob as u32).expect("a timing the core keeps")
    }

    pub fn worker_timings(&mut self) -> (Distribution, Distribution) {
        self.core().worker_timings()
    }

    fn core(&mut self) -> &mut CoreApi {
        // SAFETY: the core lives in our block until `drop`, and `&mut self` makes this the only borrow.
        unsafe { CoreApi::of(self.core) }
    }

    pub fn view(&mut self) -> &MorkView {
        self.core().pump();
        self.core().view()
    }

    pub fn connect(&mut self, address: SocketAddr) {
        assert_eq!(self.core().connect(address), MorkResult::Ok);
    }

    pub fn disconnect(&mut self) {
        assert_eq!(self.core().disconnect(), MorkResult::Ok);
    }

    /// Pumps until `done` holds of the view, and returns how long that took.
    pub fn pump_until(&mut self, what: &str, done: impl Fn(&MorkView) -> bool) -> Duration {
        let started = Instant::now();
        loop {
            let view = self.view();
            assert!(
                view.state != MorkConnState::Failed,
                "the session failed ({:?}) while waiting for {what}",
                view.failure
            );
            if done(view) {
                return started.elapsed();
            }
            assert!(started.elapsed() < STEP_LIMIT, "gave up waiting for {what}");
            std::thread::sleep(PUMP_INTERVAL);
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

/// A server on a free local port with the given tick rate and link conditions.
pub fn start_server(tick_hz: u32, link: Option<LinkConditions>) -> Server {
    start_server_with(tick_hz, link, |content| content)
}

/// The same, with the shipped content changed by `change` for what the scenario is about.
pub fn start_server_with(
    tick_hz: u32,
    link: Option<LinkConditions>,
    change: impl FnOnce(ServerContent) -> ServerContent,
) -> Server {
    let shipped = ServerContent::load(&content_folder()).expect("the shipped content loads");
    start_server_on(change(ServerContent { tick_hz, ..shipped }), link, &shipped_announcement())
}

/// A server on the shipped content that announces `announcement` instead of what it is, to be
/// joined by clients it does not agree with.
pub fn start_server_announcing(announcement: &MorkAnnouncement) -> Server {
    let shipped = ServerContent::load(&content_folder()).expect("the shipped content loads");
    start_server_on(shipped, None, announcement)
}

fn start_server_on(content: ServerContent, link: Option<LinkConditions>, announcement: &MorkAnnouncement) -> Server {
    let options = ServerOptions {
        listen: ([127, 0, 0, 1], 0).into(),
        content,
        blocks: BlocksContent::load(&content_folder()).expect("the shipped content loads").table(),
        link,
        stop_after_sessions: None,
        secret_seed: TEST_SECRET_SEED,
        announcement: *announcement,
    };
    Server::start(options).expect("the server starts")
}

/// Polls `read` until `done` holds of it, for the server's side of a step.
pub fn wait_for<T>(what: &str, read: impl Fn() -> T, done: impl Fn(&T) -> bool) -> T {
    let started = Instant::now();
    loop {
        let value = read();
        if done(&value) {
            return value;
        }
        assert!(started.elapsed() < STEP_LIMIT, "gave up waiting for {what}");
        std::thread::sleep(PUMP_INTERVAL);
    }
}
