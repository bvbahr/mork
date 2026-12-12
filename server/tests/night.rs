//! Night falls on the server's clock (slice/night, DESIGN part 1): a client draws the sky of the newest
//! server tick it heard, computed from the shared day and the game time the server's welcome tells, so
//! that its sky is the server's at that tick whichever datagrams carried it. And a player spawns with the
//! spawn kit (DESIGN part 2): its character keeps the kit across its sessions, a stranger in its place starts
//! anew, and every client sees what each player wields. Its own binary, because every scenario here runs on
//! the test set with a day short enough to watch (content/sets/test-nightfall.content.ts), and a process runs on
//! one content set.

mod support;

use std::cell::Cell;
use std::net::SocketAddr;
use std::time::Duration;

use mork_capi::lights::MORK_CARRIED_GRID_SIDE;
use mork_capi::sky::MorkSky;
use mork_capi::state::{MorkConnState, MorkResult, MorkView};
use mork_core::actors::position::MorkPosition;
use mork_core::actors::table::MorkActorLight;
use mork_core::movement::MoveInput;
use mork_core::net::test_peers::join_with_inputs;
use mork_core::protocol::{CloseCode, Message};
use mork_core::replica::LitActor;
use mork_core::session::MorkSessionSpec;
use mork_core::world::day::{Day, LEVEL_THOUSANDTHS, MS_PER_DAY};
use mork_core::world::light::MAX_LIGHT;
use mork_core::world::{ChunkPos, VoxelPos};
use mork_server::Server;
use mork_test_support::wall::HANG_GUARD;
use mork_test_support::{CountingAllocator, thread_allocations};
use support::{Player, ScriptedClient, shared, start_server, start_server_with, wait_for};

#[global_allocator]
static COUNTING: CountingAllocator = CountingAllocator;

const TICK_HZ: u32 = 30;
/// A watcher's session: room for a few other players, and few chunks, as it watches no terrain.
const WATCHER: MorkSessionSpec =
    MorkSessionSpec { resident_chunks: 4, spare_slots: 2, actors: 4, columns: 9, mesh_pages: 64 };
/// Ticks a scenario watches the sky for: two seconds, 48 game minutes at the set's 1440x.
const WATCHED_TICKS: u64 = 60;

fn day() -> Day {
    shared().time().day()
}

/// The sky the server's sim is under at `tick`: its day, from the game time at its tick 0, which the
/// test server starts at the day's start, as a new world does.
fn servers_sky(tick: u64) -> MorkSky {
    let day = day();
    MorkSky::at(&day, u64::from(day.start_ms()), TICK_HZ, tick)
}

/// A server, and a player in it, to whom the server sends an actors frame each tick beside its `Tick`.
fn session() -> (Server, ScriptedClient) {
    support::choose_content("test-nightfall");
    let server = start_server(TICK_HZ, None);
    let mut client = ScriptedClient::start(None);
    client.enter(server.local_addr());
    (server, client)
}

/// Every pump's sky is the server's at the view's clock tick, with no `Tick` heard: the actors frames
/// alone carry the clock, and the sky moves with them.
#[test]
fn the_clients_sky_is_the_servers_at_every_tick() {
    let (server, mut client) = session();
    client.ignore_ticks(true);
    let (heard, from) = (client.view().ticks_received, client.view().clock_tick);
    let same = |view: &MorkView| view.sky == servers_sky(view.clock_tick);
    let mut skies = Vec::new();
    client.pump_until("the clock to move on actors frames alone", |view| {
        assert!(same(view), "the sky at tick {} is the server's: {:?}", view.clock_tick, view.sky);
        assert_eq!(view.ticks_received, heard, "no Tick is heard");
        view.clock_tick >= from + WATCHED_TICKS
    });
    for _ in 0..WATCHED_TICKS {
        let view = client.view();
        assert!(same(view), "the sky at tick {} is the server's: {:?}", view.clock_tick, view.sky);
        skies.push(view.sky.level_thousandths);
    }
    let first = servers_sky(from).level_thousandths;
    assert!(skies.iter().all(|level| *level < first), "the sky fell from {first} as the ticks went on: {skies:?}");
    // And with the Ticks heard again, they carry it too.
    client.ignore_ticks(false);
    client.pump_until("a Tick to be heard", |view| view.ticks_received > heard);
    let view = client.view();
    assert!(same(view) && view.clock_tick >= view.last_server_tick);
    server.stop();
}

