//! The values the client and the server run on, read from content so a mod or a test changes them
//! without a code edit. Code owns what a value may be at most; content owns what it is. Both
//! sides load through the core, so one validation stands for them, and a server running inside
//! the client (single-player) reads the same files.

use std::collections::BTreeMap;
use std::path::Path;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};

use crate::actors::position::{MAX_MOVE_METRES, MorkPosition};
use crate::announcement::{MORK_MAX_PACKS, MORK_PACK_NAME_BYTES};
use crate::identity::{Identified, IdentityHasher};
use crate::protocol::{JoinRefusal, MAX_DIGESTS};
use crate::replica::MorkViewShape;
use crate::session::{MAX_MESH_PAGES, MorkSessionSpec};
use crate::world::ChunkPos;
use crate::world::block::{BlockId, MorkBlockLight, MorkBlockTable, NAMES, placeable};
use crate::world::coords::{CHUNK_EDGE_METRES, VOXEL_METRES};
use crate::world::light::MAX_LIGHT;
use crate::world::mesh::COARSE_LEVELS;

/// A tick's digests fit one datagram.
#[allow(clippy::cast_possible_truncation)] // at most 255, asserted in protocol.rs
const MAX_DIGESTS_PER_TICK: u32 = MAX_DIGESTS as u32;

/// The fastest tick the tick loop's timer can keep: its resolution is a millisecond.
pub const MAX_TICK_HZ: u32 = 1000;

/// More threads than a machine has cores only costs; this is the most a runtime is ever given.
pub const MAX_THREADS: u32 = 64;

/// The core's workers: past this a single queue stops serving them better (B-JYU2O6CFKXEM5CLF).
pub const MAX_WORKER_THREADS: u32 = 8;

/// A live client acknowledges every tick, and the slowest tick the content allows is a second
/// apart, so a shorter limit could end a session that is alive. Two periods leave room for one
/// ack to be lost.
pub const MIN_IDLE_TIMEOUT_MS: u32 = 2000;

/// A session silent for longer than this is as good as lost, so a longer limit only keeps a dead
/// player's slot: ten minutes is already generous.
pub const MAX_IDLE_TIMEOUT_MS: u32 = 600_000;

/// A join waits for the sim's next tick, and the slowest tick the content allows is a second
/// apart, so a shorter patience could give up a join the sim was about to take.
pub const MIN_JOIN_PATIENCE_MS: u32 = 1000;

/// A join waiting longer than this holds its gate and its client past any use: a player has long
/// since given up on it.
pub const MAX_JOIN_PATIENCE_MS: u32 = 60_000;

/// A day of play: a longer threshold would let a stranger replace a player who has made the
/// server their own.
pub const MAX_KEEP_CHARACTER_AFTER_S: u32 = 86_400;
/// The largest window edge, in pixels, that a graphics API takes.
pub const MAX_WINDOW_EDGE: u32 = 16384;

#[derive(Debug)]
pub enum ContentError {
    Unreadable(String),
    Invalid(String),
}

impl std::fmt::Display for ContentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreadable(why) | Self::Invalid(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for ContentError {}

/// Whether a peer must hold the same content file: `PeerShared` or `Local`. Every content type
/// names one, so a new file cannot be added without deciding whether it takes part in the
/// handshake's identities (`identity::Identified` is only for `PeerShared`).
pub trait Scope {}

/// Content the server and its clients must agree on, because a world depends on it.
pub enum PeerShared {}

/// Content that belongs to the machine or the process that reads it: how many threads to run, how
/// long to wait, what words to show. Peers differ in it without disagreeing about the world.
pub enum Local {}

impl Scope for PeerShared {}
impl Scope for Local {}

/// A content file: its name in the content folder, and what makes its values possible. Unknown
/// fields are errors, so a misspelt value is never a silent default.
pub trait Content: DeserializeOwned {
    const FILE: &'static str;
    type Scope: Scope;

    /// Fails with the reason when a value is outside what the code can run.
    fn validate(&self) -> Result<(), String>;

    fn parse(text: &str) -> Result<Self, String> {
        let content: Self = serde_json::from_str(text).map_err(|error| error.to_string())?;
        content.validate()?;
        Ok(content)
    }

    fn load(folder: &Path) -> Result<Self, ContentError> {
        let path = folder.join(Self::FILE);
        let text = std::fs::read_to_string(&path)
            .map_err(|error| ContentError::Unreadable(format!("{}: {error}", path.display())))?;
        Self::parse(&text).map_err(|error| ContentError::Invalid(format!("{}: {error}", path.display())))
    }
}

fn between(name: &str, value: u32, least: u32, most: u32) -> Result<(), String> {
    if (least..=most).contains(&value) { Ok(()) } else { Err(format!("{name} {value} is outside {least}..={most}")) }
}

fn within(name: &str, value: u32, most: u32) -> Result<(), String> {
    between(name, value, 1, most)
}

/// How many chunks each way from its own an actor's step reads: its box and the step it takes are
/// less than a chunk, which `MovementContent::check_for_tick` holds the content to.
pub const STEP_REACH_CHUNKS: i32 = 1;

/// The most chunks a store pools: each is a whole chunk, so this bounds the server's memory.
pub const MAX_EDITED_CHUNKS: u32 = 1 << 16;

/// The most chunks one client may follow; it bounds that client's subscription list.
pub const MAX_SUBSCRIPTIONS: u32 = 1 << 16;

/// The farthest a view may reach: the world is this many metres tall (D-IBHNQ4KHH6FS5FEP).
pub const MAX_VIEW_METRES: u32 = 1024;

/// The fewest datagrams an outbox must hold: a tick sends its tick, its actors and its digests, and
/// an edit another.
pub const MIN_OUTBOX: u32 = 4;

/// The most actors a server's table holds; a slot's number is sixteen bits on the wire.
pub const MAX_SERVER_ACTORS: u32 = 1 << 14;

/// The most chunks the sim holds resident for all its players together: each is a whole chunk.
pub const MAX_RESIDENT_CHUNKS: u32 = 1 << 14;

/// The longest an input may be stamped ahead of the tick it reaches the sim at, in ticks.
pub const MAX_INPUT_LEAD_TICKS: u32 = 256;

/// How far from the origin a spawn may be, in voxels: well inside the world's horizontal span.
pub const MAX_SPAWN_VOXELS: i32 = 1 << 20;

/// The threads that generate chunks for clients, apart from the tick loop and the network: past
/// the cores of any machine they only cost.
pub const MAX_GENERATION_THREADS: u32 = 64;

/// The fastest chunk streaming the content may name, in kilobits a second: a gigabit.
pub const MAX_STREAM_KBIT_PER_S: u32 = 1_000_000;

/// The most slots a session block holds, resident and spare together: room for the view a frame
/// is budgeted for (D-CBCY4M2MH23FPM7A), 128 m by 48 m each way, which is 14157 chunks. The
/// workers' queues are sized by it whatever the view, so it is no larger than that view needs.
pub const MAX_SLOTS: u32 = 1 << 14;

/// The most players a server holds places for: each has its queues, answer slots and
/// subscriptions in the server's block, so this bounds that block.
pub const MAX_PLAYERS: u32 = 64;

/// The most characters a server keeps: the table is searched whole at every join, so it stays
/// small enough for that to cost the sim nothing worth measuring.
pub const MAX_CHARACTERS: u32 = 1 << 12;

/// The deepest any one queue of the server's may be, for the same reason.
pub const MAX_QUEUE_DEPTH: u32 = 1 << 12;

/// The most answers one client may have in flight: each holds a chunk and its encoding.
pub const MAX_ANSWERS_IN_FLIGHT: u32 = 256;

/// The most chunks the sim may have on their way to its pool at once: its own limit, the same
/// order as the answers a client may have, since both are built by the generation threads.
pub const MAX_LOADS_IN_FLIGHT: u32 = 256;

/// The most ticks a held input may stand in for a client that has gone quiet: no longer than
/// `MAX_INPUT_LEAD_TICKS`, the window the inputs it was sent in were stamped within.
pub const MAX_STALE_AFTER_TICKS: u32 = MAX_INPUT_LEAD_TICKS;

/// The most ticks a chunk may take to become visible to the sim once it is sent to be generated:
/// about a second, past which a player would walk a long way on ground that is not there yet.
pub const MAX_LOAD_TICKS: u32 = 32;

/// The most actors a client draws at once. The actor budget is set for a horde of 300
/// (D-CBCY4M2MH23FPM7A); this leaves content room to try far past it.
pub const MAX_DRAWN_ACTORS: u32 = 4096;

/// The most actor kinds the content block holds: every kind is a draw call a frame.
pub const MAX_ACTOR_KINDS: usize = 64;

/// `actors.json`: the actor kinds the client can draw, by their names in one skelly-assets pack.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ActorsContent {
    /// The unpacked pack the kinds' files are read from.
    pub pack: String,
    /// The kinds, in the order their numbers name them.
    pub kinds: Vec<String>,
    /// The kind every player is drawn as, one of `kinds` (D-PEN2IMC2LDAPWBO2: a player is an actor
    /// like any other, so it has a kind like any other).
    pub player: String,
}

impl ActorsContent {
    /// The number of the player's kind among `kinds`.
    pub fn player_kind(&self) -> u8 {
        let at = self.kinds.iter().position(|kind| *kind == self.player).expect("validation found it among the kinds");
        u8::try_from(at).expect("a kind number is below MAX_ACTOR_KINDS")
    }
}

/// A name that is one path component: a content value never reaches outside the asset folder.
fn file_name(what: &str, name: &str) -> Result<(), String> {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.');
    if !name.is_empty() && name.chars().all(plain) && !name.starts_with('.') {
        Ok(())
    } else {
        Err(format!("{what} {name:?} is not a plain file name"))
    }
}

impl Content for ActorsContent {
    const FILE: &'static str = "actors.json";
    type Scope = PeerShared;

    fn validate(&self) -> Result<(), String> {
        file_name("pack", &self.pack)?;
        if !(1..=MAX_ACTOR_KINDS).contains(&self.kinds.len()) {
            return Err(format!("{} kinds is outside 1..={MAX_ACTOR_KINDS}", self.kinds.len()));
        }
        self.kinds.iter().try_for_each(|kind| file_name("kind", kind))?;
        if self.kinds.contains(&self.player) {
            Ok(())
        } else {
            Err(format!("player {:?} is not one of the kinds", self.player))
        }
    }
}

impl Identified for ActorsContent {
    fn feed_structural(&self, into: &mut IdentityHasher) {
        let Self { pack, kinds, player: _ } = self;
        // A kind is told by its number, so the order is part of what a world means; the pack's name
        // stands in for its contents as the assets' do.
        into.text(pack);
        into.texts(kinds.iter().map(String::as_str));
    }

    fn feed_tunable(&self, into: &mut IdentityHasher) {
        let Self { pack: _, kinds: _, player } = self;
        into.text(player);
    }
}

/// The fastest any actor may move, in metres a second: past it a tick's step could leave the
/// chunks held around the actor.
pub const MAX_SPEED_METRES: f32 = 64.0;

/// The tallest and widest an actor's box may be, in metres: it must stay inside the chunks held
/// around it however it stands.
pub const MAX_BODY_METRES: f32 = 4.0;

/// The farthest above its feet an actor may reach, its eyes' height and its reach together, in
/// metres. Its line of sight reads only voxels it enters within its reach, so each holds a point
/// within this of its feet and lies in the chunks a step holds around its own, however it stands in
/// its own, which is where the sim reads what is there.
#[allow(clippy::cast_precision_loss)] // 1 and 8
pub const MAX_REACH_METRES: f32 = STEP_REACH_CHUNKS as f32 * CHUNK_EDGE_METRES as f32;

