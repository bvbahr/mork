//! The two checks of the brief.

use std::collections::{BTreeSet, HashMap};

use mork_core::actors::position::MorkPosition;
use mork_core::content::SharedContent;
use mork_core::look_map;
use mork_core::movement::{ActorState, FULL_INPUT, Ladders, MorkMovementMode, MoveInput, Solids, step};
use mork_core::world::block::{AIR, Facing, MorkBlockId, MorkBlockTable};
use mork_core::world::chunk::{Blocks, air};
use mork_core::world::coords::{ChunkPos, EDGE, VoxelPos};
use mork_core::world::map::{Builder, Foot, List, SQUARE, Square};
use mork_core::world::worldgen::{Generator, MorkWorldgen, block_at};

use crate::{Land, Road, SEED};

/// A square's list built here, apart from the generator's cache.
struct Own {
    builder: Box<Builder>,
    lists: HashMap<Square, Box<List>>,
    feet: HashMap<(i32, i32), Foot>,
}

impl Own {
    fn list(&mut self, square: Square) -> &List {
        let builder = &mut self.builder;
        self.lists.entry(square).or_insert_with(|| {
            let mut list = Box::new(List::new());
            builder.build(look_map::map().expect("installed"), SEED, square, &mut list);
            list
        })
    }

    /// The field at the middle of `v`, from `List::foot` at the four nodes of its tetrahedron: the weights are those
    /// of the simplex that sorting the voxel's middle within its cell gives. Above 0 in the ground.
    fn field(&mut self, v: VoxelPos) -> f64 {
        let square = [v.x, v.z].map(|c| i64::from(c).div_euclid(SQUARE));
        let at = [v.x, v.y, v.z].map(|c| (f64::from(c) + 0.5) / 4.0);
        let mut node = at.map(|c| c.floor() as i32);
        let within: [f64; 3] = std::array::from_fn(|i| at[i] - at[i].floor());
        let mut order = [0, 1, 2];
        order.sort_by(|&a, &b| within[b].total_cmp(&within[a]));
        let weights = [
            1.0 - within[order[0]],
            within[order[0]] - within[order[1]],
            within[order[1]] - within[order[2]],
            within[order[2]],
        ];
        let mut value = 0.0;
        for (i, weight) in weights.into_iter().enumerate() {
            if i > 0 {
                node[order[i - 1]] += 1;
            }
            if weight == 0.0 {
                continue;
            }
            let [x, y, z] = node.map(|n| n * 4);
            let foot = match self.feet.get(&(x, z)) {
                Some(foot) => *foot,
                None => {
                    let foot = self.list(square).foot(look_map::map().expect("installed"), SEED, x.into(), z.into());
                    // A node on a border has the same from the square across it.
                    for (axis, c) in [x, z].into_iter().enumerate() {
                        if i64::from(c).rem_euclid(SQUARE) == 0 {
                            let mut other = square;
                            other[axis] = i64::from(c) / SQUARE - i64::from(square[axis] == i64::from(c) / SQUARE);
                            let across = self
                                .list(other)
                                .foot(look_map::map().expect("installed"), SEED, x.into(), z.into());
                            assert_eq!(across, foot, "the two squares' nodes differ at {x} {z}");
                        }
                    }
                    self.feet.insert((x, z), foot);
                    foot
                }
            };
            value += weight * foot.depth(y.into()) as f64;
        }
        value
    }
}

