//! The search for a place on faceted ground, which asks its shaft first, against the facets alone: the same places.
#![allow(clippy::cast_precision_loss, reason = "a place within a chunk")]

use std::collections::VecDeque;
use std::thread::ScopedJoinHandle;

use mork_core::actors::position::MorkPosition;
use mork_core::content::{MAX_BODY_METRES, ServerPlayersContent};
use mork_core::movement::ActorState;
use mork_core::movement::facets;
use mork_core::world::block::MorkBlockTable;
use mork_core::world::coords::{MAX_Y, MIN_Y, SHIFT, VOXEL_METRES, VoxelPos};
use mork_core::world::map::square_of;
use mork_core::world::plants::{ColumnPlants, Plant, PlantId, PlantKind, PlantRemovalStore, PlantRules, Pool};
use mork_core::world::store::{ChunkStore, SavedChunk};
use mork_core::world::voxel::{RampMode, Voxel};
use mork_core::world::{ChunkPos, ColumnPos};
use mork_test_support::thread_allocations;

use super::shaft::tests::{Draw, Land, words};
use super::*;

struct Fixture {
    land: Land,
    rules: PlantRules,
    removals: PlantRemovalStore,
    player: facets::Reach,
    hunter: facets::Reach,
    words: Vec<Voxel>,
}

/// What each sort of asker is given: a mob arriving, a new player, one who returns and a mob restored.
type Given = [Option<ActorState>; 4];

impl Fixture {
    fn load() -> Self {
        let land = Land::load();
        let actors = land.shared.actors();
        let kind = (0..=u8::MAX)
            .find(|&kind| kind != 0 && actors.habitus_table().of(kind).is_some_and(|h| h.flight().is_none()))
            .expect("a walking mob");
        Self {
            player: land.reach(actors.habitus_table().player()),
            hunter: land.reach(actors.habitus_table().of(kind).expect("found")),
            rules: land.shared.plants().expect("new-ground has plant rules"),
            removals: PlantRemovalStore::new(0, 0),
            words: words(&land.table, land.shared.worldgen().rock),
            land,
        }
    }

    fn room(&self) -> PlacingRoom {
        PlacingRoom::new(&self.land.table)
    }

    /// A room whose searches ask the facets alone.
    fn alone(&self) -> PlacingRoom {
        let mut room = self.room();
        room.ground.alone = true;
        room
    }

    fn mob(&self, room: &mut PlacingRoom, store: &ChunkStore, [x, z]: [i32; 2]) -> Option<ActorState> {
        let (rules, removals) = (Some(&self.rules), Some(&self.removals));
        spawn_mob_state_faceted(room, x, z, 0.0, &self.hunter, store, &self.land.table, rules, removals).0
    }

    fn seat(&self, room: &mut PlacingRoom, store: &ChunkStore, [x, z]: [i32; 2], seat: usize) -> Option<ActorState> {
        let players = ServerPlayersContent { spawn_x: x, spawn_z: z, ..self.land.content.players };
        let (rules, removals) = (Some(&self.rules), Some(&self.removals));
        spawn_state_faceted(room, &players, &self.player, seat, store, &self.land.table, rules, removals)
    }

    fn rejoin(&self, room: &mut PlacingRoom, store: &ChunkStore, left: ActorState) -> ActorState {
        let (rules, removals) = (Some(&self.rules), Some(&self.removals));
        rejoin_state_faceted(room, left, &self.player, store, &self.land.table, rules, removals)
    }

    fn all(&self, room: &mut PlacingRoom, store: &ChunkStore, at: [i32; 2], left: ActorState) -> Given {
        let (rules, removals) = (Some(&self.rules), Some(&self.removals));
        [
            self.mob(room, store, at),
            self.seat(room, store, at, 0),
            Some(self.rejoin(room, store, left)),
            Some(restore_mob_state_faceted(room, left, &self.player, store, &self.land.table, rules, removals)),
        ]
    }

    /// The plants of the chunk columns within `chunks` of the one (`x`, `z`) lies in.
    fn plants_about(&self, store: &ChunkStore, [x, z]: [i32; 2], chunks: i32) -> Vec<(PlantId, Plant)> {
        let mut all = Vec::new();
        for cz in (z >> SHIFT) - chunks..=(z >> SHIFT) + chunks {
            for cx in (x >> SHIFT) - chunks..=(x >> SHIFT) + chunks {
                let at = ColumnPos::new(cx, cz);
                let of = store.with_square(square_of(at.key()), |map, built, seed| {
                    ColumnPlants::of(map, &self.rules, built, seed, at, 0)
                });
                all.extend(of.expect("the square is there").iter(at));
            }
        }
        all
    }

