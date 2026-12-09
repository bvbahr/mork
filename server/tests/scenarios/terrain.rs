//! A chunk is drawn when its neighbours are refused after it arrives, as it would be had they
//! arrived. How soon an edit is drawn is a world scenario (`server/tests/world.rs`, `drawn`), since
//! its bound in frames is held where the world scenarios are measured.

use std::time::Duration;

use crate::support::{ScriptedClient, start_server_with};
use mork_core::net::LinkConditions;
use mork_core::session::MorkSessionSpec;
use mork_core::world::ChunkPos;

const TICK_HZ: u32 = 30;
/// The chunk at the surface where the content's visit starts, and every chunk around it.
const CENTRE: ChunkPos = ChunkPos::new(0, 0, 0);
const RADIUS: i32 = 1;
const SPEC: MorkSessionSpec =
    MorkSessionSpec { resident_chunks: 27, spare_slots: 8, actors: 0, columns: 25, mesh_pages: 1024 };
/// A frame of the client at 60 Hz: one pump each.
const FRAME: Duration = Duration::from_micros(16_667);
/// Frames before the first meshes are counted as stuck.
const SETTLE_FRAMES: u32 = 600;

fn held_volume() -> impl Iterator<Item = ChunkPos> {
    let span = -RADIUS..=RADIUS;
    span.clone().flat_map(move |dx| {
        let span = span.clone();
        span.clone()
            .flat_map(move |dy| span.clone().map(move |dz| ChunkPos::new(CENTRE.x + dx, CENTRE.y + dy, CENTRE.z + dz)))
    })
}

/// The latency the client's wants for the neighbours take to the server, which holds their refusals
/// back until the centre has arrived and waits for them.
const WANT_LATENCY: Duration = Duration::from_millis(100);

#[test]
fn a_chunk_whose_neighbours_are_refused_is_meshed_without_them() {
    // A view distance of no metres follows one chunk and the ring kept around it: nine chunks, as
    // many as the centre's layer of the held volume, so as many wants as lie off it are refused.
    let server = start_server_with(TICK_HZ, None, |mut content| {
        (content.world.view_distance.horizontal_m, content.world.view_distance.vertical_m) = (0, 0);
        content
    });
    let link = LinkConditions::new(WANT_LATENCY, 0.0, 1).expect("a valid link");
    let mut client = ScriptedClient::start(Some(link));
    client.enter(server.local_addr());
    client.begin_world(&SPEC);
    client.want(CENTRE);
    client.view();
    // The centre's answer is on its way back before the neighbours are asked for, so it is held and
    // waits for them before their refusals arrive.
    std::thread::sleep(2 * WANT_LATENCY);
    for pos in held_volume().filter(|pos| *pos != CENTRE) {
        client.want(pos);
    }
    client.frames_until(FRAME, SETTLE_FRAMES, |client| client.mesh_version(CENTRE).is_some());
    let off_the_layer = held_volume().filter(|pos| pos.y != CENTRE.y).count();
    assert_eq!(
        client.view().world.wants_refused as usize,
        off_the_layer,
        "the wants past the nine followed, as many as lie off the layer, were refused"
    );
}
