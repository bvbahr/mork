//! The actors the sim holds: the players today, and whatever else walks the world when
//! mobs arrive. One table of a fixed capacity, whose slot numbers are the ids clients are told
//! (D-PEN2IMC2LDAPWBO2): an actor is an actor whoever decides what it does.

use mork_core::actors::position::MorkPosition;
use mork_core::build::BuildKind;
use mork_core::content::{MorkHabitus, ServerPlayersContent};
use mork_core::movement::{ActorState, stand};
use mork_core::protocol::{ActorWire, INCARNATIONS, LastBuild, MAX_ACTORS};
use mork_core::world::VoxelPos;
use mork_core::world::block::MorkBlockTable;
use mork_core::world::coords::MAX_Y;
use mork_core::world::light::{MAX_BODY_VOXELS, NO_TOP};
use mork_core::world::store::ChunkStore;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Actor {
    /// Its kind's number in the actors content: the habitus it moves by and the model it is drawn as.
    pub(crate) kind: u8,
    pub(crate) state: ActorState,
    /// The last build it made, `None` until it has made one: clients are told it as state, its age with it.
    pub(crate) last_build: Option<Built>,
    /// The item it wields, a number among the items content's, 0 for an empty hand: a player's is its
    /// character's wielded slot's, set as it enters the world; actors that are not players hold none.
    pub(crate) wielded: u8,
}

/// A build an actor made: what it did and the tick it took effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Built {
    pub(crate) kind: BuildKind,
    pub(crate) tick: u64,
}

impl Actor {
    /// An actor of `kind` in `state` that has built nothing yet and wields nothing.
    pub(crate) const fn new(kind: u8, state: ActorState) -> Self {
        Self { kind, state, last_build: None, wielded: 0 }
    }

    /// What clients are told of it at `tick`, as `id` in its `incarnation`.
    fn wire(&self, id: u16, incarnation: u8, tick: u64) -> ActorWire {
        let last_build = self.last_build.map(|built| LastBuild::aged(built.kind, tick.saturating_sub(built.tick)));
        ActorWire { id, incarnation, kind: self.kind, state: self.state, last_build, wielded: self.wielded }
    }
}

pub(crate) struct ActorTable {
    slots: Box<[Option<Actor>]>,
    /// How many actors each slot has held, wrapping as the wire does, so that clients tell the
    /// actor of a slot from the one that held it before.
    incarnations: Box<[u8]>,
}

impl ActorTable {
    pub(crate) fn new(capacity: usize) -> Self {
        Self { slots: vec![None; capacity].into_boxed_slice(), incarnations: vec![0; capacity].into_boxed_slice() }
    }

    pub(crate) const fn bytes(capacity: usize) -> usize {
        capacity * (size_of::<Option<Actor>>() + size_of::<u8>())
    }

    /// Puts `actor` in the first free slot and returns its id; `None` when the table is full.
    pub(crate) fn spawn(&mut self, actor: Actor) -> Option<u16> {
        let (id, slot) = self.slots.iter_mut().enumerate().find(|(_, slot)| slot.is_none())?;
        *slot = Some(actor);
        self.incarnations[id] = (self.incarnations[id] + 1) % INCARNATIONS;
        Some(u16::try_from(id).expect("content bounds the actors to what an id holds"))
    }

    pub(crate) fn despawn(&mut self, id: u16) {
        self.slots[usize::from(id)] = None;
    }

    pub(crate) fn get(&self, id: u16) -> Option<&Actor> {
        self.slots.get(usize::from(id))?.as_ref()
    }

    pub(crate) fn get_mut(&mut self, id: u16) -> Option<&mut Actor> {
        self.slots.get_mut(usize::from(id))?.as_mut()
    }

    /// Every actor with its id and incarnation, in id order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (u16, u8, &Actor)> {
        self.slots.iter().zip(&self.incarnations).enumerate().filter_map(|(id, (slot, incarnation))| {
            Some((u16::try_from(id).expect("an id fits"), *incarnation, slot.as_ref()?))
        })
    }
}

