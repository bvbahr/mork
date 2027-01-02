//! A porch and a chimney on the ground: bodies walk over the deck whichever way they come, a house with both asks for
//! no more ground than one without but for a row before its door, unless it is too wide for the cache, and nobody is set down on a chimney.

#![allow(clippy::float_arithmetic, reason = "ways a body walks, in metres")]

use std::collections::BTreeMap;
use std::sync::Arc;

use super::tests::ranges_answer_as_their_columns;
use super::tests::{
    ChunkGroundMap, TEST_SEED, columns, doors_give_back_their_accesses, find_sample_settlement_squares,
    target_from_access,
};
use super::*;
use crate::content::{BuildingsContent, MAX_BUILDING_FOOTPRINT, MorkHabitus, RoofDef, SharedContent};
use crate::movement::facets::Reach;
use crate::world::buildings::{DOOR_LANDING, OutworkAreas, enumerate_stretches};
use crate::world::chunk::air;
use crate::world::coords::VOXEL_METRES;
use crate::world::map::worst_square::{STANDING_AT, Shape, map};
use crate::world::map::{Builder, square_of};

pub(super) const HOUSE: &str = "mork.deadvox:slate_house";

pub(super) fn slate_set() -> SharedContent {
    SharedContent::load(&mork_test_support::content::compiled("trial-slate-house")).expect("the slate house's set")
}

/// The player, a zombie upright and one stooping.
fn bodies(set: &SharedContent) -> [(&'static str, Reach); 3] {
    let actors = set.actors();
    let upright = actors.kinds["mork.bestiary:zombie_1"].habitus;
    let stooping = MorkHabitus { height: 1.48, eye_height: 1.28, ..upright };
    [("the player", actors.kinds[&actors.player].habitus), ("a zombie", upright), ("a stooping zombie", stooping)]
        .map(|(name, habitus)| (name, Reach::of(&habitus, 30, facets::Limit::FIFTY_DEGREES)))
}

/// The middle of a voxel column or of a border between two, in metres.
fn metres(halves: i32) -> f64 {
    f64::from(halves) * f64::from(VOXEL_METRES) / 2.0
}

/// What a way on and off the deck goes past.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Past {
    /// Between the posts before the door, down its steps.
    Steps,
    /// Between two posts beside it.
    Posts,
    Sides,
}

/// A straight way over a deck, whose ends are in half voxels: from the wall outward, or from side to side.
struct Way {
    kind: Past,
    ends: [[i32; 2]; 2],
}

/// A house by itself on level ground.
struct Lone {
    ground: ChunkGroundMap,
    accesses: Vec<EntranceAccess>,
    deck: Area,
    floor: i32,
}

impl Lone {
    /// Puts the house of `spec` with its floor `drop` voxels over the ground, a step of its doors for each.
    fn new(lib: &CompiledLibrary, table: &MorkBlockTable, spec: &VariantSpec, drop: i32) -> Self {
        let origin = [40, 36, 40];
        let placed = lib.place(spec, origin);
        let level = origin[1] - drop;
        let accesses: Vec<_> = spec.entrances.iter().map(|e| access(lib, spec, origin, e, drop)).collect();
        let mut doors = Vec::new();
        let house = BuiltBuilding::new(placed, &accesses, &mut doors);
        let feet = [Foot::unbored(i64::from(level) * Q); 25];
        let mut chunks = BTreeMap::new();
        for pos in (0..3).flat_map(|y| (1..5).flat_map(move |z| (1..5).map(move |x| ChunkPos::new(x, y, z)))) {
            let low = pos.voxel(0);
            let mut ground = ChunkGround::new(nodes_from_feet(&feet, low.y));
            if house.overlaps_chunk(pos) {
                for index in 0..EDGE * EDGE * EDGE {
                    let at = local_xyz(index);
                    let [x, y, z] = [low.x + at.0 as i32, low.y + at.1 as i32, low.z + at.2 as i32];
                    let word = house.sample_voxel(lib, &doors, x, y, z, level);
                    if let Some(mark) = word.and_then(|word| voxel_mark(word, table)) {
                        ground.set_mark([at.0, at.1, at.2], Some(mark));
                    }
                }
            }
            chunks.insert(pos, ground);
        }
        let deck = lib.outwork_areas(&placed).deck.expect("a porch");
        Self { ground: ChunkGroundMap(chunks), accesses, deck, floor: origin[1] }
    }

