//! Builds over the chunks round one corner.
//!
//! The save's cut: the world reopened from a cut taken right before the tick a build over four chunks lands on
//! has all four as they were, and from one taken right after it, all four as built. A cut is taken on the sim's
//! thread between two ticks (`Sim::run`: `run_tick`, then `Saves::boundary`), so these two are the nearest a cut
//! comes to a build.
//!
//! Builds of one tick: three players' builds that overlap, queued for one tick, leave the ground, the versions and
//! what followers are sent as the same builds do one tick after another, in the order the sim takes them.

use mork_core::actors::position::MorkPosition;
use mork_core::build::{Build, Look, eyes};
use mork_core::movement::facets::{CELL_VOXELS, NODES, NODES_A_SIDE};
use mork_core::movement::{ActorState, MoveInput};
use mork_core::net::MorkLinkStats;
use mork_core::net::server::Input;
use mork_core::protocol::{EditsRecord, edits_in};
use mork_core::world::block::MorkBlockId;
use mork_core::world::chunk::air;
use mork_core::world::coords::VOXEL_METRES;
use mork_core::world::ground::chunk_ground_from;
use mork_core::world::voxel::Voxel;
use mork_core::world::{Blocks, ChunkPos, VoxelPos};
use mork_test_support::Scratch;

use super::plants_removal_tests::{new_ground_options, new_ground_shared, run_tick_sync};
use super::tests::Arena;
use crate::actors::Actor;
use crate::block::Block;
use crate::storage::{Cut, Room, Seeds, WorldFile};
use crate::{ServerOptions, sim::Seat};

/// The voxel dug, at the far corner of its chunk, and the chunks its dig writes: its own, and the ones beyond
/// three of its sides.
const DUG: VoxelPos = VoxelPos::new(15, 15, 15);
const CHUNKS: [ChunkPos; 4] =
    [ChunkPos::new(0, 0, 0), ChunkPos::new(1, 0, 0), ChunkPos::new(0, 1, 0), ChunkPos::new(0, 0, 1)];
const WRITTEN: [VoxelPos; 4] = [DUG, VoxelPos::new(16, 15, 15), VoxelPos::new(15, 16, 15), VoxelPos::new(15, 15, 16)];

fn open(folder: &std::path::Path, options: &ServerOptions) -> (WorldFile, Arena) {
    let (shared, ..) = new_ground_shared();
    let room = Room::new(&options.content, options.spawn_kit.slots(), false, true);
    let seeds = || Seeds { terrain: options.content.world.terrain_seed, secret: options.secret_seed };
    let (file, store, plants) = WorldFile::open(folder, shared, room, seeds).expect("open");
    let saved = (!file.created).then_some(&file.image);
    let block = Block::from_world(options, shared.payload(), &[], &[], store, plants, saved).expect("block");
    (file, Arena::on(options, block))
}

/// The corner depths of `chunk`: -1 everywhere but +0.25 at the chunks' corner at (16, 16, 16) and +2 at the node
/// inside it.
fn corner_nodes(chunk: ChunkPos) -> [i16; NODES] {
    let depth = |at: [i32; 3]| match at {
        [16, 16, 16] => 0.25_f64,
        [12, 12, 12] => 2.0,
        _ => -1.0,
    };
    let low = chunk.voxel(0);
    let cell = i32::try_from(CELL_VOXELS).expect("a few voxels");
    let mut nodes = [0; NODES];
    for (index, node) in nodes.iter_mut().enumerate() {
        let at = |part: usize| i32::try_from(part).expect("a few nodes") * cell;
        let (nx, ny) = (index % NODES_A_SIDE, index / (NODES_A_SIDE * NODES_A_SIDE));
        let nz = index / NODES_A_SIDE % NODES_A_SIDE;
        #[allow(clippy::cast_possible_truncation, reason = "depths of a few voxels")]
        let fixed = (depth([low.x + at(nx), low.y + at(ny), low.z + at(nz)]) * 256.0) as i16;
        *node = fixed;
    }
    nodes
}

