//! The server: starts the sim thread and the generation pool on the block its content sizes, and
//! accepts sessions on the network runtime. The sim keeps the tick rate, the generation threads
//! build chunk answers, and the runtime's tasks only carry bytes between connections and lanes.

use crate::storage::{Cut, Room, Seeds, WorldFile};
use mork_core::content::SharedContent;
use std::fmt;
use std::io;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

#[cfg(feature = "test-hooks")]
use crate::desk::{TOPS_IN_A_ROW, Top};
use mork_core::announcement::MorkAnnouncement;
use mork_core::content::{
    HearingTable, HerdSeed, HerdTable, HuntTable, MobSpawn, MorkHabitus, MorkHabitusTable, ServerConfig, SightTable,
    SpawnKit, StrikeContent, ToughnessTable, WanderTable, WieldedLights,
};
use mork_core::movement::facets;
use mork_core::net::server::Listener;
use mork_core::net::trust::{Credential, Fingerprint};
use mork_core::net::{LinkConditions, LinkCounters};
use mork_core::world::block::{MorkBlockId, MorkBlockTable};
use mork_core::world::chunk::{Blocks, air};
use mork_core::world::codec::chunk_hash;
use mork_core::world::day::Day;
use mork_core::world::ground::{Room as SquareRoom, SquareMaker, SquareSlots, generate_map_chunk};
use mork_core::world::map::{Map, Square, square_of};
use mork_core::world::plants::PlantRules;
use mork_core::world::sky::ColumnState;
use mork_core::world::store::{ChunkState, EditError, EditEvent, generated_state};
use mork_core::world::voxel::{PLAYER_WORK, RampMode};
use mork_core::world::worldgen::MorkWorldgen;
use mork_core::world::{ChunkPos, ColumnPos, VoxelPos};
use tokio::runtime::{Builder, Runtime};
use tokio::time::{Instant, sleep_until};

use crate::actors::ActorHandle;
use crate::block::{Block, Shared};
use crate::desk::{DespawnMobError, EditAsked, PerceptionReply, SpawnMobError, SpawnedMob};
use crate::generation::{self, Workshop};
use crate::lane::Lane;
use crate::mobs::MobIdle;
use crate::session::serve_session;
use crate::sim::Sim;
use crate::squares;
use crate::stages::StageLog;
use crate::stats::{Carried, ServerStats};
use crate::threads;

/// How long a stopping server waits for its tasks.
const STOP_PATIENCE: Duration = Duration::from_secs(2);

#[derive(Clone, Debug)]
pub struct ServerOptions {
    pub listen: SocketAddr,
    pub content: ServerConfig,
    /// What each block is: the server keeps the heights sky light starts from, which a block's
    /// opacity decides, and judges builds and walking by which blocks are solid. It is the
    /// clients' blocks content, which both read alike.
    pub blocks: MorkBlockTable,
    /// Each block's toughness, which the hits of the kinds that bash are judged by; no client is told it.
    pub toughness: ToughnessTable,
    /// What the terrain is generated from, besides its seed.
    pub worldgen: MorkWorldgen,
    /// The resolved map from shared content, kept in an `Arc` so cloning `ServerOptions` into
    /// `Shared` allocates nothing. Required when `worldgen.is_faceted()` is true, and the server then
    /// makes its squares.
    pub map: Option<Arc<Map>>,
    /// The resolved plant rules from shared content, kept in an `Arc` alongside `map`. Inactive
    /// unless `worldgen.is_faceted()` is true.
    pub plants: Option<Arc<PlantRules>>,
    /// Each actor kind's habitus, by which its actors move and build, and the kind every player is;
    /// the clients that predict and aim for their own player share the player's.
    pub habitus_table: MorkHabitusTable,
    /// Each sighted actor kind's per-level squared sight ranges, field of view, and shared
    /// `seen_from_level`.
    pub sight_table: SightTable,
    /// Each hunting actor kind's hunt parameters.
    pub hunt_table: HuntTable,
    /// Each wandering actor kind's wander parameters.
    pub wander_table: WanderTable,
    /// What each actor kind hears and what the players' noises are.
    pub hearing_table: HearingTable,
    /// Each actor kind's herd parameters, where the kind takes part in herds.
    pub herd_table: HerdTable,
    /// What a player's bare-handed strike on a standing plant deals and how often it may land;
    /// `None` when the player's kind cannot strike plants.
    pub player_strike: Option<StrikeContent>,
    /// The game time at the sim's tick 0, in game milliseconds since the world began, which every
    /// welcome tells (`Message::Welcome`): the saved time, or the content's day start on creation.
    pub game_time_at_start_ms: u64,
    /// The day cycle from shared content, which perception reads for `SkyLevels` at each tick.
    pub day: Day,
    /// The carried light of each item number from shared content, which perception reads.
    pub item_lights: WieldedLights,
    /// The longest run a ramp is drawn with, which every welcome tells: the one the content was
    /// held to when it was loaded (`ServerLocal`).
    pub ramp_cap: u8,
    /// The ticks whose stages can be kept (`stages`), with the pursuits beside them: room made at start and in the
    /// block's bytes. 0, a released server's, keeps none and takes none.
    pub stage_ticks: u32,
    /// The kit a new character starts with, from the items content, whose slots size the kit table.
    pub spawn_kit: SpawnKit,
    /// Impairs what the server sends, for tests and playtests of a bad link.
    pub link: Option<LinkConditions>,
    /// Stops the server once this many sessions have ended.
    pub stop_after_sessions: Option<u64>,
    /// The world's private seed for loot, spawns and container contents. Supplied or drawn at
    /// creation and restored from the save; never shared with clients.
    pub secret_seed: u64,
    /// What the server tells every client that joins about its build and content; the world's
    /// palette is the one it names. The server's own is `MorkAnnouncement::of_this_build`; a test
    /// that plays a server of another protocol, worldgen or content changes it, and nothing else does. The actor
    /// slots it says are the content's `capacity.actors`, whatever this holds.
    pub announcement: MorkAnnouncement,
    /// Writes a line to the server's log, which tells the operator in detail why something
    /// happened that a player meets, such as a declined join (D-WKXBE4UQWRSC7MZS). The binary's
    /// prints to its output; a test's keeps the lines to read.
    pub log: fn(fmt::Arguments<'_>),
}

/// The bytes the server allocates at start for `content`, kits of `spawn_kit`'s slots and a shared
/// content's payload of `payload_bytes` and room for the stages of `stage_ticks` ticks, which the capacities, the
/// payload's length and that room alone decide. The network runtime's and the transport's heap, and the threads' stacks, are not in it.
#[allow(clippy::too_many_arguments)]
pub fn block_bytes(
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
    Block::bytes(content, habitus, hunt, herd, spawn_kit, payload_bytes, stage_ticks, new_ground)
        + Room::new(content, spawn_kit.slots(), herd.any(), has_plants).bytes()
}

pub struct Server {
    runtime: Runtime,
    shared: Arc<Shared>,
    link: Arc<LinkCounters>,
    address: SocketAddr,
    accepting: tokio::task::JoinHandle<()>,
    threads: Vec<JoinHandle<()>>,
    supervisor: JoinHandle<()>,
}

/// The state of the unedited chunk at `pos` of the new ground, its square made in a slot for this call alone:
/// only a test asks, and no client is answered from here.
fn generated_on_map(options: &ServerOptions, map: &Map, pos: ChunkPos) -> ChunkState {
    let slot = made_square(options, map, square_of(pos));
    ChunkState { version: 0, hash: chunk_hash(generated_blocks(options, map, &slot, pos).iter().copied()) }
}

/// The square `square` of the new ground, in a slot of its own.
fn made_square(options: &ServerOptions, map: &Map, square: Square) -> SquareSlots<'static> {
    let slot = SquareSlots::new(1, SquareRoom::of(map));
    slot.make(0, square, &mut SquareMaker::new(), map, options.content.world.terrain_seed);
    slot
}

