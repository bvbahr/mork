//! Measures the chunk-light core for the chunk edge it was built with:
//! `chunk-light-bench run <report.tsv>` appends this edge's rows; `compare <report.tsv>` prints
//! the edges side by side. Single-threaded, seeded, so runs on two hosts compare.

mod report;

use std::hint::black_box;

use chunk_light_core::blocks::{AIR, BlockId, GLOWSTICK, STONE, is_opaque};
use chunk_light_core::coords::{
    AREA, ChunkPos, ColumnPos, EDGE, MAX_CHUNK_Y, MAX_Y, MIN_CHUNK_Y, SHIFT, VOLUME, VoxelPos, WorldPos,
};
use chunk_light_core::hash::SplitMix;
use chunk_light_core::mesh::{MAX_QUADS, Mesher, Vertex};
use chunk_light_core::sim::{Cone, Sky};
use chunk_light_core::stream::{
    chunks_in_sphere, columns_in_circle, encode_chunk_diff, encode_column_delta, encode_column_full, encode_edit,
};
use chunk_light_core::world::{Column, Role, World};
use chunk_light_core::worldgen::{Generator, plot_building};

use report::{Report, Samples, compare};

const SEED: u64 = 0x5eed;
/// The measured region is this many voxels on each side (80 m): 10³ chunks of 16, 5³ of 32.
const REGION: i32 = 160;
/// Edits stay this far inside the region, so their light never meets its border.
const MARGIN: i32 = 24;
const EDITS: usize = 300;
/// Room for far-above roof chunks beside the region.
const EXTRA_CHUNKS: usize = EDITS + 64;
const E: i32 = EDGE as i32;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match (args.get(1).map(String::as_str), args.get(2)) {
        (Some("run"), Some(path)) => run(path),
        (Some("compare"), Some(path)) => compare(path).expect("read report"),
        _ => {
            eprintln!("usage: chunk-light-bench run|compare <report.tsv>");
            std::process::exit(2);
        }
    }
}

/// The region: a box of chunks around the first tower near the origin.
struct Region {
    min: ChunkPos,
    chunks: i32,
    centre: VoxelPos,
}

impl Region {
    fn find() -> Self {
        let tower = (-8..8)
            .flat_map(|pz| (-8..8).map(move |px| (px, pz)))
            .filter_map(|(px, pz)| plot_building(SEED, px, pz))
            .find(|b| b.storeys() >= 10)
            .expect("a tower near the origin");
        let centre = VoxelPos::new((tower.min_x + tower.max_x) / 2, tower.base + 32, (tower.min_z + tower.max_z) / 2);
        let chunks = REGION / E;
        let c = centre.chunk();
        Self { min: c.offset([-chunks / 2, -chunks / 2, -chunks / 2]), chunks, centre }
    }

    fn positions(&self) -> Vec<ChunkPos> {
        let n = self.chunks;
        let mut all: Vec<ChunkPos> =
            (0..n * n * n).map(|k| self.min.offset([k % n, k / n % n, k / (n * n)])).collect();
        // Nearest first, as a client streams.
        let c = self.centre.chunk();
        all.sort_by_key(|p| (p.x - c.x).pow(2) + (p.y - c.y).pow(2) + (p.z - c.z).pow(2));
        all
    }

    fn count(&self) -> usize {
        (self.chunks * self.chunks * self.chunks) as usize
    }

    fn columns(&self) -> Vec<ColumnPos> {
        let n = self.chunks;
        (0..n * n).map(|k| ColumnPos { x: self.min.x + k % n, z: self.min.z + k / n }).collect()
    }

    /// A random voxel inside the region's margin.
    fn inner(&self, rng: &mut SplitMix) -> VoxelPos {
        let lo = self.min.voxel(0);
        let size = self.chunks * E;
        VoxelPos::new(
            lo.x + rng.range(MARGIN, size - MARGIN),
            lo.y + rng.range(MARGIN, size - MARGIN),
            lo.z + rng.range(MARGIN, size - MARGIN),
        )
    }