    fn is_open(&self, x: i32, z: i32) -> bool {
        let at = VoxelPos::new(x, self.floor, z);
        let (lx, ly, lz) = local_xyz(at.index());
        self.ground.0[&at.chunk()].mark([lx, ly, lz]) != Some(Mark::Shaped(SolidShape::Post))
    }

    /// The front door, whose landing is the deck's.
    fn front(&self) -> &EntranceAccess {
        self.accesses.iter().find(|access| i32::from(access.landing) == PORCH_DEPTH).expect("a door on the porch")
    }

    /// The ways between the posts, from before the wall out past the deck, and the way along the deck from past one
    /// side to past the other.
    fn ways(&self) -> Vec<Way> {
        let door = self.front();
        let along_x = matches!(door.outward, Dir::Pz | Dir::Nz);
        let lateral = usize::from(!along_x);
        let across = |along: i32, out: i32| if along_x { [along, out] } else { [out, along] };
        // Half voxels out from the wall's outer side.
        let out = |halves: i32| {
            let (dx, dz) = door.outward.delta();
            2 * door.wall + 1 + (dx + dz) * (1 + halves)
        };
        let [first, last] = [self.deck.min[lateral], self.deck.max[lateral]];
        let outer = (out(2 * PORCH_DEPTH - 1) - 1) / 2;
        let open = |along: i32| {
            let [x, z] = across(along, outer);
            self.is_open(x, z)
        };
        let mut ways = Vec::new();
        let mut from = first;
        for along in first..=last {
            if along < last && open(along) {
                continue;
            }
            if along > from {
                let middle = from + along;
                let kind = if from < door.lat_min && door.lat_max < along { Past::Steps } else { Past::Posts };
                ways.push(Way { kind, ends: [across(middle, out(2)), across(middle, out(11))] });
            }
            from = along + 1;
        }
        assert_eq!(ways.len(), 2, "a deck with three posts, two of them at its ends");
        ways.push(Way { kind: Past::Sides, ends: [across(2 * first - 5, out(2)), across(2 * last + 5, out(2))] });
        ways
    }
}

/// What the placement makes of a door over level ground.
pub(super) fn access(
    lib: &CompiledLibrary,
    spec: &VariantSpec,
    origin: [i32; 3],
    e: &ExteriorEntrance,
    drop: i32,
) -> EntranceAccess {
    let plan = &lib.plans[usize::from(spec.plan_idx)];
    let look = usize::from(spec.look_idx);
    let (wall, lat) = if matches!(e.outward, Dir::Pz | Dir::Nz) { (1, 0) } else { (0, 1) };
    let at = |side: usize, local: i32| origin[2 * side] + local;
    let mut strip_walk_y = [origin[1]; MAX_ENTRANCE_STRIPS];
    let landing = usize::try_from(e.landing()).expect("a landing");
    for (step, walk) in (1..=drop).zip(&mut strip_walk_y[landing..]) {
        *walk -= step;
    }
    EntranceAccess {
        outward: e.outward,
        wall: at(wall, e.opening_min[wall]),
        lat_min: at(lat, e.opening_min[lat]),
        lat_max: at(lat, e.opening_max[lat]),
        floor_y: origin[1],
        landing: landing as u8,
        strip_count: landing as u8 + drop as u8,
        strip_walk_y,
        slab_block: plan.look_slab[look],
        foundation_block: plan.look_foundation[look],
        foundation_max_depth: plan.foundation_max_depth,
    }
}