/// `movement.json`: how an actor walks. `PeerShared`, because the client steps its own player with
/// the same function the server does, to predict it, and a client whose values differed would
/// predict a world the server does not make. Every value is tunable and none is structural.
/// Plain data, so that the client hands the core the values its settings were loaded with.
#[repr(C)]
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MovementContent {
    /// Top speed on foot, in metres a second.
    pub walk_speed: f32,
    /// How fast the speed on the ground approaches the wanted one, in metres a second each second.
    pub ground_acceleration: f32,
    /// The same in the air, which is what a player steers a jump with.
    pub air_acceleration: f32,
    /// Metres a second each second, downward.
    pub gravity: f32,
    /// The upward speed a jump starts at, in metres a second.
    pub jump_speed: f32,
    /// The fastest an actor falls, in metres a second.
    pub terminal_speed: f32,
    /// The highest ledge an actor on the ground walks up without jumping, in metres.
    pub step_height: f32,
    /// Half the width of an actor's box, in metres.
    pub radius: f32,
    /// The height of an actor's box, in metres.
    pub height: f32,
    /// How high above its feet the player's eyes are, in metres: a view looks out from there.
    /// Shared with the server like the rest of the body, though only the client draws from it: the
    /// eyes are body geometry, the dig reach of 6c measures from them on the server, and the
    /// prediction of slice 8 needs one body on both sides.
    pub eye_height: f32,
    /// How far from its eyes an actor breaks and places blocks, in metres. Shared, because the
    /// client aims with the reach the server judges by.
    pub reach: f32,
}

/// The least a speed, an acceleration or a gravity may be: a body that cannot move is no content.
const LEAST_RATE: f32 = f32::MIN_POSITIVE;
/// The most an acceleration or a gravity may be, in metres a second each second: past it a body
/// is at its speed within a tick.
const MAX_ACCELERATION_METRES: f32 = 1000.0;
/// The least an actor's box may be across, and so what its radius is held to, in metres.
const LEAST_RADIUS_METRES: f32 = 0.05;
/// The least height an actor's box may have, in metres.
const LEAST_HEIGHT_METRES: f32 = 0.1;

fn ranged(name: &str, value: f32, least: f32, most: f32) -> Result<(), String> {
    if (least..=most).contains(&value) { Ok(()) } else { Err(format!("{name} {value} is outside {least}..={most}")) }
}

impl MovementContent {
    /// Whether the actors can be held to the chunks around them at `tick_hz`: what an actor moves
    /// in a tick, and its box, must fit the chunk it is in and the one beside it.
    pub fn check_for_tick(&self, tick_hz: u32) -> Result<(), String> {
        let fastest = self.walk_speed.max(self.terminal_speed).max(self.jump_speed);
        #[allow(clippy::cast_precision_loss)] // a rate of at most MAX_TICK_HZ
        let step = fastest / tick_hz as f32;
        let reach = step + self.radius.max(self.height) + self.step_height;
        #[allow(clippy::cast_precision_loss)] // 8
        let held = CHUNK_EDGE_METRES as f32;
        if reach > held {
            return Err(format!("an actor reaches {reach} m in a tick, past the {held} m of chunk held around it"));
        }
        Ok(())
    }
}

impl Content for MovementContent {
    const FILE: &'static str = "movement.json";
    type Scope = PeerShared;

    fn validate(&self) -> Result<(), String> {
        ranged("walk_speed", self.walk_speed, LEAST_RATE, MAX_SPEED_METRES)?;
        ranged("ground_acceleration", self.ground_acceleration, LEAST_RATE, MAX_ACCELERATION_METRES)?;
        ranged("air_acceleration", self.air_acceleration, 0.0, MAX_ACCELERATION_METRES)?;
        ranged("gravity", self.gravity, LEAST_RATE, MAX_ACCELERATION_METRES)?;
        ranged("jump_speed", self.jump_speed, 0.0, MAX_SPEED_METRES)?;
        ranged("terminal_speed", self.terminal_speed, LEAST_RATE, MAX_SPEED_METRES)?;
        ranged("radius", self.radius, LEAST_RADIUS_METRES, MAX_BODY_METRES / 2.0)?;
        ranged("height", self.height, LEAST_HEIGHT_METRES, MAX_BODY_METRES)?;
        ranged("eye_height", self.eye_height, 0.0, self.height)?;
        ranged("reach", self.reach, VOXEL_METRES, MAX_REACH_METRES - self.eye_height)?;
        ranged("step_height", self.step_height, 0.0, self.height / 2.0)
    }
}

impl Identified for MovementContent {
    fn feed_structural(&self, _into: &mut IdentityHasher) {
        let Self {
            walk_speed: _,
            ground_acceleration: _,
            air_acceleration: _,
            gravity: _,
            jump_speed: _,
            terminal_speed: _,
            step_height: _,
            radius: _,
            height: _,
            eye_height: _,
            reach: _,
        } = self;
    }

    fn feed_tunable(&self, into: &mut IdentityHasher) {
        let Self {
            walk_speed,
            ground_acceleration,
            air_acceleration,
            gravity,
            jump_speed,
            terminal_speed,
            step_height,
            radius,
            height,
            eye_height,
            reach,
        } = self;
        for value in [
            walk_speed,
            ground_acceleration,
            air_acceleration,
            gravity,
            jump_speed,
            terminal_speed,
            step_height,
            radius,
            height,
            eye_height,
            reach,
        ] {
            into.f32(*value);
        }
    }
}

/// `blocks.json`: what each block is to light, keyed by the names the world's ids have
/// (`block::NAMES`). Peer-shared and structural: the server's perception and every client's picture
/// must agree on how lit a place is, and the column tops sky light starts from follow opacity.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct BlocksContent {
    pub blocks: BTreeMap<String, BlockContent>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct BlockContent {
    pub opaque: bool,
    pub emission: u8,
}

impl BlocksContent {
    /// The table by id; the content check has made sure every name is there.
    pub fn table(&self) -> MorkBlockTable {
        let mut table = MorkBlockTable::default();
        for (light, name) in table.blocks.iter_mut().zip(NAMES) {
            let BlockContent { opaque, emission } = self.blocks[name];
            *light = MorkBlockLight { opaque, emission };
        }
        table
    }
}

impl Content for BlocksContent {
    const FILE: &'static str = "blocks.json";
    type Scope = PeerShared;

    fn validate(&self) -> Result<(), String> {
        if let Some(missing) = NAMES.iter().find(|name| !self.blocks.contains_key(**name)) {
            return Err(format!("block {missing} is not given"));
        }
        if let Some(unknown) = self.blocks.keys().find(|name| !NAMES.contains(&name.as_str())) {
            return Err(format!("block {unknown} is not one the world has"));
        }
        self.table().fault().map_or(Ok(()), Err)
    }
}

impl Identified for BlocksContent {
    fn feed_structural(&self, into: &mut IdentityHasher) {
        let Self { blocks: _ } = self;
        // In id order, which the names fed before these already fix.
        for MorkBlockLight { opaque, emission } in self.table().blocks {
            into.u32(u32::from(opaque));
            into.u32(u32::from(emission));
        }
    }

    fn feed_tunable(&self, _into: &mut IdentityHasher) {
        let Self { blocks: _ } = self;
    }
}

/// The world as the server makes it and tells it.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ServerWorldContent {
    /// Clients receive this one and generate terrain from it (D-FM5HROUS7T3JWQNK). The secret
    /// seed is not here: a secret in the repository is none, so the server takes it at start.
    pub terrain_seed: u64,
    /// How many chunks may be edited at once.
    pub max_edited_chunks: u32,
    /// How far a client sees on the ground, in metres (D-CBCY4M2MH23FPM7A sets 128). Each client
    /// may follow every chunk of that view, and one that asks for more is refused the extra
    /// ones and stays connected.
    pub view_horizontal_m: u32,
    /// How far a client sees up and down, in metres (D-CBCY4M2MH23FPM7A sets 48).
    pub view_vertical_m: u32,
    /// Threads that generate chunks for the clients that ask, so a crowd of them cannot take every
    /// thread the server has.
    pub generation_threads: u32,
    /// How many chunks' digests a client hears each tick, round-robin: how fast a lost edit is
    /// noticed against what the steady-state bandwidth costs.
    pub digests_per_tick: u32,
    /// The same for the digests of the columns whose heights edits have changed, which a standing
    /// roof keeps sending for as long as it stands: its steady cost is set apart from the chunks'.
    pub column_digests_per_tick: u32,
    /// The most requests the sim takes from the operator's desk in one tick, so that a flood of
    /// edits makes the desk wait and never the tick overrun.
    pub desk_requests_per_tick: u32,
    /// The most answers the sim starts in a tick. Each seated client may start an equal part of
    /// them; what is left is shared, round after round, among those that want more. So a lone
    /// client, or one joining among idle ones, may start all of them, as far as its answer slots
    /// (`capacity.answers_in_flight`) allow; but players who open their views together would
    /// otherwise start all of theirs in one tick, which the tick's budget does not hold.
    pub answers_per_tick: u32,
    /// How fast chunk states are streamed to one client, in kilobits a second (D-CBCY4M2MH23FPM7A).
    pub stream_kbit_per_s: u32,
    /// How far around each player the sim holds the world resident for collision, in metres: whole
    /// chunks, as the view's are. An actor moves only while all of them are held.
    /// The vertical reach must be more than `STEP_REACH_CHUNKS`: a player at a chunk's edge steps
    /// into the next, and ground that is only just the step's is never loaded ahead of it.
    pub sim_horizontal_m: u32,
    pub sim_vertical_m: u32,
    /// Chunks the sim may make resident in one tick, so that a player who walks into new ground,
    /// or joins, costs the tick a bounded few generations and never a burst of them.
    pub chunk_loads_per_tick: u32,
    /// The ticks between the sim sending a chunk to be generated and the chunk being held: a chunk
    /// sent at tick T is held from tick T plus this, never sooner and never later, however long
    /// the threads took (D-NQZOY45L24TQMRQ7). The sim waits for one the threads have not finished
    /// by then, which it counts, so that what the world is does not depend on how fast they are.
    pub load_ticks: u32,
    /// How far from a player another actor is told to it, in metres.
    pub interest_horizontal_m: u32,
    pub interest_vertical_m: u32,
}

/// How many whole chunks cover `metres`: what a box reaching that far goes each way from a chunk.
const fn reach_chunks(metres: u32) -> u32 {
    metres.div_ceil(CHUNK_EDGE_METRES)
}

/// The ring of chunks around the view, on the ground, that a client keeps and the server lets it
/// follow (D-KFVSEX4SLQPSYIIH): a player pacing over a chunk's border finds what it stepped away
/// from still held, instead of letting a face of the view go and asking for it again at each step.
/// Up and down a player crosses borders seldom enough that the room is not worth it there.
const KEPT_RING_METRES: u32 = CHUNK_EDGE_METRES;

/// The chunks in a box that reaches `horizontal_m` and `vertical_m` metres each way around a chunk,
/// its own included.
fn chunks_in_reach(horizontal_m: u32, vertical_m: u32) -> u32 {
    let (across, tall) = (2 * u64::from(reach_chunks(horizontal_m)) + 1, 2 * u64::from(reach_chunks(vertical_m)) + 1);
    u32::try_from(across * across * tall).unwrap_or(u32::MAX)
}

impl ServerWorldContent {
    /// The chunks the sim holds around one player.
    pub fn resident_per_player(&self) -> u32 {
        chunks_in_reach(self.sim_horizontal_m, self.sim_vertical_m)
    }

    /// The chunks a client follows when it sees the whole view: a box of chunks around it, each
    /// side reaching as many whole chunks as cover the view's metres, and the ring it keeps around
    /// that. At least one, its own.
    pub fn max_subscriptions(&self) -> u32 {
        chunks_in_reach(self.view_horizontal_m + KEPT_RING_METRES, self.view_vertical_m)
    }

    /// How many chunks the sim holds each way around a player, horizontally and vertically.
    pub fn sim_reach_chunks(&self) -> (i32, i32) {
        let reach = |metres: u32| i32::try_from(reach_chunks(metres)).unwrap_or(i32::MAX);
        (reach(self.sim_horizontal_m), reach(self.sim_vertical_m))
    }

    /// The columns a client follows when it sees the whole view: those of the chunks it keeps,
    /// and the ring around them that the outermost chunks are lit from.
    pub fn max_column_subscriptions(&self) -> u32 {
        columns_lighting(self.view_horizontal_m + KEPT_RING_METRES)
    }
}

/// The chunk columns a box of chunks reaching `horizontal_m` metres each way is lit from: its own
/// and the ring around them.
fn columns_lighting(horizontal_m: u32) -> u32 {
    let across = 2 * (u64::from(reach_chunks(horizontal_m)) + 1) + 1;
    u32::try_from(across * across).unwrap_or(u32::MAX)
}

