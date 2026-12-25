//! Night falls on the server's clock (D-GYSU6IRHWRKW2AAF): a client draws the sky of the newest
//! server tick it heard, computed from the shared day and the game time the server's welcome tells, so
//! that its sky is the server's at that tick whichever datagrams carried it. And a player spawns with the
//! spawn kit (D-P4LVRTC4GUFM4IHU): its character keeps the kit across its sessions, a stranger in its place starts
//! anew, and every client sees what each player wields. Its own binary, because every scenario here runs on
//! the test set with a day short enough to watch (content/sets/test-nightfall.content.ts), and a process runs on
//! one content set.

mod support;

use std::cell::Cell;
use std::net::SocketAddr;
use std::time::Duration;

use mork_capi::lights::{MORK_CARRIED_GRID_SIDE, MORK_POOLED_OFFSET_1, MorkLightSlots};
use mork_capi::sky::MorkSky;
use mork_capi::state::{MorkConnState, MorkResult, MorkView};
use mork_core::actors::position::MorkPosition;
use mork_core::actors::table::MorkActorLight;
use mork_core::content::LightShape;
use mork_core::movement::{MorkMovementMode, MoveInput};
use mork_core::net::test_peers::join_with_inputs;
use mork_core::protocol::{ActorWire, CloseCode, Message};
use mork_core::replica::LitActor;
use mork_core::session::MorkSessionSpec;
use mork_core::world::block::AIR;
use mork_core::world::cone::{Beam, beam_box_origin};
use mork_core::world::day::{Day, LEVEL_THOUSANDTHS, MS_PER_DAY, Phase};
use mork_core::world::light::{MAX_LIGHT, carried_level};
use mork_core::world::perception::Verdict;
use mork_core::world::{ChunkPos, VoxelPos};
use mork_server::{ActorHandle, PerceptionState};
use mork_test_support::wall::HANG_GUARD;
use mork_test_support::{CountingAllocator, thread_allocations};
use support::Server;
use support::{Player, ScriptedClient, shared, start_server, wait_for};

#[global_allocator]
static COUNTING: CountingAllocator = CountingAllocator;

const TICK_HZ: u32 = 30;
/// A watcher's session: room for a few other players, and few chunks, as it watches no terrain.
const WATCHER: MorkSessionSpec = MorkSessionSpec {
    resident_chunks: 4,
    spare_slots: 2,
    actors: 0,
    remote_actors: 4,
    columns: 9,
    mesh_pages: 64,
    predicted_builds: 0,
    predicted_slots: 0,
};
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

