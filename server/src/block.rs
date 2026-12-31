//! The server's block: everything its content's capacities size, allocated once before the server
//! starts and never grown (D-PSG42SGCEEZ762OS). A table that runs out is full and rejects. What the
//! block leaves out is named: the async runtime's and the transport's own heap, which the network
//! tasks live on, and the stacks of the threads.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use bytes::Bytes;
use std::sync::atomic::Ordering::{Acquire, Release};

use mork_core::content::{
    HerdSeed, HerdTable, HuntTable, MobSpawn, MorkHabitusTable, ServerConfig, ServerWorldConfig, SpawnKit,
};
use mork_core::world::ground::SquareMaker;
#[cfg(any(test, feature = "test-hooks"))]
use mork_core::world::ground::TestSquares;
use mork_core::world::map::Map;
use mork_core::world::perception::sight_reach;
use mork_core::world::plants::PlantRemovalStore;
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
    /// The slots the squares' table is written in, on new ground.
    pub(crate) square_table: Option<Squares>,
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
        let loads = if options.worldgen.is_faceted() {
            Loads::new_faceted(capacity.loads_in_flight as usize)
        } else {
            Loads::new(capacity.loads_in_flight as usize)
        };
        Self {
            options: options.clone(),
            lanes: (0..capacity.players).map(|_| Lane::new(capacity)).collect(),
            gates: (0..capacity.pending_joins).map(|_| Gate::new()).collect(),
            joining: Semaphore::new(capacity.pending_joins as usize),
            connections: Semaphore::new(capacity.connections() as usize),
            in_flight: Semaphore::new(capacity.joins_in_flight as usize),
            payload,
            mob_spawns: MobSpawns::new(capacity.mob_room(), spawns),
            desk: Desk::new(capacity.operator_requests as usize),
            jobs: Jobs::new(answers + capacity.loads_in_flight as usize),
            loads,
            square_table: options.new_ground().map(|map| Squares::new(&options.content, map)),
            stats: Counters::with_stage_room(
                StageLog::new(options.stage_ticks as usize, capacity.actors as usize)
                    .telling(options.stage_ticks as usize, capacity.players as usize),
            ),
            saves: crate::storage::writer::Exchange::default(),
            stopping: AtomicBool::new(false),
            stopped: Notify::new(),
        }
    }

    /// The heap of a `Shared` made for `content` and a payload of `payload_bytes`, and the `Arc`
    /// around it.
    fn bytes(content: &ServerConfig, new_ground: Option<&Map>, payload_bytes: usize, stage_ticks: u32) -> usize {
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
            + new_ground
                .map_or(0, |map| Loads::ground_bytes(capacity.loads_in_flight as usize) + Squares::bytes(content, map))
            + StageLog::bytes(stage_ticks as usize, capacity.actors as usize, capacity.players as usize)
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
        if let Some(table) = &self.square_table {
            table.wake();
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

/// A store of the new ground's squares of a test's own, to survey the map by: the server holds none.
#[cfg(any(test, feature = "test-hooks"))]
pub(crate) fn surveyed_squares(options: &ServerOptions) -> TestSquares {
    TestSquares::new(options.map.clone().expect("new ground has a map"), options.content.world.terrain_seed)
}

/// What the capacities allocate, before the threads that use it exist.
pub(crate) struct Block {
    pub(crate) shared: Arc<Shared>,
    pub(crate) sim: Sim,
    pub(crate) workshops: Vec<Workshop>,
    /// What the squares' threads make squares with, where there are any.
    pub(crate) mapmakers: Option<squares::Makers>,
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
            &options.blocks,
            world.max_edited_chunks as usize,
        );
        let plant_room = crate::storage::PlantRoom::of(&options.content, options.worldgen.is_faceted());
        let plants = PlantRemovalStore::new(plant_room.dig, plant_room.fell);
        Self::from_world(options, payload, spawns, &[], store, plants, None).expect("new world")
    }

    pub(crate) fn from_world(
        options: &ServerOptions,
        payload: &[u8],
        spawns: &[MobSpawn],
        herd_seeds: &[HerdSeed],
        mut store: mork_core::world::store::ChunkStore,
        plants: PlantRemovalStore,
        saved: Option<&crate::storage::Image>,
    ) -> std::io::Result<Self> {
        let content = &options.content;
        if options.worldgen.is_faceted() && options.map.is_none() {
            let why = "worldgen: faceted is set without map";
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, why));
        }
        let shared = Arc::new(Shared::new(options, payload, spawns));
        if let (Some(slots), Some(map)) = (&shared.square_table, &options.map) {
            store.attach_table(slots.slots(), Arc::clone(map), crate::squares::slots_of(content));
        }
        let navigation = Sim::nav_plan(content, &options.habitus_table, &options.hunt_table)
            .map_err(|why| std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("navigation: {why:?}")))?;
        let reach = sight_reach(&options.day, options.sight_table.seen_from_level());
        let mut sim = Sim::new(options, store, plants, navigation.as_ref(), reach);
        // The first squares are made here, before any tick, with what the first of the squares' threads takes over.
        let mut mapmakers: Option<squares::Makers> =
            options.new_ground().map(|_| std::array::from_fn(|_| SquareMaker::new()));
        let mut start = crate::sim::Start { maker: mapmakers.as_mut().map(|makers| &mut *makers[0]), made: 0 };
        #[allow(
            clippy::disallowed_methods,
            clippy::disallowed_types,
            reason = "the clock is read for the log line alone"
        )]
        let began = std::time::Instant::now();
        sim.make_spawn_squares(&shared, &mut start);
        if let Some(image) = saved {
            sim.restore(&shared, image, &mut start)?;
        } else {
            sim.spawn_content_mobs(&shared, &mut start);
            sim.seed_herds(&shared, herd_seeds);
        }
        if options.new_ground().is_some() {
            eprintln!(
                "mork-server: {} squares of the map made before the first tick, in {} ms",
                start.made,
                began.elapsed().as_millis()
            );
        }
        sim.publish_herds(&shared);
        let workshops = (0..content.world.generation_threads).map(|_| Workshop::new()).collect();
        Ok(Self { shared, sim, workshops, mapmakers })
    }

    /// The bytes `allocate` takes from the heap for `content`, kits of `spawn_kit`'s slots, a payload of
    /// `payload_bytes` and room for `stage_ticks` ticks' stages: a function of their capacities, the payload's
    /// length and that room alone.
    /// A navigation the content cannot size has no block to count: it is 0 here, and the server refuses it.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn bytes(
        content: &ServerConfig,
        habitus: &MorkHabitusTable,
        hunt: &HuntTable,
        herd: &HerdTable,
        spawn_kit: &SpawnKit,
        payload_bytes: usize,
        stage_ticks: u32,
        new_ground: Option<&Map>,
    ) -> usize {
        let has_plants = new_ground.is_some();
        let navigation = Sim::nav_plan(content, habitus, hunt).ok().flatten();
        let mapmakers = if has_plants { squares::MAKERS * SquareMaker::bytes() } else { 0 };
        Shared::bytes(content, new_ground, payload_bytes, stage_ticks)
            + Sim::heap_bytes(content, spawn_kit.slots(), hunt, herd, navigation.as_ref(), has_plants)
            + workshops_bytes(&content.world)
            + mapmakers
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

/// The test content pack's shared content with `wander` and `herd` added to `mork.test:hunter` and
/// `mork.test:steerer` (leaving `mork.test:crawler` and `mork.test:player` without `herd`).
#[cfg(test)]
pub(crate) fn herding_test_shared() -> &'static mork_core::content::SharedContent {
    static SHARED: std::sync::OnceLock<mork_core::content::SharedContent> = std::sync::OnceLock::new();
    SHARED.get_or_init(|| {
        let mut rest = test_shared().payload();
        let mut files: Vec<Vec<u8>> = Vec::with_capacity(7);
        while !rest.is_empty() {
            let len = usize::try_from(u32::from_le_bytes(rest[..4].try_into().expect("length"))).expect("fits");
            files.push(rest[4..4 + len].to_vec());
            rest = &rest[4 + len..];
        }
        let mut actors: serde_json::Value = serde_json::from_slice(&files[2]).expect("actors json");
        let kinds = actors["kinds"].as_object_mut().expect("kinds object");
        let wander = serde_json::json!({
            "pace_m_per_s": 0.8,
            "pause_min_s": 1.0,
            "pause_max_s": 2.0,
            "radius_m": 4.0
        });
        let herd = serde_json::json!({
            "pace_m_per_s": 0.5,
            "rest_min_s": 300.0,
            "rest_max_s": 900.0,
            "roam_radius_m": 600.0
        });
        for key in ["mork.test:hunter", "mork.test:steerer"] {
            let kind = kinds.get_mut(key).expect("test kind").as_object_mut().expect("kind object");
            kind.insert("wander".to_owned(), wander.clone());
            kind.insert("herd".to_owned(), herd.clone());
        }
        files[2] = serde_json::to_vec(&actors).expect("serialize actors");
        let mut payload = Vec::new();
        for file in files {
            payload.extend_from_slice(&u32::try_from(file.len()).expect("fits").to_le_bytes());
            payload.extend_from_slice(&file);
        }
        mork_core::content::SharedContent::from_payload(&payload).expect("herding test shared content loads")
    })
}

