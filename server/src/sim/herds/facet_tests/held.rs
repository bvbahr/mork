//! The try the faceted pass holds over ticks: what a tick may spend, where a try stops, and how a
//! held one ends.

use std::collections::BTreeSet;

use mork_core::actors::position::MorkPosition;
use mork_core::movement::ActorState;
use mork_core::world::block::AIR;
use mork_core::world::coords::{ChunkPos, ColumnPos, VoxelPos};
use mork_core::world::map::square_of;
use mork_core::world::plants::{PlantId, Pool};

use super::{CELL, Faceted, find_house, live_herded_snapshot, metres};
use crate::actors::Actor;
use crate::sim::herds::unfold::{HeldTry, UnfoldTick, spiral_offset, spiral_spots};
use crate::sim::herds::{HerdPos, SearchProgress, cost};
use crate::sim::reduced::{GroundCheck, Prepared, SpotBox};
use crate::stages::{HerdPart, HerdParts};

/// The least that begins a try on as many ground cells as a zombie lies on, four, and builds one natural
/// chunk. On fewer what is left over builds nothing more.
const ONE_BUILD: u32 = cost::TRY + cost::ground(4) + cost::READY + cost::CHUNK;
/// The least that holds any try which has one chunk with a house to build.
const ONE_HOUSE: u32 = cost::TRY + cost::ground(4) + cost::READY + cost::HOUSE_CHUNK + cost::let_down(4);
/// What a tick spends on a held try beside its builds and the letting down.
const RESUMED: u32 = cost::TRY + cost::READY;

/// What a try spends before the letting down on ready ground, its body on `cells` ground cells.
const fn readied(cells: u32) -> u32 {
    cost::TRY + cost::ground(cells) + cost::READY
}

/// What a try placed on ready ground spends.
const fn ready_try(cells: u32) -> u32 {
    readied(cells) + cost::let_down(cells)
}

/// Where the player stands east of the first place: within reach of every line up to 40 m east of
/// it, and out of interest of all of their spots.
const PLAYER_EAST_M: i32 = 152;

/// A place on plain natural ground.
fn natural_place() -> [i32; 2] {
    Faceted::new(0, 8, true).draw_places(13, 1, 0)[0]
}

/// The middle of a house of the village.
fn town_place() -> [i32; 2] {
    let placed = find_house(&Faceted::new(0, 8, true), false, 2).placed;
    let (low, high) = (placed.footprint_min_xz(), placed.footprint_max_xz());
    [(low[0] + high[0]).div_euclid(4), (low[1] + high[1]).div_euclid(4)]
}

/// Lines of these counts, `east_m` metres east of `place`, on warm squares, resting where they are,
/// with empty caches.
fn lines_at(place: [i32; 2], lines: &[(u32, i32)]) -> Faceted {
    let seeds: Vec<_> = lines.iter().map(|&(count, east_m)| (count, [place[0] + east_m, place[1]])).collect();
    let mut world = Faceted::with_lines(0, 8, true, &seeds);
    for &(_, at) in &seeds {
        world.warm_round(at);
    }
    world.warm_round([place[0] + PLAYER_EAST_M, place[1]]);
    for row in &mut world.block.sim.herds.as_mut().expect("herds").rows {
        row.goal = row.place;
        row.rest_ticks = u32::MAX;
    }
    world.move_player(place[0] + PLAYER_EAST_M, place[1]);
    world
}

impl Faceted {
    fn set_cap(&mut self, cap: u32) {
        self.block.sim.herds.as_mut().expect("herds").facet_cap = cap;
    }

    /// One tick of the pass, which may not spend more than its cap.
    fn tick(&mut self) -> UnfoldTick {
        let cap = self.block.sim.herds.as_ref().expect("herds").facet_cap;
        let out = self.block.sim.step_herds(&self.block.shared);
        assert!(out.reads <= cap, "spent {} of {cap}", out.reads);
        out
    }

    /// How many ground cells a zombie lies on at a spot of the first line's first turn, counted from the
    /// columns under it.
    fn cells_at(&self, spot: u32) -> u32 {
        let herds = self.block.sim.herds.as_ref().expect("herds");
        let (dx, dz) = spiral_offset(SearchProgress { spot, turn: 0 }, &herds.limits);
        let at = herds.rows[0].place.to_position().moved([dx, 0.0, dz]).expect("in the world");
        let cells: BTreeSet<_> = self.columns_under(&at).iter().map(|at| at.map(|n| n.div_euclid(CELL))).collect();
        u32::try_from(cells.len()).expect("a few cells")
    }