/// The voxels of the unedited chunk at `pos`, made of its square in `slot` (`made_square`).
fn generated_blocks(options: &ServerOptions, map: &Map, slot: &SquareSlots<'_>, pos: ChunkPos) -> Box<Blocks> {
    let seed = options.content.world.terrain_seed;
    let mut blocks = air();
    slot.read(0, square_of(pos), |built| {
        let _ = generate_map_chunk(&options.worldgen, &options.blocks, map, built, seed, pos, &mut blocks);
    })
    .expect("the square was just made");
    blocks
}

impl ServerOptions {
    /// The map of the new ground, where the world is made on it: what the map's squares are made of.
    pub fn new_ground(&self) -> Option<&Map> {
        self.map.as_deref().filter(|_| self.worldgen.is_faceted())
    }

    /// The habitus of `kind` as a mob has it: any kind of the content that no player plays, whatever mechanisms it
    /// has. The one rule of what may be a mob, for every way one is placed.
    pub(crate) fn mob_habitus(&self, kind: u8) -> Result<&MorkHabitus, SpawnMobError> {
        let habitus = self.habitus_table.of(kind).ok_or(SpawnMobError::UnknownKind)?;
        if kind == self.habitus_table.player_kind() {
            return Err(SpawnMobError::PlayersKind);
        }
        Ok(habitus)
    }

    /// Why a world cannot be made with the mobs `spawns` place: more than the mobs' room holds, or one of a kind
    /// that cannot be a mob (`mob_habitus`), the first such spawn named by its place in the list.
    fn check_mob_spawns(&self, spawns: &[MobSpawn]) -> Result<(), String> {
        let room = self.content.capacity.mob_room();
        if spawns.len() > room {
            return Err(format!("mob spawns: {} exceeds the mobs' room ({room})", spawns.len()));
        }
        for (i, spawn) in spawns.iter().enumerate() {
            if let Err(why) = self.mob_habitus(spawn.kind) {
                let why = if why == SpawnMobError::PlayersKind { "is the players'" } else { "is not one of the kinds" };
                return Err(format!("mob spawn {i}: kind {} {why}", spawn.kind));
            }
        }
        Ok(())
    }