/// The sky falls to the night's level exactly at the server tick the day says, never rising on the way.
#[test]
fn night_falls_on_the_servers_clock() {
    let (server, mut client) = session();
    let night = day().phases().iter().map(|phase| phase.sky_level).min().expect("phases");
    let night_thousandths = u32::from(night) * LEVEL_THOUSANDTHS;
    // The first tick of the world's first game day whose game time is the night phase's.
    let day_ticks = u64::from(MS_PER_DAY) * u64::from(TICK_HZ) / (u64::from(day().game_time_factor()) * 1000);
    let nightfall =
        (0..day_ticks).find(|tick| servers_sky(*tick).level_thousandths == night_thousandths).expect("night falls");
    assert!(client.view().clock_tick < nightfall, "the client joined before night, at tick {nightfall}");
    let last = Cell::new(client.view().sky.level_thousandths);
    client.pump_until("night to fall", |view| {
        let (tick, level) = (view.clock_tick, view.sky.level_thousandths);
        assert!(level <= last.get(), "the sky never rises toward night: {} then {level} at tick {tick}", last.get());
        assert_eq!(level == night_thousandths, tick >= nightfall, "night at tick {tick}, falling at {nightfall}");
        assert_eq!(view.sky, servers_sky(tick), "the sky at tick {tick} is the server's");
        last.set(level);
        level == night_thousandths
    });
    server.stop();
}

/// The item a new character wields: the spawn kit's first, which gives light (the test set's glowstick).
fn spawn_wielded() -> u8 {
    let items = shared().items();
    let first = items.spawn_kit().items()[0];
    let (_, kind) = items.kinds.iter().nth(usize::from(first) - 1).expect("the spawn kit wields an item first");
    assert!(kind.light.is_some(), "the item wielded first gives light");
    first
}

/// Enters the server at `address` as `player`, and waits until the server has said where its actor is.
fn entered(player: &Player, address: SocketAddr) -> ScriptedClient {
    let mut client = ScriptedClient::start_as(player, None);
    client.enter(address);
    client.pump_until("the server to tell the player's actor", |view| view.player.tick > 0);
    client
}

fn leave(client: &mut ScriptedClient) {
    client.disconnect();
    client.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
}

#[test]
fn a_new_character_spawns_with_the_kit_and_its_first_slot_wielded() {
    support::choose_content("test-nightfall");
    let server = start_server(TICK_HZ, None);
    let mut client = entered(&Player::new(), server.local_addr());
    assert_eq!(client.player().wielded, spawn_wielded(), "the server tells the player what it wields");
    server.stop();
}

/// The item in the spawn kit's `slot`, 0 for an empty slot.
fn spawn_item(slot: u8) -> u8 {
    shared().items().spawn_kit().items()[usize::from(slot)]
}

/// The test set's spawn kit's slot that holds the other light than the one wielded first (the candle), and
/// its empty slot.
const OTHER_LIGHT: u8 = 1;
const EMPTY: u8 = 2;

/// Takes the kit's `slot` into the player's hand, and waits until the server has applied it.
fn choose_hand(client: &mut ScriptedClient, slot: u8) {
    let seq = client.choose_hand(slot);
    client.pump_until("the hand to be applied", |view| view.player.applied_seq >= seq);
}

/// The player's character keeps its kit and the hand it chose across its sessions; `characters.rs`'s tests
/// keep a changed kit across them.
#[test]
fn a_character_taken_up_again_keeps_its_kit_and_hand() {
    support::choose_content("test-nightfall");
    let server = start_server(TICK_HZ, None);
    let player = Player::new();
    let mut first = entered(&player, server.local_addr());
    choose_hand(&mut first, OTHER_LIGHT);
    assert_eq!(first.player().wielded, spawn_item(OTHER_LIGHT));
    leave(&mut first);
    wait_for("the seat to be free", || server.stats(), |stats| stats.seats_taken == 0);
    let mut again = entered(&player, server.local_addr());
    assert_eq!(again.player().wielded, spawn_item(OTHER_LIGHT), "the hand chosen in the first session");
    assert_eq!(server.stats().characters_replaced, 0, "the character was taken up again, not made anew");
    server.stop();
}

#[test]
fn a_hand_of_an_empty_slot_empties_the_hand() {
    support::choose_content("test-nightfall");
    let server = start_server(TICK_HZ, None);
    let mut client = entered(&Player::new(), server.local_addr());
    assert_eq!(spawn_item(EMPTY), 0, "the test set's kit has its last slot empty");
    choose_hand(&mut client, EMPTY);
    assert_eq!(client.player().wielded, 0);
    choose_hand(&mut client, 0);
    assert_eq!(client.player().wielded, spawn_wielded(), "and the first slot fills it again");
    server.stop();
}