    fn held(&self) -> Option<HeldTry> {
        self.block.sim.herds.as_ref().expect("herds").held
    }

    fn kept(&mut self) -> Option<SpotBox> {
        self.block.sim.reduced.faceted_mut().expect("faceted").kept()
    }

    /// The horde of line `at`, its folded members and its search.
    fn line(&self, at: usize) -> (u32, u16, SearchProgress) {
        let row = &self.block.sim.herds.as_ref().expect("herds").rows[at];
        (row.id.get(), row.folded, row.search)
    }

    fn held_line(&self) -> Option<u32> {
        self.held().map(|held| held.horde.get())
    }

    fn box_of(&self, state: &ActorState) -> SpotBox {
        let step_box = self.block.sim.step_boxes[usize::from(self.zombie)].expect("step box");
        SpotBox { chunks: step_box.chunks(&state.position), columns: step_box.plant_columns(&state.position) }
    }

    /// Whether what is kept is what the held try needs: nothing where none is held.
    fn assert_kept_for_the_held(&mut self) {
        let wanted = self.held().map(|held| self.box_of(&held.state));
        assert_eq!(self.kept(), wanted);
    }

    fn refused(&self) -> crate::stats::HerdRefusals {
        self.block.sim.herds.as_ref().expect("herds").refused
    }

    /// Changes one voxel high in `chunk`, which makes what was built of it stale.
    fn edit_chunk(&mut self, chunk: ChunkPos) {
        let low = chunk.voxel(0);
        let at = VoxelPos::new(low.x, low.y + 15, low.z);
        let before = self.block.sim.store.voxel(at).block();
        let target = if before == AIR { self.block.shared.options.worldgen.rock } else { AIR };
        let edited = self.block.sim.edit(at, target, &self.block.shared).expect("edited chunk room");
        assert!(edited.is_some(), "the edit changed {at:?}");
    }

    /// Builds 32 chunks and four plant columns round `[x_m, z_m]`, as the far zombies' turns of a
    /// tick may.
    fn far_turns_build(&mut self, [x_m, z_m]: [i32; 2]) {
        self.warm_round([x_m, z_m]);
        let at = HerdPos::from_metres(x_m, z_m).to_position();
        let [cx, _, cz] = at.chunk;
        let (low, high) = (ChunkPos::new(cx, 0, cz), ChunkPos::new(cx + 3, 1, cz + 3));
        let sim = &mut self.block.sim;
        let options = &self.block.shared.options;
        let column = ColumnPos::new(cx, cz);
        let next = ColumnPos::new(cx + 1, cz + 1);
        let built = sim.reduced.faceted_mut().expect("faceted").prepare(
            low,
            high,
            (column, next),
            &sim.residency,
            &sim.store,
            &options.blocks,
            options.plants.as_deref(),
            &sim.plant_removals,
            false,
        );
        assert!(matches!(built, Prepared::Ready { chunks_built: 32, .. }), "{built:?}");
    }

    /// [`Self::far_turns_build`] at enough places east of `first` that the chunks built are more
    /// than the cache holds, so that only what is held stays in it.
    fn far_turns_flood(&mut self, [x_m, z_m]: [i32; 2]) {
        const PLACES: i32 = 9;
        assert!(self.cache_slots() < 32 * PLACES as usize, "a flood is over the cache");
        for place in 0..PLACES {
            self.far_turns_build([x_m + 64 * place, z_m]);
        }
    }

    fn cache_slots(&mut self) -> usize {
        self.block.sim.reduced.faceted_mut().expect("faceted").slots()
    }
}

/// What the builds of the first spot at the natural place cost, by one try in one tick, and the ground
/// cells under it.
fn first_spot() -> (u32, u32) {
    let mut world = lines_at(natural_place(), &[(1, 0)]);
    let cells = world.cells_at(0);
    let out = world.tick();
    assert_eq!((out.tries, out.placed), (1, 1));
    let builds = out.reads - ready_try(cells);
    assert!(builds > cost::CHUNK, "the spot is cold");
    (builds, cells)
}