/// Where a new player of `seat`, an actor of `habitus`, stands: in the seat's spawn column, on the
/// highest voxel there that `table` says is solid, as `world` has it now, its buildings and edits
/// included, with room over it for the player's box inside the world. Where only what was built
/// over the ground stands in the way, as a roof at the world's top does, the player stands under
/// it on the highest with room, down to the ground the terrain seed made; where nothing has room
/// down to there, as when a pillar to the world's top stands in a column the box covers, it stands
/// on the world's floor (`stand`). What the sim will hold of those chunks is what the world has, so
/// the player stands there however late they are held, and stands still until they are.
pub(crate) fn spawn_state(
    players: &ServerPlayersContent,
    habitus: &MorkHabitus,
    seat: usize,
    world: &ChunkStore,
    table: &MorkBlockTable,
) -> ActorState {
    // A box no wider than `MAX_BODY_METRES` covers at most `MAX_BODY_VOXELS` voxel columns on
    // each axis (a test holds `stand`'s reach to it); a wider one, which content refuses, would
    // only find its columns' seeds again.
    const COVERED: usize = MAX_BODY_VOXELS * MAX_BODY_VOXELS;
    let seat = i32::try_from(seat).expect("content bounds the seats");
    let x = players.spawn_x + seat * players.spawn_spacing_voxels;
    let solid = |block| table.solid(block);
    // `stand` may search a column again and again, lower each time, under what stood in the way, so
    // each column's seed top is found once, and its last find answers a search from lower down that
    // it is still under: a search down a pillar reads each voxel of it once, not those of the
    // columns beside it again.
    let (mut columns, mut known) = ([Searched::default(); COVERED], 0);
    let top = |x, z, below| {
        let slot = columns[..known].iter().position(|column| (column.x, column.z) == (x, z));
        let slot = slot.unwrap_or_else(|| {
            let column = Searched { x, z, seed_top: world.seed_top(x, z, solid), below: i32::MIN, found: NO_TOP };
            // A box no wider than content allows covers no more columns than are kept; past them a
            // column is searched as if new, which costs time, not truth.
            let slot = known.min(COVERED - 1);
            columns[slot] = column;
            known = (known + 1).min(COVERED);
            slot
        });
        let column = &mut columns[slot];
        if !(below <= column.below && column.found < below) {
            column.found = world.topmost_below_seeded(VoxelPos::new(x, below, z), column.seed_top, solid);
            column.below = below;
        }
        // Searched again under what stood in the way, a column has no ground for the player below
        // what the terrain seed made of it: a cave under it is no spawn, and the search past what
        // was built over the ground ends there.
        if below < MAX_Y && column.found < column.seed_top { NO_TOP } else { column.found }
    };
    stand(habitus, x, players.spawn_z, top, |x, y, z| solid(world.block(VoxelPos::new(x, y, z))))
}

/// What `spawn_state` found of one voxel column: the terrain seed's top of it, and the highest
/// solid voxel below `below`, its last search.
#[derive(Clone, Copy, Default)]
struct Searched {
    x: i32,
    z: i32,
    seed_top: i32,
    below: i32,
    found: i32,
}

/// The actors one client is told of: those within its interest, the nearest first when more than a
/// datagram holds, and always its own. Its scratch is allocated with the sim, so selecting
/// allocates nothing.
pub(crate) struct Interest {
    wire: [ActorWire; MAX_ACTORS],
    /// How far each of the first `len` is, squared; the client's own is least.
    rank: [f32; MAX_ACTORS],
    len: usize,
}

const NOBODY: ActorWire = ActorWire {
    id: 0,
    incarnation: 0,
    kind: 0,
    state: ActorState {
        position: MorkPosition { chunk: [0; 3], offset: [0.0; 3] },
        velocity: [0.0; 3],
        grounded: false,
        yaw: 0,
        pitch: 0,
    },
    last_build: None,
    wielded: 0,
};