/// In every length of the house, mirrored and not and in every turn, each body goes in and out by both doors, between
/// the posts either way and over the deck from side to side, with the deck level with the ground and a step over it.
/// From a deck two steps up it gets off by every side, and gets on by the door's steps alone.
#[test]
fn every_body_walks_between_a_porch_s_posts_and_off_its_sides() {
    let set = slate_set();
    let (lib, table, bodies) = (CompiledLibrary::compile(set.buildings(), set.blocks()), set.table(), bodies(&set));
    let plan = lib.plan_index(HOUSE).expect("the slate house");
    let mut cells = facets::Cells::new(facets::Limit::FIFTY_DEGREES);
    let mut walked = 0;
    for stretch in enumerate_stretches(&set.buildings().plans[HOUSE]) {
        let repeats: Vec<i32> = stretch.iter().map(|choice| choice.repeats).collect();
        for (mirror, turn) in [false, true].into_iter().flat_map(|mirror| (0..4).map(move |turn| (mirror, turn))) {
            let spec = lib.build_variant(plan, 0, 0, &repeats, mirror, turn);
            for drop in 0..3 {
                let house = Lone::new(&lib, &table, &spec, drop);
                let level = house.floor - drop;
                for (name, reach) in &bodies {
                    let what = format!("{name}, {repeats:?}, mirrored {mirror}, turn {turn}, {drop} up");
                    for access in &house.accesses {
                        let target = target_from_access(access);
                        let walks = facets::door_walkable(&mut cells, reach, &house.ground, &target);
                        assert!(walks, "{what}: the door to {:?}", access.outward);
                    }
                    for Way { kind, ends } in house.ways() {
                        let is_side = kind == Past::Sides;
                        let [near, far] = ends.map(|end| end.map(metres));
                        let mut goes = |from, from_y, to, to_y: i32| {
                            let came = facets::walks_straight(&mut cells, reach, &house.ground, from, from_y, to)?;
                            let over = came - f64::from(to_y) * f64::from(VOXEL_METRES);
                            walked += 1;
                            (over.abs() < 0.05).then_some(()).ok_or(format!("it comes to {over} m over"))
                        };
                        let middle = [0, 1].map(|axis| f64::midpoint(near[axis], far[axis]));
                        let ways = if is_side {
                            // Off by one side and by the other, and all the way over.
                            vec![(middle, house.floor, far, true), (middle, house.floor, near, true)]
                                .into_iter()
                                .chain([(near, level, far, false), (far, level, near, false)])
                                .collect()
                        } else {
                            vec![(near, house.floor, far, true), (far, level, near, false)]
                        };
                        for (from, from_y, to, is_off) in ways {
                            let to_y = if is_side || is_off { level } else { house.floor };
                            let came = goes(from, from_y, to, to_y);
                            let gets_there = is_off || drop < 2 || kind == Past::Steps;
                            assert_eq!(
                                came.is_ok(),
                                gets_there,
                                "{what}: past {kind:?}, from {from:?} to {to:?}: {came:?}"
                            );
                        }
                    }
                }
            }
        }
    }
    // Of the eight walks over a deck two steps up, those three are off it.
    assert_eq!(walked, 24 * 3 * (8 + 8 + 5), "the walks that get there");
}

/// Tries at the same spots with a porch and a chimney and without, by the lattice columns that miss the cache of a
/// square's making.
struct Tries<'a> {
    seed: u64,
    of: Square,
    list: &'a List,
    cache: FootCache<'static>,
    /// The house's set with both and without.
    maps: [Map; 2],
    /// How many stood both ways, and the most columns more that one of those asked for with both: for the house's
    /// ground, for its doors' ways, and in all.
    both: u32,
    most: [i64; 3],
}

impl<'a> Tries<'a> {
    fn new(
        set: &SharedContent,
        map: &Map,
        houses: [&BuildingsContent; 2],
        (seed, of): (u64, Square),
        list: &'a List,
    ) -> Self {
        let maps = houses.map(|content| {
            let library = CompiledLibrary::compile(content, set.blocks());
            Map { buildings: Arc::new(library), ..map.clone() }
        });
        Self { seed, of, list, cache: FootCache::new(), maps, both: 0, most: [0; 3] }
    }

