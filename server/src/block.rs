//! The server's block: everything its content's capacities size, allocated once before the server
//! starts and never grown (D-PSG42SGCEEZ762OS). A table that runs out is full and rejects. What the
//! block leaves out is named: the async runtime's and the transport's own heap, which the network
//! tasks live on, and the stacks of the threads.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use bytes::Bytes;
use std::sync::atomic::Ordering::{Acquire, Release};

use mork_core::content::{HuntTable, MobSpawn, MorkHabitusTable, ServerConfig, ServerWorldConfig, SpawnKit};
use mork_core::world::map::{Builder, Map};
use mork_core::world::perception::sight_reach;
use tokio::sync::{Notify, Semaphore};

use crate::desk::Desk;
use crate::gate::Gate;
use crate::generation::{Jobs, Workshop};
use crate::lane::Lane;
use crate::residency::Loads;
use crate::server::ServerOptions;
use crate::sim::Sim;
use crate::squares::{self, Squares};
use crate::stages::StageLog;
use crate::stats::Counters;

/// Resolved mob spawns from content, in sorted-key order, backed by a fixed array sized from the
/// mobs' room (`capacity.actors - capacity.players`).
pub(crate) struct MobSpawns {
    slots: Box<[MobSpawn]>,
    count: usize,
}

impl MobSpawns {
    fn new(room: usize, spawns: &[MobSpawn]) -> Self {
        assert!(spawns.len() <= room, "mob spawns ({}) exceed the mobs' room ({room})", spawns.len());
        let slots: Box<[MobSpawn]> = (0..room).map(|i| spawns.get(i).copied().unwrap_or_default()).collect();
        Self { slots, count: spawns.len() }
    }

    fn bytes(room: usize) -> usize {
        room * size_of::<MobSpawn>()
    }

    pub(crate) fn as_slice(&self) -> &[MobSpawn] {
        &self.slots[..self.count]
    }
}

/// What the sim, the generation threads and the network tasks share, each part with the rule for
/// who may touch it.
pub(crate) struct Shared {
    pub(crate) options: ServerOptions,
    /// A lane for each seat a client may hold.
    pub(crate) lanes: Box<[Lane]>,
    /// One for each join that may be waiting for the sim's answer at once.
    pub(crate) gates: Box<[Gate]>,
    /// A place for each gate: a join that waits for one is not declined for want of a seat, since
    /// the gates are not seats.
    pub(crate) joining: Semaphore,
    /// A place from before the handshake until just before the session closes its connection,
    /// including stalled joins (no `.await` runs between releasing it and task exit): one for each
    /// seat and each join in flight (`capacity.connections()`), so that a returning player finds one.
    pub(crate) connections: Semaphore,
    /// A place from establishment through the join's answer. Waiting for one counts against
    /// the same patience as establishment and the hello.
    pub(crate) in_flight: Semaphore,
    /// The shared content's payload, as `SharedContent::load` read it at start, which every
    /// `ContentWant` is answered with: a clone shares it, so no connection copies it.
    pub(crate) payload: Bytes,
    /// Resolved mob spawns from content, sized from the mobs' room.
    pub(crate) mob_spawns: MobSpawns,
    /// Where edits and reads of the edited chunks wait for the sim.
    pub(crate) desk: Desk,
    pub(crate) jobs: Jobs,
    /// The slots the sim's pool of chunks is generated in.
    pub(crate) loads: Loads,
    /// The slots the squares of the map are made in, for content whose map has places.
    pub(crate) squares: Option<Squares>,
    pub(crate) stats: Counters,
    pub(crate) saves: crate::storage::writer::Exchange,
    stopping: AtomicBool,
    stopped: Notify,
}