    fn surface(&self, store: &ChunkStore, x: i32, z: i32) -> i32 {
        store.seed_top(x, z, |block| self.land.table.solid(block))
    }
}

/// A position in the middle of the voxel column (`x`, `z`), its feet at the bottom of row `y`.
fn standing(x: i32, y: i32, z: i32) -> ActorState {
    let mut position = MorkPosition { chunk: [x, y, z].map(|v| v >> SHIFT), offset: [0.0; 3] };
    position.offset = [x, y, z].map(|v| (v & 15) as f32 * VOXEL_METRES);
    position.offset[0] += VOXEL_METRES / 2.0;
    position.offset[2] += VOXEL_METRES / 2.0;
    ActorState { position, ..ActorState::default() }
}

/// The env's number `name`, or `or`: a longer comparison is run by hand with these set.
#[allow(clippy::disallowed_methods, reason = "a longer run by hand, never set by the gate")]
fn number(name: &str, or: u32) -> u32 {
    std::env::var(name).ok().map_or(or, |n| n.parse().expect("a number"))
}

/// A number below `n`, as an index.
fn few(n: u32, draw: &mut Draw) -> usize {
    usize::try_from(draw.below(n)).expect("small")
}

/// One drawn build near a site: the ground with it, the place searched and the state an asker left there in.
fn drawn(fixture: &Fixture, draw: &mut Draw, [sx, sz]: [i32; 2], build: u32) -> (ChunkStore, [i32; 2], ActorState) {
    let dug = fixture.words[1];
    let [x, z] = [sx + draw.below(200) - 100, sz + draw.below(200) - 100];
    let mut store = fixture.land.store(sx, sz);
    // In a wood, the first of each site, and among whatever else.
    let tree = fixture.plants_about(&store, [x, z], 2).first().map(|(_, p)| p.centre_units());
    let [x, z] = match tree {
        Some(at) if build.is_multiple_of(2) => at.map(|v| i32::try_from(v / i64::from(facets::VOXEL)).expect("near")),
        _ => [x, z],
    };
    let ground = fixture.surface(&store, x, z);
    let to_the_top = draw.below(4) == 0;
    let low = (ground - draw.below(30)).max(MIN_Y);
    let up = if to_the_top { MAX_Y } else { (ground + draw.below(40)).min(MAX_Y) };
    let kinds: Vec<Voxel> = (0..=draw.below(4)).map(|_| fixture.words[few(11, draw)]).collect();
    let apart = 1 + draw.below(if to_the_top { 5 } else { 6 });
    let strewn = !to_the_top && draw.below(2) == 0;
    let share = 1 + draw.below(100);
    let whole = to_the_top || draw.below(2) == 0;
    // Bare ground now and then.
    let bare = draw.below(8) == 0;
    let pockets: Vec<[i32; 6]> = (0..draw.below(4))
        .map(|_| {
            let rows = u32::try_from((up - low).max(1)).expect("over");
            let at = [draw.below(13) - 6, low + draw.below(rows), draw.below(13) - 6];
            let size = [1 + draw.below(3), 2 + draw.below(5), 1 + draw.below(3)];
            [at[0], at[1], at[2], at[0] + size[0], at[1] + size[1], at[2] + size[2]]
        })
        .collect();
    let digging = draw.below(3) == 0;
    let mut voxels = Vec::new();
    for y in low..if bare { low } else { up } {
        for vz in z - 9..=z + 9 {
            for vx in x - 9..=x + 9 {
                let at = [vx - x, y, vz - z];
                let voxel = if pockets.iter().any(|p| (0..3).all(|i| p[i] <= at[i] && at[i] < p[i + 3])) {
                    Some(dug)
                } else if if strewn {
                    draw.below(100) < share && draw.below(3) == 0
                } else {
                    (y - low) % apart == 0 && (whole || draw.below(100) <= 97)
                } {
                    Some(kinds[few(u32::try_from(kinds.len()).expect("few"), draw)])
                } else {
                    (digging && y <= ground).then_some(dug)
                };
                voxels.extend(voxel.map(|voxel| (VoxelPos::new(vx, y, vz), voxel)));
            }
        }
    }
    fixture.land.lay(&mut store, voxels);
    let rows = u32::try_from((up - low).max(1)).expect("over");
    let left = standing(x, low + draw.below(rows), z);
    (store, [x, z], left)
}

