//! An edit reaches the drawn terrain: the server edits a chunk a client holds and draws, and the
//! client's workers light and mesh it again within a bound of frames, counted from the frame the
//! edit arrives on, so the link's latency is not in it. And a chunk is drawn when its neighbours are
//! refused after it arrives, as it would be had they arrived.

mod support;

use std::time::Duration;

use mork_core::net::LinkConditions;
use mork_core::session::MorkSessionSpec;
use mork_core::world::block::LAMP;
use mork_core::world::{ChunkPos, VoxelPos};
use support::{ScriptedClient, start_server, start_server_with};

const TICK_HZ: u32 = 30;
/// The chunk at the surface where the shipped content's visit starts, and every chunk around it.
const CENTRE: ChunkPos = ChunkPos::new(0, 0, 0);
const RADIUS: i32 = 1;
const SPEC: MorkSessionSpec =
    MorkSessionSpec { resident_chunks: 27, spare_slots: 8, actors: 0, columns: 25, mesh_pages: 1024 };
/// A frame of the client at 60 Hz: one pump each.
const FRAME: Duration = Duration::from_micros(16_667);
/// The frames an edit may take to be drawn once it arrives. The pump that applies it lists the
/// chunk and its 26 neighbours, whose light it may change, and the two workers mesh all of them
/// over the next frames; three are taken, and the bound keeps a frame to spare. The core is
/// optimised in every profile, so the bound holds for a test build too.
const REMESH_FRAMES: u32 = 4;
/// Frames before the first meshes are counted as stuck.
const SETTLE_FRAMES: u32 = 600;

fn window() -> impl Iterator<Item = ChunkPos> {
    let span = -RADIUS..=RADIUS;
    span.clone().flat_map(move |dx| {
        let span = span.clone();
        span.clone()
            .flat_map(move |dy| span.clone().map(move |dz| ChunkPos::new(CENTRE.x + dx, CENTRE.y + dy, CENTRE.z + dz)))
    })
}

/// Pumps a frame at a time until `done`, and says how many frames that took.
fn frames_until(client: &mut ScriptedClient, limit: u32, mut done: impl FnMut(&mut ScriptedClient) -> bool) -> u32 {
    for frame in 1..=limit {
        client.view();
        if done(client) {
            return frame;
        }
        std::thread::sleep(FRAME);
    }
    panic!("not done within {limit} frames");
}

#[test]
fn an_edit_is_drawn_within_a_few_frames_of_its_arrival() {
    let server = start_server(TICK_HZ, None);
    let mut client = ScriptedClient::start(None);
    client.connect(server.local_addr());
    client.pump_until("the welcome", |view| view.state == mork_capi::state::MorkConnState::Connected);
    client.begin_world(&SPEC);
    for pos in window() {
        client.want(pos);
    }
    frames_until(&mut client, SETTLE_FRAMES, |client| window().all(|pos| client.mesh_version(pos).is_some()));
    assert!(client.live_pages() > 0, "the surface has faces to draw");

    let at = VoxelPos::new(CENTRE.x * 16 + 5, CENTRE.y * 16 + 5, CENTRE.z * 16 + 5);
    let edit = server.edit(at, LAMP).expect("the edit is allowed").expect("the voxel was not a lamp");
    frames_until(&mut client, SETTLE_FRAMES, |client| {
        client.held(CENTRE).is_some_and(|(state, _)| state.version >= edit.version)
    });
    let frames = frames_until(&mut client, REMESH_FRAMES, |client| {
        client.mesh_version(CENTRE).is_some_and(|version| version >= edit.version)
    });
    println!("the edit was drawn {frames} frames after it arrived; mesh jobs {}", client.mesh_timing());
}

/// The latency the client's wants for the neighbours take to the server, which holds their refusals
/// back until the centre has arrived and waits for them.
const WANT_LATENCY: Duration = Duration::from_millis(100);

#[test]
fn a_chunk_whose_neighbours_are_refused_is_meshed_without_them() {
    // A view of no metres follows one chunk and the ring kept around it, so every want past the
    // centre's layer is refused.
    let server = start_server_with(TICK_HZ, None, |mut content| {
        (content.world.view_horizontal_m, content.world.view_vertical_m) = (0, 0);
        content
    });
    let link = LinkConditions::new(WANT_LATENCY, 0.0, 1).expect("a valid link");
    let mut client = ScriptedClient::start(Some(link));
    client.connect(server.local_addr());
    client.pump_until("the welcome", |view| view.state == mork_capi::state::MorkConnState::Connected);
    client.begin_world(&SPEC);
    client.want(CENTRE);
    client.view();
    // The centre's answer is on its way back before the neighbours are asked for, so it is held and
    // waits for them before their refusals arrive.
    std::thread::sleep(2 * WANT_LATENCY);
    for pos in window().filter(|pos| *pos != CENTRE) {
        client.want(pos);
    }
    frames_until(&mut client, SETTLE_FRAMES, |client| client.mesh_version(CENTRE).is_some());
    let off_the_layer = window().filter(|pos| pos.y != CENTRE.y).count();
    assert_eq!(client.view().world.wants_refused as usize, off_the_layer, "every neighbour off the layer was refused");
}
