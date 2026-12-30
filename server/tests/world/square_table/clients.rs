//! The bench's eight load clients: they ask for their whole view without end and fly off when told, and
//! each is followed by itself, so that a load that fell short is seen. The first of them, the asker, has a thread
//! and a runtime of its own in every case, so that the cases differ only in what it asks: in a case other than the
//! base it asks for what `Asks` says (nothing, chunks far apart, or its own view anew without end), as fast as its
//! stream takes it, while it flies as the others do. The other seven share one thread.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Barrier, Mutex, MutexGuard, mpsc};
use std::time::{Duration, Instant};

use mork_core::actors::position::MorkPosition;
use mork_core::movement::{FULL_INPUT, MorkMovementMode, MoveInput};
use mork_core::net::test_peers::{self, Load};
use mork_core::net::trust::Credential;
use mork_core::protocol::{Message, Refusal};
use mork_core::replica::MORK_SQUARE_CHUNKS;
use mork_core::replica::MorkViewDistance;
use mork_core::world::{ChunkPos, ColumnPos};
use tokio::sync::Notify;

use super::{HZ, PLAYERS};

/// What a client has asked for and not had an answer to: twice what the server has out for one.
const ASKED_AT_ONCE: usize = 512;
/// How many wants sent after one may be answered before it is taken for lost. The server takes wants in order and
/// holds half of `ASKED_AT_ONCE` answers for a client, so far fewer overtake one it has in hand. A round of the
/// view would not do: it is more places than the asker of its own view has answers in much of a pass.
const LOST_AFTER: u64 = 8 * ASKED_AT_ONCE as u64;
/// The least each client makes over the ticks of its flight, in metres a second: far under the 20 it asks, as
/// the server holds back a player whose chunks are not there, and far over what keeps chunks to be generated.
const FLIES_AT_LEAST: f64 = 5.0;
/// The client that asks for what `Asks` says.
pub(super) const ASKER: usize = 0;
/// Where the chunks far from everybody lie, in squares along x and z: past every corner searched for the bodies.
const FAR_FROM_SQUARE: i32 = 40;
/// The squares along each of x and z the far chunks are spread over, one chunk in each.
const FAR_SQUARES: u64 = 64;

/// What the asker asks for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Asks {
    /// Its view as the others ask theirs: the bench as it was.
    AsTheOthers,
    Nothing,
    /// Chunks a square apart from each other, where nobody is.
    FarApart,
    /// Its own view over and over, without waiting for the answers: each want is the server's to serve. Up to the
    /// whole view waits in the stream, so many are served some seconds after they were asked.
    OwnAnew,
}

impl Asks {
    /// The case `MORK_SQUARE_ASKER` names.
    pub(super) fn named(name: &str) -> Self {
        match name {
            "base" => Self::AsTheOthers,
            "nothing" => Self::Nothing,
            "far" => Self::FarApart,
            "own" => Self::OwnAnew,
            _ => panic!("MORK_SQUARE_ASKER is base, nothing, far or own, not {name}"),
        }
    }
}

/// An answer a client had.
#[derive(Clone, Copy)]
pub(super) struct Answered {
    /// The newest tick the client was told of as it came.
    pub(super) tick: u64,
    /// Since the want was sent, where the client timed it: a client that asks without waiting does not.
    pub(super) waited: Option<Duration>,
    pub(super) refused: Option<Refusal>,
    /// Whether it is of a column, not of a chunk.
    pub(super) column: bool,
}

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
    answered: Mutex<Vec<Answered>>,
    /// The chunk the server had it in along x and z, by tick.
    track: Mutex<Vec<(u64, [i32; 2])>>,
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
    pub(super) asks: Asks,
    /// What the asker of its own view follows, and the word that an answer came to it.
    own: Mutex<OwnView>,
    own_answered: Notify,
}

impl Told {
    pub(super) fn new(asks: Asks) -> Self {
        Self {
            asks,
            join: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            move_from: AtomicU64::new(u64::MAX),
            refused: AtomicU64::new(0),
            clients: std::array::from_fn(|_| Followed::default()),
            ended: Mutex::default(),
            own: Mutex::default(),
            own_answered: Notify::new(),
        }
    }

    pub(super) fn answers(&self) -> [u64; PLAYERS] {
        std::array::from_fn(|n| self.clients[n].answers.load(Relaxed))
    }

    pub(super) fn answered(&self) -> [Vec<Answered>; PLAYERS] {
        std::array::from_fn(|n| locked(&self.clients[n].answered).clone())
    }