impl Shared {
    fn new(options: &ServerOptions, payload: &[u8], spawns: &[MobSpawn]) -> Self {
        let capacity = &options.content.capacity;
        let answers = capacity.players as usize * capacity.answers_in_flight as usize;
        // Made shared now, so that the clone of each answer allocates nothing.
        let payload = Bytes::from_owner(Box::<[u8]>::from(payload));
        Self {
            options: *options,
            lanes: (0..capacity.players).map(|_| Lane::new(capacity)).collect(),
            gates: (0..capacity.pending_joins).map(|_| Gate::new()).collect(),
            joining: Semaphore::new(capacity.pending_joins as usize),
            connections: Semaphore::new(capacity.connections() as usize),
            in_flight: Semaphore::new(capacity.joins_in_flight as usize),
            payload,
            mob_spawns: MobSpawns::new(capacity.mob_room(), spawns),
            desk: Desk::new(capacity.operator_requests as usize),
            jobs: Jobs::new(answers + capacity.loads_in_flight as usize),
            loads: Loads::new(capacity.loads_in_flight as usize),
            squares: squares::mapped(options.map.as_ref()).then(|| Squares::new(&options.content)),
            stats: Counters::with_stage_room(StageLog::new(options.stage_ticks as usize, capacity.actors as usize)),
            saves: crate::storage::writer::Exchange::default(),
            stopping: AtomicBool::new(false),
            stopped: Notify::new(),
        }
    }

    /// The heap of a `Shared` made for `content` and a payload of `payload_bytes`, and the `Arc`
    /// around it.
    fn bytes(content: &ServerConfig, map: Option<&Map>, payload_bytes: usize, stage_ticks: u32) -> usize {
        let capacity = &content.capacity;
        let answers = capacity.players as usize * capacity.answers_in_flight as usize;
        2 * size_of::<usize>()
            + size_of::<Self>()
            + payload_bytes
            + PAYLOAD_OWNER_BYTES
            + MobSpawns::bytes(capacity.mob_room())
            + capacity.players as usize * Lane::bytes(capacity)
            + capacity.pending_joins as usize * size_of::<Gate>()
            + Desk::bytes(capacity.operator_requests as usize)
            + Jobs::bytes(answers + capacity.loads_in_flight as usize)
            + Loads::bytes(capacity.loads_in_flight as usize)
            + if squares::mapped(map) { Squares::bytes(content) } else { 0 }
            + StageLog::bytes(stage_ticks as usize, capacity.actors as usize)
    }

    pub(crate) fn is_stopping(&self) -> bool {
        self.stopping.load(Acquire)
    }

    /// The supervisor must not wait for a generation worker holding the queue lock.
    pub(crate) fn signal_stop(&self) {
        self.stopping.store(true, Release);
        self.stopped.notify_waiters();
    }

    /// Asks every thread and task to end.
    pub(crate) fn stop(&self) {
        self.signal_stop();
        self.jobs.wake_all();
        if let Some(squares) = &self.squares {
            squares.wake();
        }
    }

    /// Resolves once the server has been asked to stop.
    pub(crate) async fn stopped(&self) {
        loop {
            let notified = self.stopped.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if self.is_stopping() {
                return;
            }
            notified.await;
        }
    }
}

/// What `Bytes::from_owner` takes besides the payload: the shared record that holds its owner, the
/// boxed payload's pointer and length, beside its reference count (bytes 1.x's `Owned`).
const PAYLOAD_OWNER_BYTES: usize = size_of::<std::sync::atomic::AtomicUsize>() + size_of::<Box<[u8]>>();

/// What the capacities allocate, before the threads that use it exist.
pub(crate) struct Block {
    pub(crate) shared: Arc<Shared>,
    pub(crate) sim: Sim,
    pub(crate) workshops: Vec<Workshop>,
    /// What the squares' thread makes squares with, where there is one.
    pub(crate) mapmaker: Option<Box<Builder>>,
}

impl Block {
    /// Allocates the block for `options`, with the shared content's `payload` and the resolved
    /// `spawns` kept in it.
    #[cfg(test)]
    pub(crate) fn allocate(options: &ServerOptions, payload: &[u8], spawns: &[MobSpawn]) -> Self {
        let world = &options.content.world;
        let store = mork_core::world::store::ChunkStore::new(
            world.terrain_seed,
            options.worldgen,
            options.blocks.kinds,
            world.max_edited_chunks as usize,
        );
        Self::from_world(options, payload, spawns, store, None).expect("new world")
    }

