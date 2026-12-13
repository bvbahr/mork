//! Kill the whole serving process, not a substitute publisher. Stage a seated actor before
//! launch and advance the first request only; ticks, capture, exchange and writing are real.
use std::path::Path;
use std::sync::OnceLock;

use mork_core::actors::position::MorkPosition;
use mork_core::net::trust::Credential;
use mork_test_support::Scratch;

use super::*;
use crate::Server;
use crate::block::{Block, test_block, test_options, test_shared};
use crate::characters::Play;
use crate::storage::tests::{block_writer, child_folder, child_phase, hold, run_child};
use crate::storage::{Cut, Room, Seeds, WorldFile};

const AT: VoxelPos = VoxelPos::new(1, 100, -1);
const PLAYER: Fingerprint = Fingerprint([9; 32]);
static BLOCKED: OnceLock<Arc<Shared>> = OnceLock::new();

fn open(folder: &Path) -> (WorldFile, Block) {
    let mut options = test_options(|content| content.world.max_edited_chunks = 2);
    let capacity = Room::new(&options.content, options.spawn_kit.slots());
    let (file, store) = WorldFile::open(folder, test_shared(), capacity, || Seeds {
        terrain: options.content.world.terrain_seed,
        secret: options.secret_seed,
    })
    .expect("open");
    if !file.created {
        options.game_time_at_start_ms = file.cut().game_ms;
    }
    let block =
        Block::from_world(&options, test_shared().payload(), &[], store, (!file.created).then_some(&file.image))
            .expect("block");
    (file, block)
}

fn state(x: i32) -> ActorState {
    ActorState { position: MorkPosition::of_voxel_centre([x, 100, 8]), yaw: 123, ..ActorState::default() }
}

fn child(folder: &Path) {
    let (mut file, mut block) = open(folder);
    let phase = child_phase();
    let stopping = phase == "stop";
    Arc::get_mut(&mut block.shared).expect("before launch").saves.first_period_elapsed = !stopping;
    let shared = &block.shared;
    let sim = &mut block.sim;
    sim.edit(AT, 0, shared).expect("room").expect("take down roof");
    let row = sim.characters.find(PLAYER).expect("returning player");
    sim.characters.take_up(row, 0, 0);
    sim.characters.wield(row, 1);
    let actor = sim.actors.spawn(Actor::new(shared.options.habitus_table.player_kind(), state(7))).expect("seat");
    sim.clients[0].actor = Some(actor);
    sim.clients[0].character = Some(row);
    sim.clients[0].seat = Seat::Occupied;
    if stopping || phase == "busy" {
        assert!(BLOCKED.set(shared.clone()).is_ok());
        file.at = |stage| {
            if stage == "partial" {
                block_writer(&child_phase(), || BLOCKED.get().expect("server").saves.expire());
            }
        };
    } else {
        file.at = hold;
    }
    let server = Server::serve(block, file, &Credential::generate()).expect("serve");
    if !stopping {
        server.wait();
    }
    let _ = server.stop();
    panic!("the writer should still be blocked");
}

#[test]
fn periodic_publication_and_blocked_exit() {
    if let Some(folder) = child_folder() {
        return child(&folder);
    }
    let dir = Scratch::new("periodic-crash");
    let folder = dir.path();
    let stone = test_block("stone");
    {
        let (mut file, mut block) = open(folder);
        block.sim.edit(AT, stone, &block.shared).expect("room").expect("roof");
        block.sim.characters.create(PLAYER, &state(2)).expect("character");
        block.sim.capture(&mut file, 0, Cut::default());
        file.publish().expect("old cut");
    }
    for phase in ["busy", "stop", "partial", "replaced"] {
        run_child(
            folder,
            "sim::restart::periodic_publication_and_blocked_exit",
            phase,
            matches!(phase, "partial" | "replaced"),
        );
        let (file, block) = open(folder);
        let new = phase == "replaced";
        let sim = block.sim;
        assert!(!file.created);
        assert_eq!(file.cut().stopped_at, None);
        assert_eq!(file.cut().game_ms > 0, new);
        assert_eq!(sim.store.block(AT), if new { 0 } else { stone });
        assert_eq!(sim.store.edited_state(AT.chunk()).expect("edited").version, if new { 2 } else { 1 });
        let row = sim.characters.find(PLAYER).expect("saved row");
        assert_eq!(sim.characters.seat(row), None);
        assert_eq!(sim.characters.get(row).position, state(if new { 7 } else { 2 }).position);
        assert_eq!(sim.characters.get(row).played > Play::ZERO, new);
        assert_eq!(sim.characters.kit(row).wielded_slot, u8::from(new));
    }
}