/// What the server holds places for. Its memory is sized from these when it starts and never
/// grows, so a table that fills is a refusal (D-NQZOY45L24TQMRQ7).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ServerCapacityContent {
    /// Players at once; a join past it is refused with `JoinRefusal::ServerFull`.
    pub players: u32,
    /// Joins that may wait for the next tick at once.
    pub pending_joins: u32,
    /// Chunk asks one client may have sent that the sim has not yet taken, and inputs likewise,
    /// each in a ring of its own; past it the stream they came on is not read, so that the client
    /// alone waits.
    pub input_ring: u32,
    /// Datagrams one client may have waiting to be sent; past it that client's datagrams for the
    /// tick are dropped, which digests repair.
    pub outbox: u32,
    /// Chunk answers one client may have generated or waiting on the wire at once, which ties
    /// generation to the client's link.
    pub answers_in_flight: u32,
    /// Of those, the answers that may carry a chunk's blocks at once: edited chunks, and chunks
    /// asked for whole. Each holds a chunk and its encoding while it is built and sent, and most
    /// answers carry only a chunk's state.
    pub chunk_answers_in_flight: u32,
    /// Chunks the sim's pool may have waiting for a generation thread at once, so that a player
    /// who walks into new ground never makes the tick generate.
    pub loads_in_flight: u32,
    /// Requests from the server's own process (edits, state reads) that may wait for a tick.
    pub operator_requests: u32,
    /// Actors the sim holds at once, the players' among them.
    pub actors: u32,
    /// Characters the server keeps, one for every player who has joined it. A player new to a full
    /// table takes the place of one not kept for good (`players.keep_character_after_s`), and is
    /// refused with `JoinRefusal::ServerFull` only when every character is kept or played now.
    pub characters: u32,
}

/// Where and how players enter the world and send their movement.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ServerPlayersContent {
    /// How many ticks ahead of the sim an input may be stamped (D-NQZOY45L24TQMRQ7); a later one is
    /// refused. Also how far the queue of inputs waiting for their tick reaches.
    pub input_lead_ticks: u32,
    /// How many ticks a player may hold its last input without a new one, before it stands: a
    /// client that fell silent must not walk on forever.
    pub stale_after_ticks: u32,
    /// The voxel column the player of the first seat appears above.
    pub spawn_x: i32,
    pub spawn_z: i32,
    /// How many voxels along x each seat's column is from the one before, so that players who
    /// join together do not stand in one another; 0 puts every seat in one column, which a
    /// scenario wanting them to end in one place asks for.
    pub spawn_spacing_voxels: i32,
    /// How far above that column's terrain surface, in metres, so that the player lands.
    pub spawn_height_m: u32,
    /// How long a character must have been played to be kept for good. Until then a player new to
    /// a full table may take its place, so that keys made to join once cannot fill the table and
    /// lock every new player out: filling it for good takes this long a stay for every character.
    /// 0 keeps every character from its first join.
    pub keep_character_after_s: u32,
}

impl ServerPlayersContent {
    /// `keep_character_after_s` in ticks of `tick_hz`.
    #[must_use]
    pub fn keep_character_after_ticks(&self, tick_hz: u32) -> u64 {
        u64::from(self.keep_character_after_s) * u64::from(tick_hz)
    }
}

/// `server.json`: how this server runs (rates, threads, limits). Local: a client plays on a server
/// of any tuning, and what the tuning makes of the world reaches it as chunks.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ServerContent {
    pub tick_hz: u32,
    /// Where the server listens unless told otherwise.
    pub port: u16,
    /// Threads of the server's async runtime, which is its networking; the sim and the
    /// generation pool have threads of their own.
    pub threads: u32,
    /// How long a session may be silent before the server counts it lost. Live clients are never
    /// silent, as they acknowledge every tick, so this is how fast a vanished one is noticed.
    pub idle_timeout_ms: u32,
    /// How long a join may wait for its seat, from asking for one to the sim's answer: past it the
    /// join is refused as one to a full server, so that a sim that cannot answer, or a takeover
    /// that does not end, holds no gate and no client for longer.
    pub join_patience_ms: u32,
    pub capacity: ServerCapacityContent,
    pub world: ServerWorldContent,
    pub players: ServerPlayersContent,
}

impl Content for ServerContent {
    const FILE: &'static str = "server.json";
    type Scope = Local;

    fn validate(&self) -> Result<(), String> {
        within("tick_hz", self.tick_hz, MAX_TICK_HZ)?;
        within("threads", self.threads, MAX_THREADS)?;
        between("idle_timeout_ms", self.idle_timeout_ms, MIN_IDLE_TIMEOUT_MS, MAX_IDLE_TIMEOUT_MS)?;
        between("join_patience_ms", self.join_patience_ms, MIN_JOIN_PATIENCE_MS, MAX_JOIN_PATIENCE_MS)?;
        let capacity = &self.capacity;
        within("capacity.players", capacity.players, MAX_PLAYERS)?;
        within("capacity.pending_joins", capacity.pending_joins, MAX_PLAYERS)?;
        within("capacity.input_ring", capacity.input_ring, MAX_QUEUE_DEPTH)?;
        between("capacity.outbox", capacity.outbox, MIN_OUTBOX, MAX_QUEUE_DEPTH)?;
        within("capacity.answers_in_flight", capacity.answers_in_flight, MAX_ANSWERS_IN_FLIGHT)?;
        // Each is lent to one answer in flight.
        within("capacity.chunk_answers_in_flight", capacity.chunk_answers_in_flight, capacity.answers_in_flight)?;
        within("capacity.loads_in_flight", capacity.loads_in_flight, MAX_LOADS_IN_FLIGHT)?;
        within("capacity.operator_requests", capacity.operator_requests, MAX_QUEUE_DEPTH)?;
        between("capacity.actors", capacity.actors, capacity.players, MAX_SERVER_ACTORS)?;
        between("capacity.characters", capacity.characters, capacity.players, MAX_CHARACTERS)?;
        let world = &self.world;
        within("world.max_edited_chunks", world.max_edited_chunks, MAX_EDITED_CHUNKS)?;
        between("world.view_horizontal_m", world.view_horizontal_m, 0, MAX_VIEW_METRES)?;
        between("world.view_vertical_m", world.view_vertical_m, 0, MAX_VIEW_METRES)?;
        within("the view's chunks", world.max_subscriptions(), MAX_SUBSCRIPTIONS)?;
        within("world.generation_threads", world.generation_threads, MAX_GENERATION_THREADS)?;
        within("world.digests_per_tick", world.digests_per_tick, MAX_DIGESTS_PER_TICK)?;
        within("world.column_digests_per_tick", world.column_digests_per_tick, MAX_DIGESTS_PER_TICK)?;
        within("world.desk_requests_per_tick", world.desk_requests_per_tick, MAX_QUEUE_DEPTH)?;
        // Each seat's part of it is at least an answer, so no client waits on the others.
        between("world.answers_per_tick", world.answers_per_tick, capacity.players, MAX_QUEUE_DEPTH)?;
        within("world.stream_kbit_per_s", world.stream_kbit_per_s, MAX_STREAM_KBIT_PER_S)?;
        between("world.sim_horizontal_m", world.sim_horizontal_m, 1, MAX_VIEW_METRES)?;
        between("world.sim_vertical_m", world.sim_vertical_m, 1, MAX_VIEW_METRES)?;
        let (_, vertical_reach) = world.sim_reach_chunks();
        if vertical_reach <= STEP_REACH_CHUNKS {
            return Err(format!(
                "world.sim_vertical_m {} reaches {vertical_reach} chunk each way, which a step alone needs: \
                 it must reach more than {STEP_REACH_CHUNKS}, so that the ground below a walker is held ahead of it",
                world.sim_vertical_m
            ));
        }
        let resident = u64::from(world.resident_per_player()) * u64::from(capacity.players);
        within(
            "the chunks resident for the players",
            u32::try_from(resident).unwrap_or(u32::MAX),
            MAX_RESIDENT_CHUNKS,
        )?;
        within("world.chunk_loads_per_tick", world.chunk_loads_per_tick, MAX_RESIDENT_CHUNKS)?;
        between("world.load_ticks", world.load_ticks, 1, MAX_LOAD_TICKS)?;
        between("world.interest_horizontal_m", world.interest_horizontal_m, 0, MAX_VIEW_METRES)?;
        between("world.interest_vertical_m", world.interest_vertical_m, 0, MAX_VIEW_METRES)?;
        let players = &self.players;
        within("players.input_lead_ticks", players.input_lead_ticks, MAX_INPUT_LEAD_TICKS)?;
        within("players.stale_after_ticks", players.stale_after_ticks, MAX_STALE_AFTER_TICKS)?;
        between("players.spawn_height_m", players.spawn_height_m, 0, MAX_VIEW_METRES)?;
        between("players.keep_character_after_s", players.keep_character_after_s, 0, MAX_KEEP_CHARACTER_AFTER_S)?;
        let last_x =
            i64::from(players.spawn_x) + i64::from(capacity.players - 1) * i64::from(players.spawn_spacing_voxels);
        let columns = [
            ("spawn_x", players.spawn_x.into()),
            ("spawn_x of the last seat", last_x),
            ("spawn_z", players.spawn_z.into()),
        ];
        for (name, voxel) in columns {
            if voxel.abs() > i64::from(MAX_SPAWN_VOXELS) {
                return Err(format!("players.{name} {voxel} is past {MAX_SPAWN_VOXELS} voxels from the origin"));
            }
        }
        Ok(())
    }
}

/// The window the client opens, in pixels. The world renders at a resolution of its own; this is
/// the surface the UI draws on at native size.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct WindowContent {
    pub width: u32,
    pub height: u32,
}

/// What a visit to a server is made of, until there is a game to play.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct VisitContent {
    /// Server ticks a visit listens to before it leaves.
    pub ticks: u32,
    /// How long a visit may wait, beyond the time its ticks take to come, before it is given up as
    /// hung: a visit asked for more ticks is not more likely to hang.
    pub timeout_ms: u32,
    /// The chunk a visit looks from, in chunk coordinates, until its camera is elsewhere.
    pub centre: [i32; 3],
}

/// How far the client sees (D-CBCY4M2MH23FPM7A): a box of whole chunks around the chunk it looks
/// from. Everything the session holds of the world is sized from it.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ClientViewContent {
    /// On the ground, in metres.
    pub horizontal_m: u32,
    /// Up and down, in metres.
    pub vertical_m: u32,
    /// The distances, in metres, past which terrain is meshed a step coarser each, nearest first:
    /// how much of the view at full detail the GPU it is tuned for draws within its budget. A
    /// distance at or past the view's reach leaves its step unused.
    pub coarse_beyond_m: [u32; COARSE_LEVELS],
}

impl ClientViewContent {
    /// The view in chunks, as the core follows it.
    pub fn shape(self) -> MorkViewShape {
        MorkViewShape {
            horizontal: reach_chunks(self.horizontal_m),
            vertical: reach_chunks(self.vertical_m),
            coarse_beyond: self.coarse_beyond_m.map(reach_chunks),
        }
    }

    /// Whether every chunk of the view lies inside the world when it is looked at from `centre`:
    /// whether its two far corners do.
    fn in_world_from(self, centre: [i32; 3]) -> bool {
        let shape = self.shape();
        let reach = [shape.horizontal, shape.vertical, shape.horizontal];
        let corner = |sign: i64| {
            let at = |axis: usize| i32::try_from(i64::from(centre[axis]) + sign * i64::from(reach[axis])).ok();
            matches!((at(0), at(1), at(2)), (Some(x), Some(y), Some(z)) if ChunkPos::new(x, y, z).in_world())
        };
        corner(-1) && corner(1)
    }
}

