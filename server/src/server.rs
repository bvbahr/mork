//! The server: accepts sessions over the core's transport, runs the tick loop, and counts both.

use std::io;
use std::net::SocketAddr;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mork_core::net::server::{Listener, Pending, SessionEnd, Ticker};
use mork_core::net::{LinkConditions, LinkCounters};
use tokio::runtime::{Builder, Runtime};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep_until};

use crate::content::ServerContent;
use crate::stats::{Counters, ServerStats};

/// Threads of the server's async runtime: networking and the tick loop share them.
const RUNTIME_THREADS: usize = 2;

/// How long a stopping server waits for its tasks.
const STOP_PATIENCE: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug)]
pub struct ServerOptions {
    pub listen: SocketAddr,
    pub content: ServerContent,
    /// Impairs what the server sends, for tests and playtests of a bad link.
    pub link: Option<LinkConditions>,
    /// Stops the server once this many sessions have ended.
    pub stop_after_sessions: Option<u64>,
}

/// What the tasks share.
struct Context {
    options: ServerOptions,
    stats: Counters,
    link: Arc<LinkCounters>,
    /// The number of the tick the loop is on, which a new session learns in its welcome.
    tick: AtomicU64,
    tickers: Mutex<Vec<Ticker>>,
    stop: watch::Sender<bool>,
}

pub struct Server {
    runtime: Runtime,
    context: Arc<Context>,
    address: SocketAddr,
    tasks: Vec<JoinHandle<()>>,
}

impl Server {
    pub fn start(options: ServerOptions) -> io::Result<Self> {
        let runtime = Builder::new_multi_thread().worker_threads(RUNTIME_THREADS).enable_all().build()?;
        let listener = {
            let _entered = runtime.enter();
            Listener::bind(options.listen, options.link)?
        };
        let address = listener.local_addr();
        let (stop, _) = watch::channel(false);
        let context = Arc::new(Context {
            options,
            stats: Counters::default(),
            link: listener.link_counters(),
            tick: AtomicU64::new(0),
            tickers: Mutex::new(Vec::new()),
            stop,
        });
        let tasks =
            vec![runtime.spawn(accept_sessions(listener, context.clone())), runtime.spawn(run_ticks(context.clone()))];
        Ok(Self { runtime, context, address, tasks })
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.address
    }

    pub fn stats(&self) -> ServerStats {
        self.context.stats.snapshot(self.context.link.snapshot())
    }

    /// Makes Ctrl-C stop the server.
    pub fn stop_on_ctrl_c(&self) {
        let stop = self.context.stop.clone();
        self.runtime.spawn(async move {
            if tokio::signal::ctrl_c().await.is_ok() {
                stop.send_replace(true);
            }
        });
    }

    /// Blocks until the server has been asked to stop, or has served all the sessions it was told to.
    pub fn wait(&self) {
        let mut stop = self.context.stop.subscribe();
        self.runtime.block_on(async { stop.wait_for(|stopped| *stopped).await.ok() });
    }

    /// Stops accepting, ends the open sessions, and returns the final counters.
    pub fn stop(self) -> ServerStats {
        self.context.stop.send_replace(true);
        for task in self.tasks {
            // A task that panicked has already aborted the process; there is nothing to report here.
            let _ = self.runtime.block_on(task);
        }
        let stats = self.context.stats.snapshot(self.context.link.snapshot());
        self.runtime.shutdown_timeout(STOP_PATIENCE);
        stats
    }
}

async fn accept_sessions(listener: Listener, context: Arc<Context>) {
    let mut stop = context.stop.subscribe();
    loop {
        tokio::select! {
            pending = listener.accept() => match pending {
                Some(pending) => { tokio::spawn(serve_session(pending, context.clone())); }
                None => break,
            },
            _ = stop.wait_for(|stopped| *stopped) => break,
        }
    }
    listener.close().await;
}

async fn serve_session(pending: Pending, context: Arc<Context>) {
    let Ok(mut session) = pending.establish().await else {
        return;
    };
    context.stats.session_started();
    let tick = context.tick.load(Relaxed);
    let clean = match session.greet(context.options.content.tick_hz, tick).await {
        Ok(true) => {
            context.tickers.lock().expect("no task panics while holding the lock").push(session.ticker());
            session.until_end().await == SessionEnd::Clean
        }
        Ok(false) | Err(_) => false,
    };
    let ended = context.stats.session_ended(clean);
    if context.options.stop_after_sessions.is_some_and(|limit| ended >= limit) {
        context.stop.send_replace(true);
    }
}

/// Ticks at the content's rate, sending every session its tick, and records how well it keeps time.
async fn run_ticks(context: Arc<Context>) {
    let mut stop = context.stop.subscribe();
    let period = Duration::from_secs(1) / context.options.content.tick_hz;
    let mut due = Instant::now() + period;
    loop {
        tokio::select! {
            () = sleep_until(due) => {}
            _ = stop.wait_for(|stopped| *stopped) => break,
        }
        let started = Instant::now();
        let lateness = started.saturating_duration_since(due);
        let tick = context.tick.fetch_add(1, Relaxed) + 1;
        context.tickers.lock().expect("no task panics while holding the lock").retain(|ticker| ticker.send(tick));
        let finished = Instant::now();
        due += period;
        // A loop that fell whole periods behind skips them rather than bursting to catch up.
        let behind = finished.saturating_duration_since(due).as_nanos() / period.as_nanos();
        let missed = u64::try_from(behind).unwrap_or(u64::MAX);
        due += period * u32::try_from(missed).unwrap_or(u32::MAX);
        context.stats.record_tick(lateness, finished - started, missed);
    }
}
