//! Builds the look study's stage (`mork_core::look_ground`), and says whether its shape closes, whether the
//! generator's chunks agree with it and how many polygons its chunk columns take. Set `MORK_LOOK_FIELD` for it.
#![allow(clippy::pedantic, reason = "a study's tool, never merged")]

use std::collections::BTreeMap;

use mork_core::look_ground::{SEED, STAGE, field, paint, shape, stage};
use mork_core::world::block::AIR;
use mork_core::world::chunk::Blocks;
use mork_core::world::coords::{SHIFT, VOLUME, VoxelPos};
use mork_core::world::worldgen::{Generator, block_at};

fn main() {
    let world = stage();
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