/// A block a player can dig and place.
fn stone(arena: &Arena) -> MorkBlockId {
    let table = arena.shared.options.blocks;
    (1..table.kinds)
        .filter_map(|id| MorkBlockId::try_from(id).ok())
        .find(|&id| table.solid(id) && table.placeable(id))
        .expect("a block to place")
}

/// Puts ground round the chunks' corner in which the voxel inside that corner is filled and the ground reaches out
/// of it into its three neighbours across the chunks' sides (`corner_nodes`), with a block at each of `blocked`.
fn lay_the_corner(arena: &mut Arena, blocked: &[VoxelPos]) {
    let table = arena.shared.options.blocks;
    let stone = stone(arena);
    for x in -1..=1 {
        for y in -1..=1 {
            for z in -1..=1 {
                let chunk = ChunkPos::new(x, y, z);
                let mut blocks: Box<Blocks> = air();
                for at in blocked.iter().filter(|at| at.chunk() == chunk) {
                    blocks[at.index()] = Voxel::bare(stone).expect("natural stone");
                }
                let ground = chunk_ground_from(corner_nodes(chunk), &blocks, &table);
                arena.sim.residency.replace_test_chunk(chunk, blocks, ground);
            }
        }
    }
}

/// The corner laid with a block at each of `blocked`, a platform in the open air over it, and `players` players
/// standing together on that, the ground round them held.
fn corner_world(
    folder: &std::path::Path,
    options: &ServerOptions,
    blocked: &[VoxelPos],
    players: usize,
) -> (WorldFile, Arena) {
    let (file, mut arena) = open(folder, options);
    arena.warm_origin();
    lay_the_corner(&mut arena, blocked);
    let stone = stone(&arena);
    // The platform, and a voxel in each of the four chunks away from the builds: every one of them is then saved
    // whole, whatever the builds do.
    let platform = [(13, 15), (13, 16), (14, 15), (14, 16)].map(|(x, z)| VoxelPos::new(x, 17, z));
    let aside = CHUNKS.map(|chunk| {
        let low = chunk.voxel(0);
        VoxelPos::new(low.x + 2, low.y + 2, low.z + 2)
    });
    for at in platform.into_iter().chain(aside) {
        assert!(arena.sim.edit(at, stone, &arena.shared).expect("an edit").is_some(), "{at:?}");
    }
    let position = MorkPosition::default().moved([7.48, 9.0, 7.8]).expect("near the origin");
    let state = ActorState { position, ..ActorState::default() };
    let kind = arena.shared.options.habitus_table.player_kind();
    for seat in 0..players {
        let actor = arena.sim.actors.spawn(Actor::new(kind, state)).expect("room");
        (arena.sim.clients[seat].seat, arena.sim.clients[seat].actor) = (Seat::Occupied, Some(actor));
    }
    for _ in 0..4 {
        arena.tick += 1;
        run_tick_sync(&mut arena);
    }
    (file, arena)
}

/// The look from the eyes of the player in `seat` to `point`, in voxels.
fn look_at(arena: &Arena, seat: usize, point: [f32; 3]) -> Look {
    let habitus = arena.shared.options.habitus_table.player();
    let actor = arena.sim.clients[seat].actor.expect("seated");
    let feet = arena.sim.actors.get(actor).expect("the player").state.position;
    let eye = eyes(&feet, habitus.eye_height).expect("in the world");
    let aim = MorkPosition::default().moved(point.map(|voxel| voxel * VOXEL_METRES)).expect("near the origin");
    Look::along(eye.to(&aim)).expect("a direction")
}

/// Queues `build` of the player in `seat` for the next tick to be run.
fn queue(arena: &mut Arena, seat: usize, build: Build) {
    let input = Input {
        seq: 1,
        placement: arena.sim.clients[seat].pilot.placement(),
        tick: arena.tick + 1,
        input: MoveInput::neutral(),
        hand: None,
        build: Some(build),
        mode: None,
    };
    assert!(arena.shared.lanes[seat].inputs.push(input));
}

fn tick(arena: &mut Arena) {
    arena.tick += 1;
    run_tick_sync(arena);
}

/// The voxels of the four chunks as the sim has them.
fn voxels(arena: &Arena) -> Vec<Voxel> {
    CHUNKS.iter().flat_map(|chunk| (0..air().len()).map(|index| arena.sim.store.voxel(chunk.voxel(index)))).collect()
}