    fn inner_y(&self, y: i32) -> bool {
        let lo = self.min.min_y();
        (lo + MARGIN..lo + self.chunks * E - MARGIN).contains(&y)
    }
}

fn run(path: &str) {
    let mut r = Report::new(EDGE);
    let region = Region::find();
    println!(
        "edge {EDGE}: region {}³ chunks around {:?}, vertical range {}..{} voxels",
        region.chunks,
        region.centre,
        MIN_CHUNK_Y << SHIFT,
        MAX_Y
    );
    worldgen(&mut r, &region);
    region_light(&mut r, &region);
    let mut world = streamed_light(&mut r, &region);
    memory(&mut r, &mut world, &region);
    edits(&mut r, &mut world, &region);
    sim_light(&mut r, &world, &region);
    streaming(&mut r, &region);
    vertical_range(&mut r);
    r.value("flood queue high water, streaming and edits", "entries", world.flood_high_water() as f64);
    let host = std::fs::read_to_string("/etc/hostname").unwrap_or_default();
    let cpu = std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("model name")).map(|l| l.split(':').nth(1).unwrap_or("").trim().to_string()))
        .unwrap_or_default();
    r.append(path, &format!("# host {}\n# cpu {cpu}\n", host.trim())).expect("write report");
}

fn worldgen(r: &mut Report, region: &Region) {
    let mut generator = Generator::new(SEED);
    let mut out = Box::new([AIR; VOLUME]);
    let mut generation = Samples::new();
    for pos in region.positions() {
        generation.time(|| black_box(generator.generate_chunk(pos, &mut out)));
    }
    r.samples("worldgen per chunk", "us", &generation);
    let mut tops = [0i32; AREA];
    let mut summary = Samples::new();
    for col in region.columns() {
        summary.time(|| generator.column_tops(col, &mut out, &mut tops));
    }
    r.samples("column summary from seed per column", "us", &summary);
}

fn new_world(region: &Region, role: Role) -> World {
    let columns = ((region.chunks + 2) * (region.chunks + 2)) as usize + EXTRA_CHUNKS * 4;
    World::new(SEED, role, region.count() + EXTRA_CHUNKS, columns)
}

/// Lighting a whole region at once, after loading it unlit; three times.
fn region_light(r: &mut Report, region: &Region) {
    let mut load = Samples::new();
    let mut light = Samples::new();
    let mut per_chunk = Samples::new();
    let mut high_water = 0;
    for _ in 0..3 {
        let mut world = new_world(region, Role::Authority);
        for pos in region.positions() {
            load.time(|| world.load_chunk_unlit(pos).expect("pool sized for the region"));
        }
        let us = light.time(|| {
            let start = std::time::Instant::now();
            world.relight_all();
            start.elapsed().as_secs_f64() * 1e6
        });
        per_chunk.push(us / region.count() as f64);
        high_water = world.flood_high_water();
    }
    r.samples("load unlit per chunk (gen + palette + link)", "us", &load);
    r.samples("light region from scratch", "us", &light);
    r.samples("light region from scratch per chunk", "us", &per_chunk);
    r.value("flood queue high water, region from scratch", "entries", high_water as f64);
}

/// Streaming in nearest first, each chunk lit as it arrives.
fn streamed_light(r: &mut Report, region: &Region) -> World {
    let mut world = new_world(region, Role::Authority);
    let mut light = Samples::new();
    for pos in region.positions() {
        let s = world.load_chunk_unlit(pos).expect("pool sized for the region");
        light.time(|| world.light_new_chunk(s));
    }
    r.samples("light per streamed chunk", "us", &light);
    world
}