/// What the client holds of the world: its session block is sized from these and the server's
/// announcement.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ClientWorldContent {
    pub view: ClientViewContent,
    /// Slots beyond the view's chunks, in which a chunk's next version is built while its current
    /// one is still in use.
    pub spare_slots: u32,
    /// How many actors the client draws at once; their table is part of the session block.
    pub actors: u32,
    /// How many other players' actors the table has room for beyond `actors`.
    pub remote_actors: u32,
    /// How fast the other players' actors close on where the server has them, as the whole number
    /// of times a second would close the gap if it were alone: higher follows the server more
    /// closely and shows its steps more, lower is smoother and lags more.
    pub remote_blend_per_second: u32,
    /// How long, in milliseconds, an actor the server has gone quiet on is carried on at the
    /// velocity it was last told, before it is held where it is: past it the server is gone, or
    /// the actor, and walking on would only walk it through walls.
    pub remote_carry_ms: u32,
    /// Pages of quads (`session::PAGE_QUADS` a page) the meshes of one chunk column of the view
    /// fill at each level of detail, voxel by voxel first: measured on the shipped world, with room
    /// to spare, since what a mesh takes is known only once it is built (D-VJ4AJBXXRDPTBKNA).
    pub mesh_pages_per_column: [u32; COARSE_LEVELS + 1],
}

impl ClientWorldContent {
    /// The chunks of the view and the ring kept around it, which are all the session holds: the
    /// server follows no more for a client (`ServerWorldContent::max_subscriptions`).
    pub fn resident_chunks(&self) -> u32 {
        chunks_in_reach(self.view.horizontal_m + KEPT_RING_METRES, self.view.vertical_m)
    }

    /// The chunk columns whose tops the client keeps, where sky light starts: every column of the
    /// chunks it keeps and the ring around them, which the outermost are lit from.
    pub fn columns(&self) -> u32 {
        columns_lighting(self.view.horizontal_m + KEPT_RING_METRES)
    }

    /// The pages the meshes of the chunks kept fill: each column's at the level its distance on
    /// the ground gives it, as none of its chunks is meshed finer than that, give or take the
    /// chunk a level is kept past its border.
    pub fn mesh_pages(&self) -> u32 {
        let shape = self.view.shape();
        let kept = shape.horizontal + reach_chunks(KEPT_RING_METRES);
        let outer_edges = shape.coarse_beyond.map(|edge| edge.saturating_add(1)).into_iter().chain([kept]);
        let (mut nearer, mut pages) = (0_u64, 0_u64);
        for (edge, per_column) in outer_edges.zip(self.mesh_pages_per_column) {
            let across = 2 * u64::from(edge.min(kept)) + 1;
            let columns = (across * across).max(nearer);
            pages += (columns - nearer) * u64::from(per_column);
            nearer = columns;
        }
        u32::try_from(pages).unwrap_or(u32::MAX)
    }

    /// What the client asks of a session: all of it follows from the view, so none of it can be
    /// stated beside the view and disagree with it.
    pub fn session(&self) -> MorkSessionSpec {
        MorkSessionSpec {
            resident_chunks: self.resident_chunks(),
            spare_slots: self.spare_slots,
            actors: self.actors,
            columns: self.columns(),
            mesh_pages: self.mesh_pages(),
        }
    }
}

/// Content gives its times in milliseconds; the client works in seconds.
pub const MS_PER_SECOND: u32 = 1000;

/// The fastest the other players' actors may be eased: past it a frame closes the whole gap.
const MAX_REMOTE_BLEND_PER_SECOND: u32 = 1000;
/// The longest a silent actor may be carried on, in milliseconds.
const MAX_REMOTE_CARRY_MS: u32 = 5000;

/// Whether the easing of the other players' actors is within what content allows, for the core
/// to hold what a client hands it to the same bounds as the content it came from.
pub fn check_remote_easing(blend_per_second: u32, carry_ms: u32) -> Result<(), String> {
    between("world.remote_blend_per_second", blend_per_second, 1, MAX_REMOTE_BLEND_PER_SECOND)?;
    between("world.remote_carry_ms", carry_ms, 1, MAX_REMOTE_CARRY_MS)
}

/// How the player steers the client's view.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ControlsContent {
    /// How long a held turn key takes to turn the player once around, in milliseconds.
    pub full_turn_ms: u32,
    /// The block the player places, by its name among the world's.
    #[serde(deserialize_with = "block_named")]
    pub place_block: BlockId,
}

/// A block by its name among the world's.
fn block_named<'de, D: Deserializer<'de>>(deserializer: D) -> Result<BlockId, D::Error> {
    let name = String::deserialize(deserializer)?;
    NAMES
        .iter()
        .position(|known| *known == name)
        .and_then(|id| BlockId::try_from(id).ok())
        .ok_or_else(|| serde::de::Error::custom(format!("no block is named {name}")))
}

/// The quickest and the slowest a full turn may take, in milliseconds.
const MIN_FULL_TURN_MS: u32 = 100;
const MAX_FULL_TURN_MS: u32 = 60_000;

/// How much of each kind of work the client's core does in one pump, on the thread that draws:
/// each bound keeps a pump within its share of a frame (D-CBCY4M2MH23FPM7A), and what is past it
/// waits for the next pump.
#[repr(C)]
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MorkPumpLimits {
    /// Events of the session's stream taken.
    pub events: u32,
    /// Jobs the workers finished, taken.
    pub completions: u32,
    /// Chunks wanted or let go as the window follows the view.
    pub view_changes: u32,
    /// Chunks of the window looked at, whether wanted then or found held: once the view moves,
    /// the walk from its centre finds most of the window held before it finds what is new.
    pub view_looks: u32,
    /// Chunks held looked at again once the view has moved, for the level each is meshed at and
    /// for what the view is said to hold.
    pub held_looks: u32,
    /// Chunks looked at for a mesh.
    pub mesh_looks: u32,
    /// Chunks and columns whose work found no room or no pages before, tried again.
    pub retries: u32,
}

/// The most chunks a pump may let go, which it picks from all those held in one look: they are
/// kept in order on the stack while it does.
pub const MAX_VIEW_CHANGES_PER_PUMP: u32 = 1024;
/// The most of any other kind of work a pump may do, past which a pump is a frame.
const MAX_PUMP_WORK: u32 = 1 << 16;

/// Whether the pump's limits are within what content allows, for the core to hold what a client
/// hands it to the same bounds as the content it came from. Each must let a pump do some work.
pub fn check_pump_limits(limits: &MorkPumpLimits) -> Result<(), String> {
    within("pump.events", limits.events, MAX_PUMP_WORK)?;
    within("pump.completions", limits.completions, MAX_PUMP_WORK)?;
    within("pump.view_changes", limits.view_changes, MAX_VIEW_CHANGES_PER_PUMP)?;
    within("pump.view_looks", limits.view_looks, MAX_PUMP_WORK)?;
    within("pump.held_looks", limits.held_looks, MAX_PUMP_WORK)?;
    within("pump.mesh_looks", limits.mesh_looks, MAX_PUMP_WORK)?;
    within("pump.retries", limits.retries, MAX_PUMP_WORK)
}

/// `client.json`: how this client runs (threads, window, what a visit asks for). Local: no server
/// depends on it.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ClientContent {
    /// Threads of the core's async runtime, the client's networking.
    pub net_threads: u32,
    /// Threads of the core's workers, which generate and rebuild chunks.
    pub worker_threads: u32,
    pub window: WindowContent,
    pub visit: VisitContent,
    pub world: ClientWorldContent,
    pub controls: ControlsContent,
    pub pump: MorkPumpLimits,
}

impl Content for ClientContent {
    const FILE: &'static str = "client.json";
    type Scope = Local;

    fn validate(&self) -> Result<(), String> {
        within("net_threads", self.net_threads, MAX_THREADS)?;
        within("worker_threads", self.worker_threads, MAX_WORKER_THREADS)?;
        let view = self.world.view;
        between("world.view.horizontal_m", view.horizontal_m, 0, MAX_VIEW_METRES)?;
        between("world.view.vertical_m", view.vertical_m, 0, MAX_VIEW_METRES)?;
        if !view.coarse_beyond_m.is_sorted() {
            return Err(format!(
                "world.view.coarse_beyond_m {:?} does not grow: each step coarser starts farther out",
                view.coarse_beyond_m
            ));
        }
        within("the view's chunks and the ring kept around them", self.world.resident_chunks(), MAX_SLOTS - 1)?;
        between("world.spare_slots", self.world.spare_slots, 1, MAX_SLOTS - self.world.resident_chunks())?;
        within("the columns the view is lit from", self.world.columns(), MAX_SLOTS)?;
        for pages in self.world.mesh_pages_per_column {
            within("world.mesh_pages_per_column", pages, MAX_MESH_PAGES)?;
        }
        within("the view's mesh pages", self.world.mesh_pages(), MAX_MESH_PAGES)?;
        between("world.actors", self.world.actors, 0, MAX_DRAWN_ACTORS)?;
        between("world.remote_actors", self.world.remote_actors, 0, MAX_DRAWN_ACTORS - self.world.actors)?;
        check_remote_easing(self.world.remote_blend_per_second, self.world.remote_carry_ms)?;
        check_pump_limits(&self.pump)?;
        between("controls.full_turn_ms", self.controls.full_turn_ms, MIN_FULL_TURN_MS, MAX_FULL_TURN_MS)?;
        if !placeable(self.controls.place_block) {
            let name = NAMES.get(usize::from(self.controls.place_block)).copied().unwrap_or("of none the world has");
            return Err(format!("controls.place_block {name} is no block a player can place"));
        }
        within("window.width", self.window.width, MAX_WINDOW_EDGE)?;
        within("window.height", self.window.height, MAX_WINDOW_EDGE)?;
        within("visit.ticks", self.visit.ticks, u32::MAX)?;
        within("visit.timeout_ms", self.visit.timeout_ms, u32::MAX)?;
        if !view.in_world_from(self.visit.centre) {
            return Err(format!(
                "the view of {} m by {} m around visit.centre {:?} reaches out of the world",
                view.horizontal_m, view.vertical_m, self.visit.centre
            ));
        }
        Ok(())
    }
}

/// The most views a scripted camera flies.
pub const MORK_MAX_VIEWS: usize = 8;
/// The field a view's name sits in, its NUL included; the name also names the view's shot file.
pub const MORK_VIEW_NAME_BYTES: usize = 32;
/// The vertical fields of view content may ask for, in degrees: past these a picture is a slit or
/// a fisheye.
const FOV_Y_DEGREES: std::ops::RangeInclusive<f32> = 20.0..=120.0;
/// The farthest fog may reach, in metres: no view reaches farther, so a fog past it hides nothing.
#[expect(clippy::cast_precision_loss, reason = "the view's metres are exact in an f32")]
const MAX_FOG_METRES: f32 = MAX_VIEW_METRES as f32;
/// The camera's near plane, in metres: past a quarter of a voxel an eye that stands against a wall
/// sees through it, and below a centimetre the depth buffer loses what lies near the fog's end.
const NEAR_METRES: std::ops::RangeInclusive<f32> = 0.01..=0.125;
/// The steepest a view may look up or down, in degrees, at a view or on the way between two: a
/// camera looking straight up or down has no way that is right.
const MAX_PITCH_DEGREES: f32 = 85.0;

/// `view.json`: how the client shows the world: the resolution it draws it at, the air and light
/// it is seen through, each block's colour, and the views a scripted camera flies. Local: how one
/// client shows the world is no other peer's concern.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ViewContent {
    /// The world is drawn at this size and scaled to the window; the UI draws at the window's.
    pub render: WindowContent,
    /// sRGB: what the window shows around the world's picture where their shapes differ.
    pub letterbox: [u8; 3],
    pub fov_y_degrees: f32,
    pub sky: SkyContent,
    pub fog: FogContent,
    pub light: LightCurveContent,
    pub actor_light: ActorLightContent,
    /// Each block's colour, sRGB, keyed by its name; every block but air, which is not drawn.
    pub blocks: BTreeMap<String, [u8; 3]>,
    pub camera: CameraContent,
    pub crosshair: CrosshairContent,
}

/// The mark at the middle of the picture, where the player's eyes aim.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CrosshairContent {
    /// sRGB, while a block is in reach.
    pub aimed: [u8; 3],
    /// sRGB, while none is.
    pub unaimed: [u8; 3],
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SkyContent {
    /// sRGB; the fog fades to it too.
    pub colour: [u8; 3],
    /// How bright the sky is, of `MAX_LIGHT`: sky light is seen scaled by it.
    pub level: u8,
    /// The direction the sun shines from, which lights the actors; the terrain is lit by its
    /// light levels alone.
    pub sun: [f32; 3],
}

