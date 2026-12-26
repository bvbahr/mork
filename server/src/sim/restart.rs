//! Kill the whole serving process, not a substitute publisher. Stage a seated actor before
//! launch. Control scheduler samples and writer barriers, not the tick or the stop decision.
use std::num::NonZeroU64;
use std::path::Path;
use std::sync::{Barrier, OnceLock};

use mork_core::actors::position::MorkPosition;
use mork_core::net::trust::Credential;
use mork_core::world::block::AIR;
use mork_core::world::voxel::PLAYER_WORK;
use mork_test_support::Scratch;

use super::damage::Hit;
use super::tests::customize_hunter;
use super::*;
use crate::Server;
use crate::block::{Block, test_block, test_options, test_shared};
use crate::characters::Play;
use crate::server::{ServerOptions, restoring};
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
    open_with(folder, |_| {})
}

/// Start as `Server::start` does, with the content's options as `change` leaves them.
fn open_with(folder: &Path, change: impl FnOnce(&mut ServerOptions)) -> (WorldFile, Block) {
    let mut options = test_options(|content| content.world.max_edited_chunks = 2);
    change(&mut options);
    let capacity =
        Room::new(&options.content, options.spawn_kit.slots(), options.herd_table.any(), options.worldgen.is_faceted());
    let (file, store, plants) = WorldFile::open(folder, test_shared(), capacity, || Seeds {
        terrain: options.content.world.terrain_seed,
        secret: options.secret_seed,
    })
    .expect("open");
    restoring(&file, &mut options, folder);
    let block = Block::from_world(
        &options,
        test_shared().payload(),
        &[],
        &[],
        store,
        plants,
        (!file.created).then_some(&file.image),
    )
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
            Ok(())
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
        assert_eq!(sim.store.voxel(AT).block(), if new { 0 } else { stone });
        assert_eq!(sim.store.edited_state(AT.chunk()).expect("edited").version, if new { 2 } else { 1 });
        let row = sim.characters.find(PLAYER).expect("saved row");
        assert_eq!(sim.characters.seat(row), None);
        assert_eq!(sim.characters.get(row).position, state(if new { 7 } else { 2 }).position);
        assert_eq!(sim.characters.get(row).played > Play::ZERO, new);
        assert_eq!(sim.characters.kit(row).wielded_slot, u8::from(new));
    }
}

/// Options whose seeds and day start are never the ones a world was saved with, for each `n`.
fn other_content(n: u64) -> impl FnOnce(&mut ServerOptions) {
    move |options| {
        options.content.world.terrain_seed = 1000 + n;
        options.secret_seed = 2000 + n;
        options.game_time_at_start_ms += n * 3_600_000;
    }
}

/// Restart on content that disagrees with the save: the save decides.
fn reopen(folder: &Path, n: u64) -> (WorldFile, Block) {
    let (file, block) = open_with(folder, other_content(n));
    assert!(!file.created);
    let options = &block.shared.options;
    assert_eq!(
        (options.content.world.terrain_seed, options.secret_seed, options.game_time_at_start_ms),
        (file.seeds().terrain, file.seeds().secret, file.cut().game_ms),
        "a restored world runs on its saved seeds and clock"
    );
    assert_eq!(block.sim.store.terrain_seed(), file.seeds().terrain);
    (file, block)
}

