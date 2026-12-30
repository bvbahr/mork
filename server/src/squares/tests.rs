use std::sync::atomic::AtomicBool;
use std::sync::mpsc;

use mork_core::content::{ServerLocal, SharedContent};
use mork_core::world::ground::TestSquares;

use mork_core::world::map::{Builder, costliest, square_of_voxel};

use super::*;
use crate::block::{Block, test_options, test_shared};
use crate::server::ServerOptions;
use crate::stages::SquareTick;

/// How long a test waits for a thread before it says that it will not come: far past anything a loaded host
/// takes over one bare square.
const PATIENCE: Duration = Duration::from_secs(30);
/// How long a test holds a squares' thread in a square: shorter than [`PATIENCE`], so that a thread that gives
/// up has made its square, and the test has said why it gave up, before the test stops waiting for that square.
const HELD_AT_MOST: Duration = Duration::from_secs(20);

/// What a test and the workers tell each other, each waiting on the other.
#[derive(Default)]
struct Gate {
    said: Mutex<Vec<(Square, String)>>,
    open: Mutex<bool>,
    changed: Condvar,
    /// Set by a thread that was held until it gave up.
    gave_up: AtomicBool,
}

impl Gate {
    /// Says that this worker has taken up `square`.
    fn take_up(&self, square: Square) {
        let name = thread::current().name().unwrap_or_default().to_owned();
        self.said.lock().expect("unpoisoned").push((square, name));
        let _open = self.open.lock().expect("unpoisoned");
        self.changed.notify_all();
    }

    fn open(&self) {
        *self.open.lock().expect("unpoisoned") = true;
        self.changed.notify_all();
    }

    /// A squares' thread: stays in its square until `holds`, or gives up after [`HELD_AT_MOST`] and says so.
    fn hold(&self, holds: impl Fn(bool, &[(Square, String)]) -> bool) {
        if !self.wait(HELD_AT_MOST, holds) {
            self.gave_up.store(true, Relaxed);
        }
    }

    fn gave_up(&self) -> bool {
        self.gave_up.load(Relaxed)
    }

    /// Waits until `holds`, and says whether it did within `patience`.
    fn wait(&self, patience: Duration, holds: impl Fn(bool, &[(Square, String)]) -> bool) -> bool {
        let open = self.open.lock().expect("unpoisoned");
        let waiting = |open: &mut bool| !holds(*open, &self.said.lock().expect("unpoisoned"));
        !self.changed.wait_timeout_while(open, patience, waiting).expect("unpoisoned").1.timed_out() // wall: guard
    }
}

/// A block of a new ground whose map has no places, so its squares are bare, and the squares' threads that
/// `taken_up` sees at work.
struct Workers {
    shared: Arc<Shared>,
    running: Vec<JoinHandle<()>>,
}

impl Workers {
    fn start(taken_up: impl Fn(Square) + Send + Sync + 'static) -> Self {
        let map = Map { places: None, ..costliest::Content::PLAIN.map() };
        let mut options = ServerOptions { map: Some(Arc::new(map)), ..test_options(|_| {}) };
        options.worldgen.faceted = 1;
        let block = Block::allocate(&options, test_shared().payload(), &[]);
        let shared = block.shared.clone();
        assert!(table_of(&shared).probe.taken_up.set(Box::new(taken_up)).is_ok(), "set once");
        let mut running = Vec::new();
        start(&shared, block.mapmakers.expect("new ground"), &mut running).expect("threads");
        Self { shared, running }
    }

    fn squares(&self) -> &Squares {
        table_of(&self.shared)
    }

    /// Waits until the square of `slot` is made.
    fn made(&self, slot: usize) {
        assert!(
            self.squares().lists.done_within(slot, PATIENCE),
            "the square of slot {slot} was never made: its work was lost, or no thread came to it"
        );
    }

    /// Waits until every squares' thread waits for a square.
    fn all_idle(&self) {
        let squares = self.squares();
        let some_work = |_: &mut VecDeque<usize>| squares.probe.idle.load(Relaxed) < MAKERS;
        let (queue, waited) =
            squares.probe.idled.wait_timeout_while(squares.queue(), PATIENCE, some_work).expect("unpoisoned"); // wall: guard
        drop(queue);
        assert!(!waited.timed_out(), "the threads do not come to wait");
    }

    /// Stops the block and waits for the threads to end.
    fn stop(self) {
        self.shared.stop();
        let (ended, all) = mpsc::channel();
        let running = self.running;
        thread::spawn(move || {
            for thread in running {
                thread.join().expect("a squares' thread ran");
            }
            ended.send(()).expect("the test waits");
        });
        all.recv_timeout(PATIENCE).expect("a squares' thread does not end"); // wall: guard
    }
}

fn table_of(shared: &Shared) -> &Squares {
    shared.square_table.as_ref().expect("new ground")
}

/// Fails if one square that takes long holds up the next: each worker is held in its square until the other
/// has taken up its own.
#[test]
fn two_squares_are_made_at_the_same_time_by_two_threads() {
    let gate = Arc::new(Gate::default());
    let seen = gate.clone();
    let workers = Workers::start(move |square| {
        seen.take_up(square);
        seen.hold(|_, said| said.len() == 2);
    });
    workers.all_idle();
    for slot in 0..2 {
        workers.squares().hand(slot, [slot.try_into().expect("small"), 0]);
    }
    workers.made(0);
    workers.made(1);
    assert!(!gate.gave_up(), "a square waited for the thread that was making the other");
    let mut names: Vec<String> = gate.said.lock().expect("unpoisoned").iter().map(|said| said.1.clone()).collect();
    names.sort();
    assert_eq!(names, [0, 1].map(|at| format!("{}-{at}", threads::SQUARES)));
    workers.stop();
}