impl Interest {
    pub(crate) const fn new() -> Self {
        Self { wire: [NOBODY; MAX_ACTORS], rank: [0.0; MAX_ACTORS], len: 0 }
    }

    /// The actors `own` is told of at `tick`, with `horizontal_m` and `vertical_m` of interest each way.
    pub(crate) fn select(
        &mut self,
        table: &ActorTable,
        own: u16,
        tick: u64,
        horizontal_m: f32,
        vertical_m: f32,
    ) -> &[ActorWire] {
        self.len = 0;
        let Some(centre) = table.get(own).map(|actor| actor.state.position) else { return &[] };
        for (id, incarnation, actor) in table.iter() {
            let [dx, dy, dz] = centre.to(&actor.state.position);
            let near = dx.abs() <= horizontal_m && dz.abs() <= horizontal_m && dy.abs() <= vertical_m;
            if id != own && !near {
                continue;
            }
            let rank = if id == own { -1.0 } else { dx * dx + dy * dy + dz * dz };
            self.offer(rank, actor.wire(id, incarnation, tick));
        }
        &self.wire[..self.len]
    }

    /// Takes the actor if there is room, or in place of the farthest if it is nearer.
    fn offer(&mut self, rank: f32, actor: ActorWire) {
        let place = if self.len < MAX_ACTORS {
            self.len += 1;
            self.len - 1
        } else {
            let (farthest, far) = self
                .rank
                .iter()
                .copied()
                .enumerate()
                .fold((0, f32::MIN), |most, (at, rank)| if rank > most.1 { (at, rank) } else { most });
            if rank >= far {
                return;
            }
            farthest
        };
        (self.rank[place], self.wire[place]) = (rank, actor);
    }
}

#[cfg(test)]
#[allow(clippy::cast_precision_loss)] // small counts and heights
mod tests {
    use std::time::Instant;

    use mork_core::content::{MAX_BODY_METRES, ServerLocal, SharedContent};
    use mork_core::movement::reach_columns;
    use mork_core::world::coords::MIN_Y;
    use mork_core::world::store::generated_chunk;
    use mork_core::world::worldgen::surface_height;

    use super::*;
    use crate::block::{test_block, test_options, test_shared, test_worldgen};

    /// A player `x` m along from the origin.
    fn walker(x: f32) -> Actor {
        let position = MorkPosition { chunk: [0; 3], offset: [x, 0.0, 0.0] };
        Actor::new(test_options(|_| {}).habitus_table.player_kind(), ActorState { position, ..ActorState::default() })
    }

    #[test]
    fn a_table_fills_refuses_and_reuses_what_was_let_go() {
        let mut table = ActorTable::new(2);
        assert_eq!(
            (table.spawn(walker(0.0)), table.spawn(walker(0.0)), table.spawn(walker(0.0))),
            (Some(0), Some(1), None)
        );
        table.despawn(0);
        assert!(table.get(0).is_none());
        assert_eq!(table.spawn(walker(0.0)), Some(0));
        assert_eq!(table.iter().map(|(id, _, _)| id).collect::<Vec<_>>(), [0, 1]);
    }

    #[test]
    fn a_slot_given_to_another_actor_is_another_incarnation() {
        let mut table = ActorTable::new(1);
        let id = table.spawn(walker(0.0)).expect("room");
        let first = table.iter().next().expect("one").1;
        table.despawn(id);
        table.spawn(walker(0.0)).expect("room");
        let second = table.iter().next().expect("one").1;
        assert_ne!(first, second);
        for _ in 0..INCARNATIONS {
            table.despawn(id);
            table.spawn(walker(0.0)).expect("room");
        }
        assert_eq!(table.iter().next().expect("one").1, second, "the count wraps as the wire's does");
    }

    fn ids(told: &[ActorWire]) -> Vec<u16> {
        let mut ids: Vec<u16> = told.iter().map(|actor| actor.id).collect();
        ids.sort_unstable();
        ids
    }

