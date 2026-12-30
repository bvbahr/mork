//! A house with a roof of slants, standing over a chunk corner: what the server and a client hold of it as it is
//! generated, installed, broken into, set right by the server and saved.

use std::alloc::{Layout, alloc_zeroed, dealloc};
use std::collections::BTreeSet;
use std::sync::Arc;

use super::*;
use crate::actors::arena::OwnedBlock;
use crate::content::SharedContent;
use crate::movement::facets::{ChunkGround, Mark};
use crate::session::{
    ApiSide, BLOCK_ALIGNMENT, ColumnJob, Job, MeshOutput, MorkSessionSpec, NO_PAGE, OverlayVoxel, PAGE_QUADS,
    PAGE_TRIM, SlotState, footprint, page_count,
};
use crate::world::block::{AIR, Facing, MorkBlockId, MorkBlockTable};
use crate::world::chunk::air;
use crate::world::ground::{SquareView, TestSquares, chunk_ground_from, generate_map_chunk};
use crate::world::light::{NEIGHBOUR_COLUMNS, NEIGHBOURS, neighbour_column_offset, neighbour_offset};
use crate::world::map::square_of;
use crate::world::mesh::trim::TrimTriangle;
use crate::world::shape::SolidShape;
use crate::world::store::{ChunkStore, SavedChunk};
use crate::world::voxel::RampMode;
use crate::world::worldgen::MorkWorldgen;
use crate::world::{ChunkPos, VoxelPos};

const SEED: u64 = 7;
/// How many squares each way of the origin a house is looked for in.
const NEAR: i64 = 3;
/// Slots for four chunks as generated, as installed, and the results of edits; or for a chunk and those round it.
const SLOTS: u32 = 27;

/// The four chunks round an edge that slants of one house lie on every side of, and a slant's place in each: the first
/// such house near the origin.
fn chunks_of_one_roof(squares: &TestSquares, slant: MorkBlockId) -> [(ChunkPos, VoxelPos); 4] {
    let near = (-NEAR..=NEAR).flat_map(|z| (-NEAR..=NEAR).map(move |x| [x, z]));
    let found = near.into_iter().find_map(|square| {
        squares.make(square);
        squares.read(square, |built| corner_in(squares, built, slant))
    });
    found.expect("a slate house over a chunk corner")
}

fn corner_in(squares: &TestSquares, built: SquareView<'_>, slant: MorkBlockId) -> Option<[(ChunkPos, VoxelPos); 4]> {
    let edge = i32::try_from(EDGE).expect("small");
    built.buildings.iter().find_map(|building| {
        let (low, high) = (building.bounds_min, building.bounds_max);
        let slants: Vec<VoxelPos> = (low[1]..high[1])
            .flat_map(|y| (low[2]..high[2]).flat_map(move |z| (low[0]..high[0]).map(move |x| (x, y, z))))
            .filter(|&(x, y, z)| {
                let word = building.sample_voxel(&squares.map().buildings, built.doors, x, y, z, low[1]);
                word.is_some_and(|word| word.block() == slant)
            })
            .map(|(x, y, z)| VoxelPos::new(x, y, z))
            .collect();
        slants.iter().find_map(|at| {
            let corner = [at.x, at.z].map(|c| c.div_euclid(edge) * edge);
            let sides = [(0, 0), (-1, 0), (0, -1), (-1, -1)].map(|(dx, dz)| {
                let pos = VoxelPos::new(corner[0] + dx, at.y, corner[1] + dz).chunk();
                slants.iter().find(|at| at.chunk() == pos).map(|&at| (pos, at))
            });
            sides.iter().all(Option::is_some).then(|| sides.map(|side| side.expect("all are")))
        })
    })
}

/// A client's session on the slate house's world, whose jobs the test runs one by one.
struct Client<'a> {
    api: &'a ApiSide,
    pool: &'a Pool,
    inbox: &'a Inbox,
    scratch: Scratch<'a>,
    shown: u32,
}

