//! Hordes coming out on the faceted ground of the set `new-ground`: in houses, over tunnels and on
//! drawn slopes. Squares are warmed by hand, the hordes stand still, and nothing but the pass that
//! brings them out steps.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "places, columns and heights of one map square are small whole numbers"
)]

use std::collections::BTreeMap;

use mork_core::actors::position::MorkPosition;
use mork_core::content::{ServerHerdsContent, ServerLocal, SharedContent};
use mork_core::movement::facets::{self, Limit, Reach};
use mork_core::movement::{ActorState, MorkMovementMode, MoveInput, SKIN};
use mork_core::world::block::{MORK_SHAPE_POST, MorkBlockId};
use mork_core::world::buildings::CompiledRoof;
use mork_core::world::buildings::PlacedBuilding;
use mork_core::world::coords::{CHUNK_EDGE_METRES, ColumnPos, VOXEL_METRES, VoxelPos};
use mork_core::world::ground::{BuiltBuilding, TestSquares, map_block_at};
use mork_core::world::light::NO_TOP;
use mork_core::world::map::{Foot, Map, Q, SQUARE, Square, square_of, square_of_voxel};
use mork_core::world::plants::ColumnPlants;

use super::unfold::{Landing, most_faceted_spot_builds, spiral_offset, spiral_spots};
use super::unfold_tests::{build_options, live_herded_snapshot, new_block, place_seed, spawn_player_at};
use super::{HerdPos, SearchProgress, cost};
use crate::actors::ActorHandle;
use crate::block::Block;
use crate::sim::reduced::{self, GroundCheck, Prepared};

/// A block of `new-ground` with one zombie horde, and the one player who calls it out.
struct Faceted {
    block: Block,
    map: Map,
    seed: u64,
    squares: TestSquares,
    zombie: u8,
    player: ActorHandle,
    cells: facets::Cells,
    actor_tick: u64,
}

fn limits(near_radius_m: u32) -> ServerHerdsContent {
    ServerHerdsContent {
        max_herds: 16,
        max_members: 256,
        max_per_herd: 64,
        unfold_margin_m: 64,
        fold_margin_m: 128,
        join_radius_m: 64,
        fold_after_s: 1,
        body_area_m2: 4.0,
        near_radius_m,
        wide_radius_m: 32,
        widen_after_s: 600,
        edited_margin_m: 16,
    }
}

impl Faceted {
    fn new(seed_offset: u64, near_radius_m: u32, plants: bool) -> Self {
        Self::with_lines(seed_offset, near_radius_m, plants, &[(1, [0, 0])])
    }

    /// [`Self::new`] with one line for each count and place, in the order given.
    fn with_lines(seed_offset: u64, near_radius_m: u32, plants: bool, lines: &[(u32, [i32; 2])]) -> Self {
        Self::of_set("new-ground", seed_offset, near_radius_m, plants, lines)
    }

    /// [`Self::with_lines`] of another set on the same ground.
    fn of_set(set: &str, seed_offset: u64, near_radius_m: u32, plants: bool, lines: &[(u32, [i32; 2])]) -> Self {
        let folder = mork_test_support::content::compiled(set);
        let shared = SharedContent::load(&folder).expect("the set's shared content");
        let local = ServerLocal::load(&folder, &shared).expect("the set's server content");
        let seed = local.server.config().world.terrain_seed + seed_offset;
        let zombie = shared.actors().kind_number("mork.bestiary:zombie_1").expect("zombie");
        let mut options = build_options(&shared, |content| {
            content.world.terrain_seed = seed;
            content.world.herds = Some(limits(near_radius_m));
            content.world.max_edited_chunks = 8;
        });
        options.worldgen = shared.worldgen();
        if !plants {
            options.plants = None;
        }
        let seeds: Vec<_> = lines.iter().map(|&(count, [x, z])| place_seed(zombie, count, x, z)).collect();
        let mut block = new_block(&shared, &options, &seeds);
        let player = spawn_player_at(&mut block, MorkPosition::default());
        let squares = crate::block::surveyed_squares(&block.shared.options);
        Self {
            block,
            map: shared.map().expect("the set has a map"),
            seed,
            squares,
            zombie,
            player,
            cells: facets::Cells::new(Limit::FIFTY_DEGREES),
            actor_tick: 0,
        }
    }

    /// Holds every square within `reach` voxels of the column (`x`, `z`).
    fn warm(&mut self, [x, z]: [i32; 2], reach: i32) {
        for dz in [-reach, reach] {
            for dx in [-reach, reach] {
                self.block.sim.hold_square(&self.block.shared, square_of_voxel(x + dx, z + dz));
            }
        }
    }

    fn near_radius_m(&self) -> u32 {
        self.block.sim.herds.as_ref().expect("herds").limits.near_radius_m
    }

    /// Despawns every mob and frees its slot at once.
    fn clear(&mut self) {
        let mobs: Vec<ActorHandle> = self
            .block
            .sim
            .actors
            .iter()
            .filter(|(handle, _)| self.block.sim.mobs.is_mob(handle.id))
            .map(|(handle, _)| handle)
            .collect();
        for handle in mobs {
            self.block.sim.despawn_mob(handle).expect("live mob despawns");
        }
        self.free_slots();
    }