/// Fails if a square is taken in before its own tick because it was made before one handed out earlier.
#[test]
fn a_square_made_before_one_handed_out_earlier_is_taken_in_at_its_own_tick() {
    let gate = Arc::new(Gate::default());
    let seen = gate.clone();
    let workers = Workers::start(move |square| {
        seen.take_up(square);
        if square == [0, 0] {
            seen.hold(|open, _| open);
        }
    });
    let squares = workers.squares();
    let content = test_options(|_| {}).content;
    let mut table = Table::new(&content);
    // Two mobs, each in the middle of a square of its own.
    let askers = || (0..2).map(|n| Asker { number: n, player: false, at: [1024 + 8192 * i64::from(n != 0), 1024] });
    let tick = |table: &mut Table, tick: u64| {
        let mut record = SquareTick::default();
        squares.take_in(table, tick, &workers.shared.stats, &mut record);
        squares.ask(table, tick, askers(), &workers.shared.stats, &mut record);
        record
    };
    assert_eq!(tick(&mut table, 1).handed, Some([0, 0]));
    assert_eq!(tick(&mut table, 2).handed, None);
    assert_eq!(tick(&mut table, 3).handed, Some([4, 0]));
    let later = table.held().iter().find(|held| held.square == [4, 0]).expect("handed out").slot;
    workers.made(later);
    assert!(!gate.gave_up(), "the later square was not made while the earlier one was still being made");
    let earlier = table.held().iter().find(|held| held.square == [0, 0]).expect("handed out").slot;
    gate.open();
    workers.made(earlier);
    let taken = |record: SquareTick| record.taken.into_iter().flatten().map(|taken| taken.square).collect::<Vec<_>>();
    for at in 4..7 {
        assert_eq!(taken(tick(&mut table, at)), [] as [Square; 0], "tick {at}");
    }
    assert_eq!(taken(tick(&mut table, 7)), [[0, 0]]);
    assert_eq!(taken(tick(&mut table, 8)), [] as [Square; 0]);
    assert_eq!(taken(tick(&mut table, 9)), [[4, 0]]);
    workers.stop();
}

/// Fails if a thread that waits for a square does not end as the server stops.
#[test]
fn the_server_stops_with_both_squares_threads_waiting() {
    let workers = Workers::start(|_| {});
    workers.all_idle();
    workers.stop();
}

/// Fails if a square handed out and not yet taken up as the server stops is never made: the sim may wait for it.
#[test]
fn a_square_still_queued_as_the_server_stops_is_made_before_the_threads_end() {
    let gate = Arc::new(Gate::default());
    let seen = gate.clone();
    let workers = Workers::start(move |square| {
        seen.take_up(square);
        seen.hold(|open, _| open);
    });
    workers.all_idle();
    for slot in 0..2 {
        workers.squares().hand(slot, [slot.try_into().expect("small"), 0]);
    }
    assert!(gate.wait(PATIENCE, |_, said| said.len() == 2), "the two squares handed out were not both taken up");
    workers.squares().hand(2, [2, 0]);
    workers.shared.stop();
    gate.open();
    let shared = workers.shared.clone();
    workers.stop();
    assert!(!gate.gave_up(), "a thread was not let out of its square");
    assert!(table_of(&shared).lists.lock(2).done.is_some(), "the queued square was not made");
}

/// Fails if a square the thread writes into its slot, over whatever the slot held, differs from the same square
/// made in a slot of its own that held nothing, or if making it allocates.
#[test]
fn the_squares_thread_writes_whole_squares_and_allocates_nothing() {
    let folder = mork_test_support::content::compiled("new-ground");
    let shared = SharedContent::load(&folder).expect("new-ground shared content loads");
    let ServerLocal { server, .. } = ServerLocal::load(&folder, &shared).expect("new-ground server content loads");
    let (map, seed) = (Arc::new(shared.map().expect("new-ground has a map")), server.world.terrain_seed);
    let squares = Squares::new(&server.config(), &map);
    let alone = TestSquares::new(map.clone(), seed);
    let mut maker = SquareMaker::new();
    let village = square_of_voxel(-692, 316);
    let (mut settled, mut doors) = (0, 0);
    for [dx, dz] in [[0, 0], [1, 0], [0, -1], [3, 3], [0, 0]] {
        let square = [village[0] + dx, village[1] + dz];
        squares.lists.lock(0).square = square;
        squares.lists.hand(0);
        squares.build(0, &mut maker, &map, seed);
        squares.lists.wait(0);
        squares.lists.free(0);
        alone.make(square);
        alone.read(square, |want| {
            squares
                .slots
                .read(0, square, |held| {
                    // A list used again keeps older entries behind its counts: building over a copy leaves those.
                    let mut over = *held.list;
                    Builder::new().build(&map, seed, square, &mut over);
                    assert!(*held.list == over, "the list of {square:?}");
                    assert_eq!(held.past, want.past, "the roads past {square:?}");
                    assert_eq!(held.buildings, want.buildings, "the buildings of {square:?}");
                    assert_eq!(held.doors, want.doors, "the doors of {square:?}");
                })
                .expect("the slot holds the square");
            settled = settled.max(want.buildings.len());
            doors = doors.max(want.doors.len());
        });
    }
    assert!(settled > 8 && doors > 8, "a settlement among them: {settled} buildings, {doors} doors");
    assert_eq!(squares.allocated.load(Relaxed), 0, "allocated while making");
}