impl Client<'_> {
    fn run(&mut self, task: Task) {
        assert!(self.pool.submit(task));
        assert_eq!(self.pool.next_work(), Some(task));
        // SAFETY: popped from the pool, so the slot is this thread's.
        let worker = unsafe { self.api.worker_side(task) };
        let outcome = match task {
            Task::Chunk(slot) => build_chunk(&worker, self.api, slot, self.inbox, &mut self.scratch),
            Task::Mesh(mesh) => mesh_chunk(self.pool, &worker, self.api, mesh, &mut self.scratch),
            Task::Column(column) => find_tops(&worker, self.api, column, &mut self.scratch),
            _ => unreachable!("no test here has another"),
        };
        worker.finish(outcome);
        self.api.delivered(task);
        assert_eq!(self.api.state(task), SlotState::Ready, "{task:?}");
    }

    fn generate(&mut self, slot: u32, pos: ChunkPos, hash: u64) {
        let job = Job { expected_hash: hash, ..plain(JobKind::Generate, pos) };
        assert!(self.api.request_chunk(slot, &job, 0));
        self.run(Task::Chunk(slot));
    }

    fn install(&mut self, slot: u32, pos: ChunkPos, blocks: &Blocks) {
        let mut encoded = Vec::new();
        codec::encode(blocks, &mut encoded);
        let parcel = self.inbox.put(&encoded).expect("a free buffer");
        let hash = chunk_hash(blocks.iter().copied());
        let job =
            Job { expected_hash: hash, source: parcel.buffer, input_len: parcel.len, ..plain(JobKind::Install, pos) };
        assert!(self.api.request_chunk(slot, &job, 0));
        self.run(Task::Chunk(slot));
        self.inbox.free(parcel.buffer);
    }

    /// The server's edit of the chunk in slot `from`, whose hash it then says is `hash`.
    fn edit(&mut self, slot: u32, from: u32, at: VoxelPos, voxel: Voxel, hash: u64) {
        let expected_hash = u64::from(fold_check(hash));
        let job = Job { source: from, expected_hash, ..plain(JobKind::Edit, at.chunk()) };
        assert!(self.api.request_edit(slot, &job, &[one(at, voxel)], 0));
        self.run(Task::Chunk(slot));
    }

    /// Lays a foretold voxel over the chunk in slot `from`, looks at it, and lets it go again.
    fn foretell(&mut self, from: u32, at: VoxelPos, voxel: Voxel, look: impl FnOnce(&ApiSide, u32)) {
        let job = Job { source: from, ..plain(JobKind::Overlay, at.chunk()) };
        assert!(self.api.request_overlay(self.shown, &job, &[one(at, voxel)], 0));
        self.run(Task::Chunk(self.shown));
        look(self.api, self.shown);
        assert!(self.api.release(Task::Chunk(self.shown)));
    }

    fn holds(&self, slot: u32, blocks: &Blocks, ground: &ChunkGround, what: &str) {
        let words = (0..VOLUME).map(|index| self.api.chunk_voxel(slot, index).expect("a held chunk"));
        assert!(words.eq(blocks.iter().copied()), "{what}: the words");
        assert!(self.api.ground(slot) == Some(ground), "{what}: the ground");
        assert_eq!(self.api.hash(slot), chunk_hash(blocks.iter().copied()), "{what}: the hash");
    }
}

fn plain(kind: JobKind, pos: ChunkPos) -> Job {
    Job { kind, pos, seed: SEED, version: 1, expected_hash: 0, source: 0, input_len: 0, record: 0 }
}

fn one(at: VoxelPos, voxel: Voxel) -> OverlayVoxel {
    OverlayVoxel { index: u16::try_from(at.index()).expect("small"), voxel }
}

/// The server's side: its store of edits, and the chunks as it holds them.
struct Server {
    worldgen: MorkWorldgen,
    table: MorkBlockTable,
    squares: TestSquares,
    store: ChunkStore,
}

impl Server {
    fn generated(&self, pos: ChunkPos) -> (Box<Blocks>, ChunkGround) {
        let mut blocks = air();
        let ground = self.squares.read(square_of(pos), |built| {
            generate_map_chunk(&self.worldgen, &self.table, self.squares.map(), built, SEED, pos, &mut blocks)
        });
        (blocks, ground)
    }

    fn edit(&mut self, at: VoxelPos, voxel: Voxel) -> Box<Blocks> {
        let (unedited, _) = self.generated(at.chunk());
        let made = self.store.edit(at, voxel.block(), voxel.mode(), |out| out.copy_from_slice(&*unedited));
        assert!(made.expect("a legal edit").is_some(), "the edit changes the chunk");
        let mut blocks = air();
        self.store.copy_edited(at.chunk(), &mut blocks).expect("an edited chunk");
        blocks
    }
}