    fn free_slots(&mut self) {
        self.actor_tick += u64::from(self.block.shared.options.content.expiry_ticks()) + 1;
        self.block.sim.actors.begin_tick(self.actor_tick);
    }

    fn move_player(&mut self, x_m: i32, z_m: i32) {
        let position = MorkPosition::at_metres([f64::from(x_m), 32.0, f64::from(z_m)]).expect("in the world");
        self.block.sim.actors.get_mut(self.player).expect("player").state.position = position;
    }

    /// Warms what a horde at these whole metres reads: 32 m each way.
    fn warm_round(&mut self, [x_m, z_m]: [i32; 2]) {
        self.warm([x_m * 2, z_m * 2], 64);
    }

    /// Makes the one line a horde of `count` at these whole metres, clear of every mob, with its
    /// player 120 m east: within reach of it, and out of interest of all of its spots.
    fn set_horde(&mut self, [x_m, z_m]: [i32; 2], count: u16) {
        self.move_player(x_m + 120, z_m);
        // The line is given its members before the mobs go: one that has neither is dropped.
        let row = &mut self.block.sim.herds.as_mut().expect("herds").rows[0];
        let place = HerdPos::from_metres(x_m, z_m);
        (row.place, row.home, row.goal) = (place, place, place);
        row.folded = count;
        row.search = SearchProgress::ZERO;
        row.wait_ticks = 0;
        self.clear();
    }

    /// Runs the pass until the horde is out or every near spot has been tried twice over.
    fn come_out(&mut self) {
        let spots = spiral_spots(self.near_radius_m(), 4.0);
        let mut tries = 0;
        for _ in 0..2 * spots {
            if self.block.sim.herds.as_ref().expect("herds").rows[0].folded == 0 || tries >= 2 * spots {
                break;
            }
            tries += self.block.sim.step_herds(&self.block.shared).tries;
        }
    }

    fn mobs(&self) -> Vec<ActorState> {
        self.block
            .sim
            .actors
            .iter()
            .filter(|(handle, _)| self.block.sim.mobs.is_mob(handle.id))
            .map(|(_, actor)| actor.state)
            .collect()
    }

    /// Whether `state` stands as the pass asks of it, and how far 60 steps without input move it.
    fn standing(&mut self, state: &ActorState) -> (GroundCheck, f64) {
        let reach = self.reach();
        let sim = &mut self.block.sim;
        let options = &self.block.shared.options;
        let plants = options.plants.as_deref();
        let step_box = sim.step_boxes[usize::from(self.zombie)].expect("step box");
        let faceted = sim.reduced.faceted_mut().expect("faceted");
        let (low, high) = step_box.chunks(&state.position);
        let columns = step_box.plant_columns(&state.position);
        let Prepared::Ready { view, .. } = faceted.prepare(
            low,
            high,
            columns,
            &sim.residency,
            &sim.store,
            &options.blocks,
            plants,
            &sim.plant_removals,
            false,
        ) else {
            panic!("the squares of the box are there")
        };
        let verdict = reduced::check_standing_faceted(&mut self.cells, &reach, state, &view);
        let mut stepped = *state;
        for _ in 0..60 {
            stepped = facets::step_actor(&mut self.cells, &reach, &stepped, MoveInput::default(), &view).state;
        }
        let (from, to) = (metres(&state.position), metres(&stepped.position));
        let moved = (0..3).map(|axis| (to[axis] - from[axis]).powi(2)).sum::<f64>().sqrt();
        (verdict, moved)
    }

    fn reach(&self) -> Reach {
        let options = &self.block.shared.options;
        let habitus = options.habitus_table.of(self.zombie).expect("zombie habitus");
        Reach::of(habitus, options.content.tick_hz, Limit::FIFTY_DEGREES)
    }

    /// The mob at `position` stands within the content's `near_radius_m` of `place`, give or take 10 µm:
    /// a stored position is a chunk and an `f32` offset, rounded to under a micrometre.
    fn assert_near(&self, position: &MorkPosition, place: [i32; 2]) {
        let [x, _, z] = metres(position);
        let away = (x - f64::from(place[0])).hypot(z - f64::from(place[1]));
        let radius = f64::from(self.near_radius_m());
        assert!(away <= radius + 1e-5, "{x}, {z} is {away} m from {place:?}, past the {radius} m of the content");
    }

    /// The columns the pass reads the land of for a zombie at `position`, as `unfold_ground_y` has
    /// them.
    fn columns_under(&self, position: &MorkPosition) -> Vec<[i32; 2]> {
        let radius = self.block.shared.options.habitus_table.of(self.zombie).expect("zombie habitus").radius;
        let [x, _, z] = metres(position);
        let span = |at: f64| {
            let edge = |side: f32| ((at + f64::from(side)) / f64::from(VOXEL_METRES)).floor() as i32;
            edge(SKIN - radius)..=edge(radius - SKIN)
        };
        span(z).flat_map(|vz| span(x).map(move |vx| [vx, vz])).collect()
    }