/// Eight zombies of a warm line: each try from the third on has all it reads in the cache.
fn ready_line() -> Faceted {
    let place = natural_place();
    let mut world = lines_at(place, &[(8, 0)]);
    world.come_out();
    world.set_horde(place, 8);
    world.move_player(place[0] + PLAYER_EAST_M, place[1]);
    world
}

#[test]
fn the_parts_of_a_recorded_tick_account_for_all_it_paid() {
    // A house to build, a try held over ticks, and ground that is ready at the end.
    let mut world = lines_at(town_place(), &[(8, 0)]);
    world.set_cap(ONE_HOUSE);
    let (mut built, mut held, mut let_down) = (0, 0, 0);
    while world.line(0).1 > 0 {
        world.block.sim.laps.start(Some(1));
        let out = world.tick();
        let parts = world.block.sim.laps.herd_parts();
        let runs = |part: HerdPart| parts.runs[part as usize];
        let paid = |part: HerdPart| parts.paid[part as usize];
        assert_eq!(parts.paid.iter().sum::<u32>(), out.reads, "{parts:?}");
        assert_eq!(paid(HerdPart::Checks), runs(HerdPart::Checks) * cost::TRY, "{parts:?}");
        assert_eq!(runs(HerdPart::LetDown) > 0, parts.sweeps > 0, "{parts:?}");
        let grounds = runs(HerdPart::Ground);
        assert!((grounds..=4 * grounds).contains(&parts.cells), "{parts:?}");
        let each = cost::ground(1) - cost::ground(0);
        assert_eq!(paid(HerdPart::Ground), grounds * cost::ground(0) + parts.cells * each, "{parts:?}");
        let once = [HerdPart::Travel, HerdPart::Players, HerdPart::Folds, HerdPart::Active, HerdPart::Close];
        assert_eq!(once.map(runs), [1; 5]);
        built += paid(HerdPart::Ready) - runs(HerdPart::Ready) * cost::READY;
        held += u32::from(world.held().is_some());
        let_down += runs(HerdPart::LetDown);
    }
    assert!(built > cost::HOUSE_CHUNK && held > 0 && let_down >= 8, "{built} built, {held} held, {let_down} let down");

    let mut world = ready_line();
    world.block.sim.laps.start(None);
    assert_eq!(world.tick().placed, 8);
    assert_eq!(world.block.sim.laps.herd_parts(), HerdParts::default(), "nobody asked");
}

#[test]
fn a_spot_on_ready_ground_is_paid_by_the_ground_cells_under_it() {
    let place = natural_place();
    let mut world = lines_at(place, &[(1, 0)]);
    let mut seen = BTreeSet::new();
    for spot in 0..spiral_spots(8, 4.0) {
        // Once to build what the spot needs, then with all of it ready.
        let [_, out] = [(); 2].map(|()| {
            world.set_horde(place, 1);
            world.block.sim.herds.as_mut().expect("herds").rows[0].search.spot = spot;
            world.tick()
        });
        assert_eq!((out.tries, out.placed), (1, 1), "spot {spot}");
        let cells = world.cells_at(spot);
        let price = match cells {
            1 => 22,
            2 => 25,
            4 => 31,
            _ => panic!("{cells} cells under spot {spot}"),
        };
        assert_eq!(out.reads, price, "spot {spot} on {cells} cells");
        seen.insert(cells);
    }
    assert_eq!(seen, BTreeSet::from([1, 2, 4]));
}

#[test]
fn a_tick_ends_before_the_first_checks_it_cannot_pay() {
    let mut world = ready_line();
    let two = ready_try(world.cells_at(0)) + ready_try(world.cells_at(1));
    world.set_cap(two + cost::TRY - 1);
    let out = world.tick();
    assert_eq!((out.tries, out.placed, out.reads), (2, 2, two));
    assert_eq!((world.held_line(), world.line(0).2.spot), (None, 2));
}

#[test]
fn a_tick_ends_before_the_ground_it_cannot_ask() {
    let mut world = ready_line();
    let two = ready_try(world.cells_at(0)) + ready_try(world.cells_at(1));
    world.set_cap(two + cost::TRY + cost::ground(world.cells_at(2)) - 1);
    let out = world.tick();
    assert_eq!((out.tries, out.placed, out.reads), (2, 2, two + cost::TRY));
    assert_eq!((world.held_line(), world.line(0).2.spot), (None, 2), "the third spot is untouched");
    world.assert_kept_for_the_held();
}