    /// Tries the house that `spec` makes of either library, its floor `over` the even height next to the ground, itself
    /// even as every floor is.
    fn at(&mut self, spec: impl Fn(&CompiledLibrary, usize) -> VariantSpec, [x, z]: [i32; 2], over: i32) {
        let [with, bare] = self.maps.each_ref().map(|map| {
            let feet = FootCache { slots: Lent::Block(&mut self.cache.slots) };
            let mut ctx = PlacementCtx::with_cache(map, self.seed, self.list, self.of, feet);
            let spec = spec(&map.buildings, map.buildings.plan_index(HOUSE).expect("the slate house"));
            let floor = super::super::map::nearest_even_floor(ctx.ground_q(x, z)) as i32 + over;
            ctx.feet_cache.slots.fill(None);
            let mut doors = [OutsideDoor::EMPTY; MAX_EXTERIOR_ENTRANCES];
            square_tally::start_counting();
            let stands = ctx
                .try_place_candidate(
                    &[],
                    &mut Filling::new(&mut doors, "no room left for a door"),
                    &spec,
                    [x, floor, z],
                )
                .is_some();
            let tally = square_tally::take();
            let asked = [Stage::Ground, Stage::Access].map(|stage| tally.work[stage as usize][Work::Column as usize]);
            stands.then_some(asked.map(u64::cast_signed))
        });
        if let (Some(with), Some(bare)) = (with, bare) {
            self.both += 1;
            let [ground, ways] = [0, 1].map(|stage| with[stage] - bare[stage]);
            for (most, more) in self.most.iter_mut().zip([ground, ways, ground + ways]) {
                *most = more.max(*most);
            }
        }
    }
}

/// The set's buildings, and the same without the slate house's porch and chimney.
fn with_and_bare(content: &BuildingsContent) -> [BuildingsContent; 2] {
    let mut bare = content.clone();
    let plan = bare.plans.get_mut(HOUSE).expect("the slate house");
    (plan.porch, plan.chimney) = (None, None);
    [content.clone(), bare]
}

/// The lattice columns of the ground under the house and round it hold those of both, so what stands before the walls
/// asks for none of its own. The way out of the door goes a voxel farther, which may reach one more row of the lattice
/// across it.
#[test]
fn a_porch_and_a_chimney_ask_for_no_ground_but_the_door_s_one_row() {
    let set = slate_set();
    let map = set.map().expect("the set has a map");
    let of = find_sample_settlement_squares(&map, TEST_SEED)[0];
    let (mut builder, mut list) = (Box::new(Builder::new()), Box::new(List::new()));
    builder.build(&map, TEST_SEED, of, &mut list);
    let centre = list.own_place().expect("a settlement").at.map(|at| i32::try_from(at).expect("near"));

    let [with, bare] = with_and_bare(set.buildings());
    let mut tries = Tries::new(&set, &map, [&with, &bare], (TEST_SEED, of), &list);
    for at in 0..1500 {
        let spot = [(at * 37) % 300 - 150, (at * 101) % 300 - 150];
        let spot = [centre[0] + spot[0], centre[1] + spot[1]].map(|c| c & !1);
        tries.at(|library, plan| library.pick_variant(plan, at as u64, None), spot, 0);
    }
    assert!(tries.both > 100, "{} stood both ways", tries.both);
    assert_eq!(tries.most, [0, 3, 3], "a row of the lattice across the door's way");
}

/// The slate house made `[width, depth]` voxels, without stretches or windows, with as wide a deck as a load admits
/// and a chimney over the whole of the gable on `side`.
fn widened(set: &SharedContent, [width, depth]: [u16; 2], side: Dir) -> BuildingsContent {
    let mut content = set.buildings().clone();
    content.capacities.max_footprint = MAX_BUILDING_FOOTPRINT;
    content.plans.retain(|name, _| name == HOUSE);
    let plan = content.plans.get_mut(HOUSE).expect("the slate house");
    // Its chimney is too wide for a cap.
    plan.trim = None;
    for look in plan.looks.values_mut() {
        look.trim = None;
    }
    plan.stretches.clear();
    plan.storeys.retain(|name, _| name == "ground_loft");
    let rows = &mut plan.storeys.get_mut("ground_loft").expect("the ground storey").rows;
    for row in &mut *rows {
        let mut cells: Vec<char> = row.replace('w', "#").chars().collect();
        cells.splice(9..9, vec![cells[9]; usize::from(width) - cells.len()]);
        *row = cells.into_iter().collect();
    }
    rows.splice(7..7, vec![rows[7].clone(); usize::from(depth) - rows.len()]);
    (plan.width, plan.depth) = (width, depth);
    for layout in plan.layouts.values_mut() {
        let RoofDef::Pitched { loft_windows, .. } = &mut layout.roof else { panic!("a gable") };
        loft_windows.clear();
    }
    plan.porch.as_mut().expect("a porch").after = 12;
    let chimney = plan.chimney.as_mut().expect("a chimney");
    (chimney.side, chimney.span) = (side, [0, depth]);
    crate::content::validate_all(&content, set.blocks()).expect("a load admits it");
    content
}