/// How many builds the facets alone may be asked about at once, which bounds what a longer run holds.
const AT_ONCE: usize = 8;

/// Counts of askers, of those given a place and of those given one elsewhere than they were.
type Counts = [usize; 3];

/// Builds of every sort round places all over the map, pockets in them that a body may just fit in: every asker is
/// given what the facets alone give. `MORK_SEARCH_SEED`, `MORK_SEARCH_SITES` and `MORK_SEARCH_BUILDS` set a longer run.
///
/// Asking the facets alone is nearly all of the time, most of it over the few builds that reach the world's top, so
/// each build is asked so on a thread of its own. The search under test is asked in turn, of one room.
#[test]
fn the_search_answers_as_the_facets_alone_do() {
    let fixture = Fixture::load();
    let (sites, builds) = (number("MORK_SEARCH_SITES", 3), number("MORK_SEARCH_BUILDS", 6));
    let seed = number("MORK_SEARCH_SEED", 1);
    let mut draw = Draw(u64::from(seed) << 32);
    // One room for every search, so that what one leaves in it meets the next.
    let mut room = fixture.room();
    let mut counts: Counts = [0; 3];
    std::thread::scope(|scope| {
        let mut add = |of: ScopedJoinHandle<'_, Counts>| match of.join() {
            Ok(of) => counts.iter_mut().zip(of).for_each(|(sum, n)| *sum += n),
            Err(panic) => std::panic::resume_unwind(panic),
        };
        let mut at_once = VecDeque::new();
        for site in 0..sites {
            let [sx, sz] = [draw.below(4000) - 2000, draw.below(4000) - 2000];
            for build in 0..builds {
                let (store, [x, z], left) = drawn(&fixture, &mut draw, [sx, sz], build);
                let given = fixture.all(&mut room, &store, [x, z], left);
                if at_once.len() == AT_ONCE {
                    add(at_once.pop_front().expect("full"));
                }
                let fixture = &fixture;
                at_once.push_back(scope.spawn(move || {
                    let as_alone = fixture.all(&mut fixture.alone(), &store, [x, z], left);
                    let kinds = fixture.land.table.kinds;
                    assert_eq!(given, as_alone, "seed {seed} site {site} build {build} at {x} {z}, table {kinds}");
                    let moved = given.iter().flatten().filter(|state| state.position != left.position).count();
                    [given.len(), given.iter().flatten().count(), moved]
                }));
            }
        }
        at_once.into_iter().for_each(add);
    });
    let [asked, found, moved] = counts;
    println!("asked {asked}, found a place {found}, of them moved {moved}");
    assert!(found * 4 > asked && moved > 0, "the builds leave places to find: {asked} {found} {moved}");
}

/// Where the facets alone give a place, so does the search, in a case built so that a higher place lies out of the
/// upper end's reach.
fn same_as_alone(fixture: &Fixture, store: &ChunkStore, [x, z]: [i32; 2], over: Ground) -> ActorState {
    let ask = |room: &mut PlacingRoom| {
        let (rules, removals) = (Some(&fixture.rules), Some(&fixture.removals));
        let (table, player) = (&fixture.land.table, &fixture.player);
        spawn_state_at_faceted(room, x, z, 2, over, player, store, table, rules, removals).0.expect("a place")
    };
    let as_alone = ask(&mut fixture.alone());
    assert_eq!(ask(&mut fixture.room()), as_alone);
    as_alone
}

/// A column of cube from the ground to the world's top: no place in its column or the two beside it.
fn pillar(fixture: &Fixture, store: &ChunkStore, x: i32, z: i32) -> Vec<(VoxelPos, Voxel)> {
    let cube = fixture.land.cube();
    (fixture.surface(store, x, z) - 2..MAX_Y).map(|y| (VoxelPos::new(x, y, z), cube)).collect()
}