    pub(crate) fn from_world(
        options: &ServerOptions,
        payload: &[u8],
        spawns: &[MobSpawn],
        store: mork_core::world::store::ChunkStore,
        saved: Option<&crate::storage::Image>,
    ) -> std::io::Result<Self> {
        let content = &options.content;
        let shared = Arc::new(Shared::new(options, payload, spawns));
        let navigation = Sim::nav_plan(content, &options.habitus_table, &options.hunt_table)
            .map_err(|why| std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("navigation: {why:?}")))?;
        let reach = sight_reach(&options.day, options.sight_table.seen_from_level());
        let mut sim = Sim::new(options, store, navigation.as_ref(), reach);
        if let Some(image) = saved {
            sim.restore(&shared, image)?;
        } else {
            sim.spawn_content_mobs(&shared);
        }
        let workshops = (0..content.world.generation_threads).map(|_| Workshop::new()).collect();
        let mapmaker = squares::mapped(options.map.as_ref()).then(|| Box::new(Builder::new()));
        Ok(Self { shared, sim, workshops, mapmaker })
    }

    /// The bytes `allocate` takes from the heap for `content`, kits of `spawn_kit`'s slots, a payload of
    /// `payload_bytes` and room for `stage_ticks` ticks' stages: a function of their capacities, the payload's
    /// length and that room alone.
    /// A navigation the content cannot size has no block to count: it is 0 here, and the server refuses it.
    pub(crate) fn bytes(
        content: &ServerConfig,
        habitus: &MorkHabitusTable,
        hunt: &HuntTable,
        spawn_kit: &SpawnKit,
        map: Option<&Map>,
        payload_bytes: usize,
        stage_ticks: u32,
    ) -> usize {
        let navigation = Sim::nav_plan(content, habitus, hunt).ok().flatten();
        let mapmaker = if squares::mapped(map) { size_of::<Builder>() } else { 0 };
        Shared::bytes(content, map, payload_bytes, stage_ticks)
            + Sim::heap_bytes(content, spawn_kit.slots(), hunt, navigation.as_ref(), map)
            + workshops_bytes(&content.world)
            + mapmaker
    }
}

fn workshops_bytes(world: &ServerWorldConfig) -> usize {
    world.generation_threads as usize * (size_of::<Workshop>() + Workshop::heap_bytes())
}

/// The test content pack's shared content, which the server's tests of mechanisms run on.
#[cfg(test)]
pub(crate) fn test_shared() -> &'static mork_core::content::SharedContent {
    static SHARED: std::sync::OnceLock<mork_core::content::SharedContent> = std::sync::OnceLock::new();
    SHARED.get_or_init(|| {
        let folder = mork_test_support::content::compiled("test");
        mork_core::content::SharedContent::load(&folder).expect("the test content pack's shared content loads")
    })
}

/// The test content pack's worldgen, resolved.
#[cfg(test)]
pub(crate) fn test_worldgen() -> &'static mork_core::world::worldgen::MorkWorldgen {
    static WORLDGEN: std::sync::OnceLock<mork_core::world::worldgen::MorkWorldgen> = std::sync::OnceLock::new();
    WORLDGEN.get_or_init(|| test_shared().worldgen())
}

/// The test content pack's block `name`.
#[cfg(test)]
pub(crate) fn test_block(name: &str) -> mork_core::world::block::MorkBlockId {
    test_shared().blocks().id(&format!("mork.test:{name}")).expect("the test content pack has the block")
}

/// Options of the test content, as `change` leaves it.
#[cfg(test)]
pub(crate) fn test_options(change: impl FnOnce(&mut ServerConfig)) -> ServerOptions {
    use mork_core::content::ServerLocal;

    let folder = mork_test_support::content::compiled("test");
    let shared = test_shared();
    let ServerLocal { server, ramp_cap, .. } = ServerLocal::load(&folder, shared).expect("the test content loads");
    let mut content = server.config();
    change(&mut content);
    options_of(shared, &content, ramp_cap)
}

/// Options for `content`, a server config of the set whose shared content is `shared`, which was
/// held to `ramp_cap` when it was loaded.
#[cfg(test)]
pub(crate) fn options_of(
    shared: &mork_core::content::SharedContent,
    content: &ServerConfig,
    ramp_cap: u8,
) -> ServerOptions {
    use mork_core::announcement::MorkAnnouncement;

    ServerOptions {
        listen: ([127, 0, 0, 1], 0).into(),
        content: *content,
        blocks: shared.table(),
        worldgen: shared.worldgen(),
        map: shared.map(),
        habitus_table: shared.actors().habitus_table(),
        sight_table: shared.actors().sight_table(),
        hunt_table: shared.actors().hunt_table(),
        wander_table: shared.actors().wander_table(),
        hearing_table: shared.actors().hearing_table(),
        game_time_at_start_ms: u64::from(shared.time().day().start_ms()),
        day: shared.time().day(),
        item_lights: shared.items().wielded_lights(),
        ramp_cap,
        stage_ticks: 0,
        spawn_kit: shared.items().spawn_kit(),
        link: None,
        stop_after_sessions: None,
        secret_seed: 0,
        announcement: MorkAnnouncement::of_this_build(shared),
        // The tests that read the log are the scenarios, against a whole server.
        log: |_| {},
    }
}