fn memory(r: &mut Report, world: &mut World, region: &Region) {
    r.value("chunk slot (blocks + light + slot)", "B", World::chunk_slot_bytes() as f64);
    r.value("light per chunk", "B", VOLUME as f64);
    r.value("blocks per chunk, palette slot", "B", chunk_light_core::palette::Blocks::slot_bytes() as f64);
    let mut packed = Samples::new();
    let mut palette = Samples::new();
    let mut uniform = 0;
    let mut quads = Samples::new();
    let mut mesh_bytes = Samples::new();
    let mut mesh_time = Samples::new();
    let mut mesher = Mesher::new();
    let mut out: Vec<Vertex> = Vec::with_capacity(MAX_QUADS * 4);
    for s in world.loaded_slots() {
        let blocks = &world.chunk(s).blocks;
        packed.push(blocks.packed_bytes() as f64);
        palette.push(blocks.palette_len() as f64);
        uniform += usize::from(blocks.uniform().is_some());
        let q = mesh_time.time(|| mesher.mesh(world, s, &mut out));
        quads.push(q as f64);
        mesh_bytes.push((q * 4 * size_of::<Vertex>()) as f64);
    }
    r.samples("blocks per chunk, bit-packed", "B", &packed);
    r.samples("palette entries per chunk", "count", &palette);
    r.value("uniform chunks in region", "%", 100.0 * uniform as f64 / region.count() as f64);
    r.samples("mesh per chunk", "us", &mesh_time);
    r.samples("quads per chunk", "count", &quads);
    r.samples("mesh bytes per chunk", "B", &mesh_bytes);
    r.value("column summary in memory", "B", size_of::<Column>() as f64);
    r.value("world pools for the region", "MiB", world.footprint_bytes() as f64 / (1 << 20) as f64);
    let mut dirty = Vec::new();
    world.take_dirty(&mut dirty);
}

/// One edit and its undo per sample: relight, then remesh of every chunk it dirtied.
struct EditMeasure {
    relight: Samples,
    writes: Samples,
    remesh: Samples,
    remeshed: Samples,
}

impl EditMeasure {
    fn new() -> Self {
        Self { relight: Samples::new(), writes: Samples::new(), remesh: Samples::new(), remeshed: Samples::new() }
    }

    fn edit(&mut self, world: &mut World, mesher: &mut Mesher, buffers: &mut Buffers, v: VoxelPos, block: BlockId) {
        let stats = self.relight.time(|| world.set_block(v, block).expect("loaded"));
        self.writes.push(f64::from(stats.light_writes));
        world.take_dirty(&mut buffers.dirty);
        self.remeshed.push(buffers.dirty.len() as f64);
        let (dirty, out) = (&buffers.dirty, &mut buffers.out);
        self.remesh.time(|| {
            for &s in dirty {
                black_box(mesher.mesh(world, s, out));
            }
        });
    }

    fn report(&self, r: &mut Report, name: &str) {
        r.samples(&format!("relight {name}"), "us", &self.relight);
        r.samples(&format!("relight {name} light writes"), "count", &self.writes);
        r.samples(&format!("remesh {name}"), "us", &self.remesh);
        r.samples(&format!("remesh {name} chunks"), "count", &self.remeshed);
    }
}

struct Buffers {
    dirty: Vec<u32>,
    out: Vec<Vertex>,
}

