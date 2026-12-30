//! What is told, not judged: the size of a chunk's collider and the time to build it, in f32, over 64 chunks each of the
//! real map's calm ground and village, and of a high-rise made here.
//!
//! `cargo test --release -p mork-core --lib strikes::figures -- --ignored --nocapture` prints them.

use std::time::Instant;

use mork_test_support::{thread_allocated_bytes, thread_live_bytes};
use rapier3d::math::Vector;
use rapier3d::prelude::{SharedShape, TriMeshFlags};

use super::scene::{Design, Scene};
use super::*;

const CHUNKS: usize = 64;
const TIMES: usize = 9;

/// The collider of one mesh, as the engine of the probe builds it.
fn build(mesh: &Triangles) -> SharedShape {
    let mesh = mesh.parted(false);
    let points: Vec<Vector> = mesh.points.iter().map(|&[x, y, z]| Vector::new(x as f32, y as f32, z as f32)).collect();
    let flags = TriMeshFlags::FIX_INTERNAL_EDGES | TriMeshFlags::DELETE_DEGENERATE_TRIANGLES;
    SharedShape::trimesh_with_flags(points, mesh.indices, flags).expect("a mesh with triangles")
}

/// The median and the most of `of`.
fn median_and_worst(mut of: Vec<f64>) -> (f64, f64) {
    of.sort_by(f64::total_cmp);
    (of[of.len() / 2], of[of.len() - 1])
}

fn measure(what: &str, meshes: &[Triangles]) {
    assert_eq!(meshes.len(), CHUNKS, "{what}");
    let (mut triangles, mut asked, mut held, mut time) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for mesh in meshes {
        triangles.push(mesh.indices.len() as f64);
        let (bytes, live) = (thread_allocated_bytes(), thread_live_bytes());
        let shape = build(mesh);
        asked.push((thread_allocated_bytes() - bytes) as f64 / 1024.0);
        held.push((thread_live_bytes() - live) as f64 / 1024.0);
        drop(shape);
        let taken = (0..TIMES).map(|_| {
            // wall: measure
            let began = Instant::now();
            let shape = std::hint::black_box(build(mesh));
            // wall: measure
            let taken = began.elapsed().as_secs_f64() * 1000.0;
            drop(shape);
            taken
        });
        time.push(median_and_worst(taken.collect()).0);
    }
    let told = [triangles, asked, held, time].map(median_and_worst);
    println!(
        "{what} | {:.0}, {:.0} | {:.1}, {:.1} | {:.1}, {:.1} | {:.3}, {:.3}",
        told[0].0, told[0].1, told[1].0, told[1].1, told[2].0, told[2].1, told[3].0, told[3].1
    );
}

/// The first 64 chunks of `bounds` of the real map that have a surface and pass `wanted`, the nearest the middle first.
fn of_the_map(bounds: [[i32; 2]; 3], wanted: impl Fn(&[Quad]) -> bool) -> Vec<Triangles> {
    let shared = base_shared();
    let table = base_blocks();
    let mut wg = shared.worldgen();
    wg.faceted = 1;
    let squares = TestSquares::new(shared.map().expect("base shared holds map").clone(), NEW_GROUND_SEED);
    let patch = RealPatch::generate(&wg, &table, &squares, bounds);
    let [mut meshes] = patch.meshes([0], |built, v, held| patch.told(built, v, held));
    let middle = bounds.map(|[low, high]| (low + high) / 2);
    meshes.retain(|(_, quads)| !quads.is_empty() && wanted(quads));
    meshes.sort_by_key(|(at, _)| (at.x - middle[0]).pow(2) + (at.z - middle[2]).pow(2));
    assert!(meshes.len() >= CHUNKS, "only {} chunks wanted", meshes.len());
    meshes.iter().take(CHUNKS).map(|(at, quads)| Triangles::of(world_triangles(*at, quads).into_iter())).collect()
}

/// A high-rise 32 m each way on flat ground: a floor every 3 m, outer walls with a window every 2 m, and inner walls
/// with doorways every 4 m.
fn high_rise() -> Vec<Triangles> {
    let design = Design::natural(
        |_, _| 0.0,
        |x, y, z| {
            let within = (0..64).contains(&x) && (0..64).contains(&z) && (0..64).contains(&y);
            let floor = y % 6 == 0;
            let outer = x == 0 || x == 63 || z == 0 || z == 63;
            let along = if x == 0 || x == 63 { z } else { x };
            let window = (2..4).contains(&(y % 6)) && along % 4 >= 2;
            let inner = (x % 8 == 7 && !(z % 8 < 2 && y % 6 < 5)) || (z % 8 == 7 && !(x % 8 < 2 && y % 6 < 5));
            let built = floor || (outer && !window) || (!outer && inner);
            (within && built).then(|| Voxel::new(WALL, RampMode::Off).expect("fits"))
        },
    );
    let scene = Scene::new(&design, [[8.0, 8.0, 8.0], [24.0, 24.0, 24.0]]);
    let inside = |at: &ChunkPos| [at.x, at.y, at.z].iter().all(|c| (0..4).contains(c));
    scene.chunks.into_iter().filter(|(at, _)| inside(at)).map(|(_, mesh)| mesh).collect()
}

#[test]
#[ignore = "a throwaway probe, run by name"]
fn figures() {
    let calm = of_the_map([[-62, -47], [-1, 2], [12, 31]], |quads| quads.iter().all(|q| q.is_facet()));
    let town = of_the_map([[-54, -41], [-1, 2], [30, 43]], |quads| quads.iter().any(|q| !q.is_facet()));
    println!("64 chunks each, f32 | triangles median, worst | KiB asked for | KiB held | ms to build");
    measure("calm ground", &calm);
    measure("town", &town);
    measure("high-rise", &high_rise());
}