    fn with_square_of<R>(
        &self,
        [x, z]: [i32; 2],
        read: impl FnOnce(&Map, u64, Square, &[BuiltBuilding], mork_core::world::ground::SquareView<'_>) -> R,
    ) -> R {
        let sq = square_of_voxel(x, z);
        self.squares.make(sq);
        self.squares.read(sq, |built| read(&self.map, self.seed, sq, built.buildings, built))
    }

    fn foot(&self, [x, z]: [i32; 2]) -> Foot {
        self.with_square_of([x, z], |map, seed, _, _, built| built.list.foot(map, seed, i64::from(x), i64::from(z)))
    }

    /// The highest land, in metres, at the corners of the cells of the columns under `position`.
    fn highest_foot_m(&self, position: &MorkPosition) -> f64 {
        self.columns_under(position)
            .iter()
            .flat_map(|&[x, z]| {
                let [lx, lz] = [x, z].map(|n| n.div_euclid(CELL) * CELL);
                [[0, 0], [CELL, 0], [0, CELL], [CELL, CELL]].map(|[dx, dz]| self.foot([lx + dx, lz + dz]).ground)
            })
            .map(voxel_metres)
            .fold(f64::MIN, f64::max)
    }

    /// The steepest triangle of the lattice cells of these columns, in degrees, by the heights of
    /// their corners and split as the ground is.
    fn steepest_deg(&self, columns: impl IntoIterator<Item = [i32; 2]>) -> f64 {
        let mut steepest = 0.0_f64;
        for [x, z] in columns {
            let [lx, lz] = [x, z].map(|n| n.div_euclid(CELL) * CELL);
            let [g00, g10, g01, g11] = [[0, 0], [CELL, 0], [0, CELL], [CELL, CELL]]
                .map(|[dx, dz]| self.foot([lx + dx, lz + dz]).ground as f64);
            let run = f64::from(CELL) * Q as f64;
            for (dx, dz) in [(g10 - g00, g11 - g10), (g11 - g01, g01 - g00)] {
                steepest = steepest.max((dx.hypot(dz) / run).atan().to_degrees());
            }
        }
        steepest
    }

    /// Whether no house, bore or road lies within 2 m of the columns under `position`.
    fn plain(&self, position: &MorkPosition) -> bool {
        self.widened(position, 4).into_iter().all(|[x, z]| {
            self.with_square_of([x, z], |map, seed, _, buildings, built| {
                let (wide_x, wide_z) = (i64::from(x), i64::from(z));
                !buildings.iter().any(|b| b.contains_column(x, z))
                    && !built.list.foot(map, seed, wide_x, wide_z).has_bores()
                    && built.list.tread(map, wide_x, wide_z).is_none()
            })
        })
    }

    /// The columns under `position` and `margin` columns round them.
    fn widened(&self, position: &MorkPosition, margin: i32) -> Vec<[i32; 2]> {
        let under = self.columns_under(position);
        let (first, last) = (under[0], under[under.len() - 1]);
        (first[1] - margin..=last[1] + margin)
            .flat_map(|z| (first[0] - margin..=last[0] + margin).map(move |x| [x, z]))
            .collect()
    }

    /// The steepest ground, in degrees, under a body at these whole metres.
    fn slope_at(&self, [x_m, z_m]: [i32; 2]) -> f64 {
        let position = HerdPos::from_metres(x_m, z_m).to_position();
        self.steepest_deg(self.columns_under(&position))
    }

    /// The middle and the radius, in metres, of every tree, bush and rock within `reach_m` of `place`.
    fn trunks_round(&self, place: [i32; 2], reach_m: f64) -> Vec<([f64; 2], f64)> {
        let metres_of = |units: i64| units as f64 / f64::from(facets::VOXEL) * f64::from(VOXEL_METRES);
        let rules = self.block.shared.options.plants.as_deref().expect("the set has plants");
        let reach = reach_m.ceil() as i32 * 2;
        let [low, high] =
            [-reach, reach].map(|by| VoxelPos { x: place[0] * 2 + by, y: 0, z: place[1] * 2 + by }.chunk());
        let mut found = Vec::new();
        for cz in low.z..=high.z {
            for cx in low.x..=high.x {
                let column = ColumnPos::new(cx, cz);
                let plants = self
                    .block
                    .sim
                    .store
                    .with_square(square_of(column.key()), |map, built, seed| {
                        ColumnPlants::of(map, rules, built, seed, column, 0)
                    })
                    .expect("the squares round the place are held");
                found.extend(plants.iter(column).filter_map(|(_, plant)| {
                    let at = plant.centre_units().map(metres_of);
                    let away = (at[0] - f64::from(place[0])).hypot(at[1] - f64::from(place[1]));
                    (away <= reach_m).then(|| (at, metres_of(i64::from(rules.kind(plant.kind).radius_units()))))
                }));
            }
        }
        found
    }

    /// `count` places, in whole metres, in the square of the tunnel, at least `steep` of them steeper
    /// than 20°, each on natural land of at most 35° under the body; drawn from `salt`, 40 m apart.
    fn draw_places(&self, salt: u64, count: usize, steep: usize) -> Vec<[i32; 2]> {
        let sq = square_of_voxel(-477, 4204);
        self.squares.make(sq);
        let side = SQUARE as i32 / 2;
        let low = sq.map(|n| n as i32 * side);
        let mut state = salt;
        let mut draw = |span: i32| {
            state = state.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(1);
            (state >> 33) as i32 % span
        };
        let mut places: Vec<[i32; 2]> = Vec::new();
        let mut steep_found = 0;
        for _ in 0..4000 {
            if places.len() == count {
                return places;
            }
            let at = low.map(|n| n + 24 + draw(side - 48));
            if places.iter().any(|p| (p[0] - at[0]).abs() < 40 && (p[1] - at[1]).abs() < 40) {
                continue;
            }
            let position = MorkPosition::at_metres([f64::from(at[0]), 0.0, f64::from(at[1])]).expect("pos");
            if !self.plain(&position) {
                continue;
            }
            let slope = self.steepest_deg(self.columns_under(&position));
            let is_steep = slope > 20.0;
            if slope > 35.0 || (!is_steep && places.len() - steep_found >= count - steep) {
                continue;
            }
            steep_found += usize::from(is_steep);
            places.push(at);
        }
        panic!("only {} places of {count}, {steep_found} steep", places.len());
    }
}

mod held;

const CELL: i32 = 4;

fn metres(position: &MorkPosition) -> [f64; 3] {
    std::array::from_fn(|axis| {
        f64::from(position.chunk[axis]) * f64::from(CHUNK_EDGE_METRES) + f64::from(position.offset[axis])
    })
}

/// Metres of a height in 256ths of a voxel.
fn voxel_metres(height: i64) -> f64 {
    height as f64 / Q as f64 * f64::from(VOXEL_METRES)
}

fn assert_apart(mobs: &[ActorState]) {
    for (index, a) in mobs.iter().enumerate() {
        for b in &mobs[index + 1..] {
            let (a, b) = (metres(&a.position), metres(&b.position));
            let [dx, dy, dz] = [0, 1, 2].map(|axis| (a[axis] - b[axis]).abs());
            assert!(dx >= 0.7 || dz >= 0.7 || dy >= 1.8, "two bodies overlap at {a:?} and {b:?}");
        }
    }
}

/// A house of the village with that roof and at least `storeys` storeys, whatever plan and place the
/// content gave it.
fn find_house(world: &Faceted, flat: bool, storeys: i32) -> BuiltBuilding {
    let village = square_of_voxel(-692, 316);
    for [dx, dz] in [[0, 0], [0, -1], [1, 0], [0, 1], [-1, 0], [1, -1], [-1, -1], [1, 1], [-1, 1]] {
        let sq = [village[0] + dx, village[1] + dz];
        world.squares.make(sq);
        let found = world.squares.read(sq, |built| {
            built
                .buildings
                .iter()
                .find(|b| {
                    let plan = &world.map.buildings.plans[usize::from(b.placed.plan_idx)];
                    let roof = &plan.layouts[usize::from(b.placed.layout_idx)].roof;
                    matches!(roof, CompiledRoof::Flat { .. }) == flat
                        && (flat || b.placed.overhang > 0)
                        && i32::from(b.placed.top_y) / plan.storey_height >= storeys
                })
                .copied()
        });
        if let Some(house) = found {
            return house;
        }
    }
    panic!("no house with a flat roof {flat} and {storeys} storeys round the village");
}

impl Faceted {
    /// Whether a column is a wall's: on the rim of the house's footprint, and solid from the floor
    /// for 1.5 m.
    fn wall_column(&self, [x, z]: [i32; 2], house: &PlacedBuilding) -> bool {
        let (low, high) = (house.footprint_min_xz(), house.footprint_max_xz());
        let within = x >= low[0] && x < high[0] && z >= low[1] && z < high[1];
        let rim = x == low[0] || x == high[0] - 1 || z == low[1] || z == high[1] - 1;
        let options = &self.block.shared.options;
        let worldgen = self.block.sim.store.worldgen();
        within
            && rim
            && self.with_square_of([x, z], |map, seed, _, _, built| {
                (0..3).all(|up| {
                    let at = VoxelPos::new(x, house.origin[1] + up, z);
                    options.blocks.solid(map_block_at(worldgen, map, built, seed, at))
                })
            })
    }

