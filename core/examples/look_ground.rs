//! Builds the look study's stage (`mork_core::look_ground`), and says whether its shape closes, whether the
//! generator's chunks agree with it and how many polygons its chunk columns take. Set `MORK_LOOK_FIELD` for it.
//! `floor <options>` answers lines of `x z from`, in metres, with the drawn floor there; `walk <x> <z> <dx> <dz>
//! <metres a frame> <frames> <limit>` walks the stage and prints each frame's place, height and what stopped it.
#![allow(clippy::pedantic, reason = "a study's tool, never merged")]

use std::collections::BTreeMap;

use mork_core::look_ground::{SEED, STAGE, drawn, field, land, paint, scenes, shape, stage};
use mork_core::world::block::AIR;
use mork_core::world::chunk::Blocks;
use mork_core::world::coords::{SHIFT, VOLUME, VoxelPos};
use mork_core::world::worldgen::{Generator, block_at};

/// Answers each line of `x z from` with the height of the highest drawn floor not above `from`, all in metres.
fn floors(options: &str) {
    let drawn = drawn::Drawn::new(options);
    for line in std::io::stdin().lines().map_while(Result::ok) {
        let n: Vec<f64> = line.split_whitespace().filter_map(|w| w.parse().ok()).collect();
        if let [x, z, from] = n[..] {
            println!("{}", drawn.floor(x * 2.0, z * 2.0, from * 2.0) / 2.0);
        }
    }
}

/// How high above the feet a walk looks for a wall, and the highest rise it steps, in voxels.
const HEAD: f64 = 3.4;
const STEP: f64 = 1.0;

