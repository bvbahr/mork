use serde::Deserialize;

use super::{BlocksContent, Content, Local, MAX_THREADS, between, entry_key, within};
use crate::session::MAX_MESH_PAGES;
use crate::world::ChunkPos;
use crate::world::block::MorkBlockId;

/// The core's workers: past this a single queue stops serving them better (B-JYU2O6CFKXEM5CLF).
pub const MAX_WORKER_THREADS: u32 = 8;

/// The largest window edge, in pixels, that a graphics API takes.
pub const MAX_WINDOW_EDGE: u32 = 16384;

/// The most slots a session block holds, resident and spare together.
pub const MAX_SLOTS: u32 = 8192;

/// The most actors a client draws at once. The actor budget is set for a horde of 300
/// (D-CBCY4M2MH23FPM7A); this leaves content room to try far past it.
pub const MAX_DRAWN_ACTORS: u32 = 4096;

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
    pub chunks: VisitChunksContent,
}

/// The chunks a visit sees: a cube of them around the chunk it looks from, which is `centre`, in
/// chunk coordinates, until its camera is elsewhere.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct VisitChunksContent {
    pub centre: [i32; 3],
    /// Chunks on each side of the centre; 0 is the centre alone.
    pub radius: u32,
}

impl VisitChunksContent {
    /// How many chunks the cube holds; `None` past what a count can say.
    pub fn count(&self) -> Option<u64> {
        (2 * u64::from(self.radius) + 1).checked_pow(3)
    }

    /// Whether every chunk of the cube lies inside the world: whether its two far corners do.
    fn in_world(&self) -> bool {
        let corner = |sign: i64| {
            let [x, y, z] = self.centre.map(|at| i32::try_from(i64::from(at) + sign * i64::from(self.radius)).ok());
            matches!((x, y, z), (Some(x), Some(y), Some(z)) if ChunkPos::new(x, y, z).in_world())
        };
        corner(-1) && corner(1)
    }
}

/// What the client holds of the world: its session block is sized from these and the server's
/// announcement.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ClientWorldContent {
    /// How many chunks the client keeps resident at once.
    pub resident_chunks: u32,
    /// Slots beyond the resident ones, in which a chunk's next version is built while its current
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
    /// Chunk columns whose tops the client keeps, where sky light starts: every column of the
    /// chunks held and one around them.
    pub columns: u32,
    /// Pages of quads the meshes of the chunks held fill, `session::PAGE_QUADS` a page.
    pub mesh_pages: u32,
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
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ControlsContent {
    /// How long a held turn key takes to turn the player once around, in milliseconds.
    pub full_turn_ms: u32,
    /// The block the player places, by its key among the world's (`ClientContent::place_block`).
    pub place_block: String,
}

/// The quickest and the slowest a full turn may take, in milliseconds.
const MIN_FULL_TURN_MS: u32 = 100;
const MAX_FULL_TURN_MS: u32 = 60_000;

/// `client.json`: how this client runs (threads, window, what a visit asks for). Local: no server
/// depends on it.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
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
}

impl Content for ClientContent {
    const FILE: &'static str = "client.json";
    type Scope = Local;

    fn validate(&self) -> Result<(), String> {
        within("net_threads", self.net_threads, MAX_THREADS)?;
        within("worker_threads", self.worker_threads, MAX_WORKER_THREADS)?;
        within("world.resident_chunks", self.world.resident_chunks, MAX_SLOTS)?;
        between("world.spare_slots", self.world.spare_slots, 1, MAX_SLOTS - self.world.resident_chunks)?;
        between("world.actors", self.world.actors, 0, MAX_DRAWN_ACTORS)?;
        between("world.remote_actors", self.world.remote_actors, 0, MAX_DRAWN_ACTORS - self.world.actors)?;
        check_remote_easing(self.world.remote_blend_per_second, self.world.remote_carry_ms)?;
        between("controls.full_turn_ms", self.controls.full_turn_ms, MIN_FULL_TURN_MS, MAX_FULL_TURN_MS)?;
        entry_key("controls.place_block", &self.controls.place_block)?;
        between("world.mesh_pages", self.world.mesh_pages, 1, MAX_MESH_PAGES)?;
        // The cube's columns and the ring around it, which its edge chunks are lit from.
        let columns = (2 * u64::from(self.visit.chunks.radius) + 3).checked_pow(2);
        if columns.is_none_or(|columns| columns > u64::from(self.world.columns)) || self.world.columns > MAX_SLOTS {
            return Err(format!(
                "world.columns {} does not hold the columns visit.chunks of radius {} is lit from, or is past {MAX_SLOTS}",
                self.world.columns, self.visit.chunks.radius
            ));
        }
        within("window.width", self.window.width, MAX_WINDOW_EDGE)?;
        within("window.height", self.window.height, MAX_WINDOW_EDGE)?;
        within("visit.ticks", self.visit.ticks, u32::MAX)?;
        within("visit.timeout_ms", self.visit.timeout_ms, u32::MAX)?;
        let chunks = self.visit.chunks;
        if chunks.count().is_none_or(|count| count > u64::from(self.world.resident_chunks)) {
            return Err(format!(
                "visit.chunks of radius {} holds more than world.resident_chunks {}",
                chunks.radius, self.world.resident_chunks
            ));
        }
        if !chunks.in_world() {
            return Err(format!(
                "visit.chunks of radius {} around {:?} reaches out of the world",
                chunks.radius, chunks.centre
            ));
        }
        Ok(())
    }
}