#[test]
fn a_tick_ends_before_a_readying_it_cannot_pay_and_holds_the_try() {
    let mut world = lines_at(natural_place(), &[(1, 0)]);
    let asked = readied(world.cells_at(0)) - cost::READY;
    world.set_cap(asked + cost::READY - 1);
    let out = world.tick();
    assert_eq!((out.tries, out.placed, out.reads), (0, 0, asked));
    assert_eq!(world.held_line(), Some(world.line(0).0));
    world.assert_kept_for_the_held();
}

#[test]
fn a_tick_ends_before_a_build_it_cannot_pay_and_holds_the_try() {
    let (builds, cells) = first_spot();
    let mut world = lines_at(natural_place(), &[(1, 0)]);
    world.set_cap(readied(cells) + builds - 1);
    let first = world.tick();
    assert_eq!((first.tries, first.placed, world.line(0).2.spot), (0, 0, 0));
    assert_eq!(world.held_line(), Some(world.line(0).0));
    world.assert_kept_for_the_held();
    let second = world.tick();
    assert_eq!((second.tries, second.placed), (1, 1));
    assert_eq!(first.reads + second.reads, ready_try(cells) + RESUMED + builds, "nothing was built twice");
    assert_eq!((world.held_line(), world.kept()), (None, None));
}

#[test]
fn a_tick_ends_before_a_letting_down_it_cannot_pay_and_holds_the_try() {
    let (builds, cells) = first_spot();
    let mut world = lines_at(natural_place(), &[(1, 0)]);
    world.set_cap(readied(cells) + builds + cost::let_down(cells) - 1);
    let first = world.tick();
    assert_eq!((first.tries, first.placed, first.reads), (0, 0, readied(cells) + builds));
    assert_eq!(world.held_line(), Some(world.line(0).0));
    let second = world.tick();
    assert_eq!((second.tries, second.placed, second.reads), (1, 1, RESUMED + cost::let_down(cells)));
}

#[test]
fn a_spot_over_a_cold_town_is_readied_over_ticks_and_stands_at_the_held_place_while_the_horde_walks() {
    let place = town_place();
    let mut world = lines_at(place, &[(1, 0)]);
    let row = &mut world.block.sim.herds.as_mut().expect("herds").rows[0];
    (row.goal, row.rest_ticks) = (HerdPos::from_metres(place[0] + 200, place[1]), 0);
    let walked_from = row.place;
    // Room for one house chunk a tick.
    world.set_cap(ONE_HOUSE);
    world.tick();
    let held = world.held().expect("a cold house needs more than one tick");
    let mut ticks = 1;
    while world.held().is_some() {
        world.tick();
        ticks += 1;
    }
    let row = &world.block.sim.herds.as_ref().expect("herds").rows[0];
    assert_ne!(row.place, walked_from, "the horde walked");
    assert!(ticks > 1, "readied over {ticks} ticks");
    let mob = world.mobs();
    assert_eq!(mob.len(), 1, "{:?}", world.refused());
    let (at, wanted) = (metres(&mob[0].position), metres(&held.state.position));
    assert_eq!((at[0], at[2]), (wanted[0], wanted[2]), "at the held place");
    assert_eq!(world.standing(&mob[0]).0, GroundCheck::Clear);
    println!("readied over {ticks} ticks");
}

/// The tick the one zombie of a town comes out, and where, with or without the far zombies' turns
/// building between the ticks.
fn town_spot(far_turns: bool) -> (u32, Vec<(u32, MorkPosition, u16)>) {
    let place = town_place();
    let mut world = lines_at(place, &[(1, 0)]);
    world.set_cap(ONE_HOUSE);
    for tick in 1..=40 {
        world.tick();
        if !world.mobs().is_empty() {
            return (tick, live_herded_snapshot(&world.block));
        }
        if far_turns {
            world.far_turns_flood([place[0] + 64, place[1]]);
        }
    }
    panic!("none came out: {:?}", world.refused());
}

#[test]
fn a_held_try_keeps_what_it_built_while_the_far_turns_build_all_they_may() {
    let alone = town_spot(false);
    assert!(alone.0 > 2, "readied over {} ticks", alone.0);
    assert_eq!(town_spot(true), alone);
}