    /// Why a world cannot be made with `seeds`: `world.herds` absent where a kind herds, a seed of
    /// a kind without `herd`, or seed counts/placement passing the herd limits.
    fn check_herd_seeds(&self, seeds: &[HerdSeed]) -> Result<(), String> {
        if !self.herd_table.any() {
            if let Some(seed) = seeds.first() {
                return Err(format!("herd seed 0: kind {} has no herd entry", seed.kind));
            }
            return Ok(());
        }
        let Some(limits) = self.content.world.herds else {
            return Err("world.herds is required where an actor kind has herd".to_owned());
        };
        let mut total_herds: u64 = 0;
        let mut total_max_members: u64 = 0;
        for (i, seed) in seeds.iter().enumerate() {
            if self.herd_table.of(seed.kind).is_none() {
                return Err(format!("herd seed {i}: kind {} has no herd entry", seed.kind));
            }
            limits.validate_seed_shape(&format!("herd seed {i}"), seed.min_count, seed.max_count, seed.placement)?;
            let count = u64::from(seed.placement.herd_count());
            total_herds = total_herds.saturating_add(count);
            total_max_members = total_max_members.saturating_add(count.saturating_mul(u64::from(seed.max_count)));
        }
        limits.validate_seed_totals(total_herds, total_max_members)
    }
}

/// A world that already exists runs on the seeds and the clock it was saved with; the options'
/// seeds and day start are for creating one. A world just created is left as the options say.
pub(crate) fn restoring(file: &WorldFile, options: &mut ServerOptions, data: &Path) {
    if file.created {
        return;
    }
    (options.log)(format_args!("Restoring world in {}; seed overrides apply only to new worlds.", data.display()));
    options.content.world.terrain_seed = file.seeds().terrain;
    options.secret_seed = file.seeds().secret;
    options.game_time_at_start_ms = file.cut().game_ms;
}

/// Fails with the reason when a kind of `habitus`, the players' among them, may not walk on facets at
/// `tick_hz`, under the slope the sim lets a body walk.
fn check_walks_on_facets(habitus: &MorkHabitusTable, tick_hz: u32, walk: facets::Limit) -> Result<(), String> {
    (0..=u8::MAX).map_while(|kind| Some((kind, habitus.of(kind)?))).try_for_each(|(kind, habitus)| {
        facets::walks_on_facets(&format!("actor kind {kind}"), habitus, tick_hz, walk)
            .map(drop)
            .map_err(|why| format!("{why}, at walk_slope_sq {}", walk.squared_tangent()))
    })
}

impl Server {
    /// Starts the server, which proves to every client that it holds `key`, and sends a client that
    /// asks for its content the shared payload the block keeps. Open and validate the world in
    /// `data` before binding; only creation uses the supplied seeds, time and spawns. Refuse
    /// a palette, worldgen or habitus the code cannot run before starting anything.
    pub fn start(
        mut options: ServerOptions,
        content: &SharedContent,
        spawns: &[MobSpawn],
        herd_seeds: &[HerdSeed],
        key: &Credential,
        data: &Path,
    ) -> io::Result<Self> {
        let refused = |why: String| io::Error::new(io::ErrorKind::InvalidInput, why);
        options.blocks.validate().map_err(|why| refused(format!("blocks: {why}")))?;
        options.worldgen.validate_against_blocks(&options.blocks).map_err(|why| refused(format!("worldgen: {why}")))?;
        if options.worldgen.is_faceted() && options.map.is_none() {
            return Err(refused("worldgen: faceted is set without map".to_owned()));
        }
        let navigating = content.actors().kinds.iter().find(|(_, kind)| kind.navigation.is_some());
        if let Some((name, _)) = navigating.filter(|_| options.worldgen.is_faceted()) {
            return Err(refused(format!(
                "actor kind {name}: navigation is not supported with worldgen.faceted, as its graph plans over cubes \
                 and misses slopes"
            )));
        }
        options.habitus_table.validate_against_tick(options.content.tick_hz).map_err(refused)?;
        if options.worldgen.is_faceted() {
            let walk = options.worldgen.walk_limit().expect("the validated faceted worldgen names its walk slope");
            check_walks_on_facets(&options.habitus_table, options.content.tick_hz, walk).map_err(refused)?;
        }
        options.check_mob_spawns(spawns).map_err(refused)?;
        options.check_herd_seeds(herd_seeds).map_err(refused)?;
        if options.worldgen.is_faceted() {
            squares::check(&options.content).map_err(refused)?;
        }
        let capacity = Room::new(
            &options.content,
            options.spawn_kit.slots(),
            options.herd_table.any(),
            options.worldgen.is_faceted(),
        );
        let (mut file, store, plants) = WorldFile::open(data, content, capacity, || Seeds {
            terrain: options.content.world.terrain_seed,
            secret: options.secret_seed,
        })?;
        (options.log)(format_args!("checkpoint paths {} bytes in addition to the capacity block", file.path_bytes()));
        restoring(&file, &mut options, data);
        let Block { shared, mut sim, workshops, mapmakers } = Block::from_world(
            &options,
            content.payload(),
            spawns,
            herd_seeds,
            store,
            plants,
            (!file.created).then_some(&file.image),
        )?;
        if file.created {
            sim.capture(&mut file, 0, Cut { game_ms: options.game_time_at_start_ms, stopped_at: None });
            file.publish().map_err(|error| {
                io::Error::new(
                    error.kind(),
                    format!("Cannot initialise world in {}: {error}. Check storage and permissions.", data.display()),
                )
            })?;
        }
        Self::serve(Block { shared, sim, workshops, mapmakers }, file, key)
    }