/// Options of the herding test content, as `change` leaves it.
#[cfg(test)]
pub(crate) fn herding_test_options(change: impl FnOnce(&mut ServerConfig)) -> ServerOptions {
    use mork_core::content::ServerLocal;

    let folder = mork_test_support::content::compiled("test");
    let shared = herding_test_shared();
    let ServerLocal { server, ramp_cap, .. } =
        ServerLocal::load(&folder, shared).expect("the herding test content loads");
    let mut content = server.config();
    change(&mut content);
    options_of(shared, &content, ramp_cap)
}

/// Options of the test content, as `change` leaves it.
#[cfg(test)]
pub(crate) fn test_options(change: impl FnOnce(&mut ServerConfig)) -> ServerOptions {
    static BASE: std::sync::OnceLock<(ServerConfig, u8)> = std::sync::OnceLock::new();
    let shared = test_shared();
    let &(mut content, ramp_cap) = BASE.get_or_init(|| {
        use mork_core::content::ServerLocal;

        let folder = mork_test_support::content::compiled("test");
        let ServerLocal { server, ramp_cap, .. } = ServerLocal::load(&folder, shared).expect("the test content loads");
        (server.config(), ramp_cap)
    });
    change(&mut content);
    options_of(shared, &content, ramp_cap)
}