/// A pit dug beside a boulder that reaches over it, after a first column that fails: the place is the pit's floor, as
/// the facets alone give it, not the boulder's top above where the column's search begins.
#[test]
fn a_boulder_over_a_pit_does_not_take_the_place_on_its_floor() {
    let fixture = Fixture::load();
    let players = &fixture.land.content.players;
    let probe = fixture.land.store(players.spawn_x, players.spawn_z);
    let voxel = i64::from(facets::VOXEL);
    let kind = |plant: &Plant| -> PlantKind { *fixture.rules.kind(plant.kind) };
    let boulder = fixture
        .plants_about(&probe, [players.spawn_x, players.spawn_z], 20)
        .into_iter()
        .map(|(_, plant)| plant)
        .filter(|p| kind(p).flat_top() && i64::from(kind(p).radius_units()) >= voxel)
        .max_by_key(|p| kind(p).radius_units())
        .expect("a boulder near the spawn");
    let [px, pz] = boulder.centre_units().map(|v| i32::try_from(v.div_euclid(voxel)).expect("near"));
    let mut store = fixture.land.store(px, pz);
    let ground = fixture.surface(&store, px, pz);
    let floor = ground - 16;
    let mut voxels = pillar(&fixture, &store, px - 2, pz);
    for vx in px - 1..=px + 1 {
        for vz in pz - 1..=pz + 1 {
            voxels.extend((floor + 1..ground + 24).map(|y| (VoxelPos::new(vx, y, vz), fixture.words[1])));
        }
    }
    fixture.land.lay(&mut store, voxels);
    let given = same_as_alone(&fixture, &store, [px - 2, pz], Ground::Whole);
    let [gx, gy, gz] = given.position.voxel();
    assert_eq!([gx, gz], [px, pz]);
    assert!(gy < ground - 8, "on the pit's floor, under the boulder: {gy} {floor} {ground}");
}

/// Beside a building, after a first column that fails, the place is on its roof: the column's search begins over what
/// the building adds to the land.
#[test]
fn a_roof_beside_a_failing_column_is_the_place() {
    let fixture = Fixture::load();
    // Before a brick house of the first village (`content/sets/places.ts`).
    let door = [-700, 564];
    let probe = fixture.land.store(door[0], door[1]);
    let table: &MorkBlockTable = &fixture.land.table;
    let mut alone = fixture.alone();
    // The first column about the spawn, one of a building, whose place is well over the land.
    let roof = (0..48_i32)
        .flat_map(|r| (-r..=r).flat_map(move |a| [[a, -r], [a, r], [-r, a], [r, a]]))
        .map(|[a, b]| [door[0] + 2 * a, door[1] + 2 * b])
        .find(|&[x, z]| {
            let ground = super::shaft::tests::surface(&probe, x, z);
            let top = probe.topmost_below(VoxelPos::new(x, MAX_Y - 1, z), |block| table.solid(block));
            top >= ground + 5 && {
                let (rules, removals) = (Some(&fixture.rules), Some(&fixture.removals));
                spawn_state_at_faceted(
                    &mut alone,
                    x,
                    z,
                    0,
                    Ground::Seed,
                    &fixture.player,
                    &probe,
                    table,
                    rules,
                    removals,
                )
                .0
                .is_some_and(|state| state.position.voxel()[1] >= ground + 5)
            }
        });
    let [x, z] = roof.expect("a roof near the spawn");
    let mut store = fixture.land.store(x, z);
    let voxels = pillar(&fixture, &store, x - 2, z);
    fixture.land.lay(&mut store, voxels);
    let given = same_as_alone(&fixture, &store, [x - 2, z], Ground::Seed);
    assert!(
        given.position.voxel()[1] >= super::shaft::tests::surface(&probe, x, z) + 5,
        "{:?}",
        given.position.voxel()
    );
}

/// A stack of floors from the world's top to the land round (`x`, `z`), no body fitting between two.
fn stack(fixture: &Fixture, store: &mut ChunkStore, [x, z]: [i32; 2], apart: usize, mut of: impl FnMut() -> Voxel) {
    let mut voxels = Vec::new();
    for vz in z - 10..=z + 10 {
        for vx in x - 10..=x + 10 {
            let land = fixture.surface(store, vx, vz);
            voxels.extend((land + 1..MAX_Y).rev().step_by(apart).map(|y| (VoxelPos::new(vx, y, vz), of())));
        }
    }
    fixture.land.lay(store, voxels);
}

