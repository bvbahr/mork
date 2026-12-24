//! The bench's eight load clients: they ask for their whole view without end and fly off when told, and
//! each is followed by itself, so that a load that fell short is seen.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::time::Duration;

use mork_core::actors::position::MorkPosition;
use mork_core::movement::{FULL_INPUT, MorkMovementMode, MoveInput};
use mork_core::net::test_peers::{self, Load};
use mork_core::net::trust::Credential;
use mork_core::protocol::Message;
use mork_core::replica::MorkViewDistance;
use mork_core::world::{ChunkPos, ColumnPos};

use super::{HZ, PLAYERS};

/// What a client has asked for and not had an answer to: twice what the server has out for one.
const ASKED_AT_ONCE: usize = 512;
/// The least each client makes over the ticks of its flight, in metres a second: far under the 20 it asks, as
/// the server holds back a player whose chunks are not there, and far over what keeps chunks to be generated.
const FLIES_AT_LEAST: f64 = 5.0;

/// What one client has been told and has been given.
#[derive(Default)]
struct Followed {
    answers: AtomicU64,
    /// The newest tick the client was told of as its last answer came.
    answered_at: AtomicU64,
    /// The newest tick the server told of the client's actor, and where it was.
    at: Mutex<Option<(u64, MorkPosition)>>,
    /// Where the server last had it up to the tick the flight is measured from, once the speed has built up.
    from: Mutex<Option<MorkPosition>>,
}

fn locked<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().expect("a panic aborts the process, so no lock is ever poisoned")
}

/// What the eight clients share with the run.
pub(super) struct Told {
    pub(super) join: AtomicBool,
    pub(super) stop: AtomicBool,
    /// The first tick the clients move on.
    pub(super) move_from: AtomicU64,
    pub(super) refused: AtomicU64,
    clients: [Followed; PLAYERS],
    /// The tasks that ended before the run stopped them, and why.
    ended: Mutex<Vec<String>>,
}

impl Told {
    pub(super) fn new() -> Self {
        Self {
            join: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            move_from: AtomicU64::new(u64::MAX),
            refused: AtomicU64::new(0),
            clients: std::array::from_fn(|_| Followed::default()),
            ended: Mutex::default(),
        }
    }

    pub(super) fn answers(&self) -> [u64; PLAYERS] {
        std::array::from_fn(|n| self.clients[n].answers.load(Relaxed))
    }

    /// How high the server last had each client, in metres.
    pub(super) fn heights(&self) -> [f64; PLAYERS] {
        std::array::from_fn(|n| {
            let at = locked(&self.clients[n].at).map(|(_, at)| at);
            at.map_or(f64::NAN, |at| f64::from(MorkPosition::default().to(&at)[1]))
        })
    }

    /// The tick the flight is measured from: a second past its start, in which the speed builds up.
    fn measured_from(&self) -> u64 {
        self.move_from.load(Relaxed).saturating_add(u64::from(HZ))
    }

    /// Each client's speed over the whole flight from there through `tick`, in metres a second.
    pub(super) fn speeds(&self, tick: u64) -> [f64; PLAYERS] {
        let since = self.measured_from();
        std::array::from_fn(|n| {
            let (from, at) = (*locked(&self.clients[n].from), *locked(&self.clients[n].at));
            let Some((from, (_, at))) = from.zip(at).filter(|_| since < tick) else {
                return 0.0;
            };
            let [x, _, z] = from.to(&at);
            #[allow(clippy::cast_precision_loss)] // ticks of a few minutes
            let seconds = (tick - since) as f64 / f64::from(HZ);
            f64::from(x.hypot(z)) / seconds
        })
    }

    /// What the clients fell short in, by `tick`, the last of the pass: `answers` is what each had at the start
    /// of the joins, at their end and at the end of the pass.
    pub(super) fn shortfalls(&self, tick: u64, answers: [[u64; PLAYERS]; 3]) -> Vec<String> {
        let mut short = locked(&self.ended).clone();
        for (n, speed) in self.speeds(tick).into_iter().enumerate() {
            if speed < FLIES_AT_LEAST {
                short.push(format!("client {n} flew at {speed:.1} m/s over its ticks, under {FLIES_AT_LEAST}"));
            }
            for (name, [was, is]) in [("the joins", [0, 1]), ("after", [1, 2])] {
                if answers[is][n] == answers[was][n] {
                    short.push(format!("client {n} had no answer in the span {name}"));
                }
            }
            let answered = self.clients[n].answered_at.load(Relaxed);
            if answered + u64::from(HZ) < tick {
                short.push(format!("client {n} had its last answer on tick {answered}, the pass ran to {tick}"));
            }
        }
        short
    }
}

/// What a client asks for, as an offset in chunks from the one it is in.
#[derive(Clone, Copy)]
enum Ask {
    Chunk([i32; 3]),
    Column([i32; 2]),
}

/// The whole of a view as a client of the core holds it, the nearest first: the box of chunks, and the
/// columns that light them, one farther out on the ground.
fn asks(view: MorkViewDistance) -> Vec<Ask> {
    let [wide, tall] = [view.horizontal, view.vertical].map(|chunks| i32::try_from(chunks).expect("a view"));
    let mut asks = Vec::new();
    for x in -wide - 1..=wide + 1 {
        for z in -wide - 1..=wide + 1 {
            let ground = x.abs().max(z.abs());
            asks.push((ground, Ask::Column([x, z])));
            if ground <= wide {
                asks.extend((-tall..=tall).map(|y| (ground.max(y.abs()), Ask::Chunk([x, y, z]))));
            }
        }
    }
    asks.sort_by_key(|&(far, _)| far);
    asks.into_iter().map(|(_, ask)| ask).collect()
}

