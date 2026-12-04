//! The server: accepts sessions over the core's transport, runs the tick loop, and counts both.

use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::time::Duration;

use mork_core::announcement::MorkAnnouncement;
use mork_core::content::ServerContent;
use mork_core::net::server::{Listener, Pending, Session, SessionEnd};
use mork_core::net::{Failure, LinkConditions, LinkCounters, MorkFailure};
use mork_core::protocol::{JoinRefusal, Message};
use mork_core::world::block::BlockId;
use mork_core::world::store::{ChunkState, EditError, EditEvent};
use mork_core::world::{ChunkPos, VoxelPos};
use tokio::runtime::{Builder, Runtime};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep_until};

use crate::pacer::Pacer;
use crate::stats::{Counters, ServerStats};
use crate::wants::WantQueue;
use crate::world::World;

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
    /// Never leaves the server: loot, spawns and container contents are placed from it. It is
    /// not content, because content is shared; the one who starts the server gives it, or lets
    /// it be drawn at random.
    pub secret_seed: u64,
    /// What the server tells every client that joins about its build and content; the world's
    /// palette is the one it names. The server's own is `MorkAnnouncement::of_this_build`; a test
    /// that plays a server of another version or content changes it, and nothing else does.
    pub announcement: MorkAnnouncement,
}

/// What the tasks share.
struct Context {
    options: ServerOptions,
    stats: Counters,
    link: Arc<LinkCounters>,
    /// The number of the tick the loop is on, which a new session learns in its welcome.
    tick: AtomicU64,
    world: World,
    stop: watch::Sender<bool>,
}

impl Context {
    fn snapshot(&self) -> ServerStats {
        ServerStats { world_work: self.world.work(), ..self.stats.snapshot(self.link.snapshot(), self.world.traffic()) }
    }
}

pub struct Server {
    runtime: Runtime,
    context: Arc<Context>,
    address: SocketAddr,
    tasks: Vec<JoinHandle<()>>,
}

impl Server {
    pub fn start(options: ServerOptions) -> io::Result<Self> {
        // Generation is the runtime's only blocking work, so its thread limit is the generation pool.
        let runtime = Builder::new_multi_thread()
            .worker_threads(options.content.threads as usize)
            .max_blocking_threads(options.content.world.generation_threads as usize)
            .enable_all()
            .build()?;
        let listener = {
            let _entered = runtime.enter();
            Listener::bind(
                options.listen,
                options.link,
                Duration::from_millis(u64::from(options.content.idle_timeout_ms)),
            )?
        };
        let address = listener.local_addr();
        let (stop, _) = watch::channel(false);
        let context = Arc::new(Context {
            options,
            stats: Counters::default(),
            link: listener.link_counters(),
            tick: AtomicU64::new(0),
            world: World::new(options.content.world),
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
        self.context.snapshot()
    }

    /// Sets a voxel in the world and tells the clients that hold its chunk. `Ok(None)` when the
    /// voxel already had that block.
    pub fn edit(&self, at: VoxelPos, block: BlockId) -> Result<Option<EditEvent>, EditError> {
        let edit = self.context.world.edit(at, block)?;
        if edit.is_some() {
            self.context.stats.edit_applied();
        }
        Ok(edit)
    }

    /// The state the server holds a chunk in; an unedited chunk costs a generation.
    pub fn chunk_state(&self, pos: ChunkPos) -> ChunkState {
        self.context.world.chunk_state(pos)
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
        let stats = self.context.snapshot();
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
    let end = match join(&mut session, &context).await {
        Ok(Joined::Admitted(id)) => {
            let end = serve(&mut session, &context, id).await;
            context.world.leave(id);
            end
        }
        Ok(Joined::Declined(reason)) => SessionEnd::Declined(reason),
        Err(_) => SessionEnd::Lost,
    };
    session.end(end);
    let ended = context.stats.session_ended(end, session.traffic());
    if context.options.stop_after_sessions.is_some_and(|limit| ended >= limit) {
        context.stop.send_replace(true);
    }
}

/// How a client's join ended.
enum Joined {
    /// Welcomed, and known to the world by this id.
    Admitted(u64),
    /// Refused for this reason, by the server or by the client, before the world knew the client.
    Declined(JoinRefusal),
}

/// Takes the client's hello and tells it what this server is. The client then judges that and
/// asks to join or declines, and only a join takes a place in the world: a client that will not
/// stay costs the world nothing, and a full server would still say why the client cannot play.
async fn join(session: &mut Session, context: &Context) -> Result<Joined, Failure> {
    let announcement = &context.options.announcement;
    let client_version = session.receive_hello().await?;
    if let Some(reason) = announcement.protocol_disagreement(client_version) {
        session.decline(reason).await;
        return Ok(Joined::Declined(reason));
    }
    session.announce(announcement).await?;
    match session.next_message().await? {
        Message::Join => {}
        Message::Declined { reason } => return Ok(Joined::Declined(reason)),
        _ => return Err(Failure(MorkFailure::Protocol)),
    }
    let (id, join_tick) = context.world.join(session.ticker(), &context.tick);
    session.welcome(context.options.content.tick_hz, join_tick, context.world.terrain_seed()).await?;
    Ok(Joined::Admitted(id))
}

/// Answers the client's wants, paced to the content's stream rate on the wire, until it leaves. A
/// want the world refuses is answered with the refusal, and the client stays.
async fn serve(session: &mut Session, context: &Context, id: u64) -> SessionEnd {
    let stream_kbit = u64::from(context.options.content.world.stream_kbit_per_s);
    let mut wants = WantQueue::default();
    let mut pacer = Pacer::new(stream_kbit, Instant::now());
    loop {
        tokio::select! {
            message = session.next_message() => match message {
                Ok(Message::Want { pos, full }) => match context.world.subscribe(id, pos) {
                    Ok(()) => {
                        if wants.is_empty() {
                            pacer.rest(Instant::now(), session.traffic().sent_bytes);
                        }
                        wants.push(pos, full);
                    }
                    Err(reason) => {
                        if session.send(&Message::Refused { pos, reason }).await.is_err() {
                            return SessionEnd::Lost;
                        }
                    }
                },
                Ok(Message::Bye) => return SessionEnd::Clean,
                _ => return SessionEnd::Lost,
            },
            () = sleep_until(pacer.due()), if !wants.is_empty() => {
                // What the wire has carried since the last answer may put the next one off.
                pacer.observe(session.traffic().sent_bytes);
                if pacer.due() > Instant::now() {
                    continue;
                }
                let (pos, full) = wants.pop().expect("guarded by the branch condition");
                let answer = context.world.answer(id, pos, full).await;
                let Ok(sent) = session.send(&answer).await else {
                    return SessionEnd::Lost;
                };
                let sent = sent as u64;
                context.stats.chunk_served(sent);
                pacer.charge(Instant::now(), sent);
            }
        }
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
        context.world.tick(&context.tick);
        let finished = Instant::now();
        due += period;
        // A loop that fell whole periods behind skips them rather than bursting to catch up.
        let behind = finished.saturating_duration_since(due).as_nanos() / period.as_nanos();
        let missed = u64::try_from(behind).unwrap_or(u64::MAX);
        due += period * u32::try_from(missed).unwrap_or(u32::MAX);
        context.stats.record_tick(lateness, finished - started, missed);
    }
}