impl SkyContent {
    /// `sun` as a unit vector; `None` when it has no length to divide by, which validation refuses.
    #[must_use]
    pub fn sun_direction(&self) -> Option<[f32; 3]> {
        let length = self.sun.iter().map(|d| d * d).sum::<f32>().sqrt();
        length.is_normal().then(|| self.sun.map(|d| d / length))
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FogContent {
    /// Where the fog starts and where it hides everything, in metres from the eye.
    pub start_m: f32,
    pub end_m: f32,
}

/// What light looks like on a face: a level `falloff` times as bright as the one above it, and
/// nothing darker than `floor`, of full brightness; a corner shut in by blocks `occluded` times as
/// bright as an open one; and each face, in `-x, +x, -y, +y, -z, +z` order, scaled by its share
/// of `faces`, so that the sides of a block tell apart under the same light.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LightCurveContent {
    pub falloff: f32,
    pub floor: f32,
    pub occluded: f32,
    pub faces: [f32; 6],
}

/// What light looks like on an actor, of full brightness: `sun` on a face square to the sun, and
/// the sky's from `sky_below` on a face looking down to `sky_above` on one looking up. Actors are
/// lit by the sun and sky, not by the terrain's light levels.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ActorLightContent {
    pub sun: f32,
    pub sky_below: f32,
    pub sky_above: f32,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CameraContent {
    /// Metres from the eye to the nearest that is drawn; the farthest is the fog's end.
    pub near_m: f32,
    /// How long the camera takes from one view to the next.
    pub travel_ms: u32,
    pub views: Vec<ViewPointContent>,
}

/// A view the camera holds: where the eye is and what it looks at, in metres from the world's
/// origin, and for how long.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ViewPointContent {
    pub name: String,
    pub eye_m: [f64; 3],
    pub target_m: [f64; 3],
    pub hold_ms: u32,
}

impl Content for ViewContent {
    const FILE: &'static str = "view.json";
    type Scope = Local;

    fn validate(&self) -> Result<(), String> {
        within("render.width", self.render.width, MAX_WINDOW_EDGE)?;
        within("render.height", self.render.height, MAX_WINDOW_EDGE)?;
        if !FOV_Y_DEGREES.contains(&self.fov_y_degrees) {
            return Err(format!("fov_y_degrees {} is outside {FOV_Y_DEGREES:?}", self.fov_y_degrees));
        }
        between("sky.level", u32::from(self.sky.level), 0, u32::from(MAX_LIGHT))?;
        let fog = self.fog;
        if !(0.0 <= fog.start_m && fog.start_m < fog.end_m && fog.end_m <= MAX_FOG_METRES) {
            return Err(format!(
                "fog from {} m to {} m is not a range within 0..={MAX_FOG_METRES}",
                fog.start_m, fog.end_m
            ));
        }
        if !NEAR_METRES.contains(&self.camera.near_m) {
            return Err(format!("camera.near_m {} is outside {NEAR_METRES:?}", self.camera.near_m));
        }
        if self.sky.sun_direction().is_none() {
            return Err(format!("sky.sun {:?} is not a direction", self.sky.sun));
        }
        let light = self.light;
        if !(light.falloff > 0.0 && light.falloff <= 1.0 && (0.0..1.0).contains(&light.floor)) {
            return Err(format!(
                "light.falloff {} or light.floor {} is outside (0, 1] or [0, 1)",
                light.falloff, light.floor
            ));
        }
        let share = |scale: f32| scale > 0.0 && scale <= 1.0;
        if !share(light.occluded) || !light.faces.into_iter().all(share) {
            return Err(format!(
                "light.occluded {} or light.faces {:?} has a scale outside (0, 1]",
                light.occluded, light.faces
            ));
        }
        let actor = self.actor_light;
        if ![actor.sun, actor.sky_below, actor.sky_above].iter().all(|scale| (0.0..=1.0).contains(scale)) {
            return Err(format!(
                "actor_light.sun {}, sky_below {} or sky_above {} is outside [0, 1]",
                actor.sun, actor.sky_below, actor.sky_above
            ));
        }
        let drawn = &NAMES[1..];
        if let Some(missing) = drawn.iter().find(|name| !self.blocks.contains_key(**name)) {
            return Err(format!("block {missing} has no colour"));
        }
        if let Some(unknown) = self.blocks.keys().find(|name| !drawn.contains(&name.as_str())) {
            return Err(format!("block {unknown} is not one the world draws"));
        }
        let views = &self.camera.views;
        if !(1..=MORK_MAX_VIEWS).contains(&views.len()) {
            return Err(format!("camera.views holds {} views, outside 1..={MORK_MAX_VIEWS}", views.len()));
        }
        let mut aims = Vec::with_capacity(views.len());
        for view in views {
            let named = (1..MORK_VIEW_NAME_BYTES).contains(&view.name.len())
                && view.name.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
            if !named {
                return Err(format!(
                    "view {:?} is not a name of a-z, 0-9 and '-' shorter than {MORK_VIEW_NAME_BYTES}",
                    view.name
                ));
            }
            let (Some(eye), Some(target)) =
                (MorkPosition::at_metres(view.eye_m), MorkPosition::at_metres(view.target_m))
            else {
                return Err(format!("view {} lies outside the world", view.name));
            };
            let aim = eye.to(&target);
            if aim.iter().any(|d| d.abs() > MAX_MOVE_METRES) || aim.iter().all(|d| *d == 0.0) {
                return Err(format!("view {} looks at itself, or at a point too far to aim at", view.name));
            }
            if steepest_pitch_degrees(aim, aim) > MAX_PITCH_DEGREES {
                return Err(format!("view {} looks steeper than {MAX_PITCH_DEGREES} degrees up or down", view.name));
            }
            aims.push(aim);
        }
        // The camera travels from each view to the next, its aim moving straight between theirs.
        for (at, pair) in aims.windows(2).enumerate() {
            if steepest_pitch_degrees(pair[0], pair[1]) > MAX_PITCH_DEGREES {
                return Err(format!(
                    "the camera may look steeper than {MAX_PITCH_DEGREES} degrees up or down on its way from view {} to {}",
                    views[at].name,
                    views[at + 1].name
                ));
            }
        }
        Ok(())
    }
}

/// At least as steep as the steepest an aim moving straight from `from` to `to` looks up or down,
/// in degrees: its rise at its steepest over its level reach at its shortest. An aim with no level
/// reach along the way looks straight up or down, or, with no length, nowhere a camera can be
/// placed to look, and counts as straight up or down.
fn steepest_pitch_degrees(from: [f32; 3], to: [f32; 3]) -> f32 {
    const STRAIGHT_UP_OR_DOWN_DEGREES: f32 = 90.0;
    let level = |aim: [f32; 3]| [aim[0], aim[2]];
    let ([ax, az], [bx, bz]) = (level(from), level(to));
    // The level reach nearest the eye along the way, where the aim is nearest straight up or down.
    let (dx, dz) = (bx - ax, bz - az);
    let along = dx * dx + dz * dz;
    let t = if along > 0.0 { (-(ax * dx + az * dz) / along).clamp(0.0, 1.0) } else { 0.0 };
    let reach = (ax + t * dx).hypot(az + t * dz);
    if reach == 0.0 {
        return STRAIGHT_UP_OR_DOWN_DEGREES;
    }
    let rise = from[1].abs().max(to[1].abs());
    rise.atan2(reach).to_degrees()
}

/// The room the client keeps for a text the player is shown, its NUL included: the words for a
/// refusal or for a start that failed.
pub const MORK_TEXT_BYTES: usize = 256;

/// Whether `text` is what the client can show the player: UTF-8, so that a translation is
/// possible; bounded in bytes, as the client's field is; one paragraph.
fn check_player_text(what: impl std::fmt::Debug, text: &str) -> Result<(), String> {
    if text.is_empty() || text.len() >= MORK_TEXT_BYTES || text.chars().any(char::is_control) {
        return Err(format!(
            "the text for {what:?} is not 1..{MORK_TEXT_BYTES} bytes of text without control characters"
        ));
    }
    Ok(())
}

/// `assets.json`: the release the art comes from and the packs and models the game wants of it.
/// The server announces its packs, and the content identities cover all of it. `PeerShared`: a
/// world is made of what the packs hold.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AssetsContent {
    pub release: String,
    pub packs: Vec<String>,
    pub models: Vec<String>,
}

impl Content for AssetsContent {
    const FILE: &'static str = "assets.json";
    type Scope = PeerShared;

    fn validate(&self) -> Result<(), String> {
        if self.release.is_empty() {
            return Err("release is empty".to_owned());
        }
        if self.packs.len() > MORK_MAX_PACKS {
            return Err(format!(
                "{} packs are more than the {MORK_MAX_PACKS} an announcement carries",
                self.packs.len()
            ));
        }
        for pack in &self.packs {
            if pack.is_empty()
                || pack.len() >= MORK_PACK_NAME_BYTES
                || !pack.bytes().all(|byte| byte.is_ascii_graphic())
            {
                return Err(format!("pack '{pack}' is not 1..{MORK_PACK_NAME_BYTES} printable ASCII characters"));
            }
        }
        Ok(())
    }
}

impl Identified for AssetsContent {
    fn feed_structural(&self, into: &mut IdentityHasher) {
        let Self { packs, release: _, models: _ } = self;
        // The names stand in for what the packs hold until slice 5b hashes the contents: a world
        // made with other packs is another world, and a name is all that can say so before then.
        into.texts(packs.iter().map(String::as_str));
    }

    fn feed_tunable(&self, into: &mut IdentityHasher) {
        let Self { release, models, packs: _ } = self;
        into.text(release);
        into.texts(models.iter().map(String::as_str));
    }
}

/// `refusals.json`: what a player is told for each way a join is refused, so the words are
/// content and the core only says which refusal it was. Local: each side shows its own player its
/// own language, and the words never cross the wire.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RefusalContent {
    pub protocol_version: String,
    pub worldgen_version: String,
    pub structural_content: String,
    pub full_content: String,
    pub server_full: String,
}

impl RefusalContent {
    /// The words for `refusal`; a refusal added to the protocol has none until this says so.
    pub fn text(&self, refusal: JoinRefusal) -> &str {
        match refusal {
            JoinRefusal::ProtocolVersion => &self.protocol_version,
            JoinRefusal::WorldgenVersion => &self.worldgen_version,
            JoinRefusal::StructuralContent => &self.structural_content,
            JoinRefusal::FullContent => &self.full_content,
            JoinRefusal::ServerFull => &self.server_full,
        }
    }
}

impl Content for RefusalContent {
    const FILE: &'static str = "refusals.json";
    type Scope = Local;

    fn validate(&self) -> Result<(), String> {
        JoinRefusal::all().into_iter().try_for_each(|refusal| check_player_text(refusal, self.text(refusal)))
    }
}

/// Why the client could not start its core, so that it can tell its player. A code the client
/// names, and the words the player reads come from content (`StartFailureContent`), as a join's
/// refusal's do: codes are appended, never renumbered, as the client compiles them in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum StartFailure {
    /// The player's key cannot be used: it could not be read or made, or others may read it.
    KeyUnusable = 1,
    /// There was no memory for the core's block.
    NoMemory = 2,
    /// The core refused the config the client's content asked for.
    ConfigRefused = 3,
    /// The core did not start, for any other reason.
    CoreNotStarted = 4,
}

impl StartFailure {
    /// Every failure, a function and not a constant because the C header would export the constant.
    pub const fn all() -> [Self; 4] {
        [Self::KeyUnusable, Self::NoMemory, Self::ConfigRefused, Self::CoreNotStarted]
    }
}

/// `start_failures.json`: what a player is told for each way the game may fail to start, and what
/// they can do about it, so the words are content and the client only says which failure it was.
/// Local, as `refusals.json` is.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct StartFailureContent {
    pub key_unusable: String,
    pub no_memory: String,
    pub config_refused: String,
    pub core_not_started: String,
}