/// A slot no kit has is a breach no well-formed client makes, which the C API refuses before it is sent: the
/// server ends the session and logs the field, the value, the bound and the player, as a decline is logged.
#[test]
fn a_hand_past_the_kit_ends_the_session_with_the_detail_in_the_log() {
    support::choose_content("test-nightfall");
    let server = start_server(TICK_HZ, None);
    let slots = shared().items().kit_slots;
    let key = Player::new().key();
    let runtime = tokio::runtime::Runtime::new().expect("a runtime for the hostile client");
    let closed = runtime.block_on(async {
        let mut hostile = join_with_inputs(server.local_addr(), &key).await.expect("joined");
        let input = Message::Input {
            seq: 1,
            tick: hostile.joined_tick,
            input: MoveInput::default(),
            hand: Some(slots),
            build: None,
            mode: None,
        };
        hostile.send(&input).await.expect("sent");
        let closed = tokio::time::timeout(HANG_GUARD, hostile.closed_with()).await; // wall: guard
        closed.expect("the server closed the session")
    });
    assert_eq!(closed, Some(CloseCode::Violation), "the client was told it broke the protocol");
    let fingerprint = key.fingerprint().to_string();
    let line = support::server_log_line(&[&fingerprint, "hand"]);
    assert_eq!(
        line,
        format!(
            "input of {fingerprint} broke the protocol: hand {slots} is past the kit's slots, items.kit_slots {slots}"
        )
    );
    wait_for("the breach to be counted", || server.stats(), |stats| stats.sessions_ended_lost == 1);
    server.stop();
}

/// A second client sees the first player's change of hand: the item its figure wields and the light carried
/// around its eye, which is the new item's.
#[test]
fn every_client_sees_a_change_of_hand() {
    support::choose_content("test-nightfall");
    let server = start_server(TICK_HZ, None);
    let mut watcher = ScriptedClient::start(None);
    watcher.enter(server.local_addr());
    watcher.load_actors();
    watcher.begin_world(&WATCHER);
    let mut carrier = entered(&Player::new(), server.local_addr());
    let carrier_id = carrier.view().player_actor;
    let light_level = |item| u32::from(shared().items().wielded_light(item).expect("a light").level);
    let (first, other) = (light_level(spawn_wielded()), light_level(spawn_item(OTHER_LIGHT)));
    assert_ne!(first, other, "the test set's two lights differ, so the change shows in the light");
    // The light slot the watcher holds the carrier's light in, once it holds it.
    let light_of_the_carrier = |watcher: &mut ScriptedClient| {
        let slots = watcher.light_slots();
        let live = |at: &usize| slots.live & 1 << at != 0;
        (0..slots.slots.len()).filter(live).map(|at| slots.slots[at]).find(|slot| slot.actor == carrier_id)
    };
    watcher.frames_until(Duration::from_millis(5), FRAMES_WITHIN, |watcher| {
        light_of_the_carrier(watcher).is_some_and(|slot| slot.level == first)
    });

    choose_hand(&mut carrier, OTHER_LIGHT);
    assert_eq!(carrier.player().wielded, spawn_item(OTHER_LIGHT), "the carrier's own view says it");
    watcher.frames_until(Duration::from_millis(5), FRAMES_WITHIN, |watcher| {
        watcher.others_wielded() == [spawn_item(OTHER_LIGHT)]
    });
    watcher.frames_until(Duration::from_millis(5), FRAMES_WITHIN, |watcher| {
        light_of_the_carrier(watcher).is_some_and(|slot| slot.level == other)
    });
    server.stop();
}

/// A stranger who takes the place of a character that came and went starts with the spawn kit, its first slot
/// wielded: the row is written whole (`characters.rs` shows a changed kit gone).
#[test]
fn a_replaced_character_starts_with_the_spawn_kit() {
    support::choose_content("test-nightfall");
    let server = start_server_with(TICK_HZ, None, |mut content| {
        content.capacity.players = 1;
        content.capacity.characters = 1;
        content.players.keep_character_after_s = 1;
        content
    });
    let mut passing = entered(&Player::new(), server.local_addr());
    leave(&mut passing);
    wait_for("the seat to be free", || server.stats(), |stats| stats.seats_taken == 0);
    let mut stranger = entered(&Player::new(), server.local_addr());
    assert_eq!(server.stats().characters_replaced, 1, "the stranger took the place of the one who came and went");
    assert_eq!(stranger.player().wielded, spawn_wielded());
    server.stop();
}