/// The walk of the pictures: by the height under one point, up a rise of a block at once, and up natural ground no
/// steeper than the limit. It proves nothing of a body's box.
fn walk(n: &[f64]) {
    let world = stage();
    let [x, z, dx, dz, metres, frames, limit] = *n else { panic!("walk takes seven numbers") };
    let (long, fine) = (dx.hypot(dz), 32.0);
    let (dx, dz) = (dx / long / fine, dz / long / fine);
    let mut at = [x * 2.0, world.floor(x * 2.0, z * 2.0, 60.0), z * 2.0];
    let mut stopped = String::from("walks");
    let mut most: f64 = 0.0;
    for _ in 0..frames as usize {
        println!("{} {} {} {most:.0} {stopped}", at[0] / 2.0, at[1] / 2.0, at[2] / 2.0);
        for _ in 0..(metres * 2.0 * fine).round() as usize {
            let (x, z) = (at[0] + dx, at[2] + dz);
            // Past the reach of a step there is ground at `from` itself.
            let y = world.floor(x, z, at[1] + STEP + 0.1);
            if y > at[1] + STEP + 0.01 {
                stopped = format!("stopped-by-a-wall-of-{:.2}-m-or-more", (y - at[1]) / 2.0);
                break;
            }
            if (0..14).any(|k| world.solid_at([x, y + 0.1 + (HEAD - 0.1) * f64::from(k) / 13.0, z])) {
                stopped = "stopped-by-what-is-over-it".into();
                break;
            }
            let under = [x, y - 0.01, z];
            if world.mark(under.map(|c| c.floor() as i32)).is_none() {
                let steep = world.field.normal_at(under)[1].clamp(-1.0, 1.0).acos().to_degrees();
                most = most.max(steep);
                if y > at[1] && steep > limit {
                    stopped = format!("stopped-by-a-facet-of-{steep:.0}-degrees");
                    break;
                }
            }
            at = [x, y, z];
        }
    }
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    match words.first().map(String::as_str) {
        Some("floor") => return floors(&words[1..].join(" ")),
        Some("walk") => return walk(&words[1..].iter().map(|w| w.parse().expect("a number")).collect::<Vec<_>>()),
        _ => {}
    }
    let world = stage();
    println!("lone sliver and what is dug: {:?}", scenes::lone(land()));
    println!("the skin left hanging: {:?}", scenes::hanging(land()).0);
    println!("marks {}, refused {:?}", world.marks.len(), world.refused);
    for rough in [0.0, 0.2] {
        let shape = shape::Shape::new(world, rough);
        println!("rough {rough}: {} facets, {:?}", shape.facets.len(), shape.check());
        if rough > 0.0 {
            continue;
        }
        let mut columns: BTreeMap<(i32, i32), (u32, u32, bool)> = BTreeMap::new();
        for poly in &shape.polys {
            let at = shape.points[poly.corners[0] as usize];
            let count = columns.entry((at[0].floor() as i32 >> SHIFT, at[2].floor() as i32 >> SHIFT)).or_default();
            count.0 += 1;
            count.1 += poly.triangles.len() as u32;
        }
        for v in shape.marks.keys() {
            if let Some(count) = columns.get_mut(&(v[0] >> SHIFT, v[2] >> SHIFT)) {
                count.2 = true;
            }
        }
        for marked in [false, true] {
            let mut of: Vec<_> =
                columns.iter().filter(|(_, c)| c.2 == marked).map(|(&at, &c)| (c.0, c.1, at)).collect();
            of.sort_unstable();
            let sum = of.iter().fold((0, 0), |a, c| (a.0 + c.0, a.1 + c.1));
            let n = of.len().max(1) as u32;
            println!(
                "marked {marked}: {} columns, polygons {} and triangles {} on average, least {:?}, median {:?}, most {:?}",
                of.len(),
                sum.0 / n,
                sum.1 / n,
                of.first(),
                of.get(of.len() / 2),
                of.last(),
            );
        }
        let mut dug: BTreeMap<(i32, i32), u32> = BTreeMap::new();
        for v in world.marks.keys() {
            *dug.entry((v[0] >> SHIFT, v[2] >> SHIFT)).or_default() += 1;
        }
        let mut dug: Vec<_> = dug.into_iter().map(|(at, n)| (columns.get(&at).map(|c| (c.0, c.1)), n, at)).collect();
        dug.sort_unstable();
        println!("columns of the scenes, (polygons, triangles), acts' marks, place: {dug:?}");
        let painted = paint::paint(&world.field, &shape);
        println!(
            "{} corners; light in the open, least {:?}",
            painted.corners.len() / 16,
            painted.corners.chunks(16).map(|c| c[9]).fold(15.0, f32::min)
        );
        let mut made = [0u32; 4];
        painted.grown.iter().filter(|&&m| m < 4).for_each(|&m| made[m as usize] += 1);
        println!("columns of turf, earth, rock, dust: {made:?}");
    }
    // The generator's chunks hold what the shape's voxels say, and so does the voxel's own path.
    let (mut generator, mut wrong, mut asked) = (Generator::new(), 0, 0);
    let mut blocks: Box<Blocks> = vec![AIR; VOLUME].into_boxed_slice().try_into().expect("a chunk's volume");
    let low = VoxelPos::new(field::STAGE_LOW[0], field::STAGE_LOW[1], field::STAGE_LOW[2]).chunk();
    for i in 0..32 * 32 * 16 {
        let mut chunk = low;
        (chunk.x, chunk.y, chunk.z) = (low.x + 1 + i % 31, low.y + i / 1024, low.z + 1 + i / 32 % 31);
        generator.generate_chunk(&STAGE, SEED, chunk, &mut blocks);
        for index in (0..VOLUME).step_by(7) {
            let v = chunk.voxel(index);
            asked += 1;
            wrong += u32::from((blocks[index] != AIR && blocks[index] != STAGE.ladder) != world.solid([v.x, v.y, v.z]));
            wrong += u32::from(block_at(&STAGE, SEED, v) != blocks[index]);
        }
    }
    println!("generator against the shape: {wrong} of {asked} voxels differ");
}