/// Where no place is to be had, the facets are asked about chunks a number of times that follows the places tried, not
/// the hundreds of hollows over each.
#[test]
fn a_failing_search_asks_the_facets_a_bounded_number_of_times() {
    let fixture = Fixture::load();
    let players = &fixture.land.content.players;
    let [x, z] = [players.spawn_x, players.spawn_z];
    let mut room = fixture.room();
    let mut draw = Draw(7);
    let asks = |room: &mut PlacingRoom, store: &ChunkStore| {
        let before = room.ground.asked.get();
        assert_eq!(fixture.mob(room, store, [x, z]), None);
        let mob = room.ground.asked.get() - before;
        let left = standing(x, fixture.surface(store, x, z) + 40, z);
        assert_eq!(fixture.rejoin(room, store, left), left);
        [mob, room.ground.asked.get() - before - mob]
    };
    let mut store = fixture.land.store(x, z);
    stack(&fixture, &mut store, [x, z], 4, || fixture.land.cube());
    let cubes = asks(&mut room, &store);
    let mut store = fixture.land.store(x, z);
    stack(&fixture, &mut store, [x, z], 2, || fixture.words[2 + usize::try_from(draw.below(9)).expect("small")]);
    let mixed = asks(&mut room, &store);
    println!("cubes {cubes:?}, mixed {mixed:?}");
    // About twice what is measured, a mob's and a rejoin's; with the voxels not asked first it is thousands.
    assert!(cubes[0] <= 40 && cubes[1] <= 400 && mixed[0] <= 40 && mixed[1] <= 400, "{cubes:?} {mixed:?}");
}

/// The one place in a world filled to its top is in a tree's trunk, which the shaft knows nothing of: the search fails
/// with the tree and finds it without, and asks the facets about chunks few times as it fails.
#[test]
fn a_trunk_alone_can_leave_no_place() {
    let mut fixture = Fixture::load();
    let players = &fixture.land.content.players;
    let probe = fixture.land.store(players.spawn_x, players.spawn_z);
    let (id, tree) = fixture
        .plants_about(&probe, [players.spawn_x, players.spawn_z], 6)
        .into_iter()
        .find(|(_, p)| !fixture.rules.kind(p.kind).flat_top())
        .expect("a tree near the spawn");
    let [x, z] = tree.centre_units().map(|v| i32::try_from(v.div_euclid(i64::from(facets::VOXEL))).expect("near"));
    let mut store = fixture.land.store(x, z);
    let columns = || (z - 10..=z + 10).flat_map(move |vz| (x - 10..=x + 10).map(move |vx| [vx, vz]));
    let low = columns().map(|[vx, vz]| fixture.surface(&store, vx, vz)).min().expect("columns");
    let floor = fixture.surface(&store, x, z) + 1;
    // Cube all round, but for a pocket the hunter's height in the trunk's column and the eight about it.
    let voxels: Vec<_> = columns()
        .flat_map(|[vx, vz]| (low - 1..MAX_Y).map(move |y| [vx, y, vz]))
        .map(|[vx, y, vz]| {
            let open = (vx - x).abs() <= 1 && (vz - z).abs() <= 1 && (floor..floor + 5).contains(&y);
            (VoxelPos::new(vx, y, vz), if open { fixture.words[1] } else { fixture.land.cube() })
        })
        .collect();
    fixture.land.lay(&mut store, voxels);
    let mut room = fixture.room();
    assert_eq!(fixture.mob(&mut room, &store, [x, z]), None, "the trunk is in the way");
    let asked = room.ground.asked.get();
    fixture.removals = PlantRemovalStore::new(0, 1);
    fixture.removals.remove(id, Pool::FellingPool).expect("room for the one");
    let given = fixture.mob(&mut room, &store, [x, z]).expect("nothing but the trunk was in the way");
    assert_eq!(given.position.voxel(), [x, floor, z]);
    println!("by a trunk {asked}");
    // About twice what is measured.
    assert!((1..=4).contains(&asked), "{asked}");
}

/// The first search of a process that fails, in the first chunk edited, takes nothing from the heap.
#[test]
fn the_first_failing_search_allocates_nothing() {
    let fixture = Fixture::load();
    let players = &fixture.land.content.players;
    let [x, z] = [players.spawn_x, players.spawn_z];
    let mut store = fixture.land.store(x, z);
    stack(&fixture, &mut store, [x, z], 4, || fixture.land.cube());
    let left = standing(x, fixture.surface(&store, x, z) + 40, z);
    let mut room = fixture.room();
    let before = thread_allocations();
    let given = (fixture.mob(&mut room, &store, [x, z]), fixture.rejoin(&mut room, &store, left));
    let taken = thread_allocations() - before;
    assert_eq!(given, (None, left));
    assert_eq!(taken, 0, "allocations in the search");
}

