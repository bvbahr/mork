//! A chunk is drawn when its neighbours are refused after it arrives, as it would be had they
//! arrived. How soon an edit is drawn is the world scenario's figure `viewer.edit_drawn.frames`
//! (`server/tests/support/world.rs`, `Viewer::edit_drawn`), since its bound in frames is judged
//! where the measured scenarios run.

use std::time::Duration;

use crate::support::{ScriptedClient, start_server_with, wait_for};
use mork_core::session::MorkSessionSpec;
use mork_core::world::ChunkPos;
use mork_core::world::light::NEIGHBOUR_COLUMNS;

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

#[test]
fn a_chunk_whose_neighbours_are_refused_is_meshed_without_them() {
    // A view distance of no metres follows one chunk and the ring kept around it: nine chunks, as
    // many as the centre's layer of the held volume, so as many wants as lie off it are refused.
    let server = start_server_with(TICK_HZ, None, |mut content| {
        (content.world.view_distance.horizontal_m, content.world.view_distance.vertical_m) = (0, 0);
        content
    });
    let mut client = ScriptedClient::start(None);
    client.enter(server.local_addr());
    client.begin_world(&SPEC);
    client.want(CENTRE);
    client.view();
    // The server has sent the centre and its columns, every answer it owes, before the neighbours
    // are asked for, and the client takes them at its next pump with the neighbours wanted: so the
    // centre is held and waits for them, and their refusals come after it on the same stream.
    wait_for(
        "the centre's answers to be sent",
        || server.stats().chunks_served,
        |&served| served == 1 + NEIGHBOUR_COLUMNS as u64,
    );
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