/// A second client draws the first player's figure wielding the item it was spawned with, from the server's
/// actors frames, as the first player's own view says it (night task 2); and its light slots hold that item's
/// light around the first player's eye, and its own around its own, as the C client reads them, and each
/// figure is drawn by the light its own body stands in (task 3).
#[test]
fn every_client_sees_the_glowstick_wielded() {
    support::choose_content("test-nightfall");
    let server = start_server(TICK_HZ, None);
    let mut watcher = ScriptedClient::start(None);
    watcher.enter(server.local_addr());
    watcher.load_actors();
    watcher.begin_world(&WATCHER);
    let mut carrier = entered(&Player::new(), server.local_addr());
    assert_eq!(carrier.player().wielded, spawn_wielded());
    let mut seen = Vec::new();
    watcher.frames_until(Duration::from_millis(5), 2000, |watcher| {
        seen = watcher.others_wielded();
        !seen.is_empty()
    });
    assert_eq!(seen, [spawn_wielded()], "the watcher draws the carrier wielding it");

    let light = shared().items().wielded_light(spawn_wielded()).expect("the glowstick gives light");
    carrier.pump_until("the carrier to stand", |view| {
        view.player.grounded == 1 && view.player.velocity.iter().all(|speed| speed.abs() < f32::EPSILON)
    });
    let ids = [watcher.view().player_actor, carrier.view().player_actor];
    let reach = (MORK_CARRIED_GRID_SIDE / 2) as usize;
    let corner = eye_voxel(&carrier.player().position).map(|at| at - i32::try_from(reach).expect("a few voxels"));
    let mut slots = watcher.light_slots();
    watcher.frames_until(Duration::from_millis(5), 2000, |watcher| {
        slots = watcher.light_slots();
        let around_the_carrier = slots.slots.iter().any(|slot| slot.actor == ids[1] && slot.corner == corner);
        slots.live.count_ones() == 2 && around_the_carrier
    });
    for (at, slot) in slots.slots.iter().enumerate() {
        if slots.live & 1 << at == 0 {
            assert_eq!((slot.level, slot.bytes), (0, std::ptr::null()), "slot {at} holds no light");
            continue;
        }
        assert!(ids.contains(&slot.actor), "slot {at} is a player's: {}", slot.actor);
        assert_eq!(slot.level, u32::from(light.level));
        assert_eq!(slot.merges, 0, "a seat's spacing apart, each light drawn alone");
        assert_eq!(slot.colour, light.colour.map(|channel| f32::from(channel) / 255.0));
        let bytes = support::carried_bytes(slot);
        let at_source = reach + MORK_CARRIED_GRID_SIDE as usize * (reach + MORK_CARRIED_GRID_SIDE as usize * reach);
        assert_eq!(u32::from(bytes[at_source]), slot.level, "full at its source, the grid's centre");
        assert!(bytes.iter().all(|&level| u32::from(level) <= slot.level), "no voxel brighter than the source");
    }
    assert!(slots.changed == slots.live && slots.sequence >= 2, "both published, none yet taken: {slots:?}");
    assert_eq!(watcher.light_slots_taken(slots.sequence + 1), MorkResult::BadArgument);
    assert_eq!(watcher.light_slots_taken(slots.sequence), MorkResult::Ok);
    assert_eq!(watcher.light_slots().changed & slots.live, 0, "taken, unless published anew since");

    // Each figure is drawn by the light its body stands in: a lamp a few voxels beside the carrier, in a
    // chunk the watcher holds and level with the carrier's head, where nothing stands between, lights the
    // carrier's figure and not the watcher's own, a seat's spacing away.
    let standing = mork_core::movement::ActorState { position: carrier.player().position, ..Default::default() };
    let body =
        LitActor::of(0, 0, &support::player_habitus(), &standing, None).expect("the carrier stands in the world").body;
    let away = 3;
    let lamp = VoxelPos::new(body.high.x + away, body.high.y, body.low.z);
    watcher.want(lamp.chunk());
    server.edit(lamp, support::lamp()).expect("the edit is allowed").expect("the voxel was no lamp");
    let beside = MorkActorLight {
        sky: MAX_LIGHT,
        block: shared().table().emission(support::lamp()) - u8::try_from(away).expect("a few voxels"),
    };
    let open = MorkActorLight { sky: MAX_LIGHT, block: 0 };
    let mut lit = watcher.figures_lit();
    watcher.frames_until(Duration::from_millis(5), 2000, |watcher| {
        lit = watcher.figures_lit();
        lit.1 == [beside]
    });
    assert_eq!(lit, (Some(open), vec![beside]), "the watcher under open sky, the carrier lit by the lamp too");
    server.stop();
}