fn walk_through(client: &mut Client<'_>, server: &mut Server, slant: MorkBlockId) {
    let corner = chunks_of_one_roof(&server.squares, slant);
    server.squares.attach(&mut server.store, &corner.map(|(pos, _)| square_of(pos)));
    let mut saved_as = Vec::new();
    for (n, (pos, at)) in (0..).zip(corner) {
        let (blocks, ground) = server.generated(pos);
        let RampMode::Faced(facing) = blocks[at.index()].mode() else { panic!("a slant that lies no way") };
        let (x, y, z) = local_xyz(at.index());
        let mark = Some(Mark::Shaped(SolidShape::Slant(facing)));
        assert_eq!(ground.mark([x, y, z]), mark, "a slant of the roof in {pos:?}");
        assert_eq!(chunk_ground_from(*ground.nodes(), &blocks, &server.table), ground, "marks read off the words");

        let (generated, installed, edited, righted) = (n * 4, n * 4 + 1, n * 4 + 2, n * 4 + 3);
        client.generate(generated, pos, chunk_hash(blocks.iter().copied()));
        client.holds(generated, &blocks, &ground, "generated");
        client.install(installed, pos, &blocks);
        client.holds(installed, &blocks, &ground, "installed");

        // Broken: foretold, and then as the server says.
        let broken = server.edit(at, Voxel::CLEARED);
        let marked = |blocks: &Blocks| chunk_ground_from(*ground.nodes(), blocks, &server.table);
        let open = marked(&broken);
        client.foretell(generated, at, Voxel::CLEARED, |api, shown| {
            assert!(api.ground(shown) == Some(&open), "the foretold hole's ground");
            assert_eq!(api.chunk_voxel(shown, at.index()).map(Voxel::block), Some(AIR));
        });
        client.edit(edited, generated, at, Voxel::CLEARED, chunk_hash(broken.iter().copied()));
        client.holds(edited, &broken, &open, "broken");

        // The server lays a slant there that lies another way than the roof's.
        let across = Facing::of_turns((facing.turns() + 1) % Facing::COUNT).expect("a quarter turn");
        let turned = Voxel::new(slant, RampMode::Faced(across)).expect("it fits");
        let replaced = server.edit(at, turned);
        let replaced_ground = chunk_ground_from(*ground.nodes(), &replaced, &server.table);
        assert_eq!(replaced_ground.mark([x, y, z]), Some(Mark::Shaped(SolidShape::Slant(across))));
        client.edit(righted, edited, at, turned, chunk_hash(replaced.iter().copied()));
        client.holds(righted, &replaced, &replaced_ground, "set right");
        saved_as.push((pos, replaced, replaced_ground));
        for slot in [generated, installed, edited, righted] {
            assert!(client.api.release(Task::Chunk(slot)));
        }
    }

    // Saved, opened again, and sent to a client that comes then.
    let mut image = vec![SavedChunk::empty(); corner.len()];
    assert_eq!(server.store.capture(&mut image).used, corner.len());
    let mut opened = ChunkStore::new(SEED, server.worldgen, &server.table, corner.len());
    for saved in &image {
        opened.restore(saved).expect("a legal save");
    }
    for (slot, (pos, blocks, ground)) in (0..).zip(&saved_as) {
        let mut held = air();
        let state = opened.copy_edited(*pos, &mut held).expect("a saved chunk");
        assert!(held == *blocks && state.hash == chunk_hash(blocks.iter().copied()), "saved {pos:?}");
        client.install(slot, *pos, &held);
        client.holds(slot, blocks, ground, "sent from the save");
    }
}

#[test]
fn a_house_over_a_chunk_corner_is_the_same_on_both_sides_through_generation_edits_and_a_save() {
    on_the_slate_house_s_world(walk_through);
}

/// The chunks round `pos` in slots 0 on, as generated, and the columns of its mesh job.
fn generate_round(client: &mut Client<'_>, server: &Server, pos: ChunkPos) -> [u32; NEIGHBOURS] {
    join_columns(client, pos);
    std::array::from_fn(|n| {
        let [dx, dy, dz] = neighbour_offset(n);
        let (slot, at) = (u32::try_from(n).expect("small"), ChunkPos::new(pos.x + dx, pos.y + dy, pos.z + dz));
        client.generate(slot, at, chunk_hash(server.generated(at).0.iter().copied()));
        slot
    })
}

/// The columns round `pos`, in records 0 on, and their squares.
fn join_columns(client: &mut Client<'_>, pos: ChunkPos) {
    let columns: [ChunkPos; NEIGHBOUR_COLUMNS] = std::array::from_fn(|c| {
        let [x, z] = neighbour_column_offset(c);
        ChunkPos::new(pos.x + x, pos.y, pos.z + z)
    });
    for square in columns.map(square_of).into_iter().collect::<BTreeSet<_>>() {
        client.api.make_square_here(square);
    }
    for (record, ChunkPos { x, z, .. }) in (0..).zip(columns) {
        let job = ColumnJob { seed: SEED, x, z, mode: ColumnMode::Fresh };
        assert!(client.api.request_column(record, &job, &[SEEDED; AREA], 0));
        client.run(Task::Column(record));
    }
}