    /// The spots of a horde at `place` that the pass refuses with the body overlapping a wall of
    /// `house`: tried one at a time by a horde of one, which comes out elsewhere, and in block by the
    /// standing check from where the pass starts a body.
    fn wall_refusals(&mut self, place: [i32; 2], house: &PlacedBuilding) -> u32 {
        let limits = limits(self.near_radius_m());
        let mut walls = 0;
        for spot in 0..spiral_spots(limits.near_radius_m, limits.body_area_m2) {
            let (dx, dz) = spiral_offset(SearchProgress { spot, turn: 0 }, &limits);
            let centre = HerdPos::from_metres(place[0], place[1]).to_position().moved([dx, 0.0, dz]).expect("pos");
            let columns = self.columns_under(&centre);
            if !columns.iter().any(|&column| self.wall_column(column, house)) {
                continue;
            }
            self.set_horde(place, 1);
            self.block.sim.herds.as_mut().expect("herds").rows[0].search.spot = spot;
            self.block.sim.step_herds(&self.block.shared);
            let [x, _, z] = metres(&centre);
            let taken = self.mobs().iter().any(|mob| {
                let [mx, _, mz] = metres(&mob.position);
                (mx - x).hypot(mz - z) < 0.01
            });

            let solid = |b: MorkBlockId| self.block.shared.options.blocks.solid(b);
            let top = columns.iter().map(|&[x, z]| self.block.sim.store.land_top(x, z, solid)).max().expect("columns");
            assert_ne!(top, NO_TOP);
            let start_m = f64::from(top + 2) * f64::from(VOXEL_METRES) + f64::from(SKIN);
            let [_, y, _] = metres(&centre);
            let start = centre.moved([0.0, (start_m - y) as f32, 0.0]).expect("pos");
            let state = ActorState { position: start, grounded: true, ..ActorState::default() };
            walls += u32::from(!taken && self.standing(&state).0 == GroundCheck::InBlock);
        }
        walls
    }
}

/// Brings a horde out whose place is the middle of a house's ground floor.
fn horde_in_a_house(flat: bool, storeys: i32) {
    let probe = Faceted::new(0, 8, false);
    let placed = find_house(&probe, flat, storeys).placed;
    assert!(flat || placed.overhang > 0, "a pitched roof with eaves");
    let (low, high) = (placed.footprint_min_xz(), placed.footprint_max_xz());
    let middle = [(low[0] + high[0]).div_euclid(4), (low[1] + high[1]).div_euclid(4)];
    // The spots cover the house and the ring of two columns round it.
    let half = [high[0] - low[0] + 4, high[1] - low[1] + 4].map(|columns| f64::from(columns) / 4.0);
    let near = (half[0].hypot(half[1]) + 1.0).ceil() as u32;
    let mut world = Faceted::new(0, near, false);
    world.warm(middle.map(|m| m * 2), 64);
    world.set_horde(middle, 64);
    world.come_out();

    let floor_m = f64::from(placed.origin[1]) * f64::from(VOXEL_METRES);
    let columns_outside = |[x, z]: [i32; 2]| {
        let out = |at: i32, low: i32, high: i32| (low - at).max(at - high + 1).max(0);
        out(x, low[0], high[0]).max(out(z, low[1], high[1]))
    };
    let (mut inside, mut eaves) = (0, 0);
    for mob in world.mobs() {
        let [x, y, z] = metres(&mob.position);
        let column = [x, z].map(|at| (at / f64::from(VOXEL_METRES)).floor() as i32);
        let outside = columns_outside(column);
        if outside == 0 {
            inside += 1;
            assert!((y - floor_m).abs() < 0.01, "inside the walls at {x}, {z}: {y}, the floor is {floor_m}");
        } else if outside <= 2 {
            eaves += u32::from(outside <= i32::from(placed.overhang));
            let bound = floor_m.max(world.highest_foot_m(&mob.position));
            assert!(y <= bound + 0.01, "beside the house at {x}, {z}: {y} over {bound}");
        }
    }
    let refused = world.block.sim.herds.as_ref().expect("herds").refused;
    assert!(inside > 0, "no zombie came out inside: {refused:?}");
    assert!(flat || eaves > 0, "none under the eaves: {refused:?}");
    assert!(world.wall_refusals(middle, &placed) > 0, "no wall refused a spot: {refused:?}");
}

#[test]
fn a_horde_in_a_house_with_a_flat_roof_stands_on_its_floor() {
    horde_in_a_house(true, 1);
}

#[test]
fn a_horde_in_a_house_with_a_pitched_roof_stands_on_its_floor() {
    horde_in_a_house(false, 2);
}

/// The highest open voxel of a bore under this foot, if one is cut there.
fn crown(foot: Foot) -> Option<i32> {
    let surface = i32::try_from(foot.ground.div_euclid(Q)).expect("a height in the world");
    if !foot.has_bores() {
        return None;
    }
    (surface - 64..surface).rev().find(|&y| foot.depth(i64::from(y)) <= 0)
}

/// The bored columns of the tunnel's square, two apart, each with the rock over it in voxels.
fn bored_columns(world: &Faceted) -> Vec<([i32; 2], i32)> {
    let sq = square_of_voxel(-477, 4204);
    world.squares.make(sq);
    let side = SQUARE as i32;
    let low = sq.map(|n| n as i32 * side);
    let mut out = Vec::new();
    for z in (low[1] + 16..low[1] + side - 16).step_by(2) {
        for x in (low[0] + 16..low[0] + side - 16).step_by(2) {
            let foot = world.foot([x, z]);
            if let Some(top) = crown(foot) {
                out.push(([x, z], i32::try_from(foot.ground.div_euclid(Q)).expect("in world") - top));
            }
        }
    }
    out
}

/// The bored columns a cell from open ground that lies below their crown: a mouth.
fn mouths(world: &Faceted, bored: &[([i32; 2], i32)]) -> Vec<[i32; 2]> {
    bored
        .iter()
        .filter(|&&([x, z], _)| {
            let top = crown(world.foot([x, z])).expect("bored");
            [[CELL, 0], [-CELL, 0], [0, CELL], [0, -CELL]].into_iter().any(|[dx, dz]| {
                let beside = world.foot([x + dx, z + dz]);
                !beside.has_bores() && beside.ground.div_euclid(Q) < i64::from(top)
            })
        })
        .map(|&(at, _)| at)
        .collect()
}

#[test]
fn a_horde_over_a_tunnel_stands_above_its_crown() {
    let mut world = Faceted::new(0, 4, true);
    let bored = bored_columns(&world);
    let mouths = mouths(&world, &bored);
    assert!(!mouths.is_empty(), "the tunnel's square has a mouth");
    let deepest = bored
        .iter()
        .filter(|(at, _)| mouths.iter().all(|m| (m[0] - at[0]).abs().max((m[1] - at[1]).abs()) > 16))
        .max_by_key(|(_, cover)| *cover)
        .expect("a column of the tunnel away from its mouths")
        .0;
    world.warm(deepest, 64);
    world.set_horde(deepest.map(|at| at.div_euclid(2)), 16);
    world.come_out();
    let mut over = 0;
    for mob in world.mobs() {
        let crowns = world.columns_under(&mob.position).into_iter().filter_map(|at| crown(world.foot(at)));
        let Some(top) = crowns.max() else { continue };
        over += 1;
        let [x, y, z] = metres(&mob.position);
        let above = f64::from(top + 1) * f64::from(VOXEL_METRES);
        assert!(y >= above, "at {x}, {z}: {y} is in the bore, whose crown is {above}");
        let highest = world.highest_foot_m(&mob.position);
        assert!(y <= highest + 0.01, "at {x}, {z}: {y} over the land at {highest}");
    }
    assert!(over > 0, "none came out over the bore at {deepest:?}");
}

#[test]
fn a_horde_comes_out_at_the_mouths_of_a_tunnel() {
    let mut world = Faceted::new(0, 8, true);
    let bored = bored_columns(&world);
    let all = mouths(&world, &bored);
    // One column for each mouth.
    let mut apart: Vec<[i32; 2]> = Vec::new();
    for at in all {
        if apart.iter().all(|m| (m[0] - at[0]).abs().max((m[1] - at[1]).abs()) > 32) {
            apart.push(at);
        }
    }
    assert!(!apart.is_empty(), "the tunnel's square has a mouth");
    for mouth in apart {
        world.warm(mouth, 64);
        let place = mouth.map(|at| at.div_euclid(2));
        world.set_horde(place, 8);
        world.come_out();
        let mobs = world.mobs();
        let refused = world.block.sim.herds.as_ref().expect("herds").refused;
        assert!(!mobs.is_empty(), "none came out at the mouth {mouth:?}: {refused:?}");
        for mob in mobs {
            world.assert_near(&mob.position, place);
            assert_eq!(world.standing(&mob).0, GroundCheck::Clear, "at the mouth {mouth:?}");
        }
    }
}

/// Eight drawn places of one seed: each gives a zombie, and every one stands.
fn drawn_places(seed_offset: u64) {
    let mut world = Faceted::new(seed_offset, 8, true);
    let places = world.draw_places(seed_offset + 1, 8, 3);
    let mut came = BTreeMap::new();
    let steep = places.iter().filter(|&&place| world.slope_at(place) > 20.0).count();
    assert!(steep >= 3, "{steep} of the places are steep");
    for place in places {
        let slope = world.slope_at(place);
        assert!(slope <= 35.0, "{slope}° at {place:?}");
        world.warm_round(place);
        world.set_horde(place, 8);
        world.come_out();
        let mobs = world.mobs();
        let refused = world.block.sim.herds.as_ref().expect("herds").refused;
        assert!(!mobs.is_empty(), "none came out at {place:?}: {refused:?}");
        assert_apart(&mobs);
        for mob in &mobs {
            world.assert_near(&mob.position, place);
            let [x, _, z] = metres(&mob.position);
            let (verdict, moved) = world.standing(mob);
            assert_eq!(verdict, GroundCheck::Clear, "at {x}, {z}");
            assert!(moved < 0.01, "at {x}, {z} it moved {moved} m once it stood");
        }
        came.insert(place, mobs.len());
    }
    let refused = world.block.sim.herds.as_ref().expect("herds").refused;
    println!("seed {}: came out {came:?}; refused {refused:?}", world.seed);
}

#[test]
fn drawn_places_of_the_first_seed_give_standing_zombies() {
    drawn_places(0);
}

#[test]
fn drawn_places_of_the_second_seed_give_standing_zombies() {
    drawn_places(1);
}

#[test]
fn drawn_places_of_the_third_seed_give_standing_zombies() {
    drawn_places(2);
}

/// The hill wood where it is thickest: a horde of the most one line holds comes out among the trunks.
///
/// The trunks are read off the map here and measured as circles in metres, so that a fault in the lookup which the pass
/// and its own check share would still show.
#[test]
fn a_horde_comes_out_between_the_trunks_of_a_wood() {
    const PLACES: [[i32; 2]; 2] = [[-692, 1516], [-404, 1724]];
    let (radius_m, count) = (16, 60);
    let mut world = Faceted::new(0, radius_m, true);
    let limits = limits(radius_m);
    let body = f64::from(world.block.shared.options.habitus_table.of(world.zombie).expect("zombie habitus").radius);
    for place in PLACES {
        world.warm_round(place);
        world.set_horde(place, count);
        let trunks = world.trunks_round(place, f64::from(radius_m) + 4.0);
        let overlap = |[x, z]: [f64; 2]| trunks.iter().any(|&([tx, tz], r)| (x - tx).hypot(z - tz) < r + body);
        let spots = spiral_spots(radius_m, limits.body_area_m2);
        let in_trunk = (0..spots)
            .filter(|&spot| {
                let (dx, dz) = spiral_offset(SearchProgress { spot, turn: 0 }, &limits);
                overlap([f64::from(place[0]) + f64::from(dx), f64::from(place[1]) + f64::from(dz)])
            })
            .count();
        world.come_out();
        let mobs = world.mobs();
        let refused = world.block.sim.herds.as_ref().expect("herds").refused;
        println!("{place:?}: {} trunks, {in_trunk} of {spots} spots in one, {} out", trunks.len(), mobs.len());
        assert!(in_trunk >= 3, "only {in_trunk} of {spots} spots at {place:?} lie in a trunk");
        assert_eq!(mobs.len(), usize::from(count), "at {place:?}: {refused:?}");
        assert_apart(&mobs);
        for mob in &mobs {
            let [x, y, z] = metres(&mob.position);
            assert!(!overlap([x, z]), "the body at {x}, {y}, {z} stands in a trunk");
            assert_eq!(world.standing(mob).0, GroundCheck::Clear, "at {x}, {z}");
        }
    }
}

#[test]
fn no_good_spot_is_refused_on_plain_slopes() {
    let mut world = Faceted::new(0, 8, false);
    let places = world.draw_places(7, 6, 6);
    let limits = limits(8);
    let step_box = world.block.sim.step_boxes[usize::from(world.zombie)].expect("step box");
    assert!(step_box.below_m >= 1.0, "a drop of {} m is under the metre the bound needs", step_box.below_m);
    let (mut tried, mut deep, mut low_start_overlaps) = (0, 0, 0);
    for place in places {
        let at_place = world.slope_at(place);
        assert!(at_place > 20.0, "{at_place}° at {place:?} is not a slope");
        world.warm_round(place);
        for spot in 0..spiral_spots(8, limits.body_area_m2) {
            world.set_horde(place, 1);
            let (dx, dz) = spiral_offset(SearchProgress { spot, turn: 0 }, &limits);
            let centre = HerdPos::from_metres(place[0], place[1]).to_position().moved([dx, 0.0, dz]).expect("pos");
            if !world.plain(&centre) || world.steepest_deg(world.widened(&centre, 1)) > 35.0 {
                continue;
            }
            tried += 1;
            world.block.sim.herds.as_mut().expect("herds").rows[0].search.spot = spot;
            let tick = world.block.sim.step_herds(&world.block.shared);
            let slope = world.steepest_deg(world.widened(&centre, 1));
            assert_eq!((tick.tries, tick.placed), (1, 1), "spot {spot} of {place:?}, {slope}°, was refused");

            let solid = |b: MorkBlockId| world.block.shared.options.blocks.solid(b);
            let top = world
                .columns_under(&centre)
                .into_iter()
                .map(|[x, z]| world.block.sim.store.land_top(x, z, solid))
                .max()
                .expect("a body covers a column");
            assert_ne!(top, NO_TOP);
            let start_m = f64::from(top + 2) * f64::from(VOXEL_METRES) + f64::from(SKIN);
            let mob = world.mobs()[0];
            deep += u32::from(start_m - metres(&mob.position)[1] > 0.5);
            let lower = start_m - f64::from(VOXEL_METRES) - metres(&mob.position)[1];
            let lowered = mob.position.moved([0.0, lower as f32, 0.0]).expect("pos");
            low_start_overlaps +=
                u32::from(world.standing(&ActorState { position: lowered, ..mob }).0 == GroundCheck::InBlock);
        }
    }
    println!("{tried} spots, {deep} dropping over half a metre, {low_start_overlaps} overlapping a voxel lower");
    assert!(deep > 0, "no spot dropped over half a metre");
    assert!(low_start_overlaps > 0, "no spot overlaps the ground a voxel lower");
}

#[test]
fn a_horde_on_a_slope_folds_whole_and_comes_out_whole_again() {
    let mut world = Faceted::new(0, 8, true);
    let place = world.draw_places(11, 1, 1)[0];
    let slope = world.slope_at(place);
    assert!(slope > 20.0, "{slope}° at {place:?} is not a slope");
    world.warm_round(place);
    world.set_horde(place, 4);
    let id = world.block.sim.herds.as_ref().expect("herds").rows[0].id;
    let line = |world: &Faceted| {
        let herds = world.block.sim.herds.as_ref().expect("herds");
        assert_eq!(herds.rows.len(), 1, "no second line");
        (herds.rows[0].id, herds.rows[0].folded)
    };
    world.come_out();
    assert_eq!((line(&world), world.mobs().len()), ((id, 0), 4), "the horde came out");

    world.move_player(place[0] + 2000, place[1]);
    for _ in 0..80 {
        world.block.sim.step_herds(&world.block.shared);
    }
    assert_eq!((line(&world), world.mobs().len()), ((id, 4), 0), "it folded whole into its line");

    world.free_slots();
    world.move_player(place[0] + 120, place[1]);
    world.come_out();
    assert_eq!((line(&world), world.mobs().len()), ((id, 0), 4), "it came out whole again");
}

#[test]
fn the_same_seed_gives_the_same_places() {
    let run = || {
        let mut world = Faceted::new(0, 8, true);
        let place = world.draw_places(13, 1, 1)[0];
        let slope = world.slope_at(place);
        assert!(slope > 20.0, "{slope}° at {place:?} is not a slope");
        world.warm_round(place);
        world.set_horde(place, 8);
        world.come_out();
        live_herded_snapshot(&world.block)
    };
    let first = run();
    assert_ne!(first, Vec::new(), "no zombie came out");
    assert_eq!(first, run());
}

/// A held try builds at least one thing a tick and is given up after `HELD_TICKS`, so a spot may not
/// need more builds than that. A spot over a chunk's corner needs eight chunks and four plant columns;
/// one in a chunk's middle may need nine columns, and then only two chunks.
#[test]
fn a_zombie_spot_needs_fewer_builds_than_a_try_is_held_ticks() {
    let world = Faceted::new(0, 8, true);
    let step_box = world.block.sim.step_boxes[usize::from(world.zombie)].expect("zombie step box");
    let (chunks, builds) = most_faceted_spot_builds(&step_box);
    assert_eq!((chunks, builds), (8, u32::from(cost::SPOT_BUILDS)));
}

/// On a porch the land is the deck, under its posts too: a zombie let down over a post is refused, one over any other
/// column away from the wall, right beside a post among them, stands on the deck. Over a chimney there is no land.
#[test]
fn a_zombie_is_let_down_on_a_deck_beside_its_posts_and_never_on_one_or_on_a_chimney() {
    let mut world = Faceted::of_set("trial-slate-house", 0, 8, false, &[(1, [0, 0])]);
    let porches: Vec<_> = (-2..=2)
        .flat_map(|z| (-2..=2).map(move |x| [x, z].map(|at| at * SQUARE as i32)))
        .flat_map(|corner| {
            world.with_square_of(corner, |map, _, _, houses, _| {
                let areas = houses.iter().map(|house| (house.placed, map.buildings.outwork_areas(&house.placed)));
                areas.filter_map(|(placed, areas)| Some((placed, areas.deck?, areas.chimney?))).collect::<Vec<_>>()
            })
        })
        .take(6)
        .collect();
    assert_eq!(porches.len(), 6, "slate houses near by");

    let habitus = *world.block.shared.options.habitus_table.of(world.zombie).expect("zombie habitus");
    let (mut on_posts, mut on_decks) = (0, 0);
    for (house, deck, chimney) in porches {
        world.warm([house.origin[0], house.origin[2]], 48);
        let floor = house.origin[1];
        let outward = world.map.buildings.front_outward(&house);
        let (dx, dz) = outward.delta();
        let middle = |[x, z]: [i32; 2], y: i32| {
            let at = [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5].map(|c| c * f64::from(VOXEL_METRES));
            MorkPosition::at_metres(at).expect("in the world").moved([0.0, SKIN, 0.0]).expect("in the world")
        };
        for at in (chimney.min[0]..chimney.max[0]).flat_map(|x| (chimney.min[1]..chimney.max[1]).map(move |z| [x, z])) {
            let land = world.block.sim.unfold_ground_y(&middle(at, floor), &habitus, &world.block.shared);
            assert_eq!(land, None, "over the chimney at {at:?}");
        }
        for at in (deck.min[0]..deck.max[0]).flat_map(|x| (deck.min[1]..deck.max[1]).map(move |z| [x, z])) {
            // The row along the wall is too near it for a zombie's middle.
            let behind = [at[0] - dx, at[1] - dz];
            if (0..2).any(|axis| behind[axis] < deck.min[axis] || behind[axis] >= deck.max[axis]) {
                continue;
            }
            let stands = world.block.sim.store.voxel(VoxelPos::new(at[0], floor, at[1]));
            let is_post =
                world.block.shared.options.blocks.blocks[usize::from(stands.block())].shape == MORK_SHAPE_POST;
            let from = world.block.sim.unfold_ground_y(&middle(at, floor), &habitus, &world.block.shared);
            let state = ActorState {
                changing: 0,
                position: middle(at, from.expect("the deck is land")),
                velocity: [0.0; 3],
                grounded: true,
                yaw: 0,
                pitch: 0,
                mode: MorkMovementMode::Walk,
                grab_pending: false,
                ladder: None,
            };
            let landing =
                world.block.sim.let_down_faceted(&world.block.shared, world.zombie, &state, &mut { u32::MAX });
            let Landing::Let(verdict, landed) = landing else { panic!("the squares are held") };
            if is_post {
                on_posts += 1;
                assert_eq!(verdict, GroundCheck::InBlock, "over the post at {at:?}");
                continue;
            }
            on_decks += 1;
            assert_eq!(verdict, GroundCheck::Clear, "over the deck at {at:?}");
            let over = metres(&landed.position)[1] - f64::from(floor) * f64::from(VOXEL_METRES);
            // At the deck's edge the body rests on the ground beside it where that is higher, by a step at most.
            let is_within = (0..2).all(|axis| deck.min[axis] < at[axis] && at[axis] + 1 < deck.max[axis]);
            let most = if is_within { 0.01 } else { f64::from(VOXEL_METRES) + 0.01 };
            assert!((-0.01..most).contains(&over), "{over} m over the deck at {at:?}");
        }
    }
    // Two rows of ten columns, three of them posts.
    assert_eq!((on_posts, on_decks), (6 * 3, 6 * 17));
}