/// Ticks the carrier walks one way before it turns back, which keeps it within a few metres of where it
/// stood, and the walks it makes.
const WALK_TICKS: u64 = 8;
const WALKS: u64 = 4;
/// The most frames of 5 ms a step of the scenario waits for, ten seconds.
const FRAMES_WITHIN: u32 = 2000;

/// The frames of a watcher, on the thread that calls them, allocate nothing (D-PSG42SGCEEZ762OS) while
/// a carrier walks to and fro and the workers relight its grid as it goes, while a chunk in its box is
/// loaded and let go, and across the session's release: a pump, the actors' frame, and the slots read
/// and taken, as the C client calls them each frame (night task 3). The carrier's own pumps, on the
/// same thread, are not counted. What the jobs do on the workers is `world::light`'s test of the box.
#[test]
fn a_watchers_frames_allocate_nothing_while_a_carrier_walks_across_a_load_and_a_release() {
    support::choose_content("test-nightfall");
    let server = start_server(TICK_HZ, None);
    let mut watcher = ScriptedClient::start(None);
    watcher.enter(server.local_addr());
    watcher.load_actors();
    watcher.begin_world(&WATCHER);
    let mut carrier = entered(&Player::new(), server.local_addr());
    carrier.pump_until("the carrier to land", |view| view.player.grounded == 1);
    watcher.frames_until(Duration::from_millis(5), 2000, |watcher| watcher.light_frame().live.count_ones() == 2);

    let mut allocations = 0;
    let mut frame = |watcher: &mut ScriptedClient| {
        let before = thread_allocations();
        let slots = watcher.light_frame();
        allocations += thread_allocations() - before;
        std::thread::sleep(Duration::from_millis(5)); // wall: pace
        slots
    };
    let published = frame(&mut watcher).sequence;
    for walk in 0..WALKS {
        let forward = if walk % 2 == 0 { 127 } else { -127 };
        let until = carrier.view().clock_tick + WALK_TICKS;
        for count in 0.. {
            assert!(count < FRAMES_WITHIN, "the carrier's walk {walk} took too long");
            if carrier.view().clock_tick >= until {
                break;
            }
            carrier.walk_once_a_tick(MoveInput { forward, ..MoveInput::default() });
            frame(&mut watcher);
        }
    }
    let walked = frame(&mut watcher).sequence;
    assert!(walked >= published + WALKS, "the carrier's light relit as it walked: {published} to {walked}");

    // The chunk the carrier stands in, loaded into its box and let go.
    let [x, y, z] = carrier.player().position.chunk;
    let below = ChunkPos::new(x, y, z);
    // The stream's asks are counted too: a client makes them in its frames as it moves.
    let mut streamed = 0;
    let before = thread_allocations();
    watcher.want(below);
    streamed += thread_allocations() - before;
    let mut relit = false;
    for _ in 0..FRAMES_WITHIN {
        relit = frame(&mut watcher).sequence > walked && watcher.held(below).is_some();
        if relit {
            break;
        }
    }
    assert!(relit, "the chunk was held and the light relit with it");
    let before = thread_allocations();
    watcher.unwant(below);
    streamed += thread_allocations() - before;
    for _ in 0..20 {
        frame(&mut watcher);
    }

    // The session's release, the carrier still lit.
    let before = thread_allocations();
    leave(&mut watcher);
    allocations += thread_allocations() - before + streamed;
    println!("a watcher's frames: {walked} publications after {published}, {allocations} allocations");
    assert_eq!(allocations, 0, "the watcher's frames allocated");
    // The control: one allocation here is counted as one.
    let before = thread_allocations();
    std::hint::black_box(Box::new(0u64));
    assert_eq!(thread_allocations() - before, 1, "the counting allocator counts this thread's allocations");
    server.stop();
}

/// The voxel the eye of a player standing at `feet` is in.
fn eye_voxel(feet: &MorkPosition) -> [i32; 3] {
    feet.moved([0.0, support::player_habitus().eye_height, 0.0]).expect("inside the world").voxel()
}