    #[test]
    fn a_client_is_told_of_its_own_actor_and_those_within_its_interest() {
        let mut table = ActorTable::new(4);
        let own = table.spawn(walker(1.0)).expect("room");
        let near = table.spawn(walker(3.0)).expect("room");
        let far = table.spawn(walker(7.9)).expect("room");
        let mut interest = Interest::new();
        assert_eq!(ids(interest.select(&table, own, 0, 5.0, 5.0)), [own, near]);
        assert_eq!(ids(interest.select(&table, own, 0, 0.0, 5.0)), [own], "interest of nothing is still itself");
        assert_eq!(ids(interest.select(&table, far, 0, 2.0, 5.0)), [far]);
        assert_eq!(
            ids(interest.select(&table, 3, 0, 5.0, 5.0)),
            [] as [u16; 0],
            "a client with no actor hears of none"
        );
    }

    #[test]
    fn what_a_datagram_cannot_hold_is_the_farthest_left_out() {
        let mut table = ActorTable::new(MAX_ACTORS + 10);
        let own = table.spawn(walker(0.0)).expect("room");
        // Far ones first, so that nearer ones must displace them.
        for step in (1..=MAX_ACTORS + 9).rev() {
            table.spawn(walker(step as f32 * 0.01)).expect("room");
        }
        let mut interest = Interest::new();
        let told = interest.select(&table, own, 0, 100.0, 100.0);
        assert_eq!(told.len(), MAX_ACTORS);
        assert!(told.iter().any(|actor| actor.id == own));
        let farthest = told.iter().map(|actor| actor.state.position.offset[0]).fold(0.0, f32::max);
        assert!(
            farthest <= (MAX_ACTORS as f32 - 1.0) * 0.01 + 1e-4,
            "the nearest {MAX_ACTORS} are told, not {farthest}"
        );
    }

    #[test]
    fn an_actor_is_told_its_last_build_aged_to_the_tick_and_no_older_than_the_wire_says() {
        let mut table = ActorTable::new(1);
        let own = table.spawn(walker(0.0)).expect("room");
        let mut interest = Interest::new();
        let told = |interest: &mut Interest, table: &ActorTable, tick| interest.select(table, own, tick, 1.0, 1.0)[0];
        assert_eq!(told(&mut interest, &table, 9).last_build, None, "nothing built yet");
        table.get_mut(own).expect("spawned").last_build = Some(Built { kind: BuildKind::Place, tick: 100 });
        for (tick, age) in [(100, 0), (101, 1), (355, 255), (65_634, 65_534), (65_635, 65_535), (u64::MAX, 65_535)] {
            let last = told(&mut interest, &table, tick).last_build;
            assert_eq!(last, Some(LastBuild { kind: BuildKind::Place, age }), "at tick {tick}");
        }
    }

    #[test]
    fn an_actor_is_told_wielding_its_item_and_spawns_empty_handed() {
        let mut table = ActorTable::new(1);
        let own = table.spawn(walker(0.0)).expect("room");
        let mut interest = Interest::new();
        assert_eq!(interest.select(&table, own, 1, 1.0, 1.0)[0].wielded, 0, "an empty hand until a kit is given");
        table.get_mut(own).expect("spawned").wielded = 7;
        assert_eq!(interest.select(&table, own, 2, 1.0, 1.0)[0].wielded, 7);
    }

    #[test]
    fn the_widest_box_content_allows_covers_the_columns_the_spawn_search_keeps() {
        let widest = MorkHabitus { radius: MAX_BODY_METRES / 2.0, ..*test_options(|_| {}).habitus_table.player() };
        assert_eq!(usize::try_from(2 * reach_columns(&widest) + 1), Ok(MAX_BODY_VOXELS));
    }

    /// The voxel columns the box of a player standing in the middle of (`x`, `z`) covers.
    fn covered(habitus: &MorkHabitus, x: i32, z: i32) -> impl Iterator<Item = (i32, i32)> + Clone {
        let reach = reach_columns(habitus);
        (-reach..=reach).flat_map(move |dz| (-reach..=reach).map(move |dx| (x + dx, z + dz)))
    }