    pub(crate) fn serve(block: Block, file: WorldFile, key: &Credential) -> io::Result<Self> {
        let Block { shared, sim, workshops, mapmakers } = block;
        let options = &shared.options;
        let runtime = Builder::new_multi_thread()
            .worker_threads(options.content.threads as usize)
            .thread_name(threads::NETWORK)
            .enable_all()
            .build()?;
        let listener = {
            let _entered = runtime.enter();
            Listener::bind(options.listen, key, options.link, &options.content)?
        };
        let (address, link) = (listener.local_addr(), listener.link_counters());
        let monitor = shared.clone();
        let supervisor = spawn(threads::SUPERVISOR, move || monitor.saves.supervise(&monitor))?;
        let mut running = Vec::with_capacity(3 + squares::MAKERS + workshops.len());
        if let Err(error) = start_threads(&shared, sim, file, (workshops, mapmakers), &mut running) {
            shared.stop();
            shared.saves.close();
            shared.saves.finish(|| {});
            let _ = supervisor.join();
            for thread in running {
                drop(thread.join());
            }
            return Err(error);
        }
        let accepting = runtime.spawn(accept_sessions(listener, shared.clone()));
        Ok(Self { runtime, shared, link, address, accepting, threads: running, supervisor })
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.address
    }

    pub fn stats(&self) -> ServerStats {
        snapshot(&self.shared, &self.link)
    }

    /// Keeps each tick's stages from the next on, dropping what was kept before, up to the options' `stage_ticks`
    /// of them (`stages`).
    ///
    /// # Panics
    ///
    /// On a server started with no room for stages.
    pub fn record_stages(&self) {
        assert!(
            self.shared.stats.record_stages(),
            "the server was started with no room for stages (`ServerOptions::stage_ticks`)"
        );
    }

    /// Ends the keeping of stages and gives a copy of what was kept since `record_stages`, the caller's to hold.
    pub fn take_stages(&self) -> Option<StageLog> {
        self.shared.stats.take_stages()
    }

    /// Connection places free at this instant, accounting for joins and session cleanup as well as play.
    pub fn free_connection_places(&self) -> usize {
        self.shared.connections.available_permits()
    }

    /// Counts ticks actually completed in `(after, through]`, excluding skipped periods. Returns
    /// `None` for a reversed interval or one outside the sim's recent history at the next tick.
    pub fn ticks_issued(&self, after: u64, through: u64) -> Option<u64> {
        self.shared.desk.ticks(after, through)
    }

    /// Sets a voxel in the world as a player's digging and placing do, at the sim's next tick, and
    /// tells the clients that hold its chunk. `Ok(None)` when the voxel already had that block and
    /// that mode.
    pub fn edit(&self, at: VoxelPos, block: MorkBlockId) -> Result<Option<EditEvent>, EditError> {
        self.set_voxel(at, block, PLAYER_WORK)
    }

    /// `edit`, with the voxel's ramp mode given.
    pub fn set_voxel(&self, at: VoxelPos, block: MorkBlockId, mode: RampMode) -> Result<Option<EditEvent>, EditError> {
        self.shared.desk.edit(at, block, mode)
    }