/// Three hordes on natural ground, the first one's try held after one tick.
fn a_held_and_two_behind() -> Faceted {
    let mut world = lines_at(natural_place(), &[(1, 0), (1, 20), (1, 40)]);
    world.set_cap(ONE_BUILD);
    world.tick();
    assert_eq!(world.held_line(), Some(world.line(0).0));
    world.assert_kept_for_the_held();
    world
}

/// Ticks once with room for the first checks and no more, then once more: after the first nothing is
/// held or kept and the first horde has had its turn, and the second is served next.
fn ends_and_the_next_is_served(mut world: Faceted) -> Faceted {
    let first = world.block.sim.herds.as_ref().expect("herds").held.expect("held").horde;
    let second = world.block.sim.herds.as_ref().expect("herds").rows.iter().find(|row| row.id > first).map(|r| r.id);
    world.set_cap(cost::TRY);
    world.tick();
    assert_eq!((world.held_line(), world.kept()), (None, None));
    assert_eq!(world.block.sim.herds.as_ref().expect("herds").last_served, Some(first));
    world.set_cap(ONE_BUILD);
    world.tick();
    assert_eq!(world.held_line(), second.map(crate::sim::herds::HerdId::get));
    world.assert_kept_for_the_held();
    world
}

#[test]
fn a_held_try_ends_when_its_horde_is_folded_away() {
    let mut world = a_held_and_two_behind();
    world.block.sim.herds.as_mut().expect("herds").rows[0].folded = 0;
    ends_and_the_next_is_served(world);
}

#[test]
fn a_held_try_ends_when_its_horde_is_gone() {
    let mut world = a_held_and_two_behind();
    let herds = world.block.sim.herds.as_mut().expect("herds");
    let id = herds.rows[0].id;
    herds.remove(id);
    ends_and_the_next_is_served(world);
}

#[test]
fn a_held_try_ends_when_a_player_makes_its_horde_inactive() {
    let mut world = a_held_and_two_behind();
    let place = natural_place();
    world.move_player(place[0] + 175, place[1]);
    ends_and_the_next_is_served(world);
}

#[test]
fn a_held_try_ends_refused_when_a_player_comes_near_its_spot() {
    let mut world = a_held_and_two_behind();
    let held = world.held().expect("held");
    let [x, _, z] = metres(&held.state.position);
    world.move_player(x.round() as i32 + 50, z.round() as i32);
    let before = world.refused().player;
    world.set_cap(cost::TRY);
    world.tick();
    assert_eq!((world.held_line(), world.kept()), (None, None));
    assert_eq!(world.refused().player, before + 1);
    assert_eq!(world.line(0).2.spot, 1);
}

#[test]
fn a_held_try_ends_refused_when_a_body_stands_on_its_spot() {
    let mut world = a_held_and_two_behind();
    let state = world.held().expect("held").state;
    world.block.sim.actors.spawn(Actor::new(world.zombie, state)).expect("a slot");
    let world = ends_and_the_next_is_served(world);
    assert_eq!(world.refused().body, 1);
}

#[test]
fn a_held_try_ends_refused_when_an_edit_comes_near_its_spot() {
    let mut world = a_held_and_two_behind();
    let held = world.held().expect("held");
    world.edit_chunk(world.box_of(&held.state).chunks.0);
    let world = ends_and_the_next_is_served(world);
    assert_eq!(world.refused().changed_ground, 1);
}

#[test]
fn a_held_try_ends_refused_when_the_table_drops_its_square() {
    let mut world = a_held_and_two_behind();
    let held = world.held().expect("held");
    let (low, high) = world.box_of(&held.state).chunks;
    let squares = [low, high].map(square_of);
    world.block.sim.drop_square(squares[0]);
    if squares[1] != squares[0] {
        world.block.sim.drop_square(squares[1]);
    }
    world.set_cap(RESUMED);
    world.tick();
    assert_eq!((world.held_line(), world.kept()), (None, None));
    assert_eq!(world.refused().no_ground, 1);
    assert_eq!(world.line(0).2.spot, 1);
    for square in squares {
        world.block.sim.hold_square(&world.block.shared, square);
    }
    world.set_cap(ONE_BUILD);
    world.tick();
    assert_eq!(world.held_line(), Some(world.line(1).0));
}