/// Of the widest body there may be, over a world filled from a little over the land to its top: the one room is in the
/// last place the search tries, and each asker finds it.
#[test]
fn a_late_place_is_found() {
    let mut fixture = Fixture::load();
    let widest =
        MorkHabitus { radius: MAX_BODY_METRES / 2.0, ..*fixture.land.shared.actors().habitus_table().player() };
    let reach = facets::Reach::of(&widest, fixture.land.content.tick_hz, facets::Limit::FIFTY_DEGREES);
    (fixture.player, fixture.hunter) = (reach, reach);
    let reach_cols = facets::reach_columns(&widest);
    let search = search_columns_faceted(0, &widest);
    let edge = i32::try_from(EDGE).expect("a chunk is a handful of voxels");
    let players = &fixture.land.content.players;
    let [x, z] = [players.spawn_x, players.spawn_z].map(|v| v.div_euclid(edge) * edge);
    let mut room = fixture.room();
    let slab = Voxel::new(fixture.land.shared.worldgen().slab, RampMode::Off).expect("a slab fits a voxel word");
    let dug = fixture.words[1];
    let past = search + reach_cols + 1;
    // The last column a row tries is `search` back along x, and the last row `search` back along z.
    let filled = |cave: Option<[i32; 3]>| {
        let mut store = fixture.land.store(x, z);
        let ground = fixture.surface(&store, x, z);
        let low = (ground >> SHIFT) + 2;
        for chunk_y in (ground >> SHIFT) - 1..MAX_Y >> SHIFT {
            for chunk_z in (z - past) >> SHIFT..=(z + past) >> SHIFT {
                for chunk_x in (x - past) >> SHIFT..=(x + past) >> SHIFT {
                    let mut saved = SavedChunk::empty();
                    saved.pos = ChunkPos::new(chunk_x, chunk_y, chunk_z);
                    saved.version = 1;
                    saved.blocks.fill(slab);
                    if let Some([cx, _, cz]) = cave.filter(|_| chunk_y == low) {
                        for wy in 0..edge {
                            for wz in cz - reach_cols..=cz + reach_cols {
                                for wx in cx - reach_cols..=cx + reach_cols {
                                    let at = VoxelPos::new(wx, low * edge + wy, wz);
                                    if at.chunk() == saved.pos {
                                        saved.blocks[at.index()] = dug;
                                    }
                                }
                            }
                        }
                    }
                    store.restore(&saved).expect("room for the chunk");
                }
            }
        }
        (store, low * edge)
    };
    let (solid, floor) = filled(None);
    let left = standing(x, floor, z);
    assert_eq!(fixture.mob(&mut room, &solid, [x, z]), None);
    let (one_row, _) = filled(Some([x - search, floor, z]));
    let mob = fixture.mob(&mut room, &one_row, [x, z]).expect("the mob's last place");
    assert_eq!(mob.position.voxel(), [x - search, floor, z]);
    assert_eq!(fixture.mob(&mut room, &solid, [x, z]), None);
    // A new player of seats in one column searches as far as a mob.
    let players = ServerPlayersContent { spawn_x: x, spawn_z: z, spawn_spacing_voxels: 0, ..*players };
    let seat = spawn_state_faceted(&mut room, &players, &reach, 0, &one_row, &fixture.land.table, None, None);
    assert_eq!(seat.expect("the seat's last place").position.voxel(), [x - search, floor, z]);
    let (last_row, _) = filled(Some([x - search, floor, z - search]));
    let back = fixture.rejoin(&mut room, &last_row, left);
    assert_eq!(back.position.voxel(), [x - search, floor, z - search]);
}

/// What a search keeps of a voxel column's tops is that column's own, and goes with the search. A row of places covers
/// more columns along x than along z.
#[test]
fn the_kept_tops_are_each_columns_own_and_go_with_their_search() {
    let mut tops = ColumnTops::new();
    let size = [7, 3];
    for (search, low) in (0..).zip([[10, -4], [10, -4], [-30, 8]]) {
        tops.open(low, size);
        let columns = (0..size[1]).flat_map(|dz| (0..size[0]).map(move |dx| [low[0] + dx, low[1] + dz]));
        for [x, z] in columns.clone() {
            assert_eq!(tops.of(x, z, || [x + search, z]), [x + search, z], "found anew at {x} {z}");
        }
        for [x, z] in columns {
            assert_eq!(tops.of(x, z, || unreachable!("kept")), [x + search, z]);
        }
    }
}
