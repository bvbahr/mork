//! Kill the whole serving process, not a substitute publisher. Stage a seated actor before
//! launch. Control scheduler samples and writer barriers, not the tick or the stop decision.
use std::path::Path;
use std::sync::{Barrier, OnceLock};

use mork_core::actors::position::MorkPosition;
use mork_core::net::trust::Credential;
use mork_test_support::Scratch;

use super::*;
use crate::Server;
use crate::block::{Block, test_block, test_options, test_shared};
use crate::characters::Play;
use crate::storage::tests::{block_writer, child_folder, child_phase, hold, run_child};
use crate::storage::writer::TickProbe;
use crate::storage::{Cut, Room, Seeds, WorldFile};

const AT: VoxelPos = VoxelPos::new(1, 100, -1);
const PLAYER: Fingerprint = Fingerprint([9; 32]);
static BLOCKED: OnceLock<Arc<Shared>> = OnceLock::new();
static LOG: Barrier = Barrier::new(2);
static LOGGED: OnceLock<()> = OnceLock::new();

fn delayed_log(line: std::fmt::Arguments<'_>) {
    let line = line.to_string();
    if line.starts_with("Cannot save ") && LOGGED.set(()).is_ok() {
        assert!(line.contains("world.save:") && line.contains("Check storage and permissions"));
        // This output cannot complete until the sim has stopped of its own accord.
        LOG.wait();
    }
}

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

// Hold the actual stderr lock while filling the pipe. The parent never reads it before exit.
fn stall_stderr() {
    use std::io::Write;
    std::thread::spawn(|| {
        let mut output = std::io::stderr().lock();
        output.write_all(b"full").expect("stderr pipe");
        LOG.wait();
        loop {
            output.write_all(&[0; 1024]).expect("undrained pipe");
        }
    });
    LOG.wait();
    println!("\nreached:stderr");
}

fn child(folder: &Path) {
    let (mut file, mut block) = open(folder);
    let phase = child_phase();
    let stopping = phase == "stop";
    let launch = Arc::get_mut(&mut block.shared).expect("before launch");
    let control = &mut launch.saves.control;
    control.first_period_elapsed = !stopping;
    control.probe = match phase.as_str() {
        "overrun" => TickProbe::Overrun,
        "late" | "stderr" => TickProbe::LateWake,
        "repeat" => {
            std::fs::create_dir(folder.join("world.tmp")).expect("refuse both draft writes");
            launch.options.log = delayed_log;
            TickProbe::AwaitPublication
        }
        _ => TickProbe::Normal,
    };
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
    let counters = shared.clone();
    let server = Server::serve(block, file, &Credential::generate()).expect("serve");
    if !stopping {
        server.wait();
    }
    if phase == "stderr" {
        stall_stderr();
        let _ = server.stop_and_report();
        std::process::exit(0); // Returning instead of taking the supervised exit fails the parent check.
    }
    if matches!(phase.as_str(), "late" | "overrun" | "repeat") {
        let stats = server.stats();
        if phase == "repeat" {
            assert_eq!(stats.checkpoint_failures, 2);
            assert_eq!(stats.ticks, 2, "no tick admitted after collecting the second error");
            LOG.wait();
        } else {
            assert_eq!(stats.ticks, 0, "neither a late wake nor an overrun completes a boundary");
        }
        let exit = server.stop_and_report();
        let begun = counters.saves.control.begun.load(std::sync::atomic::Ordering::Relaxed);
        assert_eq!(
            begun,
            match phase.as_str() {
                "late" => 0,
                "overrun" => 1,
                _ => 2,
            }
        );
        println!("\nreached:{phase}");
        std::process::exit(i32::from(exit == std::process::ExitCode::FAILURE));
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
    for phase in ["late", "overrun", "repeat", "stderr", "busy", "stop", "partial", "replaced"] {
        run_child(
            folder,
            "sim::restart::periodic_publication_and_blocked_exit",
            phase,
            matches!(phase, "partial" | "replaced"),
        );
        if phase == "repeat" {
            std::fs::remove_dir(folder.join("world.tmp")).expect("repair draft");
        }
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
