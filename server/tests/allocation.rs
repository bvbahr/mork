//! Steady play against the static-allocation decision (D-PSG42SGCEEZ762OS): once a client has
//! joined and holds its chunks, the server's ticks and the client's pumps must not grow the heap,
//! and the client's API thread must not touch it at all. The process holds the server and the
//! client's runtime both, so the heap is judged for the two together. The allocations they still
//! make each tick are printed, not hidden: quinn's on every datagram received (B-QT3VLXEBVDOZI5X5)
//! and the tick's wire buffer (B-KW4EBVR2F5X5OMTY).

mod support;

use std::time::{Duration, Instant};

use mork_capi::state::MorkConnState;
use mork_core::session::MorkSessionSpec;
use mork_core::world::ChunkPos;
use mork_test_support::{CountingAllocator, Counts, live_bytes, thread_allocations};
use support::{ScriptedClient, start_server};

#[global_allocator]
static COUNTING: CountingAllocator = CountingAllocator;

const TICK_HZ: u32 = 30;
const SPEC: MorkSessionSpec =
    MorkSessionSpec { resident_chunks: 16, spare_slots: 4, actors: 0, columns: 36, mesh_pages: 256 };
/// Long enough for the transport's buffers to reach the size steady play keeps them at.
const WARM_UP: Duration = Duration::from_secs(1);
/// Each of the spans whose heaps are compared. A leak of one allocation a tick raises the floor in
/// every span; a buffer that grows once, as an amortised one may, raises it in one only, and is
/// not a leak. So the heap counts as growing when its floor rises across all of them.
const SPAN: Duration = Duration::from_secs(1);
const SPANS: usize = 3;
const PUMP_INTERVAL: Duration = Duration::from_millis(1);

/// What one span of steady play did to the heap.
struct Span {
    /// The lowest the process's live bytes went: what stays allocated between the moments a
    /// datagram is in flight.
    floor: i64,
    process: Counts,
    api_thread_allocations: u64,
    pumps: u64,
}

/// Pumps the client and reads its view for `span`, as a frame loop does.
fn steady(client: &mut ScriptedClient, span: Duration) -> Span {
    let (started, api_started) = (Counts::now(), thread_allocations());
    let (mut floor, mut pumps) = (i64::MAX, 0);
    let until = Instant::now() + span;
    while Instant::now() < until {
        assert_eq!(client.view().state, MorkConnState::Connected);
        pumps += 1;
        floor = floor.min(live_bytes());
        std::thread::sleep(PUMP_INTERVAL);
    }
    Span {
        floor,
        process: Counts::now().since(&started),
        api_thread_allocations: thread_allocations() - api_started,
        pumps,
    }
}

#[test]
fn steady_ticks_grow_no_heap_and_the_client_api_thread_allocates_nothing() {
    let server = start_server(TICK_HZ, None);
    let mut client = ScriptedClient::start(None);
    client.connect(server.local_addr());
    client.pump_until("the welcome", |view| view.state == MorkConnState::Connected);
    client.begin_world(&SPEC);
    let chunks: Vec<ChunkPos> =
        (0..2).flat_map(|x| (0..2).flat_map(move |z| (0..2).map(move |y| ChunkPos::new(x, y, z)))).collect();
    for pos in &chunks {
        client.want(*pos);
    }
    client.pump_until("every chunk", |view| view.world.chunks_resident as usize == chunks.len());
    steady(&mut client, WARM_UP);

    let ticks_before = server.stats().ticks;
    let spans: Vec<Span> = (0..SPANS).map(|_| steady(&mut client, SPAN)).collect();
    let ticks = server.stats().ticks - ticks_before;
    let allocations: u64 = spans.iter().map(|span| span.process.allocations).sum();
    let floors: Vec<i64> = spans.iter().map(|span| span.floor).collect();
    println!(
        "steady play: {ticks} ticks, {} pumps; the process made {allocations} allocations ({} per 10 ticks) and \
         its live bytes held at {floors:?}",
        spans.iter().map(|span| span.pumps).sum::<u64>(),
        (allocations * 10).checked_div(ticks).unwrap_or(0),
    );
    assert!(ticks > 0, "the server did not tick");
    assert_eq!(spans.iter().map(|span| span.api_thread_allocations).sum::<u64>(), 0, "a pump or a view read allocated");
    assert!(!floors.windows(2).all(|pair| pair[1] > pair[0]), "the heap grew in every span of steady play: {floors:?}");
}
