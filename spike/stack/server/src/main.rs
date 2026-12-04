//! Server (spike): prints the worldgen digest the client must agree with, then serves sessions
//! over QUIC with the core's transport.
//!
//! `mork-server [--listen ADDR] [--chunk-slots N] [--actor-slots N] [--seed N] [--digests N]
//!  [--interval-ms N] [--sessions N]`

use std::io::Write;
use std::net::SocketAddr;
use std::str::FromStr;
use std::time::Duration;

use mork_core::net::server::{self, ServerParams};
use mork_core::{panic_hook, worldgen};

/// Shared with the client on purpose: one seed, one digest.
const SEED: u64 = 0x6d6f_726b;
const DIGEST_EDGE: u32 = 8;

struct Options {
    listen: SocketAddr,
    sessions: u32,
    params: ServerParams,
}

/// The value after `flag`, parsed; the default when the flag is absent.
fn option<T: FromStr>(args: &[String], flag: &str, default: T) -> T {
    match args.iter().position(|arg| arg == flag) {
        None => default,
        Some(at) => args
            .get(at + 1)
            .and_then(|value| value.parse().ok())
            .unwrap_or_else(|| panic!("{flag} needs a valid value")),
    }
}

fn options() -> Options {
    let args: Vec<String> = std::env::args().skip(1).collect();
    Options {
        listen: option(&args, "--listen", ([127, 0, 0, 1], 0).into()),
        sessions: option(&args, "--sessions", 1),
        params: ServerParams {
            chunk_slots: option(&args, "--chunk-slots", 4),
            actor_slots: option(&args, "--actor-slots", 16),
            seed: option(&args, "--seed", SEED),
            digests: option(&args, "--digests", 200),
            digest_interval: Duration::from_millis(option(&args, "--interval-ms", 2)),
        },
    }
}

#[tokio::main]
async fn main() {
    panic_hook::install();
    let digest = worldgen::block_digest(SEED, DIGEST_EDGE).expect("digest edge is in range");
    println!("worldgen-digest 0x{digest:016x}");

    let options = options();
    let endpoint = server::bind(options.listen).expect("the listen address can be bound");
    println!("listening {}", endpoint.local_addr().expect("a bound socket has an address"));
    std::io::stdout().flush().expect("stdout is writable");

    let params = options.params;
    server::serve(&endpoint, params, options.sessions, |summary| {
        println!(
            "session {}: chunk_slots {} actor_slots {} digests_sent {}",
            summary.peer, params.chunk_slots, params.actor_slots, summary.digests_sent
        );
    })
    .await;
}