fn edits(r: &mut Report, world: &mut World, region: &Region) {
    let mut rng = SplitMix::new(SEED);
    let mut mesher = Mesher::new();
    let mut buffers = Buffers { dirty: Vec::with_capacity(world.loaded_count()), out: Vec::with_capacity(MAX_QUADS * 4) };
    let names = ["dig open sky", "place open sky", "dig under roof", "place under roof", "place glowstick", "remove glowstick"];
    let mut m: Vec<EditMeasure> = names.iter().map(|_| EditMeasure::new()).collect();

    // At a column's top: dig it (the height drops, the authority scans down), then put it back.
    let mut done = 0;
    while done < EDITS {
        let p = region.inner(&mut rng);
        let h = world.height(p.x, p.z);
        if !region.inner_y(h) {
            continue;
        }
        let v = VoxelPos::new(p.x, h, p.z);
        let block = world.block(v).expect("inside the region");
        m[0].edit(world, &mut mesher, &mut buffers, v, AIR);
        m[1].edit(world, &mut mesher, &mut buffers, v, block);
        done += 1;
    }
    // Under cover: an opaque voxel below its column's top that faces open space.
    done = 0;
    while done < EDITS {
        let v = region.inner(&mut rng);
        let Some(block) = world.block(v) else { continue };
        if !is_opaque(block) || v.y >= world.height(v.x, v.z) - 1 {
            continue;
        }
        let open = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]]
            .iter()
            .any(|d| world.block(v.offset(*d)).is_some_and(|b| !is_opaque(b)));
        if !open {
            continue;
        }
        m[2].edit(world, &mut mesher, &mut buffers, v, AIR);
        m[3].edit(world, &mut mesher, &mut buffers, v, block);
        done += 1;
    }
    // A glowstick dropped somewhere covered, then picked up.
    done = 0;
    while done < EDITS {
        let v = region.inner(&mut rng);
        if world.block(v) != Some(AIR) || v.y >= world.height(v.x, v.z) {
            continue;
        }
        m[4].edit(world, &mut mesher, &mut buffers, v, GLOWSTICK);
        m[5].edit(world, &mut mesher, &mut buffers, v, AIR);
        done += 1;
    }
    for (measure, name) in m.iter().zip(names) {
        measure.report(r, name);
    }
    far_roof(r, world, region, &mut rng, &mut mesher, &mut buffers);
}

/// A block placed far above the region (320 m, or the world's top), then removed: the authority
/// relights the loaded region below; a replica holding only the region applies the column
/// summary.
fn far_roof(r: &mut Report, world: &mut World, region: &Region, rng: &mut SplitMix, mesher: &mut Mesher, buffers: &mut Buffers) {
    let mut replica = new_world(region, Role::Replica);
    for pos in region.positions() {
        replica.load_chunk(pos).expect("pool sized for the region");
    }
    let mut place = EditMeasure::new();
    let mut remove = EditMeasure::new();
    let mut apply = Samples::new();
    let mut delta = Samples::new();
    let mut full = Samples::new();
    let mut bytes = Vec::new();
    for _ in 0..EDITS / 3 {
        let p = region.inner(rng);
        let v = VoxelPos::new(p.x, (region.centre.y + 640).min(MAX_Y - 1), p.z);
        if world.load_chunk(v.chunk()).is_err() {
            break;
        }
        world.take_dirty(&mut buffers.dirty);
        for (measure, block) in [(&mut place, STONE), (&mut remove, AIR)] {
            measure.edit(world, mesher, buffers, v, block);
            let column = world.column(v.column()).expect("authority column");
            let heights = column.heights;
            let version = column.version;
            if block == STONE {
                bytes.clear();
                encode_column_delta(&mut bytes, column);
                delta.push(bytes.len() as f64);
                bytes.clear();
                encode_column_full(&mut bytes, column);
                full.push(bytes.len() as f64);
            }
            apply.time(|| replica.apply_column(v.column(), &heights, version));
        }
    }
    place.report(r, "place far above (authority)");
    remove.report(r, "remove far above (authority)");
    r.samples("apply column summary (replica)", "us", &apply);
    r.samples("column summary delta, one voxel column moved", "B", &delta);
    r.samples("column summary full", "B", &full);
}