#[cfg(test)]
mod tests {
    use mork_core::content::{MobSpawnContent, ServerLocal};
    use mork_core::world::coords::CHUNK_EDGE_METRES;
    use mork_test_support::{CountingAllocator, thread_live_bytes};

    use mork_core::world::map::costliest;

    use super::test_options as options;
    use super::*;
    use crate::squares::Table;

    #[global_allocator]
    static COUNTING: CountingAllocator = CountingAllocator;

    /// What allocating the block takes from this thread's heap, which nothing else touches.
    fn allocated(options: &ServerOptions, spawns: &[MobSpawn]) -> usize {
        let before = thread_live_bytes();
        let block = Block::allocate(options, test_shared().payload(), spawns);
        let taken = thread_live_bytes() - before;
        drop(block);
        usize::try_from(taken).expect("allocating takes bytes")
    }

    /// What `options` declare the block takes.
    fn declared_by(options: &ServerOptions, payload_bytes: usize) -> usize {
        Block::bytes(
            &options.content,
            &options.habitus_table,
            &options.hunt_table,
            &options.spawn_kit,
            options.map.as_ref(),
            payload_bytes,
            options.stage_ticks,
        )
    }

    #[test]
    fn room_for_stages_is_in_the_declared_bytes_and_the_block_follows_it() {
        let plain = options(|_| {});
        let staged = ServerOptions { stage_ticks: 100, ..plain };
        let payload = test_shared().payload().len();
        let (without, with) = (declared_by(&plain, payload), declared_by(&staged, payload));
        assert!(with > without, "the room is in the bytes");
        assert_eq!(allocated(&staged, &[]), with);
    }

    #[test]
    fn the_block_takes_exactly_the_bytes_its_capacities_declare() {
        let plain = options(|_| {});
        let payload = test_shared().payload();
        let declared = declared_by(&plain, payload.len());
        assert_eq!(allocated(&plain, &[]), declared);

        // Non-empty spawn content with varying key lengths resolves into fixed records in
        // sorted-key order and stays within the exact capacity-declared block bytes.
        let folder = mork_test_support::content::compiled("test");
        let shared = test_shared();
        let mut server = ServerLocal::load(&folder, shared).expect("the test content loads").server;
        server.world.mobs.insert(
            "mork.test:a_very_long_spawn_key_name_to_prove_no_strings_enter_the_block".to_string(),
            MobSpawnContent { kind: "mork.test:hunter".to_string(), x: 10, z: -4, heading_deg: 90.0 },
        );
        server.world.mobs.insert(
            "mork.test:a".to_string(),
            MobSpawnContent { kind: "mork.test:hunter".to_string(), x: -2, z: 7, heading_deg: 180.0 },
        );
        let spawns = server.resolve_mob_spawns(shared.actors()).expect("spawns resolve");
        assert_eq!(spawns.len(), 2);
        assert_eq!(spawns[0].x, -2, "sorted-key order puts mork.test:a before the longer key");
        assert_eq!(spawns[1].x, 10);
        assert_eq!(allocated(&plain, &spawns), declared);
        let block = Block::allocate(&plain, payload, &spawns);
        assert_eq!(block.shared.mob_spawns.as_slice(), spawns.as_slice());
    }

    #[test]
    fn the_payload_is_in_the_block_and_an_answer_s_clone_of_it_allocates_nothing() {
        let plain = options(|_| {});
        let payload = test_shared().payload();
        assert_eq!(
            declared_by(&plain, payload.len()) - declared_by(&plain, 0),
            payload.len(),
            "the block grows by the payload alone"
        );
        let block = Block::allocate(&plain, payload, &[]);
        let before = thread_live_bytes();
        let answer = block.shared.payload.clone();
        assert_eq!(thread_live_bytes(), before, "a clone shares the payload");
        assert_eq!(&answer[..], payload);
    }