impl StartFailureContent {
    /// The words for `failure`; a failure added has none until this says so.
    pub fn text(&self, failure: StartFailure) -> &str {
        match failure {
            StartFailure::KeyUnusable => &self.key_unusable,
            StartFailure::NoMemory => &self.no_memory,
            StartFailure::ConfigRefused => &self.config_refused,
            StartFailure::CoreNotStarted => &self.core_not_started,
        }
    }
}

impl Content for StartFailureContent {
    const FILE: &'static str = "start_failures.json";
    type Scope = Local;

    fn validate(&self) -> Result<(), String> {
        StartFailure::all().into_iter().try_for_each(|failure| check_player_text(failure, self.text(failure)))
    }
}

/// The largest UI script the client takes: the client holds its text, and compiles it once.
pub const MORK_UI_SCRIPT_BYTES: usize = 64 * 1024;

/// The longest name of a UI script, with its NUL: the client names the script in what it reports.
pub const MORK_UI_SCRIPT_NAME_BYTES: usize = 128;

/// The most memory a UI script or the UI's drawing may be lent: past this a screen is not a
/// screen.
pub const MAX_UI_HEAP_KIB: u32 = 64 * 1024;

/// The least: a Luau VM with the script loaded takes some hundred KiB, though it opens none of
/// Luau's libraries, and the font atlas the UI is drawn with as much.
pub const MIN_UI_HEAP_KIB: u32 = 512;

/// The most script frames whose CPU a frame's allowance looks back over; the host keeps each.
pub const MAX_UI_WINDOW_FRAMES: u32 = 64;

/// The longest any UI time limit may be: a UI that needs more than a second is a hang.
pub const MAX_UI_BUDGET_MS: u32 = 1000;

/// `ui.json`: the UI mod the client runs, and the limits it runs under (D-XWZZ4ZLC54CTEBWR).
/// Local: a UI is the player's own, and never crosses the wire.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct UiContent {
    /// The mod's script: a path inside the content folder.
    pub script: String,
    /// The script's memory, which it may fill within a frame, and what it may keep across frames.
    pub script_heap_kib: u32,
    pub script_keeps_kib: u32,
    /// The memory the UI is drawn in.
    pub draw_heap_kib: u32,
    /// The script's CPU allowance: a frame's budget, which unused frames of the window lend it.
    pub frame_budget_us: u32,
    pub window_frames: u32,
    /// The CPU the script's top level may take to load.
    pub load_budget_ms: u32,
    /// How long a script stuck in one call is waited for after its interrupt, before its thread is
    /// given up.
    pub grace_ms: u32,
    pub look: UiLookContent,
}

/// The longest any length of the UI's look may be: past it a margin or a gap is off the screen.
pub const MAX_UI_LOOK_PX: u32 = 4096;

/// What the client draws around whatever the script draws, in pixels: where a window the script
/// did not place opens, and how far each next one steps from it; the script's error, its margin
/// from the screen's bottom left corner, the width it wraps at, and its colour (sRGB); and the
/// height of a space node that names none.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct UiLookContent {
    pub first_window_px: u32,
    pub window_cascade_px: u32,
    pub error_margin_px: u32,
    pub error_wrap_px: u32,
    pub error_colour: [u8; 3],
    pub space_px: u32,
}

impl UiLookContent {
    fn validate(&self) -> Result<(), String> {
        between("look.first_window_px", self.first_window_px, 0, MAX_UI_LOOK_PX)?;
        between("look.window_cascade_px", self.window_cascade_px, 0, MAX_UI_LOOK_PX)?;
        between("look.error_margin_px", self.error_margin_px, 0, MAX_UI_LOOK_PX)?;
        within("look.error_wrap_px", self.error_wrap_px, MAX_UI_LOOK_PX)?;
        between("look.space_px", self.space_px, 0, MAX_UI_LOOK_PX)
    }
}

impl UiContent {
    /// The script's text. Its bytes are the mod's, read through the core like any content, so the
    /// client never looks in the content folder itself.
    pub fn script_source(&self, folder: &Path) -> Result<Vec<u8>, ContentError> {
        let path = folder.join(&self.script);
        let source =
            std::fs::read(&path).map_err(|error| ContentError::Unreadable(format!("{}: {error}", path.display())))?;
        Self::check_source(&source).map_err(|why| ContentError::Invalid(format!("{}: {why}", path.display())))?;
        Ok(source)
    }

    fn check_source(source: &[u8]) -> Result<(), String> {
        if source.is_empty() || source.len() > MORK_UI_SCRIPT_BYTES {
            return Err(format!("a UI script is 1..={MORK_UI_SCRIPT_BYTES} bytes, not {}", source.len()));
        }
        // The client hands the text to Luau as a C string's bytes and a length; UTF-8 is what Luau reads.
        if std::str::from_utf8(source).is_err() || source.contains(&0) {
            return Err("a UI script is UTF-8 text without NUL bytes".to_owned());
        }
        Ok(())
    }
}

impl Content for UiContent {
    const FILE: &'static str = "ui.json";
    type Scope = Local;

    fn validate(&self) -> Result<(), String> {
        // Inside the content folder: a mod names its own files, never another's or the machine's.
        let script = Path::new(&self.script);
        let inside = script.components().all(|part| matches!(part, std::path::Component::Normal(_)));
        if !inside || script.extension().is_none_or(|extension| extension != "luau") {
            return Err(format!("script {:?} is not a .luau file inside the content folder", self.script));
        }
        if self.script.len() >= MORK_UI_SCRIPT_NAME_BYTES || self.script.chars().any(char::is_control) {
            return Err(format!("script {:?} is not a name of under {MORK_UI_SCRIPT_NAME_BYTES} bytes", self.script));
        }
        between("script_heap_kib", self.script_heap_kib, MIN_UI_HEAP_KIB, MAX_UI_HEAP_KIB)?;
        between("script_keeps_kib", self.script_keeps_kib, 1, self.script_heap_kib - 1)?;
        between("draw_heap_kib", self.draw_heap_kib, MIN_UI_HEAP_KIB, MAX_UI_HEAP_KIB)?;
        within("frame_budget_us", self.frame_budget_us, MAX_UI_BUDGET_MS * 1000)?;
        // The window holds the current frame and at least one before it, which lends it time.
        between("window_frames", self.window_frames, 2, MAX_UI_WINDOW_FRAMES)?;
        within("load_budget_ms", self.load_budget_ms, MAX_UI_BUDGET_MS)?;
        within("grace_ms", self.grace_ms, MAX_UI_BUDGET_MS)?;
        self.look.validate()
    }
}

/// What the core's own tests read of the shipped content.
#[cfg(test)]
pub(crate) mod tests_support {
    use super::{BlocksContent, ClientContent, Content, MorkPumpLimits};
    use crate::world::block::MorkBlockTable;