/// The chunks to compare, each with why it was taken.
fn chosen(land: &Land) -> Vec<(ChunkPos, &'static str)> {
    let edge = EDGE as i32;
    let mut out: Vec<(ChunkPos, &'static str)> = Vec::new();
    let mut seen = BTreeSet::new();
    let mut add = |x: f64, y: i32, z: f64, why: &'static str| {
        let pos = ChunkPos::new((x.floor() as i32).div_euclid(edge), y.div_euclid(edge), (z.floor() as i32).div_euclid(edge));
        if seen.insert((pos.x, pos.y, pos.z)) {
            out.push((pos, why));
        }
    };
    let surface = |x: f64, z: f64| look_map::surface(SEED, x.floor() as i32, z.floor() as i32);
    let spread = |points: Vec<(f64, f64, f64)>, most: usize| {
        let by = (points.len() / most).max(1);
        points.into_iter().step_by(by).take(most).collect::<Vec<_>>()
    };
    let map = look_map::map().expect("installed");
    let mut tunnels = Vec::new();
    let mut cuts = Vec::new();
    for road in &land.roads {
        for (i, p) in road.points.iter().enumerate() {
            if p.tunnel {
                // The floor and the roof of the bore.
                tunnels.push((p.at[0], p.height - 1.0, p.at[1]));
                tunnels.push((p.at[0], p.height + 12.0, p.at[1]));
            } else if i % 8 == 0 && map.land(SEED, p.at[0] as i64, p.at[1] as i64) as f64 / 256.0 - p.height > 16.0 {
                cuts.push((p.at[0], p.height, p.at[1]));
            }
        }
    }
    for (x, y, z) in spread(tunnels, 100) {
        add(x, y as i32, z, "tunnel");
    }
    for (x, y, z) in spread(cuts, 50) {
        add(x, y as i32 + 1, z, "cut");
    }
    for place in land.places.iter().take(60) {
        add(place.at[0] + 20.0, surface(place.at[0] + 20.0, place.at[1]), place.at[1], "place");
    }
    // Both sides of a square's border, where a road crosses it.
    let mut borders = 0;
    for road in &land.roads {
        for pair in road.points.windows(2) {
            let [a, b] = [pair[0].at, pair[1].at];
            let crossed = (a[0] / SQUARE as f64).floor() != (b[0] / SQUARE as f64).floor();
            if crossed && !pair[0].tunnel && borders < 40 {
                let x = (b[0] / SQUARE as f64).round() * SQUARE as f64;
                let y = surface(x, b[1]);
                add(x - 1.0, y, b[1], "border");
                add(x, y, b[1], "border");
                borders += 1;
            }
        }
    }
    // Open country.
    for i in 0..120 {
        let square = land.places[i % land.places.len()].square;
        let x = (square[0] * SQUARE) as f64 + ((i * 397) % SQUARE as usize) as f64;
        let z = (square[1] * SQUARE) as f64 + ((i * 811) % SQUARE as usize) as f64;
        add(x, surface(x, z), z, "country");
    }
    out
}

fn chunk(generator: &mut Generator, worldgen: &MorkWorldgen, pos: ChunkPos) -> Box<Blocks> {
    let mut out = air();
    generator.generate_chunk(worldgen, SEED, pos, &mut out);
    out
}

pub fn ground(shared: &SharedContent) {
    println!(
        "Fails if: any voxel outside a building differs from the field worked out from List::foot; any voxel of a \
         chunk differs between a generator that made others before, a fresh one and block_at; or fewer than 200 \
         chunks, 10 squares, or no chunk of a tunnel, cut, place or border."
    );
    let worldgen = shared.worldgen();
    let land = Land::read(4);
    let chunks = chosen(&land);
    let mut own = Own { builder: Box::new(Builder::new()), lists: HashMap::new(), feet: HashMap::new() };
    let mut warm = Generator::new();
    let mut squares = BTreeSet::new();
    let mut whys: HashMap<&str, usize> = HashMap::new();
    let (mut voxels, mut built, mut solid, mut differ, mut paths) = (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for &(pos, why) in &chunks {
        let origin = pos.voxel(0);
        squares.insert([origin.x, origin.z].map(|c| i64::from(c).div_euclid(SQUARE)));
        *whys.entry(why).or_default() += 1;
        let made = chunk(&mut warm, &worldgen, pos);
        let fresh = chunk(&mut Generator::new(), &worldgen, pos);
        for (i, &block) in made.iter().enumerate() {
            let v = pos.voxel(i);
            voxels += 1;
            hash = (hash ^ u64::from(block)).wrapping_mul(0x100_0000_01b3);
            paths += u64::from(block != fresh[i] || block != block_at(&worldgen, SEED, v));
            let in_building = look_map::building_at(&worldgen, SEED, v.x, v.z)
                .is_some_and(|b| b.block(&worldgen, SEED, v).is_some());
            if in_building {
                built += 1;
                continue;
            }
            let expected = own.field(v) > 0.0;
            solid += u64::from(expected);
            differ += u64::from(expected != (block != AIR));
        }
    }
    println!(
        "{} chunks of {EDGE}^3 over {} squares {whys:?}: {voxels} voxels, {solid} ground, {built} in buildings (left \
         out); {differ} differ from the field, {paths} differ between paths; chunk hash {hash:016x}",
        chunks.len(),
        squares.len()
    );
    let kinds = ["tunnel", "cut", "place", "border"].iter().all(|k| whys.contains_key(k));
    assert!(differ == 0 && paths == 0 && chunks.len() >= 200 && squares.len() >= 10 && kinds, "the check fails");
    println!("ground: holds");
}

/// The world as the step reads it: the generated chunks.
struct World<'a> {
    worldgen: MorkWorldgen,
    table: &'a MorkBlockTable,
    chunks: std::cell::RefCell<(Generator, HashMap<[i32; 3], Box<Blocks>>)>,
}