/// Digs `DUG` with the cut taken right before its tick (`after` false) or right after it: the four chunks as they
/// were before the dig, as they are after it, and as the reopened world has them.
fn dig_across_a_cut(after: bool) -> [Vec<Voxel>; 3] {
    let mut options = new_ground_options(8, 8);
    options.content.players.spawn_spacing_voxels = 0;
    let folder = Scratch::new("torn-build");
    let (mut file, mut arena) = corner_world(folder.path(), &options, &[DUG], 1);
    let look = look_at(&arena, 0, [15.1, 15.2, 15.1]);

    let before = voxels(&arena);
    if !after {
        arena.sim.capture(&mut file, arena.tick, Cut::default());
    }
    queue(&mut arena, 0, Build::Break { at: DUG, look });
    tick(&mut arena);
    let built = voxels(&arena);
    if after {
        arena.sim.capture(&mut file, arena.tick, Cut::default());
    }
    file.publish().expect("save");
    drop((file, arena));
    let (file, reopened) = open(folder.path(), &options);
    assert!(!file.created, "the save is read back");
    [before, built, voxels(&reopened)]
}

#[test]
fn a_dig_over_four_chunks_is_in_the_reopened_world_whole_or_not_at_all() {
    for after in [false, true] {
        let [before, built, reopened] = dig_across_a_cut(after);
        // The dig took: each of the four chunks has the one voxel it writes there changed, and no other.
        let changed: Vec<usize> = (0..built.len()).filter(|&at| built[at] != before[at]).collect();
        let expected: Vec<usize> =
            (0..).zip(WRITTEN).map(|(chunk, at): (usize, _)| chunk * air().len() + at.index()).collect();
        assert_eq!(changed, expected, "the dig writes one voxel in each of four chunks");
        let kept = if after { &built } else { &before };
        let other: Vec<usize> = (0..reopened.len()).filter(|&at| reopened[at] != kept[at]).collect();
        assert_eq!(other, Vec::<usize>::new(), "a cut {} the build's tick", if after { "after" } else { "before" });
    }
}

/// The voxel changes of one chunk that a follower was sent, each with the version it made.
type Sent = [Vec<(u16, Voxel, u32)>; CHUNKS.len()];

/// Takes the outboxes of the followers, adding the chunk edits in them to `sent`.
fn take_sent(arena: &Arena, sent: &mut [Sent]) {
    for (lane, sent) in arena.shared.lanes.iter().zip(sent) {
        let mut versions = 0..0;
        while let Some(datagram) = lane.outbox.pop() {
            for record in edits_in(datagram.as_slice()).into_iter().flatten() {
                match record {
                    EditsRecord::Chunk(section) => {
                        versions = section.last + 1 - u32::from(section.count)..section.last + 1;
                    }
                    EditsRecord::Voxel(entry) => {
                        let chunk = CHUNKS.iter().position(|&chunk| chunk == entry.pos).expect("a followed chunk");
                        let version = versions.next().expect("as many voxels as the section says");
                        sent[chunk].push((entry.index, entry.voxel, version));
                    }
                    _ => {}
                }
            }
        }
    }
}

/// What three builds left.
#[derive(Debug, PartialEq)]
struct Outcome {
    voxels: Vec<Voxel>,
    versions: [u32; CHUNKS.len()],
    applied: (u64, u64),
    /// What each of the three players, who follow the four chunks, was sent of them.
    sent: [Sent; 3],
}

