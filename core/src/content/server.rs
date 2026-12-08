use serde::Deserialize;

use super::{Content, Local, MAX_THREADS, STEP_REACH_CHUNKS, between, within};
use crate::protocol::MAX_DIGESTS;
use crate::world::coords::CHUNK_EDGE_METRES;

/// A tick's digests fit one datagram.
#[allow(clippy::cast_possible_truncation)] // at most 255, asserted in protocol.rs
const MAX_DIGESTS_PER_TICK: u32 = MAX_DIGESTS as u32;

/// The fastest tick the tick loop's timer can keep: its resolution is a millisecond.
pub const MAX_TICK_HZ: u32 = 1000;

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
pub(super) const fn reach_chunks(metres: u32) -> u32 {
    metres.div_ceil(CHUNK_EDGE_METRES)
}

/// The ring of chunks around the view, on the ground, that a client keeps and the server lets it
/// follow (D-KFVSEX4SLQPSYIIH): a player pacing over a chunk's border finds what it stepped away
/// from still held, instead of letting a face of the view go and asking for it again at each step.
/// Up and down a player crosses borders seldom enough that the room is not worth it there.
pub(super) const KEPT_RING_METRES: u32 = CHUNK_EDGE_METRES;

/// The chunks in a box that reaches `horizontal_m` and `vertical_m` metres each way around a chunk,
/// its own included.
pub(super) fn chunks_in_reach(horizontal_m: u32, vertical_m: u32) -> u32 {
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
pub(super) fn columns_lighting(horizontal_m: u32) -> u32 {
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

#[cfg(test)]
mod tests {
    use super::super::tests_support::shipped;
    use super::*;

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
}