impl World<'_> {
    fn block(&self, [x, y, z]: [i32; 3]) -> MorkBlockId {
        let edge = EDGE as i32;
        let key = [x.div_euclid(edge), y.div_euclid(edge), z.div_euclid(edge)];
        let (generator, chunks) = &mut *self.chunks.borrow_mut();
        let blocks = chunks
            .entry(key)
            .or_insert_with(|| chunk(generator, &self.worldgen, ChunkPos::new(key[0], key[1], key[2])));
        let [x, y, z] = [x, y, z].map(|c| c.rem_euclid(edge) as usize);
        blocks[x + z * EDGE + y * EDGE * EDGE]
    }
}

impl Solids for World<'_> {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        self.table.solid(self.block(voxel))
    }
}

impl Ladders for World<'_> {
    fn ladder(&self, _: [i32; 3]) -> Option<Facing> {
        None
    }
}

struct Walked {
    ticks: u64,
    metres: f64,
    stops: Vec<String>,
    /// The farthest the body's feet were from the road's height, in voxels.
    off: f64,
}

/// Walks the road's middle from its first point to its last, or back, as a player at walking speed would.
fn walk_road(shared: &SharedContent, world: &World, road: &Road) -> Walked {
    const DT: f32 = 1.0 / 30.0;
    let habitus = *shared.actors().habitus_table().player();
    let points = &road.points;
    let start = points[0].at;
    let y = look_map::surface(SEED, start[0] as i32, start[1] as i32) + 1;
    let at = [start[0].floor() as i32, y + 1, start[1].floor() as i32];
    let mut state = ActorState {
        position: MorkPosition::of_voxel_centre(at),
        velocity: [0.0; 3],
        grounded: false,
        yaw: 0,
        pitch: 0,
        mode: MorkMovementMode::Walk,
        grab_pending: false,
        ladder: None,
    };
    let chunk_metres = EDGE as f64 * 0.5;
    let (mut next, mut ticks, mut still, mut walked) = (1usize, 0u64, 0u32, 0.0f64);
    let mut stops = Vec::new();
    let mut off = 0.0f64;
    while next < points.len() {
        let here: [f64; 3] = std::array::from_fn(|i| {
            (f64::from(state.position.chunk[i]) * chunk_metres + f64::from(state.position.offset[i])) * 2.0
        });
        let before = next;
        while next < points.len() && (points[next].at[0] - here[0]).hypot(points[next].at[1] - here[2]) < 3.0 {
            next += 1;
        }
        if next == points.len() {
            break;
        }
        still = if next == before { still + 1 } else { 0 };
        if still > 90 {
            let p = points[next];
            stops.push(format!(
                "at {:.0} {:.1} {:.0} (voxels), {:.0} m along, tunnel {}, road height {:.1}",
                here[0],
                here[1],
                here[2],
                p.along / 2.0,
                p.tunnel,
                p.height
            ));
            // Set down further on, to find the other stops.
            next = (next + 8).min(points.len() - 1);
            let q = points[next];
            let y = if q.tunnel {
                q.height as i32 + 2
            } else {
                look_map::surface(SEED, q.at[0] as i32, q.at[1] as i32) + 2
            };
            state.position = MorkPosition::of_voxel_centre([q.at[0] as i32, y, q.at[1] as i32]);
            state.velocity = [0.0; 3];
            still = 0;
            next += 1;
            continue;
        }
        let to = points[next].at;
        let turn = (to[0] - here[0]).atan2(to[1] - here[2]) / std::f64::consts::TAU;
        let yaw = (turn.rem_euclid(1.0) * 65536.0) as u16;
        let input = MoveInput { forward: FULL_INPUT, yaw, ..MoveInput::neutral() };
        let moved = step(&habitus, DT, &state, input, world);
        let delta: [f64; 3] = std::array::from_fn(|i| {
            f64::from(moved.position.chunk[i] - state.position.chunk[i]) * chunk_metres
                + f64::from(moved.position.offset[i] - state.position.offset[i])
        });
        walked += delta[0].hypot(delta[2]);
        state = moved;
        if state.grounded {
            off = off.max((here[1] - points[next].height).abs());
        }
        ticks += 1;
    }
    Walked { ticks, metres: walked, stops, off }
}