#[test]
fn a_held_try_that_finds_no_mob_slot_ends_the_round_and_counts_the_shortage_once() {
    let mut world = a_held_and_two_behind();
    let shared = world.block.shared.clone();
    // Mobs beside the player, far from every spot, take every slot that is left.
    let [x, _, z] = metres(&world.block.sim.actors.get(world.player).expect("player").state.position);
    let state = ActorState {
        position: MorkPosition::at_metres([x, 32.0, z + 4.0]).expect("in the world"),
        grounded: true,
        ..ActorState::default()
    };
    let mut others = Vec::new();
    while let Ok(mob) = world.block.sim.register_mob(&shared, world.zombie, None, |_, _, _, _| Ok(state)) {
        others.push(mob);
    }
    world.set_cap(cost::TICK_CAP);
    let out = world.tick();
    assert_eq!((out.tries, out.placed, out.reads, world.refused().no_slot), (1, 0, cost::TRY, 1));
    assert_eq!((world.held_line(), world.kept(), world.line(0).2.spot), (None, None, 1));
    for mob in others {
        world.block.sim.despawn_mob(mob).expect("live mob despawns");
    }
    world.free_slots();
    world.set_cap(ONE_BUILD);
    world.tick();
    assert_eq!(world.held_line(), Some(world.line(1).0));
}

#[test]
fn a_held_try_keeps_its_plant_columns_when_the_far_turns_need_more_than_the_cache_holds() {
    // Seventeen calls of sixteen columns, more than the cache holds, no chunk among them, far from
    // the spot.
    const CALLS: i32 = 17;
    let mut world = all_built_and_held();
    let place = natural_place();
    assert!(world.cache_slots() < 16 * CALLS as usize);
    for call in 0..CALLS {
        let east = [place[0] + 512 + 64 * call, place[1]];
        world.warm_round(east);
        let [cx, _, cz] = HerdPos::from_metres(east[0], east[1]).to_position().chunk;
        let columns = (ColumnPos::new(cx, cz), ColumnPos::new(cx + 3, cz + 3));
        let sim = &mut world.block.sim;
        let options = &world.block.shared.options;
        let built = sim.reduced.faceted_mut().expect("faceted").prepare(
            ChunkPos::new(cx, 1, cz),
            ChunkPos::new(cx, 0, cz),
            columns,
            &sim.residency,
            &sim.store,
            &options.blocks,
            options.plants.as_deref(),
            &sim.plant_removals,
            false,
        );
        assert!(matches!(built, Prepared::Ready { chunks_built: 0, plants_built: 16, .. }), "{built:?}");
    }
    let cells = world.cells_at(0);
    let out = world.tick();
    assert_eq!((out.placed, out.reads), (1, RESUMED + cost::let_down(cells)), "no column was built again");
}

/// One horde whose try has built all it needs and waits to be let down.
fn all_built_and_held() -> Faceted {
    let (builds, cells) = first_spot();
    let mut world = lines_at(natural_place(), &[(1, 0)]);
    world.set_cap(readied(cells) + builds);
    world.tick();
    assert!(world.held().is_some());
    world.set_cap(cost::TICK_CAP);
    world
}

#[test]
fn a_plant_removed_under_a_held_try_builds_its_column_anew() {
    let mut world = all_built_and_held();
    let (column, _) = world.box_of(&world.held().expect("held").state).columns;
    let removed = world.block.sim.plant_removals.remove(PlantId::new(column, 0), Pool::FellingPool);
    assert!(removed.expect("room").is_some());
    let cells = world.cells_at(0);
    let out = world.tick();
    assert_eq!((out.placed, out.reads), (1, RESUMED + cost::PLANT_COLUMN + cost::let_down(cells)));
    assert_eq!((world.held_line(), world.kept()), (None, None));
}

#[test]
fn an_edit_under_a_held_try_builds_its_chunk_anew() {
    let mut world = all_built_and_held();
    world.block.sim.herds.as_mut().expect("herds").limits.edited_margin_m = 0;
    let chunk = world.box_of(&world.held().expect("held").state).chunks.0;
    world.edit_chunk(chunk);
    let cells = world.cells_at(0);
    let out = world.tick();
    assert_eq!(out.reads, RESUMED + cost::CHUNK + cost::let_down(cells));
    assert_eq!((world.held_line(), world.kept()), (None, None));
}