/// At the widest that a plan may be, in every turn, mirrored and not, at each place on the lattice, on the level and
/// up and down steps, and on the map's own slopes. A house keeps to the door's one row where the cache of a square's
/// making holds all the columns under it, and so does each that may stand alone, as those are no wider than 96 with
/// what is before their walls. From 108 a side on columns are thrown out and asked for again.
#[test]
fn only_a_house_too_wide_for_the_cache_asks_for_more_ground_with_a_porch_and_a_chimney() {
    let set = slate_set();
    let own = set.map().expect("the set has a map");
    let level = map(Shape::standing());
    let hills = find_sample_settlement_squares(&own, TEST_SEED)[0];
    let mut builder = Box::new(Builder::new());
    let [level, own] = [(&level, STANDING_AT), (&own, (TEST_SEED, hills))].map(|(map, at)| {
        let mut list = Box::new(List::new());
        builder.build(map, at.0, at.1, &mut list);
        (map, at, list)
    });
    let most_of = |sides: [u16; 2], side: Dir| {
        let [with, bare] = with_and_bare(&widened(&set, sides, side));
        let mut found = [0; 3];
        for (is_level, (map, at, list)) in [(true, &level), (false, &own)] {
            let mut tries = Tries::new(&set, map, [&with, &bare], *at, list);
            for n in 0..if is_level { 192 } else { 600 } {
                let (turn, mirror, shift, over) = ((n % 4) as u8, n / 4 % 2 == 0, n / 8 % 4, (n / 32 % 4 - 1) * 2);
                let spot = if is_level { [0; 2] } else { [n * 37 % 800, n * 101 % 800].map(|c| c * 2) };
                let spot = [spot[0] + shift % 2 * 2, spot[1] + shift / 2 * 2];
                let spot = [0, 1].map(|axis| (at.1[axis] * SQUARE) as i32 + 140 + spot[axis]);
                tries.at(|library, plan| library.build_variant(plan, 0, 0, &[], mirror, turn), spot, over);
            }
            println!("{sides:?}, chimney to {side:?}, level {is_level}: {} stood, {:?} more", tries.both, tries.most);
            assert!(tries.both >= 30, "{sides:?}, level {is_level}: {} stood both ways", tries.both);
            for (found, most) in found.iter_mut().zip(tries.most) {
                *found = most.max(*found);
            }
        }
        found
    };
    for side in [Dir::Px, Dir::Nx] {
        for sides in [[92, 90], [106, 106]] {
            assert_eq!(most_of(sides, side), [0, 3, 3], "{sides:?}, chimney to {side:?}");
        }
        let [_, _, all] = most_of([MAX_BUILDING_FOOTPRINT; 2], side);
        assert!((4..=100).contains(&all), "{all} columns more at the widest, chimney to {side:?}");
    }
}

#[test]
fn a_porch_s_door_gives_back_the_access_its_try_made() {
    doors_give_back_their_accesses(&slate_set().map().expect("the set has a map"));
}

/// Each slate house near by with the columns round it that its porch and its chimney stand on.
fn slate_houses(map: &Map, seed: u64, squares: &TestSquares) -> Vec<(Square, BuiltBuilding, OutworkAreas)> {
    let plan = map.buildings.plan_index(HOUSE).expect("the slate house");
    let mut houses = Vec::new();
    for square in find_sample_settlement_squares(map, seed) {
        squares.make(square);
        let of_it = squares.read(square, |built| {
            let slate = built.buildings.iter().filter(|house| usize::from(house.placed.plan_idx) == plan);
            slate.map(|house| (square, *house, map.buildings.outwork_areas(&house.placed))).collect::<Vec<_>>()
        });
        houses.extend(of_it);
    }
    houses
}