    /// `edit` without waiting for the tick that takes it, so that a caller has its next requests in before the reply
    /// to this one. It waits only for a place among `capacity.operator_requests`, which each edit asked holds until
    /// its reply is taken: callers that together hold more would wait for one another for ever.
    pub fn ask_edit(&self, at: VoxelPos, block: MorkBlockId) -> EditAsked<'_> {
        self.shared.desk.ask_edit(at, block, PLAYER_WORK)
    }

    /// The state the server holds a chunk in; an unedited chunk costs a generation.
    pub fn chunk_state(&self, pos: ChunkPos) -> ChunkState {
        self.shared.desk.edited_state(pos).unwrap_or_else(|| {
            let options = &self.shared.options;
            match options.new_ground() {
                Some(map) => generated_on_map(options, map, pos),
                None => generated_state(&options.worldgen, options.content.world.terrain_seed, pos),
            }
        })
    }

    /// The state the server holds a column's heights in: untouched while no edit has changed one.
    pub fn column_state(&self, column: ColumnPos) -> ColumnState {
        self.shared.desk.column_state(column)
    }

    /// The topmost solid voxel, from `from` down to `to`, of each of the `TOPS_IN_A_ROW` voxel columns from `[x, z]`
    /// on along x; `None` where there is none that high. Read by the sim at its next tick, and where it finds no map
    /// square of the new ground, finished on the caller's thread from the ground as generated, which no edit there
    /// can have changed while the square is away.
    #[cfg(feature = "test-hooks")]
    pub fn column_tops(&self, at: [i32; 2], from: i32, to: i32) -> [Option<i32>; TOPS_IN_A_ROW] {
        let tops = self.shared.desk.column_tops(at, from, to);
        // What the columns of a row share: the square last made and the chunk last generated of it.
        let mut made: Option<(Square, SquareSlots<'static>)> = None;
        let mut chunk: Option<(ChunkPos, Box<Blocks>)> = None;
        std::array::from_fn(|column| {
            let x = at[0] + i32::try_from(column).expect("a row's column");
            let mut top = tops[column];
            loop {
                let (mut y, edited) = match top {
                    Top::At(y) => return Some(y),
                    Top::None => return None,
                    Top::Unmade { from, edited } => (from, edited),
                };
                let options = &self.shared.options;
                let map = options.new_ground().expect("only new ground has squares to be away");
                while y >= edited.map_or(to, |edited| edited + 1) {
                    let v = VoxelPos::new(x, y, at[1]);
                    let pos = v.chunk();
                    if chunk.as_ref().is_none_or(|(held, _)| *held != pos) {
                        let square = square_of(pos);
                        if made.as_ref().is_none_or(|(held, _)| *held != square) {
                            made = Some((square, made_square(options, map, square)));
                        }
                        let (_, slot) = made.as_ref().expect("made above");
                        chunk = Some((pos, generated_blocks(options, map, slot, pos)));
                    }
                    let (_, blocks) = chunk.as_ref().expect("generated above");
                    if options.blocks.solid(blocks[v.index()].block()) {
                        return Some(y);
                    }
                    y -= 1;
                }
                // The edited chunk below is the sim's to read.
                top = self.shared.desk.column_tops(at, edited?, to)[column];
            }
        })
    }

    /// Spawns a mob of `kind` at column `(x, z)` facing `heading_deg`, at the sim's next tick.
    pub fn spawn_mob(&self, kind: u8, x: i32, z: i32, heading_deg: f32) -> Result<SpawnedMob, SpawnMobError> {
        self.shared.desk.spawn_mob(kind, x, z, heading_deg)
    }

    /// Removes the mob `handle` names, at the sim's next tick.
    pub fn despawn_mob(&self, handle: ActorHandle) -> Result<(), DespawnMobError> {
        self.shared.desk.despawn_mob(handle)
    }

    /// The handle of the actor in slot `id` that clients are told as `incarnation`, if it is there
    /// at the sim's next tick.
    pub fn occupant(&self, id: u16, incarnation: u8) -> Option<ActorHandle> {
        self.shared.desk.occupant(id, incarnation)
    }

    /// The ticks the mob `handle` names has not been stepped on, if it is there at the sim's next tick.
    pub fn mob_idle(&self, handle: ActorHandle) -> Option<MobIdle> {
        self.shared.desk.mob_idle(handle)
    }

    /// The damage hits have left on the blocks from `low` to `high`, both among them, at the sim's next tick.
    pub fn damage_within(&self, low: VoxelPos, high: VoxelPos) -> u64 {
        self.shared.desk.damage_within(low, high)
    }

    /// The payload bytes of the datagrams queued to each seated player's seat since the server started, by what they
    /// carry, without the envelope `ServerStats::datagram_bytes` charges each.
    pub fn datagram_bytes_by_player(&self) -> Vec<(Fingerprint, [u64; Carried::ALL.len()])> {
        self.shared.lanes.iter().filter_map(Lane::carried).collect()
    }

    /// Reads the last completed tick's perception verdict for `(mob, target)`, at the sim's next tick.
    pub fn perception(&self, mob: ActorHandle, target: ActorHandle) -> PerceptionReply {
        self.shared.desk.perception(mob, target)
    }

    /// Makes Ctrl-C stop the server.
    pub fn stop_on_ctrl_c(&self) {
        let shared = self.shared.clone();
        self.runtime.spawn(async move {
            if tokio::signal::ctrl_c().await.is_ok() {
                shared.stop();
            }
        });
    }

    /// Blocks until the server has been asked to stop, or has served all the sessions it was told to.
    pub fn wait(&self) {
        self.runtime.block_on(self.shared.stopped());
    }

    /// The standalone server's shutdown: report the final counters only on a clean stop.
    pub fn stop_and_report(self) -> std::process::ExitCode {
        match self.stop_with_report(|error| eprintln!("mork-server: {error}")) {
            Ok(stats) => {
                println!("{stats}");
                std::process::ExitCode::SUCCESS
            }
            Err(_) => std::process::ExitCode::FAILURE,
        }
    }

    /// Stops accepting, ends the open sessions and the threads, and returns the final counters.
    pub fn stop(self) -> io::Result<ServerStats> {
        self.stop_with_report(|_| {})
    }

    fn stop_with_report(self, report: impl FnOnce(&str)) -> io::Result<ServerStats> {
        const FAILURE: &str =
            "World checkpoint failed or timed out. Check storage before restarting from the last complete save.";
        let Self { runtime, shared, link, accepting, threads, supervisor, .. } = self;
        shared.stop();
        if !shared.saves.drained() {
            (shared.options.log)(format_args!(
                "Checkpoint failed or expired; last confirmed game time {} ms. Play stopped. Check storage before restarting.",
                shared.stats.confirmed_game_ms()
            ));
        }
        // A task that panicked has already aborted the process; there is nothing to report here.
        let _ = runtime.block_on(accepting);
        for thread in threads {
            let _ = thread.join();
        }
        let stats = snapshot(&shared, &link);
        runtime.shutdown_timeout(STOP_PATIENCE);
        let success = shared.saves.finish(|| report(FAILURE));
        let _ = supervisor.join();
        if !success {
            return Err(io::Error::other(FAILURE));
        }
        Ok(stats)
    }
}

fn snapshot(shared: &Shared, link: &LinkCounters) -> ServerStats {
    let seated = shared.lanes.iter().filter_map(Lane::traffic).collect();
    shared.stats.snapshot(link.snapshot(), seated)
}