#[test]
fn a_held_try_that_edits_keep_undoing_is_given_up_after_sixteen_ticks() {
    let mut world = a_held_and_two_behind();
    world.block.sim.herds.as_mut().expect("herds").limits.edited_margin_m = 0;
    let (low, high) = world.box_of(&world.held().expect("held").state).chunks;
    let first = world.line(0).0;
    for tick in 1..=cost::HELD_TICKS {
        assert_eq!(world.held_line(), Some(first), "still held before tick {tick}");
        for y in low.y..=high.y {
            for z in low.z..=high.z {
                for x in low.x..=high.x {
                    world.edit_chunk(ChunkPos::new(x, y, z));
                }
            }
        }
        world.tick();
    }
    assert_eq!((world.held_line(), world.kept()), (None, None));
    assert_eq!((world.refused().held, world.line(0).2.spot), (1, 1));
    world.tick();
    assert_eq!(world.held_line(), Some(world.line(1).0));
}

#[test]
fn a_horde_that_is_always_active_comes_out_while_two_take_turns() {
    let place = natural_place();
    let mut world = lines_at(place, &[(2, 0), (2, 40), (2, 20)]);
    world.set_cap(ONE_BUILD);
    for tick in 0..400 {
        // East of the first line's reach, or west of the second's.
        let east = if tick % 2 == 0 { 165 } else { -125 };
        world.move_player(place[0] + east, place[1]);
        world.tick();
        if world.line(2).1 == 0 {
            return;
        }
        // The cache is built over by others, so only what is held stays ready, and a try of any of
        // the three takes several ticks.
        world.far_turns_flood([place[0] + 256, place[1]]);
    }
    panic!("the third horde has {} still folded: {:?}", world.line(2).1, world.refused());
}

#[test]
fn a_zombie_that_folds_back_resets_the_search_a_held_try_then_leaves_alone() {
    let place = natural_place();
    let (builds, cells) = first_spot();
    let mut world = lines_at(place, &[(1, 0)]);
    world.block.sim.herds.as_mut().expect("herds").limits.fold_margin_m = 64;
    world.set_cap(ONE_BUILD);
    world.tick();
    assert!(world.held().is_some());
    assert_eq!(world.line(0).2, SearchProgress::ZERO, "the first spot of the first turn");
    // A zombie of the horde, out of every player's sight, looked at on the next tick.
    let horde = world.block.sim.herds.as_ref().expect("herds").rows[0].id;
    let position = HerdPos::from_metres(place[0] - 30, place[1]).to_position();
    let state = ActorState { position, grounded: true, ..ActorState::default() };
    let shared = world.block.shared.clone();
    let mob = world.block.sim.register_mob(&shared, world.zombie, Some(horde), |_, _, _, _| Ok(state)).expect("slot");
    let tick_hz = shared.options.content.tick_hz;
    world.block.sim.herds.as_mut().expect("herds").look_phase = u32::from(mob.id) % tick_hz;
    // Room for what the held try still needs and for no try after it.
    world.set_cap(RESUMED + builds - cost::CHUNK + cost::let_down(cells));
    let out = world.tick();
    assert_eq!((out.folded, out.placed), (1, 1), "the zombie folded back, and the held try ended");
    assert_eq!((world.line(0).1, world.line(0).2), (1, SearchProgress::ZERO));
}

#[test]
fn the_same_seed_gives_the_same_places_from_empty_caches() {
    let place = town_place();
    let run = || {
        let mut world = lines_at(place, &[(8, 0)]);
        let mut ticks = 0;
        while world.line(0).1 > 0 && ticks < 100 {
            world.tick();
            ticks += 1;
        }
        (ticks, live_herded_snapshot(&world.block))
    };
    let first = run();
    assert_eq!(first.1.len(), 8, "all came out in {} ticks", first.0);
    assert_eq!(run(), first);
}

#[test]
fn a_horde_of_sixty_comes_out_over_a_cold_town_in_under_two_seconds() {
    let place = town_place();
    let mut world = Faceted::with_lines(0, 16, true, &[(60, place)]);
    world.warm_round(place);
    world.move_player(place[0] + PLAYER_EAST_M, place[1]);
    let mut ticks = 0;
    while world.line(0).1 > 0 && ticks < 200 {
        world.tick();
        ticks += 1;
    }
    println!("a horde of 60 over a cold town came out in {ticks} ticks; refused {:?}", world.refused());
    let tick_hz = world.block.shared.options.content.tick_hz;
    assert_eq!(world.line(0).1, 0);
    assert!(ticks < 2 * tick_hz, "{ticks} ticks at {tick_hz} Hz");
}