/// `sources` with the chunk in slot `chunk` alone.
fn alone(chunk: u32) -> [u32; NEIGHBOURS] {
    let mut sources = [NO_SLOT; NEIGHBOURS];
    sources[neighbour(0, 0, 0)] = chunk;
    sources
}

/// The mesh of the chunk at `pos` with the chunks of `sources` round it, under open sky, at `level`, and its pages:
/// whether each is of trim, and what it holds.
fn meshed(
    client: &mut Client<'_>,
    sources: [u32; NEIGHBOURS],
    pos: ChunkPos,
    level: u32,
) -> (MeshOutput, Vec<(bool, Vec<Quad>)>) {
    let columns = std::array::from_fn(|c| u32::try_from(c).expect("small"));
    let job = MeshJob { pos, version: 1, level, sources, columns, ramp_cap: 0 };
    assert!(client.api.request_mesh(0, &job, 0));
    client.run(Task::Mesh(0));
    let mesh = client.api.mesh(0);
    let (headers, stored) = client.api.page_regions();
    let page = |page: u32| {
        // SAFETY: `page` is one of a ready mesh's, inside the session's pages, and no worker runs.
        let header = unsafe { headers.add(page as usize).read() };
        assert_eq!(header[..3], [pos.x, pos.y, pos.z]);
        // SAFETY: as above, and the header says how many quads were written.
        let quads = unsafe { std::slice::from_raw_parts(stored.add(page as usize * PAGE_QUADS), page_count(&header)) };
        (header[3].cast_unsigned() & PAGE_TRIM != 0, quads.to_vec())
    };
    let pages = if mesh.first_page == NO_PAGE {
        Vec::new()
    } else {
        client.api.page_chain(mesh.first_page).map(page).collect()
    };
    assert!(client.api.release(Task::Mesh(0)));
    (mesh, pages)
}

/// From afar there is less of it, and a pane stands for its glass, whose faces are left out as they are near by.
#[test]
fn a_mesh_job_lays_its_house_s_trim_near_by_and_as_plates_from_afar() {
    on_the_slate_house_s_world(|client, server, slant| {
        let content = SharedContent::load(&mork_test_support::content::compiled("trial-slate-house")).expect("the set");
        let glass = content.blocks().id("mork.structures:glass").expect("the panes' block");
        // Of the chunks at the roof's corner and those under them.
        let near = chunks_of_one_roof(&server.squares, slant);
        let mut round = near.iter().flat_map(|(at, _)| [0, 1].map(|down| ChunkPos::new(at.x, at.y - down, at.z)));
        let has_glass = |pos: &ChunkPos| server.generated(*pos).0.iter().any(|voxel| voxel.block() == glass);
        let pos = round.find(has_glass).expect("a chunk with a window");
        let sources = generate_round(client, server, pos);
        let [near, afar, farther] = [0, 1, 2].map(|level| meshed(client, sources, pos, level));
        assert!(near.0.trim_pages > afar.0.trim_pages && afar.0.trim_pages > 0, "{:?}, {:?}", near.0, afar.0);
        assert!(afar.1 == farther.1, "both far levels show one surface");
        for (what, (_, pages)) in [("near by", &near), ("from afar", &afar)] {
            let blocks = pages.iter().filter(|(is_trim, _)| !is_trim).flat_map(|(_, quads)| quads);
            let left = blocks.filter(|quad| quad.block() == glass).count();
            assert_eq!(left, 0, "faces of the glass are left {what}");
        }
    });
}

/// A chunk of air shows no face, so nothing of it is meshed or flooded with light but for its trim: what hangs on the
/// blocks past its sides, those of its own having been broken.
#[test]
fn a_mesh_job_lays_trim_in_a_chunk_of_air() {
    on_the_slate_house_s_world(|client, server, slant| {
        let [(pos, _), ..] = chunks_of_one_roof(&server.squares, slant);
        let mut sources = generate_round(client, server, pos);
        let centre = sources[neighbour(0, 0, 0)];
        assert!(client.api.release(Task::Chunk(centre)));
        client.install(centre, pos, &air());
        let (mesh, pages) = meshed(client, sources, pos, 0);
        assert!(mesh.trim_pages > 0 && pages.iter().all(|(is_trim, _)| *is_trim), "{mesh:?}");
        let mut triangles = pages.iter().flat_map(|(_, quads)| quads).map(|&quad| TrimTriangle::unpack(quad));
        assert!(triangles.any(|triangle| triangle.light > 0), "the sky's light is on it");
        sources = alone(centre);
        assert!(meshed(client, sources, pos, 0).1.is_empty(), "nothing it hangs on is there");
    });
}