    /// Whether `state` stands on what its box covers, with nothing solid in its box or above it.
    fn stands_clear(habitus: &MorkHabitus, state: &ActorState, world: &ChunkStore, table: &MorkBlockTable) -> bool {
        let solid = |(x, z): (i32, i32), y| table.solid(world.block(VoxelPos::new(x, y, z)));
        let [x, feet, z] = state.position.voxel();
        let columns = covered(habitus, x, z);
        columns.clone().any(|column| solid(column, feet - 1))
            && columns.flat_map(|column| (feet..MAX_Y).map(move |y| (column, y))).all(|(column, y)| !solid(column, y))
    }

    #[test]
    fn each_seat_spawns_standing_in_a_column_of_its_own_along_x() {
        let players = ServerPlayersContent {
            input_lead_ticks: 4,
            stale_after_ticks: 4,
            spawn_x: 10,
            spawn_z: 5,
            spawn_spacing_voxels: 40,
            keep_character_after_s: 0,
        };
        let (options, table) = (test_options(|_| {}), test_shared().table());
        let habitus = options.habitus_table.player();
        let world = ChunkStore::new(7, *test_worldgen(), table.kinds, 1);
        for (seat, x) in [(0, 10), (1, 50), (2, 90)] {
            let state = spawn_state(&players, habitus, seat, &world, &table);
            let [vx, _, vz] = state.position.voxel();
            assert_eq!((vx, vz), (x, 5), "seat {seat}'s column");
            assert!(state.grounded && state.position.is_valid());
            assert!(stands_clear(habitus, &state, &world, &table), "seat {seat} stands on what its box covers, clear");
        }
    }

    /// The test set's world with `voxels` of its spawn row set to stone, as a griefer builds them.
    fn built(voxels: impl Iterator<Item = VoxelPos>) -> (crate::ServerOptions, ChunkStore) {
        let options = test_options(|_| {});
        let (seed, table) = (options.content.world.terrain_seed, test_shared().table());
        let mut world = ChunkStore::new(seed, *test_worldgen(), table.kinds, 512);
        for at in voxels {
            world
                .edit(at, test_block("stone"), |blocks| *blocks = *generated_chunk(test_worldgen(), seed, at.chunk()))
                .expect("room for the build");
        }
        (options, world)
    }

    /// A pillar to the world's last voxel in a column the spawn's box covers leaves the box no room
    /// anywhere over the ground: the player stands on the world's floor, inside the world, found
    /// without a search of the ground under it.
    #[test]
    fn a_pillar_to_the_top_of_the_world_by_a_spawn_puts_the_player_on_the_world_s_floor() {
        let (spawn_x, spawn_z) = {
            let players = &test_options(|_| {}).content.players;
            (players.spawn_x, players.spawn_z)
        };
        let table = test_shared().table();
        let unbuilt =
            ChunkStore::new(test_options(|_| {}).content.world.terrain_seed, *test_worldgen(), table.kinds, 1);
        let ground = unbuilt.topmost_below(VoxelPos::new(spawn_x + 1, MAX_Y, spawn_z), |block| table.solid(block));
        let (options, world) = built((ground + 1..MAX_Y).map(|y| VoxelPos::new(spawn_x + 1, y, spawn_z)));
        let started = Instant::now();
        let state = spawn_state(&options.content.players, options.habitus_table.player(), 0, &world, &table);
        let took = started.elapsed();
        println!("a pillar from {ground} to the top of the world: found in {took:?}");
        assert_eq!(state.position.voxel(), [spawn_x, MIN_Y, spawn_z], "on the world's floor");
        assert!(state.grounded && state.position.is_valid());
    }