impl ClientContent {
    /// The id of the block the player places among `blocks`, which the client's content is
    /// checked against when both are loaded: a block it names must be one a player can place.
    pub fn place_block(&self, blocks: &BlocksContent) -> Result<MorkBlockId, String> {
        let name = &self.controls.place_block;
        blocks
            .id(name)
            .filter(|&id| blocks.table().placeable(id))
            .ok_or_else(|| format!("controls.place_block {name} is no block a player can place"))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests_support::shipped;
    use super::*;

    fn client_with(width: u32, chunks: &str, resident: u32, spare: u32) -> Result<ClientContent, String> {
        ClientContent::parse(&format!(
            r#"{{"net_threads": 1, "worker_threads": 2, "window": {{"width": {width}, "height": 720}},
                "visit": {{"ticks": 20, "timeout_ms": 30000, "chunks": {chunks}}},
                "world": {{"resident_chunks": {resident}, "spare_slots": {spare}, "actors": 0, "remote_actors": 0,
                           "remote_blend_per_second": 12, "remote_carry_ms": 250, "columns": 64, "mesh_pages": 64}},
                "controls": {{"full_turn_ms": 2850, "place_block": "t:brick"}}}}"#
        ))
    }

    #[test]
    fn the_block_a_player_places_is_one_of_the_worlds_and_solid() {
        let shipped = ClientContent::load(&shipped()).expect("the shipped client content loads");
        let solid = super::super::BlockContent { opaque: true, emission: 0, solid: true, colour: [0; 3] };
        let blocks = BlocksContent {
            blocks: [
                ("t:brick", solid),
                ("t:mist", super::super::BlockContent { solid: false, opaque: false, ..solid }),
            ]
            .into_iter()
            .map(|(name, block)| (name.to_owned(), block))
            .collect(),
        };
        let placing = |name: &str| {
            let content = ClientContent {
                controls: ControlsContent { place_block: name.to_owned(), ..shipped.controls.clone() },
                ..shipped.clone()
            };
            content.validate().and_then(|()| content.place_block(&blocks))
        };
        assert_eq!(placing("t:brick"), Ok(1));
        assert!(placing("t:mist").is_err(), "nothing rests against what is not solid");
        assert!(placing("t:gold").is_err(), "the world has no gold");
        assert!(placing("air").is_err(), "placing air would place nothing");
    }

    #[test]
    fn the_columns_hold_the_ring_around_the_visit() {
        let columns = |radius: u32, columns: u32| {
            let chunks = format!(r#"{{"centre": [0, 1, 0], "radius": {radius}}}"#);
            let content = client_with(1280, &chunks, 512, 8).expect("a client");
            ClientContent { world: ClientWorldContent { columns, ..content.world }, ..content }.validate().is_ok()
        };
        assert!(columns(1, 25) && columns(1, MAX_SLOTS));
        assert!(!columns(1, 24), "a radius of 1 is lit from 5 by 5 columns");
        assert!(!columns(1, MAX_SLOTS + 1));
    }

    #[test]
    fn a_visit_holds_chunks_inside_the_world_and_its_resident_ones() {
        let visit = |centre: &str, radius: u32, resident: u32| {
            client_with(1280, &format!(r#"{{"centre": {centre}, "radius": {radius}}}"#), resident, 8).is_ok()
        };
        assert!(visit("[0, 1, 0]", 0, 1));
        assert!(visit("[0, 1, 0]", 1, 27));
        assert!(!visit("[0, 1, 0]", 1, 26), "27 chunks do not fit 26");
        assert!(!visit("[0, 1, 0]", u32::MAX, MAX_SLOTS - 8));
        assert!(!visit("[0, 1000000, 0]", 0, 1), "above the world");
        assert!(!visit(&format!("[{}, 1, 0]", i32::MAX), 1, 27), "past the world's edge");
    }

    #[test]
    fn a_window_must_have_a_size_and_the_slots_must_fit() {
        let client = |width: u32, resident: u32, spare: u32| {
            client_with(width, r#"{"centre": [0, 1, 0], "radius": 0}"#, resident, spare)
        };
        assert!(client(1280, 64, 8).is_ok());
        assert!(client(0, 64, 8).is_err());
        assert!(client(1_000_000, 64, 8).is_err());
        assert!(client(1280, 0, 8).is_err());
        assert!(client(1280, MAX_SLOTS - 1, 1).is_ok());
        assert!(client(1280, MAX_SLOTS, 1).is_err());
        assert!(client(1280, 64, 0).is_err(), "an edit needs a spare slot to be built in");
    }
}