    fn folder() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../content")
    }

    pub fn shipped_blocks() -> MorkBlockTable {
        BlocksContent::load(&folder()).expect("the shipped blocks load").table()
    }

    pub fn shipped_pump() -> MorkPumpLimits {
        ClientContent::load(&folder()).expect("the shipped client content loads").pump
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shipped() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../content")
    }

    #[test]
    fn refusal_texts_may_be_any_language_bounded_in_bytes() {
        let said = |text: &str| RefusalContent {
            protocol_version: text.to_owned(),
            worldgen_version: "x".to_owned(),
            structural_content: "x".to_owned(),
            full_content: "x".to_owned(),
            server_full: "x".to_owned(),
        };
        assert!(said("Der Server ist älter: 古い").validate().is_ok());
        // 128 two-byte characters are 256 bytes, one more than the client's field holds with its NUL.
        assert!(said(&"ä".repeat(127)).validate().is_ok());
        assert!(said(&"ä".repeat(128)).validate().is_err());
    }

    #[test]
    fn start_failure_texts_are_held_as_refusal_texts_are() {
        let said = |text: &str| StartFailureContent {
            key_unusable: "x".to_owned(),
            no_memory: "x".to_owned(),
            config_refused: "x".to_owned(),
            core_not_started: text.to_owned(),
        };
        assert!(said("Das Spiel startete nicht: 古い").validate().is_ok());
        assert!(said("").validate().is_err());
        assert!(said("two\nlines").validate().is_err());
        assert!(said(&"ä".repeat(128)).validate().is_err());
    }

    #[test]
    fn a_ui_script_stays_inside_the_content_folder() {
        let shipped = std::fs::read_to_string(shipped().join(UiContent::FILE)).expect("the shipped UI content");
        let naming = |script: &str| {
            let mut values: serde_json::Value = serde_json::from_str(&shipped).expect("the file is JSON");
            values["script"] = script.into();
            UiContent::parse(&values.to_string())
        };
        assert!(naming("ui/base.luau").is_ok());
        assert!(naming("../ui/base.luau").is_err());
        assert!(naming("/etc/base.luau").is_err());
        assert!(naming("ui/./base.luau").is_ok(), "a `.` is dropped, not a step outside");
        assert!(naming("ui/base.lua").is_err());
    }

    #[test]
    fn a_ui_script_is_bounded_text() {
        assert!(UiContent::check_source(b"return {}").is_ok());
        assert!(UiContent::check_source(b"").is_err());
        assert!(UiContent::check_source(b"return {}\0").is_err());
        assert!(UiContent::check_source(&[0xff, 0xfe]).is_err());
        assert!(UiContent::check_source(&vec![b' '; MORK_UI_SCRIPT_BYTES]).is_ok());
        assert!(UiContent::check_source(&vec![b' '; MORK_UI_SCRIPT_BYTES + 1]).is_err());
    }

    #[test]
    fn the_shipped_content_is_valid() {
        let ui = UiContent::load(&shipped()).expect("the shipped UI content loads");
        assert!(ui.script_source(&shipped()).is_ok());
        assert!(ServerContent::load(&shipped()).is_ok());
        assert!(ClientContent::load(&shipped()).is_ok());
        assert!(ActorsContent::load(&shipped()).is_ok());
        assert!(BlocksContent::load(&shipped()).is_ok());
        let view = ViewContent::load(&shipped());
        assert!(view.is_ok(), "{view:?}");
    }

    #[test]
    fn every_block_the_world_has_is_given_light_it_can_carry() {
        let shipped = std::fs::read_to_string(shipped().join(BlocksContent::FILE)).expect("the shipped blocks");
        let changed = |change: fn(&mut serde_json::Value)| {
            let mut values: serde_json::Value = serde_json::from_str(&shipped).expect("the file is JSON");
            change(&mut values);
            BlocksContent::parse(&values.to_string())
        };
        assert!(changed(|_| {}).is_ok());
        assert!(changed(|v| v["lamp"]["emission"] = MAX_LIGHT.into()).is_ok());
        assert!(changed(|v| v["lamp"]["emission"] = (MAX_LIGHT + 1).into()).is_err());
        assert!(changed(|v| drop(v.as_object_mut().expect("an object").remove("glass"))).is_err());
        assert!(changed(|v| v["marble"] = v["stone"].clone()).is_err());
        assert!(changed(|v| v["stone"]["shiny"] = true.into()).is_err());
        assert!(changed(|v| v["air"]["opaque"] = true.into()).is_err());
        assert!(changed(|v| v["air"]["emission"] = 1.into()).is_err());
        assert!(changed(|v| v["stone"]["emission"] = 1.into()).is_err(), "an opaque emitter");
    }

    /// The camera's right is level and square to its aim, which an aim straight up or down, or no
    /// aim at all, does not give.
    #[test]
    fn every_view_and_the_way_between_them_has_an_aim_that_is_not_straight_up_or_down() {
        let shipped = std::fs::read_to_string(shipped().join(ViewContent::FILE)).expect("the shipped view");
        let views = |views: serde_json::Value| {
            let mut values: serde_json::Value = serde_json::from_str(&shipped).expect("the file is JSON");
            values["camera"]["views"] = views;
            ViewContent::parse(&values.to_string())
        };
        let view = |eye: [f64; 3], target: [f64; 3]| serde_json::json!({ "name": "v", "eye_m": eye, "target_m": target, "hold_ms": 1 });
        assert!(views(serde_json::json!([view([0.0, 10.0, 0.0], [1.0, 0.0, 1.0])])).is_ok());
        assert!(views(serde_json::json!([view([0.0, 10.0, 0.0], [0.0, 0.0, 0.0])])).is_err(), "straight down");
        assert!(views(serde_json::json!([view([0.0, 0.0, 0.0], [0.0, 10.0, 0.5])])).is_err(), "nearly straight up");
        assert!(views(serde_json::json!([view([1.0, 2.0, 3.0], [1.0, 2.0, 3.0])])).is_err(), "no aim");
        let level = |x: f64| view([0.0, 10.0, 0.0], [x, 0.0, 10.0]);
        assert!(views(serde_json::json!([level(-10.0), level(10.0)])).is_ok());
        let turning = views(serde_json::json!([
            view([0.0, 10.0, 0.0], [10.0, 0.0, 0.0]),
            view([0.0, 10.0, 0.0], [-10.0, 0.0, 0.0])
        ]));
        assert!(turning.is_err(), "the way from one view to the other passes straight down");
        let level_from = |eye_x: f64, target_x: f64| view([eye_x, 0.0, 0.0], [target_x, 0.0, 0.0]);
        let reversing = views(serde_json::json!([level_from(0.0, 10.0), level_from(10.0, 0.0)]));
        assert!(reversing.is_err(), "the way from one view to the other passes an aim of no length");
        let shipped = ViewContent::parse(&shipped).expect("the shipped view");
        let near =
            |near_m| ViewContent { camera: CameraContent { near_m, ..shipped.camera.clone() }, ..shipped.clone() };
        assert!(near(0.0).validate().is_err() && near(1.0).validate().is_err());
        let sun = |sun| ViewContent { sky: SkyContent { sun, ..shipped.sky }, ..shipped.clone() };
        assert!(sun([0.0; 3]).validate().is_err() && sun([f32::NAN, 1.0, 0.0]).validate().is_err());
        let actor_sun =
            |sun| ViewContent { actor_light: ActorLightContent { sun, ..shipped.actor_light }, ..shipped.clone() };
        assert!(actor_sun(-0.1).validate().is_err() && actor_sun(1.1).validate().is_err());
        assert!(actor_sun(f32::NAN).validate().is_err());
    }

    #[test]
    fn actor_kinds_are_plain_names_in_a_bounded_list() {
        let actors = |pack: &str, kinds: &str| {
            ActorsContent::parse(&format!(r#"{{"pack": "{pack}", "kinds": {kinds}, "player": "shambler"}}"#))
        };
        assert!(actors("skelly.bestiary", r#"["shambler", "gore_horn-2"]"#).is_ok());
        assert!(actors("skelly.bestiary", r#"["bogling"]"#).is_err(), "the player is one of the kinds");
        assert!(actors("skelly.bestiary", "[]").is_err());
        assert!(actors("../elsewhere", r#"["shambler"]"#).is_err());
        assert!(actors("skelly.bestiary", r#"["a/b"]"#).is_err());
        assert!(actors("skelly.bestiary", r#"[".."]"#).is_err());
        let many = format!("[{}]", vec![r#""x""#; MAX_ACTOR_KINDS + 1].join(","));
        assert!(actors("skelly.bestiary", &many).is_err());
    }

    #[test]
    fn the_scenario_scripts_content_is_the_shipped_content_but_for_what_it_changes() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/test-content");
        assert!(ServerContent::load(&folder).is_ok());
        let without_changes = |folder: &Path| {
            let text = std::fs::read_to_string(folder.join(ServerContent::FILE)).expect("the file is there");
            let mut values: serde_json::Value = serde_json::from_str(&text).expect("the file is JSON");
            let removed = values.as_object_mut().expect("an object").remove("idle_timeout_ms");
            assert!(removed.is_some(), "{} states the value the scenario changes", folder.display());
            values
        };
        assert_eq!(without_changes(&folder), without_changes(&shipped()), "the copy has drifted");
        for file in [AssetsContent::FILE, BlocksContent::FILE, ActorsContent::FILE, MovementContent::FILE] {
            let read = |folder: &Path| std::fs::read_to_string(folder.join(file)).expect("the file is there");
            assert_eq!(read(&folder), read(&shipped()), "the copy of {file} has drifted");
        }
    }

    #[test]
    fn the_shipped_movement_fits_the_chunks_held_around_an_actor() {
        let shipped = shipped();
        let movement = MovementContent::load(&shipped).expect("the shipped movement loads");
        let server = ServerContent::load(&shipped).expect("the shipped server content loads");
        assert!(movement.check_for_tick(server.tick_hz).is_ok());
        assert!(movement.check_for_tick(1).is_err(), "a tick a second long carries an actor past its chunks");
        let towering = MovementContent { height: 3.0, ..movement };
        assert!(towering.validate().is_ok());
        assert!(MovementContent { step_height: 2.0, ..movement }.validate().is_err(), "a step is below the knees");
        assert!(MovementContent { walk_speed: 0.0, ..movement }.validate().is_err());
        assert!(MovementContent { reach: 6.0, ..movement }.validate().is_ok());
        assert!(MovementContent { reach: 7.0, ..movement }.validate().is_err(), "past the chunks held around it");
        assert!(MovementContent { reach: 0.0, ..movement }.validate().is_err());
    }

    #[test]
    fn the_skewed_scenario_content_is_the_shipped_content_but_for_a_pack() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/test-content-skewed");
        let (skewed, shipped) =
            (AssetsContent::load(&folder).expect("loads"), AssetsContent::load(&shipped()).expect("loads"));
        assert_eq!((&skewed.release, &skewed.models), (&shipped.release, &shipped.models));
        assert!(skewed.packs.len() > shipped.packs.len() && skewed.packs.starts_with(&shipped.packs));
    }

    fn world(edited: u32, view_m: u32, digests: u32, kbit: u32) -> String {
        format!(
            r#""world": {{"terrain_seed": 1, "max_edited_chunks": {edited}, "view_horizontal_m": {view_m},
                "view_vertical_m": 0,
                "generation_threads": 2, "digests_per_tick": {digests}, "column_digests_per_tick": {digests},
                "desk_requests_per_tick": 4, "answers_per_tick": {MAX_PLAYERS}, "stream_kbit_per_s": {kbit},
                "sim_horizontal_m": 8, "sim_vertical_m": 16, "chunk_loads_per_tick": 4, "load_ticks": 2,
                "interest_horizontal_m": 64, "interest_vertical_m": 16}}"#
        )
    }

    const CAPACITY: &str = r#""capacity": {"players": 2, "pending_joins": 2, "input_ring": 8, "outbox": 8,
        "answers_in_flight": 4, "chunk_answers_in_flight": 2, "loads_in_flight": 4, "operator_requests": 4,
        "actors": 4, "characters": 4}"#;

    const PLAYERS: &str = r#""players": {"input_lead_ticks": 8, "stale_after_ticks": 8, "spawn_x": 0, "spawn_z": 0, "spawn_spacing_voxels": 8, "spawn_height_m": 4, "keep_character_after_s": 600}"#;

    fn server_with(capacity: &str, tick_hz: u32, idle_timeout_ms: u32, world: &str) -> Result<ServerContent, String> {
        ServerContent::parse(&format!(
            r#"{{"tick_hz": {tick_hz}, "port": 1, "threads": 2, "idle_timeout_ms": {idle_timeout_ms}, "join_patience_ms": 5000, {capacity}, {world}, {PLAYERS}}}"#
        ))
    }

    fn server(tick_hz: u32, idle_timeout_ms: u32, world: &str) -> Result<ServerContent, String> {
        server_with(CAPACITY, tick_hz, idle_timeout_ms, world)
    }

    #[test]
    fn the_servers_capacities_are_checked() {
        let world = world(8, 64, 4, 1000);
        let checked = |name: &str, value: u32| {
            let mut capacity: serde_json::Value = serde_json::from_str(&format!("{{{CAPACITY}}}")).expect("JSON");
            capacity["capacity"][name] = value.into();
            if name == "players" {
                capacity["capacity"]["actors"] = value.max(1).into();
                capacity["capacity"]["characters"] = value.max(1).into();
            }
            let capacity = capacity.to_string();
            server_with(&capacity[1..capacity.len() - 1], 20, 5000, &world).is_ok()
        };
        assert!(checked("players", MAX_PLAYERS) && !checked("players", 0) && !checked("players", MAX_PLAYERS + 1));
        assert!(checked("pending_joins", 1) && !checked("pending_joins", 0));
        assert!(checked("input_ring", MAX_QUEUE_DEPTH) && !checked("input_ring", MAX_QUEUE_DEPTH + 1));
        assert!(checked("outbox", 4) && !checked("outbox", 3), "a tick sends three datagrams and an edit one");
        assert!(checked("actors", 2) && !checked("actors", 1), "a player is an actor, so there are as many as players");
        assert!(checked("answers_in_flight", MAX_ANSWERS_IN_FLIGHT) && !checked("answers_in_flight", 0));
        assert!(!checked("answers_in_flight", 1), "fewer answers than may carry blocks");
        assert!(checked("chunk_answers_in_flight", 4) && !checked("chunk_answers_in_flight", 5));
        assert!(!checked("chunk_answers_in_flight", 0));
        assert!(checked("loads_in_flight", 1) && !checked("loads_in_flight", 0));
        assert!(checked("operator_requests", 1) && !checked("operator_requests", 0));
        assert!(checked("characters", 2) && !checked("characters", 1), "every player has a character");
        assert!(checked("characters", MAX_CHARACTERS) && !checked("characters", MAX_CHARACTERS + 1));
    }

    #[test]
    fn unknown_fields_and_out_of_range_values_are_errors() {
        let fine = world(8, 64, 4, 1000);
        assert!(server(20, 5000, &fine).is_ok());
        assert!(server(20, 5000, &format!(r#"{fine}, "tickhz": 5"#)).is_err());
        assert!(server(0, 5000, &fine).is_err());
        assert!(server(100_000, 5000, &fine).is_err());
        assert!(server(20, MIN_IDLE_TIMEOUT_MS - 1, &fine).is_err());
        assert!(server(20, MAX_IDLE_TIMEOUT_MS + 1, &fine).is_err());
        assert!(ServerContent::parse("{}").is_err());
        assert!(ServerContent::parse(r#"{"tick_hz": 20, "port": 1, "threads": 0, "idle_timeout_ms": 5000}"#).is_err());
    }

    #[test]
    fn the_shipped_view_is_followed_whole() {
        let shipped = ServerContent::load(&shipped()).expect("the shipped server content loads");
        // 128 m is 16 chunks out and 48 m is 6, so 33 by 33 by 13 chunks, and a ring kept around them.
        assert_eq!(shipped.world.max_subscriptions(), 35 * 35 * 13);
        assert_eq!(shipped.world.max_column_subscriptions(), 37 * 37, "the kept columns and the ring around them");
        let near = ServerWorldContent { view_horizontal_m: 1, view_vertical_m: 0, ..shipped.world };
        assert_eq!(near.max_subscriptions(), 25, "a view reaches whole chunks, and 1 m reaches into the next");
    }

    #[test]
    fn the_server_lets_a_client_follow_everything_the_client_keeps() {
        let server = ServerContent::load(&shipped()).expect("the shipped server content loads").world;
        let client = ClientContent::load(&shipped()).expect("the shipped client content loads").world;
        assert!(
            client.resident_chunks() <= server.max_subscriptions()
                && client.columns() <= server.max_column_subscriptions(),
            "a client that keeps {} chunks and {} columns would be refused some of them by a server that lets it \
             follow {} and {}",
            client.resident_chunks(),
            client.columns(),
            server.max_subscriptions(),
            server.max_column_subscriptions()
        );
    }

    #[test]
    fn the_worlds_limits_are_checked() {
        let digests = MAX_DIGESTS_PER_TICK;
        let checked = |world: String| server(20, 5000, &world).is_ok();
        assert!(checked(world(1, 1, 1, 1)));
        assert!(checked(world(MAX_EDITED_CHUNKS, 1008, digests, MAX_STREAM_KBIT_PER_S)), "255 by 255 chunks kept");
        assert!(!checked(world(0, 1, 1, 1)));
        assert!(!checked(world(MAX_EDITED_CHUNKS + 1, 1, 1, 1)));
        assert!(checked(world(1, 0, 1, 1)), "a client may see only the chunk it stands in");
        assert!(!checked(world(1, MAX_VIEW_METRES + 1, 1, 1)));
        assert!(!checked(world(1, MAX_VIEW_METRES, 1, 1)), "257 by 257 chunks are more than a client follows");
        assert!(!checked(world(1, 1, 0, 1)));
        assert!(!checked(world(1, 1, digests + 1, 1)));
        assert!(!checked(world(1, 1, 1, 0)));
        assert!(!checked(world(1, 1, 1, MAX_STREAM_KBIT_PER_S + 1)));
        let threads = |threads: u32| {
            let world =
                world(1, 1, 1, 1).replace(r#""generation_threads": 2"#, &format!(r#""generation_threads": {threads}"#));
            server(20, 5000, &world).is_ok()
        };
        assert!(threads(1) && threads(MAX_GENERATION_THREADS));
        assert!(!threads(0) && !threads(MAX_GENERATION_THREADS + 1));
        let with = |field: &str, value: u32| {
            let was = format!(r#""{field}": "#);
            let world = world(1, 1, 1, 1);
            let at = world.find(&was).expect("the field is in the world") + was.len();
            let end = at + world[at..].find(|c: char| !c.is_ascii_digit()).expect("a number ends");
            server(20, 5000, &format!("{}{value}{}", &world[..at], &world[end..])).is_ok()
        };
        assert!(with("column_digests_per_tick", MAX_DIGESTS_PER_TICK) && !with("column_digests_per_tick", 0));
        assert!(!with("column_digests_per_tick", MAX_DIGESTS_PER_TICK + 1));
        assert!(with("desk_requests_per_tick", 1) && !with("desk_requests_per_tick", 0));
        assert!(!with("desk_requests_per_tick", MAX_QUEUE_DEPTH + 1));
        assert!(with("answers_per_tick", 2) && with("answers_per_tick", MAX_QUEUE_DEPTH));
        assert!(!with("answers_per_tick", 1), "every seat starts an answer a tick");
        assert!(!with("answers_per_tick", MAX_QUEUE_DEPTH + 1));
    }

    #[test]
    fn the_sim_reaches_further_down_than_a_step_alone_or_is_refused_with_a_reason() {
        let reaching = |metres: u32| {
            let world = world(1, 1, 1, 1).replace(r#""sim_vertical_m": 16"#, &format!(r#""sim_vertical_m": {metres}"#));
            server(20, 5000, &world)
        };
        assert!(reaching(CHUNK_EDGE_METRES + 1).is_ok());
        let refused = reaching(CHUNK_EDGE_METRES).expect_err("one chunk of vertical reach is a step alone");
        assert!(refused.contains("sim_vertical_m"), "{refused}");
    }

    #[test]
    fn a_load_takes_at_least_a_tick_and_a_bounded_few() {
        let ticks = |ticks: u32| {
            let world = world(1, 1, 1, 1).replace(r#""load_ticks": 2"#, &format!(r#""load_ticks": {ticks}"#));
            server(20, 5000, &world).is_ok()
        };
        assert!(ticks(1) && ticks(MAX_LOAD_TICKS));
        assert!(!ticks(0) && !ticks(MAX_LOAD_TICKS + 1));
    }

    #[test]
    fn a_join_waits_a_bounded_while() {
        let parses = |patience_ms: u32| {
            let json = format!(
                r#"{{"tick_hz": 20, "port": 1, "threads": 2, "idle_timeout_ms": 5000, "join_patience_ms": {patience_ms}, {CAPACITY}, {}, {PLAYERS}}}"#,
                world(1, 1, 1, 1)
            );
            ServerContent::parse(&json).is_ok()
        };
        assert!(parses(MIN_JOIN_PATIENCE_MS) && parses(MAX_JOIN_PATIENCE_MS));
        assert!(!parses(MIN_JOIN_PATIENCE_MS - 1) && !parses(MAX_JOIN_PATIENCE_MS + 1));
    }

    #[test]
    fn a_character_is_kept_for_good_after_at_most_a_day_of_play() {
        let keeping = |seconds: u32| {
            let players =
                PLAYERS.replace(r#""keep_character_after_s": 600"#, &format!(r#""keep_character_after_s": {seconds}"#));
            let json = format!(
                r#"{{"tick_hz": 20, "port": 1, "threads": 2, "idle_timeout_ms": 5000, "join_patience_ms": 5000, {CAPACITY}, {}, {players}}}"#,
                world(1, 1, 1, 1)
            );
            ServerContent::parse(&json).is_ok()
        };
        assert!(keeping(0) && keeping(MAX_KEEP_CHARACTER_AFTER_S));
        assert!(!keeping(MAX_KEEP_CHARACTER_AFTER_S + 1));
    }

    #[test]
    fn every_seats_spawn_column_is_within_the_span_of_the_world() {
        let spawning = |spacing: i32| {
            let players =
                PLAYERS.replace(r#""spawn_spacing_voxels": 8"#, &format!(r#""spawn_spacing_voxels": {spacing}"#));
            let json = format!(
                r#"{{"tick_hz": 20, "port": 1, "threads": 2, "idle_timeout_ms": 5000, "join_patience_ms": 5000, {CAPACITY}, {}, {players}}}"#,
                world(1, 1, 1, 1)
            );
            ServerContent::parse(&json).is_ok()
        };
        // Two seats: the second is one spacing from the first.
        assert!(spawning(0) && spawning(MAX_SPAWN_VOXELS) && spawning(-MAX_SPAWN_VOXELS));
        assert!(!spawning(MAX_SPAWN_VOXELS + 1), "the second seat would stand past the span");
    }

    /// A client that looks from `centre` and sees `view` metres on the ground and up and down.
    fn client_with(width: u32, centre: &str, view: (u32, u32), spare: u32) -> Result<ClientContent, String> {
        let (horizontal, vertical) = view;
        ClientContent::parse(&format!(
            r#"{{"net_threads": 1, "worker_threads": 2, "window": {{"width": {width}, "height": 720}},
                "visit": {{"ticks": 20, "timeout_ms": 30000, "centre": {centre}}},
                "world": {{"view": {{"horizontal_m": {horizontal}, "vertical_m": {vertical},
                                     "coarse_beyond_m": [48, 96]}},
                           "spare_slots": {spare}, "actors": 0, "remote_actors": 0,
                           "remote_blend_per_second": 12, "remote_carry_ms": 250,
                           "mesh_pages_per_column": [4, 2, 1]}},
                "controls": {{"full_turn_ms": 2850, "place_block": "brick"}},
                "pump": {{"events": 1, "completions": 1, "view_changes": 1, "view_looks": 1, "held_looks": 1,
                          "mesh_looks": 1, "retries": 1}}}}"#
        ))
    }

    #[test]
    fn the_session_is_sized_from_the_view() {
        let world = client_with(1280, "[0, 1, 0]", (128, 48), 8).expect("a client").world;
        // 128 m is 16 chunks out and 48 m is 6, so 33 by 33 by 13 chunks, and a ring kept around them,
        // lit from 37 by 37 columns. Coarser past 6 and 12 chunks, a chunk later where a level is
        // kept: 15 by 15 columns voxel by voxel, then out to 27 by 27, then the rest.
        let spec = world.session();
        let pages = 15 * 15 * 4 + (27 * 27 - 15 * 15) * 2 + (35 * 35 - 27 * 27);
        assert_eq!((spec.resident_chunks, spec.columns, spec.mesh_pages), (35 * 35 * 13, 37 * 37, pages));
        assert_eq!(world.view.shape(), MorkViewShape { horizontal: 16, vertical: 6, coarse_beyond: [6, 12] });
        let near = client_with(1280, "[0, 1, 0]", (0, 0), 8).expect("a client").world.session();
        assert_eq!(
            (near.resident_chunks, near.columns, near.mesh_pages),
            (9, 25, 9 * 4),
            "the chunk looked from and the ring kept around it"
        );
        let fine = client_with(1280, "[0, 1, 0]", (40, 8), 8).expect("a client").world.session();
        assert_eq!(fine.mesh_pages, 13 * 13 * 4, "a view that ends before it is coarser is voxel by voxel");
    }

    #[test]
    fn the_block_a_player_places_is_one_of_the_worlds_and_not_air() {
        let shipped = ClientContent::load(&shipped()).expect("the shipped client content loads");
        assert_eq!(NAMES[usize::from(shipped.controls.place_block)], "brick");
        let placing = |name: &str| -> Result<(), serde_json::Error> {
            ClientContent {
                controls: ControlsContent {
                    place_block: serde_json::from_str::<ControlsContent>(&format!(
                        r#"{{"full_turn_ms": 2850, "place_block": "{name}"}}"#
                    ))?
                    .place_block,
                    ..shipped.controls
                },
                ..shipped
            }
            .validate()
            .map_err(serde::de::Error::custom)
        };
        assert!(placing("lamp").is_ok());
        assert!(placing("air").is_err(), "placing air would place nothing");
        assert!(placing("gold").is_err(), "the world has no gold");
    }

    #[test]
    fn a_view_lies_inside_the_world_and_what_the_session_holds() {
        let view = |centre: &str, horizontal: u32, vertical: u32| client_with(1280, centre, (horizontal, vertical), 8);
        assert!(view("[0, 1, 0]", 8, 8).is_ok());
        assert!(view("[0, 1000000, 0]", 0, 0).is_err(), "above the world");
        assert!(view(&format!("[{}, 1, 0]", i32::MAX), 8, 8).is_err(), "past the world's edge");
        assert!(view("[0, 1, 0]", MAX_VIEW_METRES + 1, 8).is_err());
        let slots = view("[0, 1, 0]", 512, 48).expect_err("129 by 129 by 13 chunks are more than a session's slots");
        assert!(slots.contains("the view's chunks"), "{slots}");
        let pages = |per_column: u32| {
            let content = view("[0, 1, 0]", 128, 48).expect("a client");
            let world = ClientWorldContent { mesh_pages_per_column: [per_column; COARSE_LEVELS + 1], ..content.world };
            ClientContent { world, ..content }.validate()
        };
        assert!(pages(MAX_MESH_PAGES / (35 * 35)).is_ok());
        assert!(pages(MAX_MESH_PAGES / (35 * 35) + 1).is_err(), "more pages than a session's meshes fill");
        assert!(pages(0).is_err());
    }

    #[test]
    fn each_step_coarser_starts_farther_out() {
        let coarse = |beyond: [u32; COARSE_LEVELS]| {
            let content = client_with(1280, "[0, 1, 0]", (128, 48), 8).expect("a client");
            let view = ClientViewContent { coarse_beyond_m: beyond, ..content.world.view };
            ClientContent { world: ClientWorldContent { view, ..content.world }, ..content }.validate().is_ok()
        };
        assert!(coarse([48, 96]) && coarse([48, 48]));
        assert!(coarse([200, 200]), "past the view's reach, so all of it is at full detail");
        assert!(!coarse([96, 48]));
    }

    #[test]
    fn a_window_must_have_a_size_and_an_edit_a_spare_slot() {
        let client = |width: u32, spare: u32| client_with(width, "[0, 1, 0]", (8, 8), spare);
        assert!(client(1280, 8).is_ok());
        assert!(client(0, 8).is_err());
        assert!(client(1_000_000, 8).is_err());
        assert!(client(1280, MAX_SLOTS - 75).is_ok(), "5 by 5 by 3 chunks kept");
        assert!(client(1280, MAX_SLOTS - 74).is_err(), "more slots than a session holds");
        assert!(client(1280, 0).is_err(), "an edit needs a spare slot to be built in");
    }

    #[test]
    fn a_pump_does_some_of_each_work_and_no_more_than_it_can() {
        let shipped = ClientContent::load(&shipped()).expect("the shipped client content loads").pump;
        assert!(check_pump_limits(&shipped).is_ok());
        assert!(check_pump_limits(&MorkPumpLimits { mesh_looks: 0, ..shipped }).is_err(), "nothing would be meshed");
        assert!(check_pump_limits(&MorkPumpLimits { view_changes: MAX_VIEW_CHANGES_PER_PUMP, ..shipped }).is_ok());
        assert!(check_pump_limits(&MorkPumpLimits { view_changes: MAX_VIEW_CHANGES_PER_PUMP + 1, ..shipped }).is_err());
        assert!(check_pump_limits(&MorkPumpLimits { events: MAX_PUMP_WORK + 1, ..shipped }).is_err());
    }
}
