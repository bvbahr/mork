//! The bench's light clients: movers, which follow their way over the land once told to move, and returning
//! players, who join far from everybody, stay a while and leave.

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;

use mork_core::movement::{FULL_INPUT, MorkMovementMode, MoveInput};
use mork_core::net::test_peers::{self, Load};
use mork_core::net::trust::Credential;
use mork_core::protocol::Message;
use mork_server::stats::ServerStats;

use super::places::{Way, flat};
use super::support::Server;

/// The speed of the game's fastest movement, flying through blocks, which a mover's input is a share of.
const FLY_THROUGH_M_PER_S: f32 = 20.0;
/// How far ahead of where it is a mover reads the height it steers for, in seconds.
const LOOKS_AHEAD_S: f32 = 0.25;
/// How far under and over the height it steers for a mover lets itself be, in metres.
const UNDER_M: f32 = 0.25;
const OVER_M: f32 = 0.75;

pub(super) fn tick_of(stats: &ServerStats) -> u64 {
    stats.ticks + stats.missed_ticks // wall: count
}

/// Waits until `done` of the server's stats; fails the run past `guard`.
pub(super) async fn wait_until(server: &Server, guard: Duration, what: &str, done: impl Fn(&ServerStats) -> bool) {
    let waited = async {
        while !done(&server.stats()) {
            tokio::time::sleep(Duration::from_millis(5)).await; // wall: pace
        }
    };
    tokio::time::timeout(guard, waited).await.unwrap_or_else(|_| panic!("waited past {guard:?} for {what}")); // wall: guard
}

/// Joins as `player`.
pub(super) async fn join(address: SocketAddr, player: &Credential) -> Load {
    let mut announced = test_peers::announce(address, player).await.expect("announced");
    announced.ask_to_join().await.expect("asked");
    announced.joined().await.expect("joined")
}

/// Sends an input for each tick the server tells, from tick `from` on, that takes the player along `way` at
/// `speed`, holding it to the land: flying through blocks, which nothing stops.
pub(super) async fn drive(load: Load, way: Arc<Way>, speed: f32, from: Arc<AtomicU64>) {
    let Load { mut inputs, told, asks: _asks, answers: _answers, .. } = load;
    #[allow(clippy::cast_possible_truncation)] // a share of the whole of an input
    let forward = (f32::from(FULL_INPUT) * speed / FLY_THROUGH_M_PER_S).round() as i8;
    let (mut seq, mut last) = (0, 0);
    while let Some((header, own)) = told.next_actors().await {
        if header.tick <= last {
            continue;
        }
        last = header.tick;
        if header.tick < from.load(Relaxed) {
            continue;
        }
        let (along, _) = way.measure(flat(&own.position));
        let feet = mork_core::actors::position::MorkPosition::default().to(&own.position)[1];
        let target = way.feet_at(along + speed * LOOKS_AHEAD_S);
        seq += 1;
        let input = MoveInput {
            forward,
            yaw: way.yaw,
            jump: feet < target - UNDER_M,
            descend: feet > target + OVER_M,
            ..MoveInput::default()
        };
        let message = Message::Input {
            seq,
            placement: header.placement,
            tick: header.tick + 2,
            input,
            hand: None,
            build: None,
            mode: Some(MorkMovementMode::FlyThrough),
        };
        inputs.send(&message).await.expect("sent its input");
    }
}

/// One returning player's visit: the ticks it asked on and was let in on.
pub(super) async fn visit(address: SocketAddr, player: Credential, asked: u64, stays: Duration) -> (u64, u64) {
    let load = join(address, &player).await;
    let joined = load.joined_tick;
    tokio::time::sleep(stays).await; // wall: pace
    (asked, joined)
}
