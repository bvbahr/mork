//! The skylight has an authority: a roof built above what a client follows darkens the client's
//! terrain below it, though no chunk of the roof is ever sent, and taking the roof away lights it
//! again, as the server's summaries and deltas of the column heights say.

mod support;

use std::time::Duration;

use mork_capi::state::MorkConnState;
use mork_core::net::LinkConditions;
use mork_core::session::MorkSessionSpec;
use mork_core::world::block::{AIR, STONE};
use mork_core::world::sky::UNTOUCHED;
use mork_core::world::{ChunkPos, ColumnPos, VoxelPos};
use mork_server::Server;
use support::{ScriptedClient, start_server};

const TICK_HZ: u32 = 120;
/// The chunks the client follows: three columns a side at the surface, one chunk above and below.
const RADIUS: i32 = 1;
/// The roof's height: in the chunk above the followed ones, so no chunk of it is wanted.
const ROOF_Y: i32 = 36;
/// How far the roof reaches past the followed columns, so that the light that floods in from its
/// edge is spent before it reaches them.
const ROOF_REACH: i32 = 20;
const SPEC: MorkSessionSpec =
    MorkSessionSpec { resident_chunks: 27, spare_slots: 8, actors: 0, columns: 25, mesh_pages: 1024 };
/// Threads that edit at once, so that the roof's voxels share ticks; within the desk's room.
const EDITORS: usize = 16;
const FRAME: Duration = Duration::from_millis(5);
const SETTLE_FRAMES: u32 = 4_000;

fn window() -> impl Iterator<Item = ChunkPos> {
    let span = -RADIUS..=RADIUS;
    span.clone().flat_map(move |x| {
        let span = span.clone();
        span.clone().flat_map(move |y| span.clone().map(move |z| ChunkPos::new(x, y, z)))
    })
}

fn columns() -> impl Iterator<Item = ColumnPos> {
    let span = -RADIUS - 1..=RADIUS + 1;
    span.clone().flat_map(move |x| span.clone().map(move |z| ColumnPos::new(x, z)))
}

/// Sets the roof's layer to `block`, from several threads at once.
fn lay_roof(server: &Server, block: u16) {
    let reach = 16 * RADIUS + 15 + ROOF_REACH;
    let voxels: Vec<VoxelPos> = (-16 * RADIUS - ROOF_REACH..=reach)
        .flat_map(|x| (-16 * RADIUS - ROOF_REACH..=reach).map(move |z| VoxelPos::new(x, ROOF_Y, z)))
        .collect();
    std::thread::scope(|scope| {
        for share in voxels.chunks(voxels.len().div_ceil(EDITORS)) {
            scope.spawn(move || {
                for &at in share {
                    server.edit(at, block).expect("the edit is allowed");
                }
            });
        }
    });
}

fn frames_until(client: &mut ScriptedClient, what: &str, mut done: impl FnMut(&mut ScriptedClient) -> bool) {
    for _ in 0..SETTLE_FRAMES {
        client.view();
        if done(client) {
            return;
        }
        std::thread::sleep(FRAME);
    }
    panic!("gave up waiting for {what}");
}

/// The sky light of what is drawn, once the client agrees with the server on every column
/// and has drawn what it holds.
fn settled_light(client: &mut ScriptedClient, server: &Server, what: &str) -> (u64, usize) {
    frames_until(client, what, |client| {
        columns().all(|column| client.column_state(column) == Some(server.column_state(column)))
            && window().all(|pos| client.mesh_version(pos).is_some())
    });
    // The remeshes the last heights asked for are still on the workers' queue.
    for _ in 0..40 {
        client.view();
        std::thread::sleep(FRAME);
    }
    client.sky_light()
}

fn roof_scenario(link: Option<LinkConditions>) {
    let server = start_server(TICK_HZ, link);
    let mut client = ScriptedClient::start(link);
    client.connect(server.local_addr());
    client.pump_until("the welcome", |view| view.state == MorkConnState::Connected);
    client.begin_world(&SPEC);
    for pos in window() {
        client.want(pos);
    }
    let (open, quads) = settled_light(&mut client, &server, "the open sky");
    assert!(quads > 0, "the surface has faces to draw");
    assert!(open > 0, "the surface is lit by the sky");

    lay_roof(&server, STONE);
    let (roofed, _) = settled_light(&mut client, &server, "the roofed sky");
    println!("sky light of the drawn terrain: open {open}, under the roof {roofed}");
    assert!(roofed < open, "the roof darkens the surface");
    assert!(
        client.column_state(ColumnPos::new(0, 0)).is_some_and(|state| state != UNTOUCHED),
        "the client holds the changed heights without any chunk of the roof"
    );
    assert!(client.mesh_version(ChunkPos::new(0, 2, 0)).is_none(), "no chunk of the roof is held");

    lay_roof(&server, AIR);
    let (reopened, _) = settled_light(&mut client, &server, "the sky open again");
    assert_eq!(reopened, open, "taking the roof away lights the surface as it was");
}

#[test]
fn a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again() {
    roof_scenario(None);
}

#[test]
fn the_roof_is_known_on_a_lossy_link_by_its_digests() {
    roof_scenario(Some(LinkConditions::new(Duration::from_millis(20), 0.15, 7).expect("a valid link")));
}