/// A world created, kept empty, roofed across a chunk boundary, edited again after a restart and
/// restarted once more: each reopening agrees with the world as it was published.
#[test]
fn restarts_agree_on_seeds_terrain_light_versions_and_the_clock() {
    use mork_core::world::sky::UNTOUCHED;
    const KEPT: VoxelPos = VoxelPos::new(-1, 100, 0);
    const REMOVED: VoxelPos = VoxelPos::new(0, 100, 0);
    let dir = Scratch::new("restart-agreement");
    let folder = dir.path();
    let stone = test_block("stone");
    let hz = test_options(|_| {}).content.tick_hz;

    // Creation defaults: the content's seeds and day start, no edits, no clean stop.
    let (mut file, block) = open_with(folder, other_content(0));
    assert!(file.created);
    let (day, start) = (block.shared.options.day, block.shared.options.game_time_at_start_ms);
    let game_ms = |tick| u64::try_from(day.game_ms(start, hz, tick)).expect("fits");
    let (seeds, mut sim) = (seeds_of(&file), block.sim);
    assert_eq!(seeds, (1000, 2000), "creation takes the content's seeds");
    sim.capture(&mut file, 0, Cut { game_ms: start, stopped_at: None });
    file.publish().expect("created");
    drop((file, sim));

    // Empty running time: nothing was edited and the clock resumes where it stopped.
    let (file, block) = reopen(folder, 1);
    assert_eq!((seeds_of(&file), file.cut()), (seeds, Cut { game_ms: start, stopped_at: None }));
    assert_eq!(block.shared.options.game_time_at_start_ms, start);
    assert_eq!((block.sim.store.edited_chunks(), block.sim.sky.len()), (0, 0));
    drop((file, block));

    // A roof across a chunk boundary, then a clean stop some running time later.
    assert_ne!(KEPT.chunk(), REMOVED.chunk());
    let (mut file, block) = reopen(folder, 2);
    let mut sim = block.sim;
    for at in [KEPT, REMOVED] {
        sim.edit(at, stone, &block.shared).expect("room").expect("roof");
    }
    let stopped = Cut { game_ms: game_ms(600), stopped_at: Some(1_700_000_000) };
    sim.capture(&mut file, 600, stopped);
    file.publish().expect("stopped");
    let live = |sim: &Sim, at: VoxelPos| {
        let column = at.chunk().column();
        (sim.store.edited_state(at.chunk()), sim.sky.state(column))
    };
    let roofed = [live(&sim, KEPT), live(&sim, REMOVED)];
    assert!(roofed.iter().all(|(chunk, sky)| chunk.is_some() && *sky != UNTOUCHED));
    drop((file, sim));

    let (file, block) = reopen(folder, 3);
    let mut sim = block.sim;
    assert_eq!((seeds_of(&file), file.cut()), (seeds, stopped));
    assert_eq!(block.shared.options.game_time_at_start_ms, stopped.game_ms);
    let levels = day.sky_at(start, hz, 600).sim_levels();
    assert_eq!(Sim::sky_levels(&block.shared, 0), levels, "light follows the clock across the restart");
    assert_eq!([live(&sim, KEPT), live(&sim, REMOVED)], roofed, "versions and rebuilt sky agree");
    let kept = live(&sim, KEPT);
    assert_eq!(sim.sky.heights(KEPT.chunk().column()).expect("rebuilt")[KEPT.column_index()], KEPT.y);

    // A subsequent edit advances versions past the restored ones, and survives another restart.
    let mut file = file;
    sim.edit(REMOVED, 0, &block.shared).expect("room").expect("roof removed");
    let (chunk, sky) = live(&sim, REMOVED);
    assert_eq!(chunk.expect("edited").version, roofed[1].0.expect("edited").version + 1);
    assert_eq!(sky.version, roofed[1].1.version + 1);
    let later = Cut { game_ms: game_ms(1200), stopped_at: None };
    sim.capture(&mut file, 1200, later);
    file.publish().expect("later");
    let after = live(&sim, REMOVED);
    drop((file, sim));

    let (file, block) = reopen(folder, 4);
    let sim = block.sim;
    assert_eq!(file.cut(), later);
    assert_eq!(block.shared.options.game_time_at_start_ms, later.game_ms);
    assert_eq!(sim.store.voxel(REMOVED).block(), 0);
    assert_eq!(sim.store.voxel(KEPT).block(), stone);
    assert_eq!(live(&sim, KEPT), kept, "the roof still standing is as before");
    assert_eq!(live(&sim, REMOVED).0, after.0, "the removal keeps its chunk version");
    assert!(
        sim.sky.heights(REMOVED.chunk().column()).is_none_or(|heights| heights[REMOVED.column_index()] < REMOVED.y),
        "light no longer stops at the removed roof"
    );
}