/// Runs the players' builds, all queued for one tick whose number leaves `first` over the seats, where
/// `together`, else each on a tick of its own, from seat `first` round: the order the sim takes one tick's in.
fn three_build(first: usize, together: bool) -> Outcome {
    let mut options = new_ground_options(16, 8);
    options.content.players.spawn_spacing_voxels = 0;
    options.content.capacity.players = 3;
    let folder = Scratch::new("builds-of-one-tick");
    let aside = VoxelPos::new(15, 15, 14);
    let (_file, mut arena) = corner_world(folder.path(), &options, &[DUG, aside], 3);
    let against = VoxelPos::new(15, 16, 15);
    let builds = [
        // Writes all four chunks.
        Build::Break { at: DUG, look: look_at(&arena, 0, [15.1, 15.2, 15.1]) },
        // Beside it, in the chunk all three write.
        Build::Break { at: aside, look: look_at(&arena, 1, [15.5, 15.5, 14.5]) },
        // A placing on the voxel the first digs, which writes it too and the one over it, a chunk up.
        Build::Place { at: against, block: stone(&arena), look: look_at(&arena, 2, [15.5, 15.99, 15.5]) },
    ];
    for seat in 0..3 {
        for chunk in CHUNKS {
            arena.sim.clients[seat].follow(chunk).expect("follow a chunk");
        }
    }
    let mut sent = [Sent::default(), Sent::default(), Sent::default()];
    // What the laying left to tell goes out first.
    tick(&mut arena);
    take_sent(&arena, &mut sent);
    let (before, mut sent) = (voxels(&arena), [Sent::default(), Sent::default(), Sent::default()]);
    while usize::try_from((arena.tick + 1) % 3).expect("a seat") != first {
        tick(&mut arena);
        take_sent(&arena, &mut sent);
    }
    if together {
        for (seat, build) in builds.into_iter().enumerate() {
            queue(&mut arena, seat, build);
        }
        tick(&mut arena);
        take_sent(&arena, &mut sent);
    } else {
        for turn in 0..3 {
            let player = (first + turn) % 3;
            queue(&mut arena, player, builds[player]);
            tick(&mut arena);
            take_sent(&arena, &mut sent);
        }
    }

    let after = voxels(&arena);
    let table = arena.shared.options.blocks;
    let versions = CHUNKS.map(|chunk| arena.sim.store.edited_state(chunk).expect("saved whole").version);
    for (chunk, held) in CHUNKS.into_iter().zip(after.chunks(air().len())) {
        let mut blocks = air();
        blocks.copy_from_slice(held);
        let ground = chunk_ground_from(corner_nodes(chunk), &blocks, &table);
        let server = arena.sim.residency.chunk_ground(chunk);
        assert!(server == Some(&ground), "the sim's ground of {chunk:?} is not that of its voxels");
    }
    for (player, sent) in sent.iter().enumerate() {
        let mut told = before.clone();
        for (chunk, edits) in sent.iter().enumerate() {
            for &(index, voxel, _) in edits {
                told[chunk * air().len() + usize::from(index)] = voxel;
            }
            let newest = edits.last().map(|&(.., version)| version);
            assert!(
                newest.is_none_or(|newest| newest == versions[chunk]),
                "player {player}: chunk {chunk} at {newest:?}"
            );
        }
        assert!(told == after, "player {player} was not sent what changed");
    }
    let stats = arena.shared.stats.snapshot(MorkLinkStats::default(), Vec::new());
    Outcome { voxels: after, versions, applied: (stats.breaks_applied, stats.placings_applied), sent }
}

#[test]
fn three_players_builds_of_one_tick_are_as_the_same_builds_one_after_another() {
    let (mut placed, mut over_four) = (0, 0);
    for first in 0..3 {
        let (together, in_turn) = (three_build(first, true), three_build(first, false));
        // Two of the three land and one is refused: the placing and the dig under it cannot both.
        assert_eq!(in_turn.applied.0 + in_turn.applied.1, 2, "from seat {first}: {:?}", in_turn.applied);
        placed += in_turn.applied.1;
        over_four += usize::from(in_turn.sent[0].iter().all(|edits| !edits.is_empty()));
        assert_eq!(together.applied, in_turn.applied, "from seat {first}: the builds that landed");
        assert_eq!(together.versions, in_turn.versions, "from seat {first}: the chunks' versions");
        assert!(together.voxels == in_turn.voxels, "from seat {first}: the ground");
        assert_eq!(together.sent, in_turn.sent, "from seat {first}: what the followers were sent");
    }
    assert!(placed > 0, "the placing lands where it is taken before the dig under it");
    assert!(over_four > 0, "the dig over four chunks lands where it is taken before the placing");
}