/// Options for `content`, a server config of the set whose shared content is `shared`, which was
/// held to `ramp_cap` when it was loaded.
#[cfg(any(test, feature = "test-hooks"))]
pub(crate) fn options_of(
    shared: &mork_core::content::SharedContent,
    content: &ServerConfig,
    ramp_cap: u8,
) -> ServerOptions {
    use mork_core::announcement::MorkAnnouncement;
    use mork_core::identity::BuildId;

    ServerOptions {
        listen: ([127, 0, 0, 1], 0).into(),
        content: *content,
        blocks: shared.table(),
        toughness: shared.toughness(),
        worldgen: shared.worldgen(),
        map: shared.map().map(Arc::new),
        plants: shared.plants().map(Arc::new),
        habitus_table: shared.actors().habitus_table(),
        sight_table: shared.actors().sight_table(),
        hunt_table: shared.actors().hunt_table(),
        wander_table: shared.actors().wander_table(),
        hearing_table: shared.actors().hearing_table(),
        herd_table: shared.actors().herd_table(),
        player_strike: shared.actors().player_strike(),
        game_time_at_start_ms: u64::from(shared.time().day().start_ms()),
        day: shared.time().day(),
        item_lights: shared.items().wielded_lights(),
        ramp_cap,
        stage_ticks: 0,
        spawn_kit: shared.items().spawn_kit(),
        link: None,
        stop_after_sessions: None,
        secret_seed: 0,
        announcement: MorkAnnouncement::of_this_build(shared, BuildId::UNSTAMPED),
        // The tests that read the log are the scenarios, against a whole server.
        log: |_| {},
    }
}