/// Starts each worker with the parts of the block it owns.
fn start_threads(
    shared: &Arc<Shared>,
    sim: Sim,
    mut file: WorldFile,
    (workshops, mapmakers): (Vec<Workshop>, Option<squares::Makers>),
    running: &mut Vec<JoinHandle<()>>,
) -> io::Result<()> {
    let reporter = shared.clone();
    let path = file.take_log_path();
    running.push(spawn(threads::SAVE_LOG, move || reporter.saves.diagnostics(&reporter, &path))?);
    let writer = shared.clone();
    running.push(spawn(threads::WRITER, move || writer.saves.write(&writer))?);
    for (at, workshop) in workshops.into_iter().enumerate() {
        let shared = shared.clone();
        running.push(spawn(&format!("{}-{at}", threads::GENERATION), move || generation::work(&shared, workshop))?);
    }
    if let Some(mapmakers) = mapmakers {
        squares::start(shared, mapmakers, running)?;
    }
    let sim_shared = shared.clone();
    running.push(spawn(threads::SIM, move || sim.run(&sim_shared, file))?);
    Ok(())
}

fn spawn(name: &str, body: impl FnOnce() + Send + 'static) -> io::Result<JoinHandle<()>> {
    thread::Builder::new().name(name.to_owned()).spawn(body)
}

/// Refuse once every connection place is taken, before starting a handshake. Below that a join can
/// still wait for the narrower join gate. Quinn drains closed connections separately from these serving tasks.
async fn accept_sessions(listener: Listener, shared: Arc<Shared>) {
    let mut reported_full = false;
    loop {
        let pending = tokio::select! {
            pending = listener.accept() => match pending {
                Some(pending) => pending,
                None => break,
            },
            () = shared.stopped() => break,
        };
        let Some(active) = Active::take(&shared) else {
            pending.refuse();
            // No authenticated key yet. Log the cause once per full spell, not per attempt.
            if !reported_full {
                let capacity = &shared.options.content.capacity;
                (shared.options.log)(format_args!(
                    "connection refused: every connection place is taken: capacity.players is {}, capacity.joins_in_flight is {}",
                    capacity.players, capacity.joins_in_flight
                ));
                reported_full = true;
            }
            continue;
        };
        reported_full = false;
        // Only a task with a connection place may wait for the join gate. The listener
        // must stay free to refuse the next attempt even when the last place is waiting.
        tokio::spawn(async move {
            if let Some(in_flight) = active.begin_join().await {
                serve_session(pending, active, in_flight).await;
            }
        });
    }
    listener.close().await;
}

pub(crate) struct Active {
    shared: Arc<Shared>,
    pub(crate) hello_by: Instant,
}

impl Active {
    fn take(shared: &Arc<Shared>) -> Option<Self> {
        let patience_ms = shared.options.content.content_patience_ms;
        let hello_by = Instant::now() + Duration::from_millis(u64::from(patience_ms));
        shared.connections.try_acquire().ok()?.forget();
        Some(Self { shared: shared.clone(), hello_by })
    }

    async fn begin_join(&self) -> Option<InFlight> {
        let shared = &self.shared;
        tokio::select! {
            // Do not start a handshake if a place opens as the patience runs out.
            biased;
            () = shared.stopped() => return None,
            () = sleep_until(self.hello_by) => return None,
            place = shared.in_flight.acquire() => place.expect("the semaphore is never closed").forget(),
        }
        Some(InFlight(shared.clone()))
    }
}

impl Drop for Active {
    fn drop(&mut self) {
        self.shared.connections.add_permits(1);
    }
}

/// A connection's place among the joins in flight (`capacity.joins_in_flight`), given back when
/// dropped: once its join is admitted, declined or given up, or the session ends before.
pub(crate) struct InFlight(pub(crate) Arc<Shared>);

impl Drop for InFlight {
    fn drop(&mut self) {
        self.0.in_flight.add_permits(1);
    }
}

#[cfg(test)]
mod tests {
    use mork_core::world::block::MORK_BLOCK_KINDS;
    use mork_core::world::worldgen::MORK_MAX_WALLS;

    use super::*;
    use crate::block::test_options;