    pub(super) fn tracks(&self) -> [Vec<(u64, [i32; 2])>; PLAYERS] {
        std::array::from_fn(|n| locked(&self.clients[n].track).clone())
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

    /// What the clients fell short in, by `tick`, the last of the pass: `answers` is what each had as they
    /// asked to join, as they flew off and at the end of the pass.
    pub(super) fn shortfalls(&self, tick: u64, answers: [[u64; PLAYERS]; 3]) -> Vec<String> {
        let mut short = locked(&self.ended).clone();
        for (n, speed) in self.speeds(tick).into_iter().enumerate() {
            if speed < FLIES_AT_LEAST {
                short.push(format!("client {n} flew at {speed:.1} m/s over its ticks, under {FLIES_AT_LEAST}"));
            }
            for (name, [was, is]) in [("the joins", [0, 1]), ("after", [1, 2])] {
                if answers[is][n] == answers[was][n] && !(n == ASKER && self.asks == Asks::Nothing) {
                    short.push(format!("client {n} had no answer in the span {name}"));
                }
            }
            let answered = self.clients[n].answered_at.load(Relaxed);
            if answered + u64::from(HZ) < tick && !(n == ASKER && self.asks == Asks::Nothing) {
                short.push(format!("client {n} had its last answer on tick {answered}, the pass ran to {tick}"));
            }
        }
        if self.asks != Asks::Nothing {
            let lost = locked(&self.own).lost();
            short.extend(asker_short(self.asks, &locked(&self.clients[ASKER].answered), lost));
        }
        short
    }
}

/// What the asker fell short in: refused for following too many, given no work of the kind its case is there
/// for, or left without the answer to `lost` of its wants.
fn asker_short(asks: Asks, answers: &[Answered], lost: u64) -> Vec<String> {
    let mut short = Vec::new();
    let too_many = answers.iter().filter(|answer| answer.refused == Some(Refusal::TooManyFollowed)).count();
    if too_many > 0 {
        short.push(format!("the asker was refused {too_many} times for following too many"));
    }
    if asks == Asks::FarApart {
        if !answers.iter().any(|answer| answer.refused == Some(Refusal::FarFromPlayer)) {
            short.push("the asker had no refusal as too far".into());
        }
    } else if answers.iter().all(|answer| answer.refused.is_some()) {
        short.push("the asker had no answer that was not a refusal".into());
    }
    if lost > 0 {
        short.push(format!("{lost} of the asker's wants were left behind, neither answered nor let go of"));
    }
    short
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

/// What an answer is of: a chunk, or a column, whose height is none.
type Of = (i32, Option<i32>, i32);

/// What an answer read says: of what, what lets go of it, and whether it is a refusal. `None` for any other message.
fn answer_of(message: &Message) -> Option<(Of, Message, Option<Refusal>)> {
    let chunk = |pos: ChunkPos, refused| ((pos.x, Some(pos.y), pos.z), Message::Unwant { pos }, refused);
    let column = |column: ColumnPos, refused| ((column.x, None, column.z), Message::UnwantColumn { column }, refused);
    match *message {
        Message::ChunkState { pos, .. } => Some(chunk(pos, None)),
        Message::Refused { pos, reason } => Some(chunk(pos, Some(reason))),
        Message::ColumnState { column: at, .. } => Some(column(at, None)),
        Message::ColumnRefused { column: at, reason } => Some(column(at, Some(reason))),
        _ => None,
    }
}

/// The want `ask` from the chunk `at`, and what it is of.
fn want_from(ask: Ask, [x, y, z]: [i32; 3]) -> (Of, Message) {
    match ask {
        Ask::Chunk([dx, dy, dz]) => {
            let pos = ChunkPos::new(x + dx, y + dy, z + dz);
            ((pos.x, Some(pos.y), pos.z), Message::Want { pos, full: false })
        }
        Ask::Column([dx, dz]) => {
            let column = ColumnPos::new(x + dx, z + dz);
            ((column.x, None, column.z), Message::WantColumn { column })
        }
    }
}

/// The chunk the server has client `n` in, once it has told of it.
fn chunk_of(told: &Told, n: usize) -> Option<[i32; 3]> {
    locked(&told.clients[n].at).map(|(_, at)| at.chunk)
}

async fn placed(n: usize, told: &Told) -> [i32; 3] {
    loop {
        if let Some(chunk) = chunk_of(told, n) {
            return chunk;
        }
        tokio::time::sleep(Duration::from_millis(1)).await; // wall: pace
    }
}

/// Counts an answer of client `n`'s.
fn answered(n: usize, told: &Told, (_, y, _): Of, waited: Option<Duration>, refused: Option<Refusal>) {
    let followed = &told.clients[n];
    let tick = locked(&followed.at).map_or(0, |(tick, _)| tick);
    followed.answers.fetch_add(1, Relaxed);
    followed.answered_at.store(tick, Relaxed);
    told.refused.fetch_add(u64::from(refused.is_some()), Relaxed);
    locked(&followed.answered).push(Answered { tick, waited, refused, column: y.is_none() });
}

/// The want from the chunk `at` of the next place of `view` whose answer is not `waited` for: no want is timed
/// from another's start, nor its answer dropped for a newer one. `None` while every place is waited for.
fn next_not_waited(
    view: &[Ask],
    next: &mut usize,
    at: [i32; 3],
    waited: impl Fn(&Of) -> bool,
) -> Option<(Of, Message)> {
    (0..view.len())
        .map(|_| {
            let ask = view[*next % view.len()];
            *next += 1;
            want_from(ask, at)
        })
        .find(|(of, _)| !waited(of))
}

/// What ends the want of `of`.
fn let_go_of((x, y, z): Of) -> Message {
    match y {
        Some(y) => Message::Unwant { pos: ChunkPos::new(x, y, z) },
        None => Message::UnwantColumn { column: ColumnPos::new(x, z) },
    }
}

/// What the asker of its own view has asked for, remembered by the chunk or column, as the server follows it:
/// after a move another place of the view names it.
#[derive(Default)]
struct OwnView {
    /// What it has not let go of, each with the number of the want it still waits for. An answer, a refusal too,
    /// leaves it here until it leaves the view, as the server may follow it yet.
    followed: HashMap<Of, Option<u64>>,
    /// The chunk the view was last laid round, and what it holds from there.
    round: Option<[i32; 3]>,
    within: HashSet<Of>,
    /// The next place of the view to ask.
    next: usize,
    /// The number of the last want sent, and the highest of one that has had its answer.
    sent: u64,
    newest_answered: u64,
    /// What it let go of while waiting for it. It is not asked for again: the answer to the first want may be on
    /// its way yet, and would be taken for the second's.
    let_go_waited: HashSet<Of>,
    /// The wants it let go of when they had already been left behind.
    let_go_behind: u64,
}

impl OwnView {
    /// From the chunk `at`: what to let go of, as it has left the view, and after that the want to send, of the
    /// next place that may be asked; none while none may.
    fn step(&mut self, view: &[Ask], at: [i32; 3]) -> (Vec<Of>, Option<Message>) {
        let mut gone = Vec::new();
        if self.round != Some(at) {
            self.round = Some(at);
            self.within = view.iter().map(|&ask| want_from(ask, at).0).collect();
            gone.extend(self.followed.keys().filter(|of| !self.within.contains(of)).copied());
            for of in &gone {
                if let Some(number) = self.followed.remove(of).flatten() {
                    self.let_go_behind += u64::from(self.behind(number));
                    self.let_go_waited.insert(*of);
                }
            }
        }
        let waited = |of: &Of| self.followed.get(of).is_some_and(Option::is_some);
        let passed_over = |of: &Of| waited(of) || self.let_go_waited.contains(of);
        let want = next_not_waited(view, &mut self.next, at, passed_over).map(|(of, want)| {
            self.sent += 1;
            self.followed.insert(of, Some(self.sent));
            want
        });
        (gone, want)
    }

    fn answered(&mut self, of: Of) {
        if let Some(number) = self.followed.get_mut(&of).and_then(Option::take) {
            self.newest_answered = self.newest_answered.max(number);
        }
    }

    /// Whether want `number` is no longer under way.
    fn behind(&self, number: u64) -> bool {
        number + LOST_AFTER < self.newest_answered
    }

    /// The wants neither answered nor let go of, beyond those still under way.
    fn lost(&self) -> u64 {
        let waited = self.followed.values().flatten();
        self.let_go_behind + waited.filter(|&&number| self.behind(number)).count() as u64
    }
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
    placed(n, &told).await;
    let mut next = 0;
    let mut asked = HashMap::new();
    let mut wanted = |asked: &mut HashMap<Of, Instant>| {
        let at = chunk_of(&told, n).expect("placed above");
        let (of, want) = next_not_waited(&view, &mut next, at, |of| asked.contains_key(of))
            .expect("a view has more places than are waited for at once");
        asked.insert(of, Instant::now()); // wall: measure
        want
    };
    for _ in 0..ASKED_AT_ONCE {
        if let Err(why) = wants.send(&wanted(&mut asked)).await {
            return format!("could not ask: {why:?}");
        }
    }
    loop {
        let answer = match answers.next().await {
            Ok(answer) => answer,
            Err(why) => return format!("could not read its answers: {why:?}"),
        };
        let Some((of, let_go, refused)) = answer_of(&answer) else { continue };
        answered(n, &told, of, asked.remove(&of).map(|at| at.elapsed()), refused); // wall: measure
        for message in [let_go, wanted(&mut asked)] {
            if let Err(why) = wants.send(&message).await {
                return format!("could not ask: {why:?}");
            }
        }
    }
}

/// The asker's wants in a case that waits for no answer: each as soon as the stream has taken the last.
async fn pour(mut wants: test_peers::Writes, view: Arc<[Ask]>, told: Arc<Told>) -> String {
    placed(ASKER, &told).await;
    if told.asks == Asks::OwnAnew {
        return pour_own(wants, view, told).await;
    }
    for turn in 0_u64.. {
        let own = chunk_of(&told, ASKER).expect("placed above");
        let message = match told.asks {
            Asks::AsTheOthers => return "is no asker of its own".into(),
            // The stream stays open, with nothing on it.
            Asks::Nothing => std::future::pending().await,
            Asks::FarApart => {
                let square = i32::try_from(MORK_SQUARE_CHUNKS).expect("a square's side");
                let along = |n: u64| (FAR_FROM_SQUARE + i32::try_from(n % FAR_SQUARES).expect("few")) * square;
                let pos = ChunkPos::new(along(turn), own[1], along(turn / FAR_SQUARES));
                Message::Want { pos, full: false }
            }
            Asks::OwnAnew => unreachable!("poured by pour_own"),
        };
        if let Err(why) = wants.send(&message).await {
            return format!("could not ask: {why:?}");
        }
        // The asker's answers are read on this thread too.
        tokio::task::yield_now().await;
    }
    "poured out every want there is".into()
}

/// `pour` for the asker of its own view: from where the server has it now, round and round.
async fn pour_own(mut wants: test_peers::Writes, view: Arc<[Ask]>, told: Arc<Told>) -> String {
    loop {
        let at = chunk_of(&told, ASKER).expect("placed by pour");
        let (gone, want) = locked(&told.own).step(&view, at);
        let all_waited = want.is_none();
        for message in gone.into_iter().map(let_go_of).chain(want) {
            if let Err(why) = wants.send(&message).await {
                return format!("could not ask: {why:?}");
            }
        }
        if all_waited {
            told.own_answered.notified().await;
        } else {
            // The asker's answers are read on this thread too.
            tokio::task::yield_now().await;
        }
    }
}

/// Reads what the asker is answered while `pour` asks. Returns only what ended it.
async fn drain(mut answers: test_peers::Reads, told: Arc<Told>) -> String {
    loop {
        match answers.next().await {
            Ok(answer) => {
                if let Some((of, _, refused)) = answer_of(&answer) {
                    answered(ASKER, &told, of, None, refused);
                    if told.asks == Asks::OwnAnew {
                        locked(&told.own).answered(of);
                        told.own_answered.notify_one();
                    }
                }
            }
            Err(why) => return format!("could not read its answers: {why:?}"),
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
        locked(&followed.track).push((header.tick, [own.position.chunk[0], own.position.chunk[2]]));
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

/// Connects the clients of `players`, and returns once those of both threads are connected.
async fn announce(
    address: std::net::SocketAddr,
    players: &[Credential],
    connected: &Barrier,
) -> Vec<test_peers::Announced> {
    let mut announced = Vec::new();
    for player in players {
        announced.push(test_peers::announce(address, player).await.expect("announced"));
    }
    // Holds the thread, which has nothing else to do till the other's clients are connected too.
    connected.wait();
    announced
}

/// Asks to join when told, for the clients from number `first`, and each asks and flies from when it is let in.
/// Returns what gives the tick each was let in on.
async fn enter(
    first: usize,
    mut announced: Vec<test_peers::Announced>,
    view: &Arc<[Ask]>,
    told: &Arc<Told>,
) -> Vec<tokio::task::JoinHandle<u64>> {
    while !told.join.load(Relaxed) {
        tokio::time::sleep(Duration::from_millis(1)).await; // wall: pace
    }
    for client in &mut announced {
        client.ask_to_join().await.expect("asked");
    }
    let mut let_in = Vec::new();
    for (n, client) in (first..).zip(announced) {
        let (view, told) = (view.clone(), told.clone());
        let_in.push(tokio::spawn(async move {
            let load = client.joined().await.expect("joined");
            let Load { joined_tick, asks: wants, answers, inputs, told: session, .. } = load;
            if n == ASKER && told.asks != Asks::AsTheOthers {
                follow(n, told.clone(), pour(wants, view.clone(), told.clone()));
                follow(n, told.clone(), drain(answers, told.clone()));
            } else {
                follow(n, told.clone(), ask(n, wants, answers, view, told.clone()));
            }
            // Eight ways from their corners, so that each comes to squares of its own.
            let yaw = u16::try_from(n).expect("few") * (u16::MAX / 8 + 1);
            follow(n, told.clone(), fly(n, inputs, session, yaw, told));
            joined_tick
        }));
    }
    let_in
}

async fn until_stopped(told: &Told) {
    while !told.stop.load(Relaxed) {
        tokio::time::sleep(Duration::from_millis(10)).await; // wall: pace
    }
}

/// The eight clients' whole life, the asker's on a thread named "bench-asker" and the seven's on this one: they
/// connect, ask to join when told, and each asks and flies from when it is let in until the pass stops them. Sends
/// an empty list once all are connected, then the ticks the server admitted them on.
pub(super) fn run(
    address: std::net::SocketAddr,
    players: &[Credential],
    view: MorkViewDistance,
    told: &Arc<Told>,
    joined: &mpsc::Sender<Vec<u64>>,
) {
    let view: Arc<[Ask]> = asks(view).into();
    let connected = Barrier::new(2);
    let (asker_in, asker_let_in) = tokio::sync::oneshot::channel();
    std::thread::scope(|scope| {
        let (view_of_asker, connected_of_asker) = (&view, &connected);
        std::thread::Builder::new()
            .name("bench-asker".into())
            .spawn_scoped(scope, move || {
                super::runtime().block_on(async {
                    let announced = announce(address, &players[..=ASKER], connected_of_asker).await;
                    let client = enter(ASKER, announced, view_of_asker, told).await.pop().expect("the asker");
                    asker_in.send(client.await.expect("let in")).expect("the seven wait");
                    until_stopped(told).await;
                });
            })
            .expect("a thread");
        super::runtime().block_on(async {
            let announced = announce(address, &players[ASKER + 1..], &connected).await;
            joined.send(Vec::new()).expect("the run waits");
            let let_in = enter(ASKER + 1, announced, &view, told).await;
            let mut welcomes = vec![asker_let_in.await.expect("the asker was let in")];
            for client in let_in {
                welcomes.push(client.await.expect("let in"));
            }
            joined.send(welcomes).expect("the run waits");
            until_stopped(told).await;
        });
    });
}

#[test]
fn an_asker_passes_over_a_place_it_still_waits_for() {
    let view = [Ask::Chunk([0, 0, 0]), Ask::Chunk([1, 0, 0]), Ask::Column([0, 0])];
    let mut next = 0;
    let mut waited = HashMap::new();
    let (first, _) = next_not_waited(&view, &mut next, [5, 0, 5], |of| waited.contains_key(of)).expect("a place");
    waited.insert(first, 1);
    // The view has come round, and its centre along: the second place now names what is waited for.
    next = view.len() + 1;
    let (second, _) = next_not_waited(&view, &mut next, [4, 0, 5], |of| waited.contains_key(of)).expect("a place");
    assert_ne!(second, first);
    assert_eq!(second, (4, None, 5), "the place after");
}

/// Two chunks side by side along x, and the column of the first.
#[cfg(test)]
const SMALL: [Ask; 3] = [Ask::Chunk([0, 0, 0]), Ask::Chunk([1, 0, 0]), Ask::Column([0, 0])];

/// The next step of `own` from the chunk at `x`: what it lets go of, in order, and what it asks.
#[cfg(test)]
fn step(own: &mut OwnView, x: i32) -> (Vec<Of>, Option<Of>) {
    let (mut gone, want) = own.step(&SMALL, [x, 0, 5]);
    gone.sort_unstable();
    let want = want.map(|want| match want {
        Message::Want { pos, .. } => (pos.x, Some(pos.y), pos.z),
        Message::WantColumn { column } => (column.x, None, column.z),
        other => panic!("not a want: {other:?}"),
    });
    (gone, want)
}

#[cfg(test)]
const fn chunk(x: i32) -> Of {
    (x, Some(0), 5)
}

#[cfg(test)]
const fn column(x: i32) -> Of {
    (x, None, 5)
}

#[test]
fn an_asker_of_its_own_view_lets_go_of_what_left_it_and_of_nothing_else() {
    let mut own = OwnView::default();
    for of in [chunk(5), chunk(6), column(5)] {
        assert_eq!(step(&mut own, 5), (vec![], Some(of)));
    }
    assert_eq!(step(&mut own, 5), (vec![], None), "all of the view is waited for");
    // By one chunk: the second place's chunk is now the first's.
    assert_eq!(step(&mut own, 6), (vec![column(5), chunk(5)], Some(chunk(7))));
    assert_eq!(step(&mut own, 6), (vec![], Some(column(6))));
    // By many: nothing of before is left.
    assert_eq!(step(&mut own, 20), (vec![column(6), chunk(6), chunk(7)], Some(chunk(20))));
}

#[test]
fn two_places_of_a_view_that_name_one_chunk_ask_for_it_once_while_it_is_waited_for() {
    let mut own = OwnView::default();
    assert_eq!(step(&mut own, 5), (vec![], Some(chunk(5))));
    assert_eq!(step(&mut own, 5), (vec![], Some(chunk(6))));
    own.next = SMALL.len();
    // The first place names what the second asked: it is neither asked again nor let go of.
    assert_eq!(step(&mut own, 6), (vec![chunk(5)], Some(chunk(7))));
    own.next = 0;
    assert_eq!(step(&mut own, 6), (vec![], Some(column(6))));
    own.answered(chunk(6));
    assert_eq!(step(&mut own, 6), (vec![], Some(chunk(6))), "answered, so asked anew");
}

#[test]
fn a_chunk_that_left_the_view_and_came_back_is_asked_for_only_if_it_had_its_answer() {
    let mut own = OwnView::default();
    assert_eq!(step(&mut own, 5), (vec![], Some(chunk(5))));
    assert_eq!(step(&mut own, 5), (vec![], Some(chunk(6))));
    own.answered(chunk(6));
    assert_eq!(step(&mut own, 20), (vec![chunk(5), chunk(6)], Some(column(20))));
    own.next = 0;
    assert_eq!(step(&mut own, 5), (vec![column(20)], Some(chunk(6))), "the first was let go of unanswered");
    // The answer to the want let go of comes late, and changes nothing.
    own.answered(chunk(5));
    assert_eq!(own.newest_answered, 2);
    assert_eq!(step(&mut own, 5), (vec![], Some(column(5))));
    assert_eq!(step(&mut own, 5), (vec![], None));
}

#[test]
fn an_asker_of_its_own_view_never_follows_more_than_the_view_has_places() {
    let mut own = OwnView::default();
    // There and back, a step at a time, answered now and then: the answered are followed too.
    for turn in 0..200 {
        let x = [0, 1, 2, 1, 7, -3][turn / 3 % 6];
        let (_, want) = step(&mut own, x);
        if let Some(of) = want.filter(|_| turn % 4 != 0) {
            own.answered(of);
        }
        assert!(own.followed.len() <= SMALL.len(), "turn {turn}: {:?}", own.followed);
    }
}

#[test]
fn an_asker_counts_a_want_left_far_behind_and_none_still_under_way() {
    let mut own = OwnView::default();
    assert_eq!(step(&mut own, 5).1, Some(chunk(5)), "never answered");
    let ask_and_answer = |own: &mut OwnView| {
        let of = step(own, 5).1.expect("a place not waited for");
        own.answered(of);
    };
    for _ in 0..LOST_AFTER {
        ask_and_answer(&mut own);
    }
    assert_eq!(own.lost(), 0, "it may yet be answered");
    ask_and_answer(&mut own);
    assert_eq!(own.lost(), 1);
    // Leaving the view does not hide it.
    step(&mut own, 20);
    assert_eq!(own.lost(), 1);
    let answers = [Answered { tick: 1, waited: None, refused: None, column: false }];
    assert_eq!(asker_short(Asks::OwnAnew, &answers, 0), Vec::<String>::new());
    assert_eq!(asker_short(Asks::OwnAnew, &answers, 1).len(), 1);
}