#[cfg(test)]
mod tests {
    use mork_core::content::{MobSpawnContent, ServerLocal};
    use mork_core::world::coords::CHUNK_EDGE_METRES;
    use mork_test_support::{CountingAllocator, thread_live_bytes};

    use mork_core::world::map::{Map, costliest};

    use super::test_options as options;
    use super::*;
    use crate::actors::PlacingRoom;
    use crate::squares::Table;
    use mork_core::world::store::TableSquares;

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
            &options.herd_table,
            &options.spawn_kit,
            payload_bytes,
            options.stage_ticks,
            options.new_ground(),
        )
    }

    #[test]
    fn room_for_stages_is_in_the_declared_bytes_and_the_block_follows_it() {
        let plain = options(|_| {});
        let staged = ServerOptions { stage_ticks: 100, ..plain.clone() };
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

    /// Every new ground has the squares' table, its slots and what the threads make them with, one whose map has no
    /// places too. Main's ground has none of it, nor the threads that would be started to make them,
    /// with a map at hand or without.
    #[test]
    fn new_ground_has_the_squares_parts_with_places_or_without_and_main_s_ground_none() {
        let payload = test_shared().payload().len();
        for actors in [8, 256] {
            let plain = options(|content| content.capacity.actors = actors);
            let map = || costliest::Content::PLAIN.map();
            let unused = ServerOptions { map: Some(Arc::new(map())), ..plain.clone() };
            let mut placed = unused.clone();
            placed.worldgen.faceted = 1;
            let unplaced = ServerOptions { map: Some(Arc::new(Map { places: None, ..map() })), ..placed.clone() };
            assert_eq!(declared_by(&unused, payload), declared_by(&plain, payload));
            assert_eq!(declared_by(&unplaced, payload), declared_by(&placed, payload));
            for options in [&plain, &unused] {
                assert_eq!(allocated(options, &[]), declared_by(options, payload), "actors {actors}");
            }
            // The squares' parts by themselves, so that a part that is wrong is named.
            let before = thread_live_bytes();
            let ground = placed.map.as_deref().expect("a map");
            let makers: squares::Makers = std::array::from_fn(|_| SquareMaker::new());
            let parts = (Squares::new(&plain.content, ground), Table::new(&plain.content), makers);
            let taken = usize::try_from(thread_live_bytes() - before).expect("making takes bytes");
            drop(parts);
            assert_eq!(
                taken,
                Squares::bytes(&plain.content, ground)
                    + Table::bytes(&plain.content)
                    + squares::MAKERS * SquareMaker::bytes()
            );
            // The room placements on new ground work in, set aside by the sim.
            let before = thread_live_bytes();
            let room = PlacingRoom::new(&plain.blocks);
            let taken = usize::try_from(thread_live_bytes() - before).expect("making takes bytes");
            drop(room);
            assert_eq!(taken, PlacingRoom::bytes());
            for (options, has) in [(&plain, false), (&unused, false), (&placed, true), (&unplaced, true)] {
                let block = Block::allocate(options, test_shared().payload(), &[]);
                assert_eq!((block.shared.square_table.is_some(), block.mapmakers.is_some()), (has, has));
            }
        }
    }

    /// The whole block of a server of the new ground, with everything its content turns on, so that a part that is
    /// left out of the count is seen whichever it is.
    #[test]
    fn a_new_ground_block_takes_exactly_the_bytes_it_declares() {
        let folder = mork_test_support::content::compiled("new-ground");
        let shared = mork_core::content::SharedContent::load(&folder).expect("the new ground's shared content loads");
        let ServerLocal { server, ramp_cap, .. } = ServerLocal::load(&folder, &shared).expect("its content loads");
        let mut content = server.config();
        content.world.sim_reach.horizontal_m = CHUNK_EDGE_METRES;
        content.world.sim_reach.vertical_m = CHUNK_EDGE_METRES;
        let options = options_of(&shared, &content, ramp_cap);
        let payload = shared.payload();
        let declared = declared_by(&options, payload.len());
        let block = Block::allocate(&options, payload, &[]);
        // Measured by what dropping it gives back: making new ground also logs a line, whose room stays taken.
        let before = thread_live_bytes();
        drop(block);
        let taken = usize::try_from(before - thread_live_bytes()).expect("dropping frees bytes");
        assert_eq!(taken, declared, "{} over", taken.wrapping_sub(declared).cast_signed());
    }

    /// The kit table is a row of `kit_slots` and a wielded slot for every character the block keeps.
    #[test]
    fn the_kits_slots_change_the_declared_bytes_by_a_byte_a_character_each_and_the_block_follows_them() {
        let plain = options(|_| {});
        // The test set's items with two more slots in a kit, whatever either set's game chooses.
        let more = 2;
        let mut items = test_shared().items().clone();
        items.kit_slots += more;
        let other = ServerOptions { spawn_kit: items.spawn_kit(), ..plain.clone() };
        let more = usize::from(more);
        let payload = test_shared().payload().len();
        let (plain_bytes, other_bytes) = (declared_by(&plain, payload), declared_by(&other, payload));
        assert_eq!(other_bytes - plain_bytes, more * plain.content.capacity.characters as usize);
        assert_eq!(allocated(&other, &[]), other_bytes);
    }

    #[test]
    fn herd_table_sizes_the_block_only_where_a_kind_herds() {
        use crate::sim::herds::Herd;

        // Where no kind has `herd` (test pack), changing `world.herds.max_herds` adds 0 bytes.
        let plain = options(|_| {});
        let more_unused = options(|content| content.world.herds.as_mut().expect("herds").max_herds += 10);
        let payload = test_shared().payload();
        assert_eq!(declared_by(&more_unused, payload.len()), declared_by(&plain, payload.len()));
        assert_eq!(allocated(&more_unused, &[]), declared_by(&plain, payload.len()));

        // Where a kind has `herd`, raising `max_herds` by 10 adds 10 lines to the block and 10 to the image.
        let herding = herding_test_options(|_| {});
        let herding_more = herding_test_options(|content| content.world.herds.as_mut().expect("herds").max_herds += 10);
        let h_payload = herding_test_shared().payload();
        let before_block = declared_by(&herding, h_payload.len());
        let after_block = declared_by(&herding_more, h_payload.len());
        assert_eq!(after_block - before_block, 10 * size_of::<Herd>());
        let before = thread_live_bytes();
        let block = Block::allocate(&herding_more, h_payload, &[]);
        let taken = usize::try_from(thread_live_bytes() - before).expect("allocated");
        drop(block);
        assert_eq!(taken, after_block);
        let full_before = crate::block_bytes(
            &herding.content,
            &herding.habitus_table,
            &herding.hunt_table,
            &herding.herd_table,
            &herding.spawn_kit,
            h_payload.len(),
            herding.stage_ticks,
            herding.new_ground(),
        );
        let full_after = crate::block_bytes(
            &herding_more.content,
            &herding_more.habitus_table,
            &herding_more.hunt_table,
            &herding_more.herd_table,
            &herding_more.spawn_kit,
            h_payload.len(),
            herding_more.stage_ticks,
            herding_more.new_ground(),
        );
        assert_eq!(full_after - full_before, 10 * 2 * size_of::<Herd>());
    }

    #[test]
    fn plant_removal_store_sizes_the_block_only_when_faceted() {
        use mork_core::world::plants::{PlantRemovalStore, SavedPlantRemoval};

        // Non-faceted world: changing `max_felled_columns` adds 0 bytes to block and image.
        let plain = options(|_| {});
        let more_felled = options(|content| content.world.max_felled_columns += 128);
        let payload = test_shared().payload();
        assert_eq!(declared_by(&more_felled, payload.len()), declared_by(&plain, payload.len()));
        assert_eq!(allocated(&more_felled, &[]), declared_by(&plain, payload.len()));
        assert_eq!(
            crate::block_bytes(
                &more_felled.content,
                &more_felled.habitus_table,
                &more_felled.hunt_table,
                &more_felled.herd_table,
                &more_felled.spawn_kit,
                payload.len(),
                more_felled.stage_ticks,
                None,
            ),
            crate::block_bytes(
                &plain.content,
                &plain.habitus_table,
                &plain.hunt_table,
                &plain.herd_table,
                &plain.spawn_kit,
                payload.len(),
                plain.stage_ticks,
                None,
            )
        );

        // When faceted, `block_bytes` includes `PlantRemovalStore`, its `Image` mirror, held-column
        // plant cache, `ReducedFaceted` plant ring and removal boxes, `TickEdits` plant edits (at
        // the faceted edit bound), and `PlantDamage`.
        let dig = plain.content.world.max_edited_chunks as usize;
        let fell = plain.content.world.max_felled_columns as usize;
        let plain_total = crate::block_bytes(
            &plain.content,
            &plain.habitus_table,
            &plain.hunt_table,
            &plain.herd_table,
            &plain.spawn_kit,
            payload.len(),
            plain.stage_ticks,
            None,
        );
        let ground = costliest::Content::PLAIN.map();
        let faceted_total = crate::block_bytes(
            &plain.content,
            &plain.habitus_table,
            &plain.hunt_table,
            &plain.herd_table,
            &plain.spawn_kit,
            payload.len(),
            plain.stage_ticks,
            Some(&ground),
        );
        let (removals, held_plants, reduced_extra, tick_edits_extra, plant_damage, placing_room, grounds) =
            Sim::faceted_extra_parts(&plain.content, &plain.hunt_table);
        assert_eq!(removals, PlantRemovalStore::bytes(dig, fell));
        assert!(held_plants > 0, "held-column plant cache is counted");
        assert!(reduced_extra > 0, "reduced plant ring, boxes, and faceted edit bound are counted");
        assert!(tick_edits_extra > 0, "plant edits and faceted edit bound are counted");
        assert!(plant_damage > 0, "plant damage table is counted");
        // The map's squares come with the new ground: the table, the slots and what the two threads make them with.
        let slots = crate::squares::slots_of(&plain.content);
        let squares = Squares::bytes(&plain.content, &ground)
            + Table::bytes(&plain.content)
            + TableSquares::bytes(slots)
            + 2 * SquareMaker::bytes();
        assert_eq!(
            faceted_total - plain_total,
            squares
                + removals
                + held_plants
                + reduced_extra
                + tick_edits_extra
                + plant_damage
                + placing_room
                + grounds
                + Loads::ground_bytes(plain.content.capacity.loads_in_flight as usize)
                + (dig + fell) * size_of::<SavedPlantRemoval>()
        );

        // Increasing players raises the faceted edit bound by `MAX_EDIT_VOXELS` per player, not 1.
        let more_players = options(|content| content.capacity.players += 1);
        let (_, _, reduced_more, tick_more, ..) =
            Sim::faceted_extra_parts(&more_players.content, &more_players.hunt_table);
        assert!(reduced_more > reduced_extra, "faceted Reduced edit bound scales with players");
        assert!(tick_more > tick_edits_extra, "faceted TickEdits edit bound scales with players");
    }
}