fn sim_light(r: &mut Report, world: &World, region: &Region) {
    let mut rng = SplitMix::new(SEED ^ 1);
    let mut point = Samples::new();
    let mut cone = Samples::new();
    let moon = Sky { level: 4 };
    for _ in 0..10_000 {
        let p = WorldPos::voxel_centre(region.inner(&mut rng));
        point.time(|| black_box(world.light_at(p, moon)));
        let origin = WorldPos::voxel_centre(region.inner(&mut rng));
        let to = WorldPos::voxel_centre(region.inner(&mut rng));
        // Aim at the target so the occlusion walk runs, up to the cone's 32-voxel range.
        let d = to.relative_to(origin.chunk);
        let o = origin.offset;
        let mut dir = [d[0] - o[0], d[1] - o[1], d[2] - o[2]];
        let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(1e-3);
        dir = dir.map(|c| c / len);
        let target = origin.translated(dir.map(|c| c * len.min(30.0)));
        let flashlight = Cone { origin, direction: dir, cos_half_angle: 0.9, range: 32.0, level: 15 };
        cone.time(|| black_box(world.perceived_light(target, moon, &[flashlight])));
    }
    r.samples("sim light_at", "us", &point);
    r.samples("sim perceived light with one flashlight", "us", &cone);
}

fn streaming(r: &mut Report, region: &Region) {
    let mut rng = SplitMix::new(SEED ^ 2);
    let mut edit = Samples::new();
    let mut bytes = Vec::new();
    for _ in 0..1000 {
        let v = region.inner(&mut rng);
        bytes.clear();
        encode_edit(&mut bytes, v.chunk(), rng.below(1000), v.index(), STONE);
        edit.push(bytes.len() as f64);
    }
    r.samples("edit event", "B", &edit);

    let mut generator = Generator::new(SEED);
    let mut generated = Box::new([AIR; VOLUME]);
    for edits in [1usize, 16, 256] {
        let mut diff = Samples::new();
        for _ in 0..50 {
            let pos = region.inner(&mut rng).chunk();
            generator.generate_chunk(pos, &mut generated);
            let mut current = generated.clone();
            for _ in 0..edits {
                let i = rng.below(VOLUME as u32) as usize;
                current[i] = if current[i] == AIR { STONE } else { AIR };
            }
            bytes.clear();
            encode_chunk_diff(&mut bytes, &generated, |i| current[i]);
            diff.push(bytes.len() as f64);
        }
        r.samples(&format!("edited chunk diff, {edits} edits"), "B", &diff);
    }

    for metres in [16, 32, 48, 64] {
        let chunks = chunks_in_sphere(metres * 2);
        r.value(&format!("chunks in interest sphere r={metres} m"), "count", chunks as f64);
        r.value(&format!("loaded voxels / sphere voxels r={metres} m"), "ratio", {
            let sphere = 4.0 / 3.0 * std::f64::consts::PI * f64::from(metres * 2).powi(3);
            (chunks * VOLUME) as f64 / sphere
        });
        r.value(&format!("interest pools r={metres} m"), "MiB", (chunks * World::chunk_slot_bytes()) as f64 / (1 << 20) as f64);
    }
    for metres in [128, 256] {
        r.value(&format!("column summaries in r={metres} m"), "count", columns_in_circle(metres * 2) as f64);
    }
}

/// The cost of the vertical range per chunk column: generating and sky-lighting all of it, and
/// its summary. A client never loads a whole column; this bounds what the authority could.
fn vertical_range(r: &mut Report) {
    let rows = (MAX_CHUNK_Y - MIN_CHUNK_Y) as usize;
    r.value("chunks per full column", "count", rows as f64);
    let mut generation = Samples::new();
    let mut light = Samples::new();
    for k in 0..4 {
        let mut world = World::new(SEED, Role::Authority, rows, 8);
        let col = ColumnPos { x: 3 * k, z: -2 * k };
        generation.time(|| {
            for cy in MIN_CHUNK_Y..MAX_CHUNK_Y {
                world.load_chunk_unlit(ChunkPos::new(col.x, cy, col.z)).expect("pool sized for a column");
            }
        });
        light.time(|| world.relight_all());
    }
    r.samples("full column load unlit", "us", &generation);
    r.samples("full column light from scratch", "us", &light);
}