    /// A roof over the spawn at the world's top leaves no room on it: the player stands on the
    /// ground under it, as it would with no roof.
    #[test]
    fn a_roof_at_the_top_of_the_world_over_a_spawn_puts_the_player_under_it() {
        let options = test_options(|_| {});
        let (players, habitus, table) =
            (&options.content.players, options.habitus_table.player(), test_shared().table());
        let unbuilt = ChunkStore::new(options.content.world.terrain_seed, *test_worldgen(), table.kinds, 1);
        let open = spawn_state(players, habitus, 0, &unbuilt, &table);
        let roof = covered(habitus, players.spawn_x, players.spawn_z).map(|(x, z)| VoxelPos::new(x, MAX_Y - 2, z));
        let (_, world) = built(roof);
        let state = spawn_state(players, habitus, 0, &world, &table);
        assert_eq!(state.position, open.position, "on the ground under the roof");
        assert!(state.grounded);
    }

    /// Where the test set's seats spawn along its row: on the ground of the column, not on a rock
    /// floating over it, so that the scenarios walk on ground. The seats at the set's spacing, and
    /// those of the scenarios that crowd their players closer, two and four voxels apart.
    #[test]
    fn the_test_set_s_spawn_row_stands_on_the_ground() {
        let options = test_options(|_| {});
        let players = &options.content.players;
        let table = test_shared().table();
        let seed = options.content.world.terrain_seed;
        let world = ChunkStore::new(seed, *test_worldgen(), table.kinds, 1);
        let seats = i32::try_from(options.content.capacity.players).expect("a few seats");
        let columns = [players.spawn_spacing_voxels, 2, 4]
            .into_iter()
            .flat_map(|spacing| (0..seats).map(move |seat| players.spawn_x + seat * spacing));
        for x in columns {
            let row = ServerPlayersContent { spawn_x: x, spawn_spacing_voxels: 0, ..*players };
            let state = spawn_state(&row, options.habitus_table.player(), 0, &world, &table);
            let [_, feet, _] = state.position.voxel();
            // A rock floats over the ground with air under it; the ground has rock under it for as
            // deep as a few metres down.
            let solid = |(x, z): (i32, i32), y| table.solid(world.block(VoxelPos::new(x, y, z)));
            let on_ground = covered(options.habitus_table.player(), x, players.spawn_z)
                .filter(|&column| solid(column, feet - 1))
                .all(|column| (feet - 12..feet).all(|y| solid(column, y)));
            assert!(on_ground, "column {x} stands on a floating rock at {feet}");
        }
    }

    /// For the owner: where the shipped world's first seats stand against the seed's surface.
    #[test]
    #[ignore = "a table for the owner, not a check"]
    fn the_shipped_seats_spawn_heights() {
        let folder = mork_test_support::content::compiled("base");
        let shared = SharedContent::load(&folder).expect("the base set's shared content loads");
        let ServerLocal { server: content } = ServerLocal::load(&folder, &shared).expect("the base set loads");
        let (table, worldgen, habitus_table) = (shared.table(), shared.worldgen(), shared.actors().habitus_table());
        let seed = content.world.terrain_seed;
        let world = ChunkStore::new(seed, worldgen, table.kinds, 1);
        let players = &content.players;
        println!(
            "seed {seed}, spawn ({}, {}), spacing {}",
            players.spawn_x, players.spawn_z, players.spawn_spacing_voxels
        );
        // Where a player fell to from the old spawn, 6 m over the seed's surface of its column: the
        // highest solid voxel under that of the columns its box covers.
        let voxels_per_metre = 1.0 / f64::from(mork_core::world::coords::VOXEL_METRES);
        println!("seat      x  surface  landed  stands  higher (m)");
        for seat in 0..16 {
            let state = spawn_state(players, habitus_table.player(), seat, &world, &table);
            let [x, feet, z] = state.position.voxel();
            let surface = surface_height(seed, x, z);
            #[allow(clippy::cast_possible_truncation)]
            let from = surface + (6.0 * voxels_per_metre) as i32;
            let landed = covered(habitus_table.player(), x, z)
                .map(|(x, z)| world.topmost_below(VoxelPos::new(x, from, z), |block| table.solid(block)))
                .max()
                .expect("a column")
                + 1;
            let higher = f64::from(feet - landed) / voxels_per_metre;
            println!("{seat:4} {x:6} {surface:8} {landed:7} {feet:7} {higher:10.1}");
        }
    }
}