    #[test]
    fn connection_places_are_the_seats_and_the_joins_in_flight() {
        let options = test_options(|content| {
            content.capacity.players = 3;
            content.capacity.joins_in_flight = 2;
        });
        let shared = Block::allocate(&options, &[], &[]).shared;
        let mut taken: Vec<Active> = (0..5).map(|_| Active::take(&shared).expect("a place")).collect();
        assert!(Active::take(&shared).is_none());
        taken.pop();
        let again = Active::take(&shared);
        assert!(again.is_some());
        assert!(Active::take(&shared).is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn queued_connections_give_back_their_places_on_their_arrival_deadline() {
        let options = test_options(|content| {
            content.capacity.players = 3;
            content.capacity.joins_in_flight = 1;
        });
        let shared = Block::allocate(&options, &[], &[]).shared;
        let first = Active::take(&shared).expect("first connection");
        let _joining = first.begin_join().await.expect("holds the only join place");
        let patience = Duration::from_millis(options.content.content_patience_ms.into());
        let queued_places = options.content.capacity.connections() as usize - 1;
        let queued: Vec<Active> =
            (0..queued_places).map(|_| Active::take(&shared).expect("queued connection")).collect();
        assert_eq!(shared.connections.available_permits(), 0);
        // Delay the tasks' first poll. Starting a fresh patience there would miss the deadline.
        tokio::time::advance(patience / 2).await;
        let mut waiting = tokio::task::JoinSet::new();
        for active in queued {
            waiting.spawn(async move { active.begin_join().await.is_none() });
        }
        // wall: guard
        let gave_up = tokio::time::timeout(patience, waiting.join_all()).await.expect("the gate need not open");
        assert!(gave_up.into_iter().all(|gave_up| gave_up));
        let released = Instant::now(); // wall: synthetic
        assert!((first.hello_by..first.hello_by + patience / 2).contains(&released));
        assert_eq!(shared.connections.available_permits(), queued_places);
    }

    /// Why `options` and `spawns` do not start a server, which they must not.
    fn start_error(options: &ServerOptions, spawns: &[MobSpawn]) -> String {
        let folder = mork_test_support::Scratch::new("invalid-options");
        let error = Server::start(
            options.clone(),
            crate::block::test_shared(),
            spawns,
            &[],
            &Credential::generate(),
            folder.path(),
        )
        .err()
        .expect("the options are refused");
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        error.to_string()
    }

    #[test]
    fn options_the_content_s_own_checks_refuse_start_nothing() {
        let mut palette = test_options(|_| {});
        palette.blocks.kinds = 0;
        assert_eq!(start_error(&palette, &[]), format!("blocks: kinds 0 is outside 1..={MORK_BLOCK_KINDS}"));
        let mut worldgen = test_options(|_| {});
        worldgen.worldgen.wall_kinds = 0;
        assert_eq!(start_error(&worldgen, &[]), format!("worldgen: wall_kinds 0 is outside 1..={MORK_MAX_WALLS}"));
        let slow = test_options(|content| content.tick_hz = 1);
        assert!(start_error(&slow, &[]).contains("actor kind"));
    }

    #[test]
    fn a_kind_with_navigation_is_refused_by_name_on_faceted_ground() {
        let folder = mork_test_support::content::compiled("new-ground");
        let new_ground = SharedContent::load(&folder).expect("new-ground loads");
        let mut options = test_options(|_| {});
        options.worldgen.faceted = 1;
        options.map = Some(std::sync::Arc::new(new_ground.map().expect("a map")));
        assert_eq!(
            start_error(&options, &[]),
            "actor kind mork.test:deaf_navigator: navigation is not supported with worldgen.faceted, as its graph \
             plans over cubes and misses slopes"
        );
    }

    /// A body a tick's bound takes at 8 Hz and whose step no facet cells hold: its walk's two legs are 14.5 m.
    #[test]
    fn a_kind_that_cannot_walk_on_facets_is_refused_by_number_on_faceted_ground() {
        let folder = mork_test_support::content::compiled("new-ground");
        let new_ground = SharedContent::load(&folder).expect("new-ground loads");
        let local = mork_core::content::ServerLocal::load(&folder, &new_ground).expect("new-ground's server");
        let mut config = local.server.config();
        // 8 Hz, and the patience that the squares of a start at that rate take.
        (config.tick_hz, config.join_patience_ms) = (8, 30_000);
        let actors = new_ground.actors();
        for key in ["mork.bestiary:zombie_1", actors.player.as_str()] {
            let mut actors = actors.clone();
            // The set's own fall is too fast to walk on facets at 8 Hz.
            actors.kinds.values_mut().for_each(|kind| kind.habitus.terminal_speed = 10.0);
            let habitus = &mut actors.kinds.get_mut(key).expect("a kind").habitus;
            (habitus.walk_speed, habitus.radius, habitus.height) = (58.0, 0.2, 0.45);
            (habitus.eye_height, habitus.step_height) = (0.4, 0.0);
            assert_eq!(habitus.validate(), Ok(()), "content takes it");
            let mut options = crate::block::options_of(&new_ground, &config, local.ramp_cap);
            assert!(options.worldgen.is_faceted());
            options.habitus_table = actors.habitus_table();
            assert_eq!(options.habitus_table.validate_against_tick(8), Ok(()), "a tick's bound takes it");
            let folder = mork_test_support::Scratch::new("kind-off-facets");
            let error = Server::start(options, &new_ground, &[], &[], &Credential::generate(), folder.path())
                .err()
                .expect("the kind is refused");
            let number = actors.kind_number(key).expect("a kind");
            let says = format!("actor kind {number}: its step reaches more than the 64 cells it may gather");
            assert!(error.to_string().starts_with(&says), "{key}: {error}");
        }
    }

    /// The steeper the set lets ground be walked up, the farther a step climbs, until no facet cells hold it.
    #[test]
    fn a_kind_is_held_to_walk_the_slope_the_world_names() {
        let folder = mork_test_support::content::compiled("new-ground");
        let new_ground = SharedContent::load(&folder).expect("new-ground loads");
        let local = mork_core::content::ServerLocal::load(&folder, &new_ground).expect("new-ground's server");
        let mut options = crate::block::options_of(&new_ground, &local.server.config(), local.ramp_cap);
        // A broad, quick zombie, which a set of 50 degrees lets walk.
        let mut actors = new_ground.actors().clone();
        let habitus = &mut actors.kinds.get_mut("mork.bestiary:zombie_1").expect("new-ground has zombie_1").habitus;
        (habitus.radius, habitus.step_height, habitus.walk_speed) = (0.75, 0.4, 9.2);
        (habitus.terminal_speed, habitus.jump_speed) = (4.0, 0.0);
        options.habitus_table = actors.habitus_table();
        let fifty = mork_core::movement::facets::Limit::FIFTY_DEGREES;
        assert_eq!(check_walks_on_facets(&options.habitus_table, options.content.tick_hz, fifty), Ok(()));
        options.worldgen.walk_slope_sq = mork_core::movement::facets::Limit::MOST_SQUARED_TANGENT;
        let folder = mork_test_support::Scratch::new("too-steep-to-walk");
        let error = Server::start(options, &new_ground, &[], &[], &Credential::generate(), folder.path())
            .err()
            .expect("the kinds are refused");
        let says = error.to_string();
        assert!(says.starts_with("actor kind ") && says.ends_with(", at walk_slope_sq 275497"), "{says}");
    }

    #[test]
    fn a_world_s_content_places_a_mob_of_any_kind_no_player_plays() {
        let options = test_options(|_| {});
        let actors = crate::block::test_shared().actors();
        let (x, z) = (options.content.players.spawn_x, options.content.players.spawn_z);
        let spawn = |kind: u8| MobSpawn { kind, x, z, heading_deg: 0.0 };
        // A kind with no mechanism at all.
        let passive = spawn(actors.kind_number("mork.test:crawler").expect("a test kind"));
        assert_eq!(options.check_mob_spawns(&[passive]), Ok(()));
        let player = actors.player_kind();
        let players = format!("mob spawn 1: kind {player} is the players'");
        assert_eq!(options.check_mob_spawns(&[passive, spawn(player)]), Err(players));
        let unknown = "mob spawn 0: kind 255 is not one of the kinds".to_owned();
        assert_eq!(options.check_mob_spawns(&[spawn(u8::MAX)]), Err(unknown));
        let room = options.content.capacity.mob_room();
        let crowd = vec![passive; room + 1];
        let full = format!("mob spawns: {} exceeds the mobs' room ({room})", room + 1);
        assert_eq!(options.check_mob_spawns(&crowd), Err(full));
        // The start refuses what the check refuses.
        assert_eq!(start_error(&options, &[spawn(player)]), format!("mob spawn 0: kind {player} is the players'"));
    }

    #[test]
    fn herd_seeds_and_missing_world_herds_are_refused_before_starting() {
        use crate::block::{herding_test_options, herding_test_shared};
        use mork_core::content::{HerdSeedArea, HerdSeedPlace, HerdSeedPlacement};

        let shared = herding_test_shared();
        let hunter = shared.actors().kind_number("mork.test:hunter").expect("hunter");
        let crawler = shared.actors().kind_number("mork.test:crawler").expect("crawler");
        let mut options = herding_test_options(|content| {
            let herds = content.world.herds.as_mut().expect("herds");
            herds.max_herds = 2;
            herds.max_members = 10;
            herds.max_per_herd = 6;
        });
        let place = HerdSeedPlacement::Place(HerdSeedPlace { x_m: 10, z_m: 20 });
        let good = HerdSeed { kind: hunter, min_count: 1, max_count: 5, placement: place };
        assert_eq!(options.check_herd_seeds(&[good, good]), Ok(()));

        // Seed of a kind without `herd`.
        let non_herd = HerdSeed { kind: crawler, min_count: 1, max_count: 2, placement: place };
        assert!(options.check_herd_seeds(&[non_herd]).unwrap_err().contains("has no herd entry"));

        // Seed exceeding max_per_herd, per-seed area count, total max_herds, and total max_members.
        let too_big = HerdSeed { kind: hunter, min_count: 1, max_count: 7, placement: place };
        assert!(options.check_herd_seeds(&[too_big]).unwrap_err().contains("max_per_herd"));
        let too_many_in_one_seed = HerdSeed {
            kind: hunter,
            min_count: 1,
            max_count: 1,
            placement: HerdSeedPlacement::Area(HerdSeedArea { count: 3, area_side_m: 100, clear_radius_m: 10 }),
        };
        assert!(options.check_herd_seeds(&[too_many_in_one_seed]).unwrap_err().contains("placement.area.count"));
        assert!(options.check_herd_seeds(&[good, good, good]).unwrap_err().contains("max_herds"));
        let too_many_members = HerdSeed { kind: hunter, min_count: 6, max_count: 6, placement: place };
        assert!(options.check_herd_seeds(&[too_many_members, too_many_members]).unwrap_err().contains("max_members"));

        // Server::start refuses invalid herd seeds before binding.
        let folder = mork_test_support::Scratch::new("invalid-herds");
        let seed_err = Server::start(options.clone(), shared, &[], &[non_herd], &Credential::generate(), folder.path())
            .err()
            .expect("invalid seed refused");
        assert_eq!(seed_err.kind(), io::ErrorKind::InvalidInput);
        assert!(seed_err.to_string().contains("has no herd entry"), "{seed_err}");

        // Missing world.herds when a kind herds is refused before bind in Server::start.
        options.content.world.herds = None;
        let error =
            Server::start(options, shared, &[], &[], &Credential::generate(), folder.path()).err().expect("refused");
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        assert!(error.to_string().contains("world.herds is required"), "{error}");
    }
}