/// Keeps `ASKED_AT_ONCE` wants waiting round where the server has the client: lets go of what is answered
/// and asks for the next. Returns only what ended it.
async fn ask(
    n: usize,
    mut wants: test_peers::Writes,
    mut answers: test_peers::Reads,
    view: Arc<[Ask]>,
    told: Arc<Told>,
) -> String {
    let followed = &told.clients[n];
    while locked(&followed.at).is_none() {
        tokio::time::sleep(Duration::from_millis(1)).await; // wall: pace
    }
    let mut next = 0;
    let mut wanted = || {
        let ask = view[next % view.len()];
        next += 1;
        let [x, y, z] = locked(&followed.at).expect("told above").1.chunk;
        match ask {
            Ask::Chunk([dx, dy, dz]) => Message::Want { pos: ChunkPos::new(x + dx, y + dy, z + dz), full: false },
            Ask::Column([dx, dz]) => Message::WantColumn { column: ColumnPos::new(x + dx, z + dz) },
        }
    };
    for _ in 0..ASKED_AT_ONCE {
        if let Err(why) = wants.send(&wanted()).await {
            return format!("could not ask: {why:?}");
        }
    }
    loop {
        let answer = match answers.next().await {
            Ok(answer) => answer,
            Err(why) => return format!("could not read its answers: {why:?}"),
        };
        let (let_go, refused) = match answer {
            Message::ChunkState { pos, .. } => (Message::Unwant { pos }, false),
            Message::Refused { pos, .. } => (Message::Unwant { pos }, true),
            Message::ColumnState { column, .. } => (Message::UnwantColumn { column }, false),
            Message::ColumnRefused { column, .. } => (Message::UnwantColumn { column }, true),
            _ => continue,
        };
        followed.answers.fetch_add(1, Relaxed);
        followed.answered_at.store(locked(&followed.at).expect("told above").0, Relaxed);
        told.refused.fetch_add(u64::from(refused), Relaxed);
        for message in [let_go, wanted()] {
            if let Err(why) = wants.send(&message).await {
                return format!("could not ask: {why:?}");
            }
        }
    }
}

/// Follows where the server has the client and, from `move_from` on, flies it through everything toward
/// `yaw` at full speed: an input for each tick told. Returns only what ended it.
async fn fly(n: usize, mut inputs: test_peers::Writes, session: test_peers::Told, yaw: u16, told: Arc<Told>) -> String {
    let followed = &told.clients[n];
    let (mut seq, mut last) = (0, 0);
    while let Some((header, own)) = session.next_actors().await {
        if header.tick <= last {
            continue;
        }
        last = header.tick;
        *locked(&followed.at) = Some((header.tick, own.position));
        if header.tick <= told.measured_from() {
            *locked(&followed.from) = Some(own.position);
        }
        if header.tick < told.move_from.load(Relaxed) {
            continue;
        }
        seq += 1;
        let input = Message::Input {
            seq,
            placement: header.placement,
            tick: header.tick + 2,
            input: MoveInput { forward: FULL_INPUT, yaw, ..MoveInput::default() },
            hand: None,
            build: None,
            mode: Some(MorkMovementMode::FlyThrough),
        };
        if let Err(why) = inputs.send(&input).await {
            return format!("could not send its input: {why:?}");
        }
    }
    "was told nothing more".into()
}

/// Runs `task` of client `n` and writes down its end, unless the run had stopped the clients by then.
fn follow(n: usize, told: Arc<Told>, task: impl Future<Output = String> + Send + 'static) {
    tokio::spawn(async move {
        let why = task.await;
        if !told.stop.load(Relaxed) {
            locked(&told.ended).push(format!("client {n} {why}"));
        }
    });
}

/// The eight clients' whole life, on one thread: they connect, ask to join when told, and ask and fly until
/// the pass stops them. Sends the ticks the server admitted them on.
pub(super) fn run(
    address: std::net::SocketAddr,
    players: &[Credential],
    view: MorkViewDistance,
    told: &Arc<Told>,
    joined: &mpsc::Sender<Vec<u64>>,
) {
    let view: Arc<[Ask]> = asks(view).into();
    super::runtime().block_on(async {
        let mut announced = Vec::new();
        for player in players {
            announced.push(test_peers::announce(address, player).await.expect("announced"));
        }
        joined.send(Vec::new()).expect("the run waits");
        while !told.join.load(Relaxed) {
            tokio::time::sleep(Duration::from_millis(1)).await; // wall: pace
        }
        for client in &mut announced {
            client.ask_to_join().await.expect("asked");
        }
        let mut loads = Vec::new();
        for client in announced {
            loads.push(client.joined().await.expect("joined"));
        }
        joined.send(loads.iter().map(|load| load.joined_tick).collect()).expect("the run waits");
        for (n, load) in loads.into_iter().enumerate() {
            let Load { asks: wants, answers, inputs, told: session, .. } = load;
            follow(n, told.clone(), ask(n, wants, answers, view.clone(), told.clone()));
            // Eight ways from their corners, so that each comes to squares of its own.
            let yaw = u16::try_from(n).expect("few") * (u16::MAX / 8 + 1);
            follow(n, told.clone(), fly(n, inputs, session, yaw, told.clone()));
        }
        while !told.stop.load(Relaxed) {
            tokio::time::sleep(Duration::from_millis(10)).await; // wall: pace
        }
    });
}