/// Every pump's sky is the server's at the view's clock tick, with no `Tick` heard: the actors frames
/// alone carry the clock, and the sky moves with them. Runs as a phase of the dusk watch while night falls on
/// the watcher's live day.
fn the_clients_sky_is_the_servers_at_every_tick(client: &mut ScriptedClient, check_sky: &impl Fn(&MorkView)) {
    client.ignore_ticks(true);
    let (heard, from) = (client.view().ticks_received, client.view().clock_tick);
    let same = |view: &MorkView| view.sky == servers_sky(view.clock_tick);
    let mut skies = Vec::new();
    client.pump_until("the clock to move on actors frames alone", |view| {
        check_sky(view);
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
    client.pump_until("a Tick to be heard", |view| {
        check_sky(view);
        view.ticks_received > heard
    });
    let view = client.view();
    assert!(same(view) && view.clock_tick >= view.last_server_tick);
}

/// Ticks of dusk a client set up at the day's start still has to be handed today's dusk: the watched
/// window and a few more, which only chooses which dusk is watched, so no host is judged by it.
const DUSK_SPARE_TICKS: u64 = 10;

/// The dusks in a game day of the test set: its day is two halves alike, so that a dusk missed is a half
/// day from the next.
const DUSKS_PER_DAY: u64 = 2;

/// Ticks from one dusk of the test set to the next, which the sky repeats at.
fn cycle_ticks() -> u64 {
    let day_ticks = u64::from(MS_PER_DAY) * u64::from(TICK_HZ) / (u64::from(day().game_time_factor()) * 1000);
    let cycle = day_ticks / DUSKS_PER_DAY;
    let looks = |tick| {
        let sky = servers_sky(tick);
        (sky.level_thousandths, sky.floor_thousandths, sky.sky_colour, sky.light_colour)
    };
    assert!((0..cycle).all(|tick| looks(tick) == looks(tick + cycle)), "the day's halves are alike");
    cycle
}

/// The sky falls to the night's level exactly at the server tick the day says, never rising on the way,
/// starting with a window where `Tick` datagrams are ignored so actors frames alone carry the clock. This
/// is the whole of the live dusk: nothing else waits on it, so no host is judged by how much else it does
/// before the night ends (the hunt runs under a sky that stays dark, `nightlong_day`).
fn night_falls_on_the_servers_clock(client: &mut ScriptedClient) {
    let night = day().phases().iter().map(|phase| phase.sky_level).min().expect("phases");
    let night_thousandths = u32::from(night) * LEVEL_THOUSANDTHS;
    // The first tick of a cycle whose game time is the night phase's.
    let cycle = cycle_ticks();
    let night_in_cycle =
        (0..cycle).find(|tick| servers_sky(*tick).level_thousandths == night_thousandths).expect("night falls");
    // The world starts at noon, where the sky begins to fall, and the server's clock repeats the cycle: the
    // dusk watched is the next one the client can see whole from its start, which is the current cycle's
    // when the client is set up in time and the next's, waited for, when it is not, so that no join is too slow.
    assert!(servers_sky(0).level_thousandths > night_thousandths, "the day starts before night");
    let now = client.view().clock_tick;
    let this = now / cycle * cycle;
    let dusk = if now + WATCHED_TICKS + DUSK_SPARE_TICKS <= this + night_in_cycle { this } else { this + cycle };
    println!("the client is set up at tick {now}: it watches the dusk of tick {dusk}, a cycle of {cycle} ticks");
    client.pump_until("the next dusk", |view| view.clock_tick >= dusk);
    let nightfall = dusk + night_in_cycle;
    let last = Cell::new(client.view().sky.level_thousandths);
    let check_sky = |view: &MorkView| {
        let (tick, level) = (view.clock_tick, view.sky.level_thousandths);
        assert!(level <= last.get(), "the sky never rises toward night: {} then {level} at tick {tick}", last.get());
        assert_eq!(level == night_thousandths, tick >= nightfall, "night at tick {tick}, falling at {nightfall}");
        assert_eq!(view.sky, servers_sky(tick), "the sky at tick {tick} is the server's");
        last.set(level);
    };
    the_clients_sky_is_the_servers_at_every_tick(client, &check_sky);
    client.pump_until("night to fall", |view| {
        check_sky(view);
        view.sky.level_thousandths == night_thousandths
    });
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

/// The item in the spawn kit's `slot`, 0 for an empty slot.
fn spawn_item(slot: u8) -> u8 {
    shared().items().spawn_kit().items()[usize::from(slot)]
}

/// The test set's spawn kit's slot that holds the other light than the one wielded first (the candle), and
/// its empty slot.
const OTHER_LIGHT: u8 = 1;
const EMPTY: u8 = 3;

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
    let data = std::sync::Arc::new(mork_test_support::Scratch::new("kit-restart"));
    let key = mork_core::net::trust::Credential::generate();
    let server = support::restartable(TICK_HZ, &key, data.clone());
    let player = Player::new();
    let mut first = entered(&player, server.local_addr());
    let spawn = first.stepping();
    choose_hand(&mut first, OTHER_LIGHT);
    assert_eq!(first.player().wielded, spawn_item(OTHER_LIGHT));
    let at = VoxelPos::new(1, 100, -1);
    let block = support::placed_block();
    let edit = server.edit(at, block).expect("room").expect("new roof");
    let yaw = 0x4000;
    wait_for(
        "walk away",
        || {
            first.walk_once_a_tick(MoveInput { yaw, forward: 127, ..MoveInput::default() });
            first.player().position
        },
        |pos| spawn.position.to(pos).iter().any(|axis| axis.abs() > 0.5),
    );
    let stop = first.walk(MoveInput { yaw, ..MoveInput::default() });
    first.pump_until("at rest", |v| v.player.applied_seq >= stop && v.player.velocity.iter().all(|s| s.abs() < 1e-3));
    let ground = first.player();
    assert_eq!(ground.yaw, yaw);
    assert!(ground.grounded != 0, "stopped on the ground before lifting off");
    // Give the first session the state that must not survive across a restart: pitch, Fly, and upward velocity.
    // Hovering vertically leaves horizontal (x, z) pinned to `ground.position`.
    assert_eq!(first.choose_mode(MorkMovementMode::Fly).mode, MorkMovementMode::Fly);
    let rise = MoveInput { yaw, pitch: -1000, jump: true, ..MoveInput::default() };
    let saved = wait_for(
        "pitched vertical flight",
        || {
            first.walk_once_a_tick(rise);
            first.player()
        },
        |p| {
            p.mode == MorkMovementMode::Fly
                && p.pitch == -1000
                && p.velocity[1] > 3.0
                && ground.position.to(&p.position)[1] > 0.5
        },
    );
    let [dx, _, dz] = ground.position.to(&saved.position);
    assert!(dx.abs() < 1e-3 && dz.abs() < 1e-3, "vertical flight did not drift horizontally: ({dx}, {dz})");
    server.stop(); // still seated in pitched upward flight
    drop(first);
    let server = support::restartable(TICK_HZ, &key, data);
    let state = server.chunk_state(at.chunk());
    assert_eq!((state.version, state.hash), (edit.version, edit.hash));
    assert_eq!(server.edit(at, block), Ok(None), "same block is already there");
    let mut again = entered(&player, server.local_addr());
    // At rest, walking, facing as left, with nothing of the old session's pitch, flight or upward momentum:
    // a restored player is placed afresh in the first placement, held by no barrier, and lands on the ground below.
    let returned = again.player();
    let [dx, _, dz] = ground.position.to(&returned.position);
    assert!(dx.abs() < 1e-3 && dz.abs() < 1e-3, "restored at different (x, z): ({dx}, {dz})");
    assert_eq!(returned.yaw, saved.yaw);
    assert_eq!((returned.pitch, returned.mode), (0, MorkMovementMode::Walk), "restored upright and walking");
    assert_eq!((returned.velocity[0], returned.velocity[2]), (0.0, 0.0), "restored with no horizontal momentum");
    assert!(returned.velocity[1] <= 0.0, "restored without upward flight velocity: {:?}", returned.velocity);
    assert_eq!((returned.placement, returned.barred, returned.resets), (0, 0, 0), "restored in the first placement");
    assert_eq!(
        returned.told_position,
        mork_core::protocol::told_position(&returned.position),
        "what is shown is what the server holds, which it told on the wire's grid"
    );
    let rest = again.walk(MoveInput { yaw, ..MoveInput::default() });
    again.pump_until("landed at rest", |view| {
        view.player.applied_seq >= rest
            && view.player.grounded != 0
            && view.player.velocity.iter().all(|s| s.abs() < 1e-3)
    });
    let stood = again.player();
    let [dx, dy, dz] = ground.position.to(&stood.position);
    assert!(
        dx.abs() < 1e-3 && dy.abs() < 1e-3 && dz.abs() < 1e-3,
        "the restored player landed at {:?}, off the ground at {:?}",
        stood.position,
        ground.position
    );
    assert_eq!((stood.yaw, stood.pitch, stood.mode), (saved.yaw, 0, MorkMovementMode::Walk));
    assert!(stood.grounded != 0, "and is on the ground");
    assert_eq!(stood.velocity, [0.0; 3], "and at rest");
    assert_eq!(again.player().wielded, spawn_item(OTHER_LIGHT), "the hand chosen in the first session");
    assert_eq!(server.stats().characters_replaced, 0, "the character was taken up again, not made anew");
    leave(&mut again);
    wait_for("the seat to be free", || server.stats(), |stats| stats.seats_taken == 0);
    let mut stranger = entered(&Player::new(), server.local_addr());
    assert_eq!(stranger.player().position, spawn.position);
    assert_eq!(stranger.player().yaw, spawn.yaw);
    assert_eq!(stranger.player().wielded, spawn_wielded());
    server.stop();
}

/// A slot no kit has is a breach no well-formed client makes, which the C API refuses before it is sent: the
/// server ends the session and logs the field, the value, the bound and the player, as a decline is logged.
fn a_hand_past_the_kit_ends_the_session_with_the_detail_in_the_log(server: &Server) {
    let slots = shared().items().kit_slots;
    let seats = server.stats().seats_taken;
    let lost_before = server.stats().sessions_ended_lost;
    let key = Player::new().key();
    let runtime = tokio::runtime::Runtime::new().expect("a runtime for the hostile client");
    let closed = runtime.block_on(async {
        let mut hostile = join_with_inputs(server.local_addr(), &key).await.expect("joined");
        let input = Message::Input {
            seq: 1,
            placement: 0,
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
    wait_for(
        "the breach to be counted and its seat freed",
        || server.stats(),
        |stats| stats.sessions_ended_lost == lost_before + 1 && stats.seats_taken == seats,
    );
}

/// A second client sees the first player's change of hand: the item its figure wields and the light carried
/// around its eye, which is the new item's; then the flashlight's beam, which the carrier sees too; then an
/// empty slot empties the hand and slot 0 fills it again.
fn every_client_sees_a_change_of_hand(watcher: &mut ScriptedClient, carrier: &mut ScriptedClient) {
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

    choose_hand(carrier, OTHER_LIGHT);
    assert_eq!(carrier.player().wielded, spawn_item(OTHER_LIGHT), "the carrier's own view says it");
    watcher.frames_until(Duration::from_millis(5), FRAMES_WITHIN, |watcher| {
        watcher.others_wielded() == [spawn_item(OTHER_LIGHT)]
    });
    watcher.frames_until(Duration::from_millis(5), FRAMES_WITHIN, |watcher| {
        light_of_the_carrier(watcher).is_some_and(|slot| slot.level == other)
    });

    the_flashlight_wielded_is_seen_by_every_client(watcher, carrier);

    assert_eq!(spawn_item(EMPTY), 0, "the test set's kit has its last slot empty");
    assert_eq!(carrier.player().wielded, 0, "an empty slot empties the hand");
    choose_hand(carrier, 0);
    assert_eq!(carrier.player().wielded, spawn_wielded(), "and the first slot fills it again");
}

/// The test set's spawn kit's slot that holds the flashlight, a cone light.
const FLASHLIGHT: u8 = 2;

/// Every client that holds the world, the carrier's own included, is told the flashlight a player wields as a
/// beam from its eye along its look, with the box the walk reads, and told of none while the hand holds a point
/// light or nothing (D-ZS43UVPNS5JBWJAV). A phase of `every_client_sees_a_change_of_hand`,
/// which holds the two clients: the carrier wields a point light when it begins.
fn the_flashlight_wielded_is_seen_by_every_client(watcher: &mut ScriptedClient, carrier: &mut ScriptedClient) {
    let ids = [watcher.view().player_actor, carrier.view().player_actor];
    for client in [&mut *watcher, &mut *carrier] {
        assert_eq!(client.beams().live, 0, "a point light is no beam");
    }

    choose_hand(carrier, FLASHLIGHT);
    carrier.pump_until("the carrier to stand", |view| {
        view.player.grounded == 1 && view.player.velocity.iter().all(|speed| speed.abs() < f32::EPSILON)
    });
    let light = shared().items().wielded_light(spawn_item(FLASHLIGHT)).expect("the flashlight gives light");
    let LightShape::Cone(cone) = light.shape else { panic!("the flashlight is a cone light") };
    let eyes = carrier.player().position.moved([0.0, support::player_habitus().eye_height, 0.0]).expect("in the world");
    let expected = Beam::new(cone, light.level, &eyes, carrier.player().yaw, 0);
    let [eye_x, eye_y, eye_z] = eye_voxel(&carrier.player().position);

    for (name, client) in [("the watcher", &mut *watcher), ("the carrier", &mut *carrier)] {
        let mut beams = client.beams();
        client.frames_until(Duration::from_millis(5), FRAMES_WITHIN, |client| {
            beams = client.beams();
            beams.live.is_power_of_two() && beams.beams[beams.live.trailing_zeros() as usize].actor == ids[1]
        });
        let at = beams.live.trailing_zeros() as usize;
        let beam = beams.beams[at];
        assert_eq!(beam.actor, ids[1], "{name} is told the carrier's beam, and no other");
        assert_eq!(beam.level, u32::from(light.level), "{name}");
        assert_eq!(beam.colour, light.colour.map(|channel| f32::from(channel) / 255.0), "{name}");
        assert_eq!((beam.cos_half_angle, beam.range), (expected.cos_half_angle, expected.range), "{name}");
        #[allow(clippy::cast_possible_truncation)] // a voxel of the beam's chunk
        let eye = [0, 1, 2].map(|axis| beam.frame[axis] * 16 + beam.eye[axis].floor() as i32);
        assert_eq!(eye, [eye_x, eye_y, eye_z], "{name}: from the carrier's eye");
        assert!(
            beam.look.iter().zip(expected.look).all(|(got, want)| (got - want).abs() < 1e-3),
            "{name}: along its look"
        );
        let origin = beam_box_origin(VoxelPos::new(eye_x, eye_y, eye_z));
        assert_eq!(beam.origin, [origin.x, origin.y, origin.z], "{name}: the box is centred on the eye's voxel");
        assert!(!beam.words.is_null(), "{name} holds the box the walk reads");
    }

    // Put away, an empty hand in its place, it is withdrawn from every client at once.
    choose_hand(carrier, EMPTY);
    for client in [watcher, carrier] {
        client.frames_until(Duration::from_millis(5), FRAMES_WITHIN, |client| client.beams().live == 0);
    }
}

/// A watcher, which draws the others, and a carrier, a new player the watcher watches, both in `server`'s
/// world, and the carrier told what it wields.
fn watcher_and_carrier(server: &Server) -> (ScriptedClient, ScriptedClient) {
    let mut watcher = ScriptedClient::start(None);
    watcher.enter(server.local_addr());
    watcher.load_actors();
    watcher.begin_world(&WATCHER);
    let mut carrier = ScriptedClient::start_as(&Player::new(), None);
    carrier.enter(server.local_addr());
    // The told set lives in the session's block: a client that is asked what the server told holds one.
    carrier.load_actors();
    carrier.begin_world(&WATCHER);
    carrier.pump_until("the server to tell the player's actor", |view| view.player.tick > 0);
    assert_eq!(carrier.player().wielded, spawn_wielded(), "the server tells the player what it wields");
    (watcher, carrier)
}

/// A second client draws the first player's figure wielding the item it was spawned with, from the server's
/// actors frames, as the first player's own view says it (night task 2); and its light slots hold that item's
/// light around the first player's eye, and its own around its own, as the C client reads them, and each
/// figure is drawn by the light its own body stands in (task 3). Then the hand, the hostile hand and the night
/// hunt, on the same server, whose sky stays dark (`nightlong_day`): none reads the clock, and the hunt has no
/// dusk before it or dawn after it. The dusk is watched on the live day of
/// `a_watchers_frames_allocate_nothing_while_a_carrier_walks_across_a_load_and_a_release`.
#[test]
#[ignore = "see ope_0401"]
fn every_client_sees_the_glowstick_wielded_and_night_hunt() {
    support::choose_content("test-nightfall");
    let server = support::start_server_under(TICK_HZ, nightlong_day());
    let (mut watcher, mut carrier) = watcher_and_carrier(&server);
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
    let reach = i32::try_from(MORK_CARRIED_GRID_SIDE / 2).expect("a few voxels");
    let corner = eye_voxel(&carrier.player().position).map(|at| at - reach);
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
        let [x, y, z] = slot.corner;
        let source = VoxelPos::new(x + reach, y + reach, z + reach);
        let at_source = carried_level(&bytes, VoxelPos::new(x, y, z), source);
        assert_eq!(u32::from(at_source), slot.level, "full at its source, the grid's centre");
        // A packed byte is two voxels' levels, a pooled one is one whole.
        let (packed, pooled) = bytes.split_at(MORK_POOLED_OFFSET_1 as usize);
        assert!(
            packed.iter().all(|&byte| u32::from((byte & 15).max(byte >> 4)) <= slot.level),
            "no voxel brighter than the source"
        );
        assert!(pooled.iter().all(|&byte| u32::from(byte) <= slot.level), "no pooled cell brighter than the source");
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

    // The lamp goes, so that the hunt's lit voxels are its own.
    server.edit(lamp, AIR).expect("lamp removal allowed");

    // The hand-change, flashlight-beam and hostile-hand checks read neither the sky nor the clock.
    carrier.end_world();
    choose_hand(&mut carrier, 0);
    carrier.load_actors();
    carrier.begin_world(&WATCHER);
    every_client_sees_a_change_of_hand(&mut watcher, &mut carrier);
    carrier.end_world();
    a_hand_past_the_kit_ends_the_session_with_the_detail_in_the_log(&server);

    // The hunt, with both players back in the world and the carrier standing.
    carrier.load_actors();
    carrier.begin_world(&WATCHER);
    carrier.pump_until("the carrier to stand", |view| {
        view.player.grounded == 1 && view.player.velocity.iter().all(|speed| speed.abs() < f32::EPSILON)
    });
    run_night_hunt_phases(&server, &mut watcher, &mut carrier);
    server.stop();
}

/// Yaw pointing due east (+X) and due west (-X) in wire units.
const YAW_EAST: u16 = 16_384;
const YAW_WEST: u16 = 49_152;

/// The test set's day with every phase its night, so that the sky is dark at every tick: the hunt needs a
/// dark sky for as long as it takes, which the live night only gives for a stretch of wall time. The glowstick,
/// hand and hunt scenario runs its server under it.
fn nightlong_day() -> Day {
    let day = day();
    let night = *day.phases().iter().min_by_key(|phase| phase.sky_level).expect("the day has phases");
    let phases = [Phase { at_ms: 0, ..night }, Phase { at_ms: MS_PER_DAY / 2, ..night }];
    let nightlong = Day::new(day.game_time_factor(), day.start_ms(), &phases);
    let seen_from = shared().actors().seen_from_level;
    let start = u64::from(nightlong.start_ms());
    for tick in [0, 1, cycle_ticks(), 100 * cycle_ticks()] {
        let level = nightlong.sky_at(start, TICK_HZ, tick).sim_levels().level;
        assert!(
            level < seen_from,
            "the sky at tick {tick} is dark to the hunter: level {level}, seen from {seen_from}"
        );
    }
    nightlong
}

fn actor_handle(server: &Server, client: &mut ScriptedClient, id: u16) -> ActorHandle {
    let (_, wire) = wait_for("actor in frame", || client.told_actor(id), Option::is_some).expect("found");
    server.occupant(wire.id, wire.incarnation).expect("the actor the frame tells is in the world")
}

fn wait_perception(
    server: &Server,
    hunter: ActorHandle,
    target: ActorHandle,
    after_tick: u64,
    what: &str,
    pred: impl Fn(PerceptionState) -> bool,
) -> (u64, PerceptionState) {
    let looked = |state| match state {
        PerceptionState::Evaluated { look, .. } => Some(look),
        _ => None,
    };
    let reply = wait_for(
        what,
        || server.perception(hunter, target),
        |r| looked(r.state).is_some_and(|look| look > after_tick) && pred(r.state),
    );
    (looked(reply.state).expect("an evaluated look was waited for"), reply.state)
}

fn walk_until(
    client: &mut ScriptedClient,
    other: &mut ScriptedClient,
    yaw: u16,
    what: &str,
    reached: impl Fn(&MorkPosition) -> bool,
) -> u64 {
    let input = MoveInput { yaw, forward: 127, ..MoveInput::default() };
    let stop = MoveInput { yaw, forward: 0, ..MoveInput::default() };
    wait_for(
        what,
        || {
            client.walk_once_a_tick(input);
            let _ = other.view();
            client.player().position
        },
        |pos| reached(pos),
    );
    let seq = client.walk(stop);
    client.pump_until("walker to stop", |v| {
        v.player.applied_seq >= seq && v.player.velocity.iter().all(|s| s.abs() < 1e-3)
    });
    client.player().tick
}

/// Waits until `client` holds an actors frame at or after `min_tick` containing `id`, and returns
/// `(frame_tick, position)`.
fn fresh_actor_pos(
    client: &mut ScriptedClient,
    other: &mut ScriptedClient,
    id: u16,
    min_tick: u64,
    what: &str,
) -> (u64, mork_core::actors::position::MorkPosition) {
    let (tick, wire) = fresh_actor(client, other, id, min_tick, what);
    (tick, wire.state.position)
}

/// Waits until `client` holds an actors frame at or after `min_tick` containing `id`, and returns
/// `(frame_tick, the actor as told)`.
fn fresh_actor(
    client: &mut ScriptedClient,
    other: &mut ScriptedClient,
    id: u16,
    min_tick: u64,
    what: &str,
) -> (u64, ActorWire) {
    wait_for(
        what,
        || {
            let _ = other.view();
            client.told_actor(id).filter(|&(tick, _)| tick >= min_tick)
        },
        Option::is_some,
    )
    .expect("actor in fresh frame")
}

/// The looks at one target that a hold has sampled: those made after the tick it started at, each once.
#[derive(Clone, Copy)]
struct HeldLooks {
    count: u64,
    last: u64,
}

impl HeldLooks {
    fn after(start_tick: u64) -> Self {
        Self { count: 0, last: start_tick }
    }

    /// Takes the verdict of the look of `look`, which may be one sampled before.
    fn take(&mut self, look: u64) {
        if look > self.last {
            (self.count, self.last) = (self.count + 1, look);
        }
    }
}

#[test]
fn a_hold_counts_each_look_made_in_it_once_and_none_from_before() {
    let mut held = HeldLooks::after(100);
    for look in [96, 100, 104, 104, 108, 112, 116] {
        held.take(look);
    }
    assert_eq!(held.count, 4);
}

type VerdictCheck<'a> = (ActorHandle, &'a str, fn(PerceptionState) -> bool);

/// Holds a dark interval of `WATCHED_TICKS` starting at completed tick `start_tick`: samples
/// the perception verdicts of five looks or more at each target across the entire hold (requiring every checked
/// target to stay evaluated and available), and checks hunter stillness on tick-qualified actors
/// frames taken after `start_tick` and at or after `start_tick + WATCHED_TICKS`.
fn hold_dark_interval(
    server: &Server,
    primary: &mut ScriptedClient,
    other: &mut ScriptedClient,
    hunter: ActorHandle,
    start_tick: u64,
    checks: &[VerdictCheck<'_>],
    phase: &str,
) {
    let end_tick = start_tick + WATCHED_TICKS;
    let hunt_before = server.stats().hunt;
    let (t_start_frame, start_wire) =
        fresh_actor(primary, other, hunter.id, start_tick, &format!("{phase}: hunter start frame"));
    let h_start = start_wire.state.position;
    assert!(!start_wire.chasing, "{phase}: hunter told chasing with nothing seen");

    let mut last_tick = start_tick;
    // The looks sampled of each of `checks`.
    let mut looks = vec![HeldLooks::after(start_tick); checks.len()];
    let mut guard = mork_test_support::wall::HangGuard::start();
    while last_tick < end_tick {
        let _ = primary.view();
        let _ = other.view();
        let mut pass_max = last_tick;
        for (&(target, label, predicate), held) in checks.iter().zip(&mut looks) {
            let reply = server.perception(hunter, target);
            assert!(
                reply.tick >= start_tick,
                "{phase}: {label} perception tick {} predates start_tick {start_tick}",
                reply.tick
            );
            assert!(predicate(reply.state), "{phase}: {label} broke hold at tick {}: {:?}", reply.tick, reply.state);
            pass_max = pass_max.max(reply.tick);
            if let PerceptionState::Evaluated { look, .. } = reply.state {
                held.take(look);
            }
        }
        last_tick = pass_max;
        guard.saw((last_tick.saturating_sub(start_tick), WATCHED_TICKS));
        guard.check(format_args!("{phase}: {WATCHED_TICKS}-tick dark hold"));
    }
    for (&(_, label, _), held) in checks.iter().zip(&looks) {
        let count = held.count;
        assert!(count >= 5, "{phase}: expected five looks or more at {label} across the hold, got {count}");
    }
    let hunt_diff = server.stats().hunt.since(hunt_before);
    assert!(hunt_diff.hunt_ticks > 0, "{phase}: hunter did not tick during hold");

    let (t_end_frame, end_wire) =
        fresh_actor(primary, other, hunter.id, end_tick, &format!("{phase}: hunter end frame"));
    let h_end = end_wire.state.position;
    assert!(!end_wire.chasing, "{phase}: hunter told chasing with nothing seen");
    assert!(
        t_end_frame >= end_tick && t_end_frame > t_start_frame,
        "{phase}: stale end frame ({t_end_frame} vs start {t_start_frame}, end {end_tick})"
    );
    let moved = h_start.to(&h_end);
    assert!(moved[0].hypot(moved[2]) < 0.05, "{phase}: hunter moved during dark hold: {moved:?}");
}

fn assert_perception_available(server: &Server, unavail_before: u64, phase: &str) {
    let stats = server.stats();
    assert_eq!(
        stats.perception_unavailable, unavail_before,
        "{phase}: perception_unavailable grew ({unavail_before} -> {})",
        stats.perception_unavailable
    );
}

#[allow(clippy::too_many_lines)] // five sequential night-hunt phases sharing one server and two players
fn run_night_hunt_phases(server: &Server, b: &mut ScriptedClient, a: &mut ScriptedClient) {
    // Lay a level stone walkway at A's ground height with headroom cleared above it so B, the hunter and A
    // stand at one elevation with clear sightlines and no ledges.
    let [base_x, floor_y, base_z] = a.player().position.voxel();
    let walkway: Vec<VoxelPos> = ((base_x - 22)..=(base_x + 26))
        .flat_map(|x| ((base_z - 1)..=(base_z + 1)).map(move |z| VoxelPos::new(x, floor_y - 1, z)))
        .collect();
    let headroom: Vec<VoxelPos> = ((base_x - 22)..=(base_x + 26))
        .flat_map(|x| {
            ((base_z - 1)..=(base_z + 1))
                .flat_map(move |z| (floor_y..=(floor_y + 3)).map(move |y| VoxelPos::new(x, y, z)))
        })
        .collect();
    let a_origin = a.player().position;
    support::fill(server, &walkway, support::rock());
    support::fill(server, &headroom, AIR);
    // Position B and A on the walkway.
    let seq = b.choose_hand(EMPTY);
    b.pump_until("B's hand to empty", |v| v.player.applied_seq >= seq);
    let walk_east = MoveInput { yaw: YAW_EAST, forward: 127, ..MoveInput::default() };
    let stop = MoveInput { yaw: YAW_EAST, forward: 0, ..MoveInput::default() };
    wait_for(
        "setup: B walks onto walkway",
        || {
            b.walk_once_a_tick(walk_east);
            let _ = a.view();
            b.player().position
        },
        |pos| a_origin.to(pos)[0] >= -5.0,
    );
    let seq = b.walk(stop);
    b.pump_until("B to stop", |v| v.player.applied_seq >= seq && v.player.velocity.iter().all(|s| s.abs() < 1e-3));
    wait_for(
        "setup: A walks east out of sight",
        || {
            a.walk_once_a_tick(walk_east);
            let _ = b.view();
            a.player().position
        },
        |pos| a_origin.to(pos)[0] >= 11.0,
    );
    let seq = a.walk(stop);
    wait_for(
        "A to stop",
        || {
            let _ = b.view();
            let v = a.view();
            v.player.applied_seq >= seq && v.player.velocity.iter().all(|s| s.abs() < 1e-3)
        },
        |&stopped| stopped,
    );
    let setup_barrier = server.perception(ActorHandle::NONE, ActorHandle::NONE).tick;

    let b_id = u16::try_from(b.view().player_actor).expect("id");
    let a_id = u16::try_from(a.view().player_actor).expect("id");
    let b_handle = actor_handle(server, b, b_id);
    let a_handle = actor_handle(server, a, a_id);
    let unavail_before = server.stats().perception_unavailable;

    let hunter_kind = shared().actors().kind_number("mork.test:hunter").expect("hunter kind");
    let arrive_m = shared().actors().hunt_table().of(hunter_kind).expect("hunter hunts").arrive_m;
    let hunter = server.spawn_mob(hunter_kind, base_x - 4, base_z, 0.0).expect("hunter spawns").handle;
    let hunter_pos0 = wait_for("hunter in actors frame", || b.told_actor(hunter.id), Option::is_some)
        .expect("hunter")
        .1
        .state
        .position;

    let ranges = shared().actors().sight_ranges("mork.test:hunter").expect("hunter sight");
    let candle_level = shared().items().wielded_light(spawn_item(OTHER_LIGHT)).expect("candle").level;
    let glowstick_level = shared().items().wielded_light(spawn_wielded()).expect("glowstick").level;
    let target_a_dist = f32::midpoint(ranges.range_m(candle_level), ranges.range_m(glowstick_level));
    let give_up_ticks = u64::from(TICK_HZ) * 2;
    let barrier = b.player().tick.max(setup_barrier);

    // Phase 1: dark only — B empty-handed within full range, A far away (> 12 m).
    let b_dark: fn(PerceptionState) -> bool =
        |s| matches!(s, PerceptionState::Evaluated { verdict: Verdict::Dark, lit_voxels: 0, .. });
    let a_out: fn(PerceptionState) -> bool =
        |s| matches!(s, PerceptionState::Evaluated { verdict: Verdict::OutOfSight, lit_voxels: 0, .. });
    let (t0, _) = wait_perception(server, hunter, b_handle, barrier, "phase 1: B dark", b_dark);
    let (t0_a, _) = wait_perception(server, hunter, a_handle, barrier, "phase 1: A out of sight", a_out);
    hold_dark_interval(
        server,
        b,
        a,
        hunter,
        t0.max(t0_a),
        &[(b_handle, "B", b_dark), (a_handle, "A", a_out)],
        "phase 1 (dark only)",
    );
    assert_perception_available(server, unavail_before, "phase 1 (dark only)");

    // Phase 2: too far for a candle — A wields candle and walks to midpoint between candle and glowstick ranges.
    choose_hand(a, OTHER_LIGHT);
    let barrier = walk_until(a, b, YAW_WEST, "phase 2: A walks to candle-dark distance", |pos| {
        hunter_pos0.to(pos)[0] <= target_a_dist
    });
    let a_candle_dark: fn(PerceptionState) -> bool =
        |s| matches!(s, PerceptionState::Evaluated { verdict: Verdict::Dark, lit_voxels, .. } if lit_voxels > 0);
    let (t0_a, _) = wait_perception(server, hunter, a_handle, barrier, "phase 2: A too far for candle", a_candle_dark);
    let (t0_b, _) = wait_perception(server, hunter, b_handle, barrier, "phase 2: B still dark", b_dark);
    hold_dark_interval(
        server,
        a,
        b,
        hunter,
        t0_a.max(t0_b),
        &[(a_handle, "A (candle)", a_candle_dark), (b_handle, "B", b_dark)],
        "phase 2 (too far for candle)",
    );
    assert_perception_available(server, unavail_before, "phase 2 (too far for candle)");

    // Phase 3: a brighter light — A takes up glowstick; hunter chases A, never toward B.
    choose_hand(a, 0);
    let barrier = a.player().tick;
    let (phase3_seen_tick, _) = wait_perception(
        server,
        hunter,
        a_handle,
        barrier,
        "phase 3: A seen with glowstick",
        |s| matches!(s, PerceptionState::Evaluated { verdict: Verdict::Seen, lit_voxels, .. } if lit_voxels > 0),
    );
    let (_, h_start) = fresh_actor_pos(a, b, hunter.id, phase3_seen_tick, "phase 3: hunter start frame");
    let chasing_a = wait_for(
        "phase 3: hunter chases A",
        || {
            let _ = b.view();
            a.told_actor(hunter.id).filter(|&(t, _)| t > phase3_seen_tick).map(|(_, w)| w)
        },
        |opt| {
            opt.is_some_and(|wire| {
                let dx = h_start.to(&wire.state.position)[0];
                assert!(dx >= -0.1, "phase 3: hunter moved toward B instead of A (dx={dx})");
                dx >= 2.0
            })
        },
    )
    .expect("hunter chased A");
    assert!(chasing_a.chasing, "phase 3: the hunter that walked to A is told chasing");
    assert_perception_available(server, unavail_before, "phase 3 (brighter light)");

    // Phase 4: swap — A empties hand, B takes up glowstick; hunter turns toward B.
    choose_hand(a, EMPTY);
    choose_hand(b, 0);
    let barrier = a.player().tick.max(b.player().tick);
    wait_perception(server, hunter, a_handle, barrier, "phase 4: A dark", |s| {
        matches!(s, PerceptionState::Evaluated { verdict: Verdict::Dark, lit_voxels: 0, .. })
    });
    let (t_b_seen, _) = wait_perception(
        server,
        hunter,
        b_handle,
        barrier,
        "phase 4: B seen",
        |s| matches!(s, PerceptionState::Evaluated { verdict: Verdict::Seen, lit_voxels, .. } if lit_voxels > 0),
    );
    let (_, h_swap) = fresh_actor_pos(b, a, hunter.id, t_b_seen, "phase 4: hunter at swap");
    let b_pos = b.player().position;
    let (_, approached) = wait_for(
        "phase 4: hunter turns toward B and closes within give_up reach",
        || {
            let _ = a.view();
            b.told_actor(hunter.id).filter(|&(t, _)| t > t_b_seen)
        },
        |opt| {
            opt.is_some_and(|(_, wire)| {
                let walked_west = h_swap.to(&wire.state.position)[0] <= -1.0;
                let dist_to_b = b_pos.to(&wire.state.position);
                walked_west && dist_to_b[0].hypot(dist_to_b[2]) <= 2.8
            })
        },
    )
    .expect("hunter approached B");
    assert!(approached.chasing, "phase 4: the hunter that turned to B is told chasing");
    assert_perception_available(server, unavail_before, "phase 4 (swap)");

    // Phase 5: lost before contact — B empties hand, the dark is told, and the hunter, told chasing, walks to
    // B's last_seen, arrives within tolerance, stands still there, and forgets without following B. How far
    // it walks after the loss is no live check, as how near it is when the dark comes is the host's speed: the
    // walk from a separated loss to the last seen place is `pursuit`'s fixture's.
    let b_last_seen = b.player().position;
    choose_hand(b, EMPTY);
    let dark_tick = b.player().tick;
    // B has gone dark but the hunter has not given up: it is still told chasing, on its way to where B was.
    let (t_dark, _) = wait_perception(server, hunter, b_handle, dark_tick, "phase 5: B gone dark", |s| {
        matches!(s, PerceptionState::Evaluated { verdict: Verdict::Dark | Verdict::OutOfSight, lit_voxels: 0, .. })
    });
    let (_, holding) = fresh_actor(b, a, hunter.id, t_dark, "phase 5: hunter frame after B went dark");
    assert!(holding.chasing, "phase 5: a hunter that has lost sight but not given up is told chasing");
    let barrier = walk_until(b, a, YAW_WEST, "phase 5: B walks away in the dark", |pos| b_last_seen.to(pos)[0] <= -5.0);
    let (t_lost, _) = wait_perception(server, hunter, b_handle, barrier, "phase 5: B dark/out of sight", |s| {
        matches!(s, PerceptionState::Evaluated { verdict: Verdict::Dark | Verdict::OutOfSight, lit_voxels: 0, .. })
    });
    // Wait for a fresh actors frame showing arrival within the kind's `arrive_m` of b_last_seen.
    let (t_arrived, h_arrived) = wait_for(
        "phase 5: hunter arrives at last_seen",
        || {
            let _ = a.view();
            b.told_actor(hunter.id).filter(|&(t, _)| t >= t_lost).map(|(t, w)| (t, w.state.position))
        },
        |opt| {
            opt.is_some_and(|(_, pos)| {
                let d = pos.to(&b_last_seen);
                d[0].hypot(d[2]) <= arrive_m
            })
        },
    )
    .expect("hunter arrived at last_seen");
    // Stand still at last_seen through give_up_s and for 30 ticks beyond it, judged on fresh frames.
    // It gives up counting from the first look that failed.
    let after_give_up = (t_dark + give_up_ticks + 15).max(t_arrived + 1);
    let (t_given_up, given_up) = fresh_actor(b, a, hunter.id, after_give_up, "phase 5: hunter frame after give_up");
    assert!(!given_up.chasing, "phase 5: a hunter that has given up is told chasing no more");
    let h_given_up = given_up.state.position;
    let drift_to_give_up = h_arrived.to(&h_given_up);
    assert!(
        drift_to_give_up[0].hypot(drift_to_give_up[2]) < 0.05,
        "phase 5: hunter drifted after arriving at last_seen: {drift_to_give_up:?}"
    );
    let (t_settled, h_settled) =
        fresh_actor_pos(b, a, hunter.id, t_given_up + 30, "phase 5: hunter frame 30 ticks after give_up");
    assert!(t_settled >= t_given_up + 30);
    let drift = h_given_up.to(&h_settled);
    assert!(drift[0].hypot(drift[2]) < 0.05, "phase 5: hunter still moving after give_up: {drift:?}");
    let dist_from_last_seen = b_last_seen.to(&h_settled);
    assert!(
        dist_from_last_seen[0].hypot(dist_from_last_seen[2]) <= arrive_m,
        "phase 5: hunter did not stand within {arrive_m} m of last_seen (offset={dist_from_last_seen:?})"
    );
    let b_now = b.player().position;
    let dist_from_b = b_now.to(&h_settled);
    assert!(
        dist_from_b[0].hypot(dist_from_b[2]) >= 4.0,
        "phase 5: hunter followed B into the dark (dist={dist_from_b:?})"
    );
    assert_perception_available(server, unavail_before, "phase 5 (lost before contact)");

    server.despawn_mob(hunter).expect("despawn hunter");
    b.frames_until(Duration::from_millis(5), FRAMES_WITHIN, |b| b.told_actor(hunter.id).is_none());
}

/// The legs the carrier walks, each to the next eye voxel and back the other way, which keeps it within a few
/// metres of where it stood.
const WALKS: u64 = 4;
/// The most frames of 5 ms a step of the scenario waits for, ten seconds.
const FRAMES_WITHIN: u32 = 2000;

/// The frames of a watcher, on the thread that calls them, allocate nothing (D-PSG42SGCEEZ762OS) while
/// a carrier walks to and fro and the workers relight its grid as it goes, while a chunk in its box is
/// loaded and let go, and across the session's release: a pump, the actors' frame, and the slots read
/// and taken, as the C client calls them each frame (night task 3). The carrier's own pumps, on the
/// same thread, are not counted. What the jobs do on the workers is `world::light`'s test of the box. The
/// watcher and the carrier live on the test set's own day, so the dusk is watched here too, before the first
/// counted frame (`night_falls_on_the_servers_clock`); each publication counts when the watcher holds the
/// carrier's light around the voxel the carrier has been seen to move to.
#[test]
#[ignore = "see ope_0401"]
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

    // The live dusk, which the watcher on this server's own day sees whole, before any frame is counted: the
    // allocation baseline is taken after it, with the carrier standing.
    night_falls_on_the_servers_clock(&mut watcher);

    let carrier_id = carrier.view().player_actor;
    let mut allocations = 0;
    let mut frame = |watcher: &mut ScriptedClient| {
        let before = thread_allocations();
        let slots = watcher.light_frame();
        allocations += thread_allocations() - before;
        std::thread::sleep(Duration::from_millis(5)); // wall: pace
        slots
    };
    let held_at = |slots: &MorkLightSlots, corner| holds_light_at(slots, carrier_id, corner);
    let mut corner = light_corner_at_rest(&mut carrier);
    let mut count = 0;
    let first = loop {
        assert!(count < FRAMES_WITHIN, "the watcher never held the standing carrier's light around {corner:?}");
        count += 1;
        let slots = frame(&mut watcher);
        if held_at(&slots, corner) {
            break slots.sequence;
        }
    };
    let mut published = first;
    for walk in 0..WALKS {
        let forward = if walk % 2 == 0 { 127 } else { -127 };
        // The leg runs until the carrier's eye is in another voxel, whatever the host's pace.
        for count in 0.. {
            assert!(count < FRAMES_WITHIN, "the carrier's walk {walk} took too long to leave its eye's voxel");
            carrier.walk_once_a_tick(MoveInput { forward, ..MoveInput::default() });
            frame(&mut watcher);
            carrier.view();
            if light_corner_at_rest(&mut carrier) != corner {
                break;
            }
        }
        let stopped = carrier.walk(MoveInput::default());
        for count in 0.. {
            assert!(count < FRAMES_WITHIN, "the carrier's walk {walk} did not come to rest");
            let view = carrier.view();
            if view.player.applied_seq >= stopped && view.player.velocity.iter().all(|speed| speed.abs() < 1e-3) {
                break;
            }
            frame(&mut watcher);
        }
        // The carrier moved, to another eye voxel, and the watcher is published the light around it anew.
        let moved = light_corner_at_rest(&mut carrier);
        assert_ne!(moved, corner, "the carrier's walk {walk} left its eye's voxel");
        corner = moved;
        for count in 0.. {
            assert!(
                count < FRAMES_WITHIN,
                "the watcher never held the carrier's light around {corner:?} after walk {walk}"
            );
            let slots = frame(&mut watcher);
            if held_at(&slots, corner) {
                assert!(slots.sequence > published, "the light around {corner:?} was published anew: {published}");
                published = slots.sequence;
                break;
            }
        }
    }
    let walked = published;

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
    println!("a watcher's frames: {walked} publications after {first},{allocations} allocations");
    assert_eq!(allocations, 0, "the watcher's frames allocated");
    // The control: one allocation here is counted as one.
    let before = thread_allocations();
    std::hint::black_box(Box::new(0u64));
    assert_eq!(thread_allocations() - before, 1, "the counting allocator counts this thread's allocations");
    server.stop();
}

/// The world voxel of the lowest corner of the light grid published around a standing `carrier`: its eye's voxel
/// less the grid's reach.
fn light_corner_at_rest(carrier: &mut ScriptedClient) -> [i32; 3] {
    let reach = i32::try_from(MORK_CARRIED_GRID_SIDE / 2).expect("a few voxels");
    eye_voxel(&carrier.player().position).map(|at| at - reach)
}

/// Whether `slots` hold a live light of `actor` whose grid's lowest corner is `corner`.
fn holds_light_at(slots: &MorkLightSlots, actor: u32, corner: [i32; 3]) -> bool {
    let live = |at: &usize| slots.live & 1 << at != 0;
    (0..slots.slots.len()).filter(live).any(|at| slots.slots[at].actor == actor && slots.slots[at].corner == corner)
}

/// The voxel the eye of a player standing at `feet` is in.
fn eye_voxel(feet: &MorkPosition) -> [i32; 3] {
    feet.moved([0.0, support::player_habitus().eye_height, 0.0]).expect("inside the world").voxel()
}