/// On the generated ground, level and sloped, the door of every porch near by is walked in and out by each body.
#[test]
fn every_porch_on_the_new_ground_is_walked_over_to_its_door() {
    let set = slate_set();
    let (map, worldgen, table) = (set.map().expect("the set has a map"), set.worldgen(), set.table());
    let bodies = bodies(&set);
    let mut cells = facets::Cells::new(facets::Limit::FIFTY_DEGREES);
    let mut scratch = air();
    let mut by_steps = BTreeMap::new();
    for seed in [TEST_SEED, 42, 77_777] {
        let squares = TestSquares::new(map.clone(), seed);
        for (square, house, _) in slate_houses(&map, seed, &squares) {
            let accesses = squares.read(square, |built| built.accesses_of(&map.buildings, &house));
            let porch: Vec<_> = accesses.iter().filter(|access| i32::from(access.landing) == PORCH_DEPTH).collect();
            assert!(accesses.iter().all(|access| [DOOR_LANDING, PORCH_DEPTH].contains(&i32::from(access.landing))));
            let &[access] = porch.as_slice() else { panic!("{} doors on the porch", porch.len()) };
            let (low, high) = access.strip_bounds_xz();
            let mut ground = ChunkGroundMap(BTreeMap::new());
            let chunk = |voxel: i32| voxel.div_euclid(EDGE as i32);
            for y in chunk(access.floor_y - 10)..=chunk(access.floor_y + 10) {
                for z in chunk(low[1] - 6)..=chunk(high[1] + 6) {
                    for x in chunk(low[0] - 6)..=chunk(high[0] + 6) {
                        let pos = ChunkPos::new(x, y, z);
                        squares.make(square_of(pos));
                        let made = squares.read(square_of(pos), |built| {
                            generate_map_chunk(&worldgen, &table, &map, built, seed, pos, &mut scratch)
                        });
                        ground.0.insert(pos, made);
                    }
                }
            }
            for (name, reach) in &bodies {
                let walks = facets::door_walkable(&mut cells, reach, &ground, &target_from_access(access));
                assert!(walks, "{name} at {:?}: {access:?}", house.placed.origin);
            }
            let last = access.strip_walk_y[usize::from(access.strip_count) - 1];
            *by_steps.entry(last - access.floor_y).or_insert(0) += 1;
        }
    }
    println!("porches walked over, by the steps up from them: {by_steps:?}");
    assert!(by_steps.len() >= 2 && by_steps.contains_key(&0), "level ones, and with a step: {by_steps:?}");
}

#[test]
fn nobody_is_set_down_on_a_chimney_or_a_post() {
    let set = slate_set();
    let map = set.map().expect("the set has a map");
    let (table, worldgen) = (set.table(), set.worldgen());
    let squares = TestSquares::new(map.clone(), TEST_SEED);
    let houses = slate_houses(&map, TEST_SEED, &squares);
    assert!(houses.len() > 5, "{} slate houses", houses.len());
    for (square, house, areas) in &houses {
        let land = |[x, z]: [i32; 2]| {
            let is = |block| table.solid(block);
            squares.read(*square, |built| map_land_top(&worldgen, &map, built, TEST_SEED, [x, z], is))
        };
        let [deck, chimney] = [areas.deck, areas.chimney].map(|area| area.expect("the house has both"));
        for at in columns(deck.min, deck.max) {
            assert_eq!(land(at), house.placed.origin[1] - 1, "the deck at {at:?}");
        }
        for at in columns(chimney.min, chimney.max) {
            assert_eq!(land(at), NO_TOP, "the chimney at {at:?}");
        }
    }
}

/// Fails if a range of columns round a porch or a chimney is answered other than its columns one by one.
#[test]
fn a_range_of_columns_at_a_porch_or_a_chimney_has_the_land_that_its_columns_have() {
    let set = slate_set();
    let map = set.map().expect("the set has a map");
    let (table, worldgen) = (set.table(), set.worldgen());
    let squares = TestSquares::new(map.clone(), TEST_SEED);
    let (square, _, areas) = slate_houses(&map, TEST_SEED, &squares).swap_remove(0);
    let mut store = crate::world::store::ChunkStore::new(TEST_SEED, worldgen, &table, 1);
    squares.attach(&mut store, &[square]);
    let [deck, chimney] = [areas.deck, areas.chimney].map(|area| area.expect("the house has both"));
    let places = [("porch", deck.min), ("porch's far end", deck.max), ("chimney", chimney.min)];
    let without = ranges_answer_as_their_columns(&store, &table, &places);
    assert!(without > 0, "no range had a column without land");
}