    type Change = fn(&mut ServerConfig);

    /// Each capacity that sizes the block, changed alone. `joins_in_flight` sizes none of it: it is
    /// a count of the accept loop's permits, which hold no storage of their own.
    const CAPACITIES: [(&str, Change); 16] = [
        ("chunk_answers_in_flight", |content| content.capacity.chunk_answers_in_flight += 1),
        ("loads_in_flight", |content| content.capacity.loads_in_flight += 1),
        ("actors", |content| content.capacity.actors += 1),
        ("characters", |content| content.capacity.characters += 1),
        ("input_lead_ticks", |content| content.players.input_lead_ticks += 1),
        ("sim_reach.horizontal_m", |content| content.world.sim_reach.horizontal_m += CHUNK_EDGE_METRES),
        ("sim_reach.vertical_m", |content| content.world.sim_reach.vertical_m += CHUNK_EDGE_METRES),
        ("players", |content| content.capacity.players += 1),
        ("pending_joins", |content| content.capacity.pending_joins += 1),
        ("input_ring", |content| content.capacity.input_ring += 1),
        ("outbox", |content| content.capacity.outbox += 1),
        ("answers_in_flight", |content| content.capacity.answers_in_flight += 1),
        ("operator_requests", |content| content.capacity.operator_requests += 1),
        ("max_edited_chunks", |content| content.world.max_edited_chunks += 1),
        ("view_distance", |content| content.world.view_distance.horizontal_m += CHUNK_EDGE_METRES),
        ("generation_threads", |content| content.world.generation_threads += 1),
    ];

    #[test]
    fn every_capacity_changes_the_declared_bytes_and_the_block_follows_it() {
        let plain = options(|_| {});
        for (name, change) in CAPACITIES {
            let changed = options(change);
            let payload = test_shared().payload().len();
            let bytes = declared_by(&changed, payload);
            assert_ne!(bytes, declared_by(&plain, payload), "{name} is not in the bytes");
            assert_eq!(allocated(&changed, &[]), bytes, "{name} is not as declared");
        }
    }

    /// The squares of the map (task/square-table): the table, the slots and the thread's builder, counted part
    /// by part, and none of it, nor the thread that would be started with the builder, without places.
    #[test]
    fn a_map_with_places_adds_the_squares_parts_to_the_block_and_no_other_content_adds_anything() {
        let payload = test_shared().payload().len();
        for actors in [8, 256] {
            let plain = options(|content| content.capacity.actors = actors);
            let map = costliest::Content::PLAIN.map();
            let mapped = ServerOptions { map: Some(map), ..plain };
            let unplaced = ServerOptions { map: Some(Map { places: None, ..map }), ..plain };
            let parts = Squares::bytes(&plain.content) + Table::bytes(actors as usize) + size_of::<Builder>();
            assert_eq!(declared_by(&mapped, payload), declared_by(&plain, payload) + parts);
            assert_eq!(declared_by(&unplaced, payload), declared_by(&plain, payload));
            for (options, has) in [(plain, false), (unplaced, false), (mapped, true)] {
                assert_eq!(allocated(&options, &[]), declared_by(&options, payload), "actors {actors}");
                let block = Block::allocate(&options, test_shared().payload(), &[]);
                assert_eq!((block.shared.squares.is_some(), block.mapmaker.is_some()), (has, has));
            }
        }
    }

    /// The kit table is a row of `kit_slots` and a wielded slot for every character the block keeps.
    #[test]
    fn the_kits_slots_change_the_declared_bytes_by_a_byte_a_character_each_and_the_block_follows_them() {
        let plain = options(|_| {});
        // The test set's items with two more slots in a kit, whatever either set's game chooses.
        let more = 2;
        let mut items = test_shared().items().clone();
        items.kit_slots += more;
        let other = ServerOptions { spawn_kit: items.spawn_kit(), ..plain };
        let more = usize::from(more);
        let payload = test_shared().payload().len();
        let (plain_bytes, other_bytes) = (declared_by(&plain, payload), declared_by(&other, payload));
        assert_eq!(other_bytes - plain_bytes, more * plain.content.capacity.characters as usize);
        assert_eq!(allocated(&other, &[]), other_bytes);
    }
}
