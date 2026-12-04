//! A scripted client: the real core, driven through the same calls the C client makes, from a
//! test. It is the only unsafe code the scenario tests need, because the core lives in a
//! caller-owned block.

#![allow(unsafe_code)]

use std::alloc::{Layout, alloc_zeroed, dealloc};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::time::{Duration, Instant};

use mork_capi::state::{self, CoreApi, MORK_API_VERSION, MorkConfig, MorkConnState, MorkCore, MorkResult, MorkView};
use mork_core::content::{Content, ServerContent};
use mork_core::net::LinkConditions;
use mork_core::panic_hook;
use mork_server::{Server, ServerOptions};

/// Longest any scenario step may take; a step that needs more is a hang, not a slow link.
pub const STEP_LIMIT: Duration = Duration::from_secs(20);
const PUMP_INTERVAL: Duration = Duration::from_millis(1);

/// Where this process's scenarios keep their crash log. The hook aborts the process after writing
/// it, so no test can read it back: a test that survives is the proof it stayed empty, and the C
/// client's crash scenario (`scripts/client-test.sh`) is the one that proves the log is written.
fn crash_log_path() -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("scenario-crash-{}.log", std::process::id()))
}

pub struct ScriptedClient {
    block: NonNull<u8>,
    layout: Layout,
    core: NonNull<MorkCore>,
}

impl ScriptedClient {
    pub fn start(link: Option<LinkConditions>) -> Self {
        // As the C client has it, a panic anywhere in the process leaves a report and aborts,
        // instead of unwinding into a test that would hang or pass.
        panic_hook::install();
        panic_hook::set_crash_log(crash_log_path());
        let config = MorkConfig {
            api_version: MORK_API_VERSION,
            net_threads: 1,
            link_latency_ms: link.map_or(0, |link| u32::try_from(link.latency.as_millis()).expect("a short latency")),
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            link_loss_permille: link.map_or(0, |link| (link.loss * 1000.0).round() as u32),
            link_seed: link.map_or(0, |link| link.seed),
            crash_log_path: std::ptr::null(),
        };
        let footprint = state::footprint(&config).expect("the config is accepted");
        let layout = Layout::from_size_align(footprint.bytes, footprint.alignment).expect("a valid layout");
        // SAFETY: the layout has a non-zero size.
        let block = NonNull::new(unsafe { alloc_zeroed(layout) }).expect("the block can be allocated");
        // SAFETY: the block is as large and aligned as the footprint says and outlives the core;
        // `Drop` shuts the core down before freeing it. The config holds no string.
        let core = unsafe { state::init(block.as_ptr(), layout.size(), &config) }.expect("the core starts");
        Self { block, layout, core }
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
        // SAFETY: the block came from `alloc_zeroed` with this layout, and the shut-down core no longer uses it.
        unsafe { dealloc(self.block.as_ptr(), self.layout) };
    }
}

/// A server on a free local port with the given tick rate and link conditions.
pub fn start_server(tick_hz: u32, link: Option<LinkConditions>) -> Server {
    let shipped = ServerContent::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../content"))
        .expect("the shipped content loads");
    let content = ServerContent { tick_hz, ..shipped };
    let options = ServerOptions { listen: ([127, 0, 0, 1], 0).into(), content, link, stop_after_sessions: None };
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