/// The one mob of `sim`.
fn only_mob(sim: &Sim) -> crate::actors::ActorHandle {
    let mut mobs = sim.actors.iter().filter(|(handle, _)| sim.mobs.is_mob(handle.id)).map(|(handle, _)| handle);
    let mob = mobs.next().expect("a mob");
    assert_eq!(mobs.next(), None, "one mob");
    mob
}

/// A block hits broke is an edit like any other, which the save holds; the damage a block has taken is not saved,
/// nor anything of the siege its hunter holds.
#[test]
fn a_restart_keeps_a_block_hits_broke_and_no_damage() {
    const BROKEN: VoxelPos = VoxelPos::new(1, 100, -1);
    const DAMAGED: VoxelPos = VoxelPos::new(2, 100, -1);
    let dir = Scratch::new("restart-bashed");
    let folder = dir.path();
    let wood = test_block("wood");
    let bashing = |options: &mut ServerOptions| {
        customize_hunter(options, |hunter| {
            hunter.bash = Some(mork_core::content::BashContent { strength: 10, interval_s: 1.0, windup_s: 0.5 });
        });
    };
    let toughness = test_shared().toughness()[usize::from(wood)];

    let (mut file, mut block) = open_with(folder, bashing);
    let sim = &mut block.sim;
    for at in [BROKEN, DAMAGED] {
        sim.edit(at, wood, &block.shared).expect("room").expect("laid");
    }
    let damage = &mut sim.bashing.as_mut().expect("a kind bashes").damage;
    assert_eq!(damage.hit(DAMAGED, 10, toughness, 0), Hit::Damaged);
    sim.set_voxel(BROKEN, AIR, PLAYER_WORK, EditCause::Bash, &block.shared).expect("room").expect("broken");
    // A hunter in mid-siege: a target, a sample it has been stuck by, and a next hit to come.
    let hunter = test_shared().actors().kind_number("mork.test:hunter").expect("a test kind");
    let mob = sim.spawn_mob(&block.shared, hunter, 8, 8, 0.0).expect("a place").handle;
    let position = sim.actors.get(mob).expect("mob").state.position;
    let brain = sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts");
    brain.target = Some(Target { handle: mob, last_seen: position, ticks_unseen: 0 });
    brain.hit_from = 100;
    brain.swing_lands = NonZeroU64::new(80);
    let _ = sim.mobs.sample_mut(mob).stood_for(&position, 50, 0.15);
    sim.capture(&mut file, 0, Cut::default());
    file.publish().expect("published");
    drop((file, block));

    let (_, mut block) = open_with(folder, bashing);
    let mob = only_mob(&block.sim);
    let brain = block.sim.mobs.get(mob).expect("mob").hunt.expect("it hunts");
    assert_eq!((brain.target, brain.hit_from, brain.swing_lands), (None, 0, None));
    // A sample begun anew has stood for no tick, however far on it is asked.
    let position = block.sim.actors.get(mob).expect("mob").state.position;
    assert_eq!(block.sim.mobs.sample_mut(mob).stood_for(&position, 1000, 0.15), 0);
    let sim = &block.sim;
    assert_eq!((sim.store.voxel(BROKEN).block(), sim.store.voxel(DAMAGED).block()), (AIR, wood));
    assert_eq!(sim.bashing.as_ref().expect("a kind bashes").damage.taken(DAMAGED, 0), 0);
}

fn seeds_of(file: &WorldFile) -> (u64, u64) {
    (file.seeds().terrain, file.seeds().secret)
}
