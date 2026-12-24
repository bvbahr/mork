//! U-B3DYJFH5EUPAZBQV throwaway: the layout's work for a chunk beside today's generator, alternated on one host.
#[path = "../../U-B3DYJFH5EUPAZBQV-draft-sketch/src/layout.rs"]
mod layout;
use layout::*;
use mork_core::world::chunk::Blocks;
use mork_core::world::coords::ChunkPos;
use mork_core::world::voxel::Voxel;
use mork_core::world::worldgen::{Generator, MorkShape, MorkWorldgen, surface_height};
use std::hint::black_box;
use std::time::Instant;

fn mid(v: &mut [f64]) -> (f64, f64) {
    v.sort_by(f64::total_cmp);
    (v[v.len() / 2], v[v.len() * 99 / 100])
}

fn counts() -> [u64; 4] {
    [NOISES.get(), ROUTES.get(), STEPS.get(), LENS.get()]
}

fn main() {
    let worldgen = MorkWorldgen {
        surface: 1, subsoil: 2, rock: 3, slab: 4, ladder: 5, window: 6, lamp: 7, walls: [4, 8, 4, 4], wall_kinds: 2,
        shape: MorkShape { overhang: 32, cave_skin: 8, subsoil_depth: 3, plot_margin: 8, storey: 8, foundation: 6, door_height: 4, roof_wall_rise: 2 },
    };
    let seed = 5;
    let mut world = deadvox(seed);
    // As `new` in the sketch's second.rs.
    if std::env::args().nth(1).as_deref() == Some("new") {
        (world.apart, world.spread, world.settle, world.tunnel) = (900, 1000, 384, [500; 3]);
    }
    // Only the work of cold squares, over many more: which one asks the most.
    if std::env::args().nth(2).as_deref() == Some("wide") {
        let mut all = vec![];
        for seed in 5..23u64 {
            world.seed = seed;
            for i in 0..120i64 {
                let s = [mix(seed, 5, i, 0) as i64 % 40, mix(seed, 5, i, 1) as i64 % 40];
                let (before, t) = (counts()[0], Instant::now());
                black_box((world.places_near(&mut Cache::default(), s), world.roads_near(&mut Cache::default(), s)));
                all.push((counts()[0] - before, t.elapsed().as_secs_f64() * 1e3, seed, s));
            }
        }
        all.sort_by(|a, b| b.0.cmp(&a.0));
        println!("noises of {} cold squares of seeds 5 to 22: median {}, p99 {}, most {}", all.len(), all[all.len() / 2].0, all[all.len() / 100].0, all[0].0);
        for w in &all[..5] { println!("  {} noises, {:.1} ms, seed {} square {:?}", w.0, w.1, w.2, w.3); }
        return;
    }
    let mut generator = Generator::new();
    let mut out: Box<Blocks> = Box::new([Voxel::default(); 4096]);
    let (mut today, mut heights, mut nodes, mut cold, mut next) = (vec![], vec![], vec![], vec![], vec![]);
    let (mut most_roads, mut most_near, mut node_noise, mut roads_sum) = (0, 0, 0u64, 0usize);
    let (mut cold_most, mut next_most) = ([0u64; 4], [0u64; 4]);
    let (mut cold_sum, mut next_sum) = ([0u64; 4], [0u64; 4]);
    let squares = 60i64;
    for i in 0..squares {
        let h = mix(9, 1, i, 0);
        let s = [(h % 40) as i64 - 20, ((h >> 32) % 40) as i64 - 20];
        let mut cache = Cache::default();
        // Nothing known, then the square beside it.
        for (who, s) in [(0, s), (1, [s[0] + 1, s[1]])] {
            let before = counts();
            let t = Instant::now();
            let places = world.places_near(&mut cache, s);
            let roads = world.roads_near(&mut cache, s);
            let took = t.elapsed().as_secs_f64() * 1e6;
            let now = counts();
            for k in 0..4 {
                let d = now[k] - before[k];
                let (most, sum) = if who == 0 { (&mut cold_most, &mut cold_sum) } else { (&mut next_most, &mut next_sum) };
                most[k] = most[k].max(d);
                sum[k] += d;
            }
            if who == 0 { cold.push(took) } else { next.push(took) }
            most_roads = most_roads.max(roads.len());
            roads_sum += roads.len();
            for c in 0..40 {
                let h = mix(9, 2, i * 2 + who, c);
                let (cx, cz) = (s[0] * 128 + (h % 128) as i64, s[1] * 128 + ((h >> 32) % 128) as i64);
                // Today's: a chunk at the surface, whole, and its columns' heights alone.
                let y = surface_height(seed, (cx * 16 + 8) as i32, (cz * 16 + 8) as i32) >> 4;
                let t = Instant::now();
                generator.generate_chunk(&worldgen, seed, ChunkPos::new(cx as i32, y, cz as i32), &mut out);
                today.push(t.elapsed().as_secs_f64() * 1e6);
                black_box(&out);
                let t = Instant::now();
                let mut sum = 0;
                for z in 0..16 {
                    for x in 0..16 {
                        sum += surface_height(seed, (cx * 16) as i32 + x, (cz * 16) as i32 + z);
                    }
                }
                heights.push(t.elapsed().as_secs_f64() * 1e6);
                black_box(sum);
                // The layout's: the chunk column's 25 nodes, the square's roads and places at hand.
                let before = counts()[0];
                let t = Instant::now();
                let mut sum = 0;
                for z in 0..=4 {
                    for x in 0..=4 {
                        sum += world.ground(&places, &roads, cx * 16 + x * 4, cz * 16 + z * 4).height;
                    }
                }
                nodes.push(t.elapsed().as_secs_f64() * 1e6);
                black_box(sum);
                node_noise = node_noise.max(counts()[0] - before);
                let close = roads.iter().filter(|r| r.near([cx * 16 + 8, cz * 16 + 8]).is_some_and(|n| n.away < 160 * Q)).count();
                most_near = most_near.max(close);
            }
        }
    }
    println!("us, median and p99: today's chunk {:.1?}, its heights alone {:.1?}, the layout's 25 nodes {:.1?}", mid(&mut today), mid(&mut heights), mid(&mut nodes));
    println!("us, median and p99: a square with nothing known {:.0?}, the square beside it {:.0?}", mid(&mut cold), mid(&mut next));
    println!("roads a square: most {most_roads}, mean {:.1}; within 80 m of a chunk: most {most_near}", roads_sum as f64 / (2 * squares) as f64);
    println!("size of a road {} bytes, a place {}", size_of::<Road>(), size_of::<Place>());
    if cfg!(feature = "counted") {
        println!("noise a chunk column, most {node_noise}; today 1024 for heights");
        println!("[noise, routes, route steps, lens tests] cold most {cold_most:?} mean {:?}; beside most {next_most:?} mean {:?}", cold_sum.map(|v| v / squares as u64), next_sum.map(|v| v / squares as u64));
    }
}