/// Whoever joins after a slate was shot away is sent the chunk as it is now, and draws what one who saw it go does.
#[test]
fn a_chunk_edited_before_one_joins_is_drawn_as_by_those_who_saw_it() {
    on_the_slate_house_s_world(|client, server, slant| {
        let [(pos, at), ..] = chunks_of_one_roof(&server.squares, slant);
        server.squares.attach(&mut server.store, &[square_of(pos)]);
        let sources = generate_round(client, server, pos);
        let (_, whole) = meshed(client, sources, pos, 0);
        let broken = server.edit(at, Voxel::CLEARED);
        let centre = sources[neighbour(0, 0, 0)];
        // One of the corners' slots serves for the chunk as edited: nothing of the roof hangs on it.
        let mut without = sources;
        let spare = std::mem::replace(&mut without[neighbour(-1, -1, -1)], NO_SLOT);
        let mut drawn = Vec::new();
        for is_sent in [false, true] {
            assert!(client.api.release(Task::Chunk(spare)));
            if is_sent {
                client.install(spare, pos, &broken);
            } else {
                client.edit(spare, centre, at, Voxel::CLEARED, chunk_hash(broken.iter().copied()));
            }
            without[neighbour(0, 0, 0)] = spare;
            drawn.push(meshed(client, without, pos, 0).1);
        }
        assert_eq!(drawn[0], drawn[1], "to one who saw it go, and to one who came after");
        let trim = |pages: &[(bool, Vec<Quad>)]| -> usize {
            pages.iter().filter(|(is_trim, _)| *is_trim).map(|(_, quads)| quads.len()).sum()
        };
        assert!(trim(&drawn[0]) < trim(&whole), "the slate is gone");
    });
}

fn on_the_slate_house_s_world(run: impl FnOnce(&mut Client<'_>, &mut Server, MorkBlockId)) {
    clock::start();
    let content = SharedContent::load(&mork_test_support::content::compiled("trial-slate-house")).expect("the set");
    let slant = content.blocks().id("mork.building-blocks:slate_slant").expect("the set's slant");
    let (table, worldgen) = (content.table(), content.worldgen());
    let squares = TestSquares::new(Arc::new(content.map().expect("the set has a map")), SEED);
    let store = ChunkStore::new(SEED, worldgen, &table, 4);
    let mut server = Server { worldgen, table, squares: squares.clone(), store };

    let spec = MorkSessionSpec {
        squares: 0,
        square_buildings: 0,
        square_doors: 0,
        resident_chunks: SLOTS,
        spare_slots: 1,
        actors: 0,
        remote_actors: 0,
        columns: 9,
        mesh_pages: 256,
        predicted_builds: 4,
        predicted_slots: 1,
    };
    let spec = spec.with_squares_of(Some(squares.map()));
    let size = footprint(&spec).expect("accepted");
    let memory = Layout::from_size_align(size, BLOCK_ALIGNMENT).expect("layout");
    // SAFETY: a non-zero size; freed below, once nothing reads the session.
    let block = unsafe { alloc_zeroed(memory) };
    // SAFETY: `block` has `size` zeroed bytes, aligned, and outlives the session.
    let session = unsafe { Session::init(block, size, &spec, &table, &worldgen) }.expect("fits");
    // SAFETY: the one handle, and the block outlives it.
    let api = unsafe { ApiSide::new(session) };
    let (pool, inbox) = (Pool::new(), Inbox::new());
    pool.attach(&api);
    let map = Arc::new(content.map().expect("the set has a map"));
    let trim = Arc::new(content.trim(&map.buildings));
    api.attach_squares(SquareSource { map, trim, seed: SEED });
    for (pos, _) in chunks_of_one_roof(&squares, slant) {
        api.make_square_here(square_of(pos));
    }
    let mut scratch_block = OwnedBlock::new(scratch_bytes());
    let scratch = Scratch::made_in(&scratch_block.arena()).expect("measured");
    let shown = spec.regular_slots().expect("regular");
    run(&mut Client { api: &api, pool: &pool, inbox: &inbox, scratch, shown }, &mut server, slant);
    pool.stop();
    pool.detach();
    // SAFETY: allocated above with this layout, and nothing reads the session after.
    unsafe { dealloc(block, memory) };
}