pub fn walk(shared: &SharedContent) {
    println!(
        "Fails if: a body stepped by movement::step at the player's walk speed, steering along a road's middle, stays \
         within a metre and a half of one point for 3 s anywhere on a road from place to place; or if no walked road \
         has a tunnel, or none a cut of 5 m or more; or if the feet are ever more than 1.5 m over or under the road's \
         height, which would be a walk over a tunnel or beside its road."
    );
    let map = look_map::map().expect("installed");
    let land = Land::read(3);
    let table = shared.table();
    let world = World { worldgen: shared.worldgen(), table: &table, chunks: Default::default() };
    let depth = |road: &Road| {
        road.points
            .iter()
            .filter(|p| !p.tunnel)
            .map(|p| map.land(SEED, p.at[0] as i64, p.at[1] as i64) as f64 / 256.0 - p.height)
            .fold(0.0, f64::max)
    };
    let tunnel = land
        .roads
        .iter()
        .filter(|r| r.points.iter().any(|p| p.tunnel))
        .min_by(|a, b| a.points[0].at[0].hypot(a.points[0].at[1]).total_cmp(&b.points[0].at[0].hypot(b.points[0].at[1])))
        .expect("a road with a tunnel");
    let cut = land.roads.iter().max_by(|a, b| depth(a).total_cmp(&depth(b))).expect("a road");
    let mut all_stops = 0;
    let mut off = 0.0f64;
    let (mut roads, mut total, mut tunnels) = (0, 0.0, 0);
    let mut walk = |name: &str, road: &Road, tell: bool| {
        let walked = walk_road(shared, &world, road);
        let [a, b] = land.ends(road);
        let in_tunnel = road.points.windows(2).filter(|w| w[1].tunnel).map(|w| w[1].along - w[0].along).sum::<f64>();
        roads += 1;
        tunnels += usize::from(in_tunnel > 0.0);
        total += walked.metres;
        all_stops += walked.stops.len();
        off = off.max(walked.off);
        if tell {
            println!("{name}: feet at most {:.1} m off the road's height", walked.off / 2.0);
        }
        if tell || !walked.stops.is_empty() {
            println!(
                "{name}: {} to {}, {} road of {:.0} m, {:.0} m in tunnel, deepest cut {:.1} m: walked {:.0} m in \
                 {:.0} s, {} stop(s)",
                a.name(),
                b.name(),
                crate::ROADS[road.kind],
                road.length() / 2.0,
                in_tunnel / 2.0,
                depth(road) / 2.0,
                walked.metres,
                walked.ticks as f64 / 30.0,
                walked.stops.len()
            );
            for stop in walked.stops.iter().take(5) {
                println!("  stopped {stop}");
            }
        }
        world.chunks.borrow_mut().1.clear();
    };
    walk("the tunnel's road", tunnel, true);
    walk("the deep cut's road", cut, true);
    for road in &land.roads {
        walk("another", road, false);
    }
    // And each the other way, since a step that is walked down may stop one going up.
    for road in &land.roads {
        let mut back = road.clone();
        back.points.reverse();
        let whole = road.length();
        for p in &mut back.points {
            p.along = whole - p.along;
        }
        walk("back", &back, false);
    }
    println!("{roads} walks, each road both ways ({tunnels} through a tunnel), {total:.0} m, {all_stops} stop(s)");
    println!("feet at most {:.1} m off the road's height on all of them", off / 2.0);
    assert!(all_stops == 0 && depth(cut) >= 10.0 && tunnels > 0 && off <= 3.0, "the check fails");
    println!("walk: holds");
}
