//! The server binary.
//!
//! `mork-server [--content DIR] [--data DIR] [--listen ADDR] [--sessions N] [--link-latency-ms N]
//!  [--link-loss-permille N] [--link-seed N] [--secret-seed N]`
//!
//! The secret seed is drawn at random unless `--secret-seed` or `MORK_SECRET_SEED` gives it.
//!
//! The data folder holds what the server keeps across its runs: its key, made on the first run,
//! which players pin the server by (D-PGXHPDFUMPM7NPDX), so it must outlive every restart.
//!
//! Prints what it is (its key, build, content and block) as it starts, `listening ADDR` once it
//! accepts, its log as it runs (`ServerOptions::log`), and its counters when it stops: on Ctrl-C,
//! or after `--sessions` sessions have ended.

#![forbid(unsafe_code)]

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::Write;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::str::FromStr;
use std::time::Duration;

use mork_core::announcement::MorkAnnouncement;
use mork_core::content::{MobSpawn, ServerLocal, SharedContent};
use mork_core::net::LinkConditions;
use mork_core::net::trust::Credential;
use mork_server::{Server, ServerOptions};

const DEFAULT_CONTENT: &str = "content";
const DEFAULT_DATA: &str = "data";
/// The server's key, in its data folder.
const SERVER_KEY: &str = "server.key";
const FLAGS: [&str; 8] = [
    "--content",
    "--data",
    "--listen",
    "--sessions",
    "--link-latency-ms",
    "--link-loss-permille",
    "--link-seed",
    "--secret-seed",
];
const SECRET_SEED_VARIABLE: &str = "MORK_SECRET_SEED";

/// The value after `flag`, parsed; `None` when the flag is absent.
fn option<T: FromStr>(args: &[String], flag: &str) -> Result<Option<T>, String> {
    let Some(at) = args.iter().position(|arg| arg == flag) else {
        return Ok(None);
    };
    args.get(at + 1).and_then(|value| value.parse().ok()).map(Some).ok_or_else(|| format!("{flag} needs a valid value"))
}

/// Every option takes a value, so the arguments are flag and value pairs; a misspelt flag is an
/// error rather than a silently ignored one.
fn reject_unknown(args: &[String]) -> Result<(), String> {
    match args.chunks(2).find(|pair| !FLAGS.contains(&pair[0].as_str())) {
        Some(pair) => Err(format!("unknown argument '{}'", pair[0])),
        None => Ok(()),
    }
}

/// The server's options, shared content, and resolved mob spawns.
fn options(args: &[String]) -> Result<(ServerOptions, SharedContent, Vec<MobSpawn>), String> {
    reject_unknown(args)?;
    let folder = option::<PathBuf>(args, "--content")?.unwrap_or_else(|| PathBuf::from(DEFAULT_CONTENT));
    let shared = SharedContent::load(&folder).map_err(|error| error.to_string())?;
    let ServerLocal { server, mob_spawns } = ServerLocal::load(&folder, &shared).map_err(|error| error.to_string())?;
    let content = server.config();
    let listen = option(args, "--listen")?.unwrap_or_else(|| SocketAddr::from(([0, 0, 0, 0], content.port)));
    let latency = Duration::from_millis(option(args, "--link-latency-ms")?.unwrap_or(0));
    let loss = f64::from(option::<u32>(args, "--link-loss-permille")?.unwrap_or(0)) / 1000.0;
    let seed = option(args, "--link-seed")?.unwrap_or(0);
    let link = LinkConditions::new(latency, loss, seed).ok_or("the link conditions are out of range")?;
    let secret_seed = match option(args, "--secret-seed")? {
        Some(seed) => seed,
        None => environment_seed()?.unwrap_or_else(random_seed),
    };
    let options = ServerOptions {
        listen,
        content,
        blocks: shared.table(),
        worldgen: shared.worldgen(),
        habitus_table: shared.actors().habitus_table(),
        sight_table: shared.actors().sight_table(),
        hunt_table: shared.actors().hunt_table(),
        game_time_at_start_ms: u64::from(shared.time().day().start_ms()),
        day: shared.time().day(),
        item_lights: shared.items().wielded_lights(),
        spawn_kit: shared.items().spawn_kit(),
        link: Some(link),
        stop_after_sessions: option(args, "--sessions")?,
        secret_seed,
        announcement: MorkAnnouncement::of_this_build(&shared),
        log: |line| println!("{line}"),
    };
    Ok((options, shared, mob_spawns))
}

/// The server's key from its data folder, made there on the first run.
fn server_key(args: &[String]) -> Result<(Credential, PathBuf), String> {
    let data = option::<PathBuf>(args, "--data")?.unwrap_or_else(|| PathBuf::from(DEFAULT_DATA));
    let key = Credential::load_or_create(&data.join(SERVER_KEY)).map_err(|error| error.to_string())?;
    Ok((key, data))
}

/// The secret seed the environment names, for a server started where arguments are visible to others.
fn environment_seed() -> Result<Option<u64>, String> {
    match std::env::var(SECRET_SEED_VARIABLE) {
        Ok(value) => value.parse().map(Some).map_err(|_| format!("{SECRET_SEED_VARIABLE} is not a number")),
        Err(_) => Ok(None),
    }
}

/// A seed nobody chose: the standard library seeds its hash maps from the operating system.
fn random_seed() -> u64 {
    RandomState::new().build_hasher().finish()
}

fn main() -> ExitCode {
    mork_core::panic_hook::install();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (options, shared, mob_spawns) = match options(&args) {
        Ok(options) => options,
        Err(why) => {
            eprintln!("mork-server: {why}");
            return ExitCode::from(2);
        }
    };
    let (key, data) = match server_key(&args) {
        Ok(key) => key,
        Err(why) => {
            eprintln!("mork-server: {why}");
            return ExitCode::FAILURE;
        }
    };
    let announcement = options.announcement;
    println!("key {}", key.fingerprint());
    println!(
        "build {} content {:#018x} ({} bytes)",
        announcement.build().unwrap_or("unreadable"),
        announcement.content.full,
        shared.payload().len()
    );
    println!("block {} bytes", mork_server::block_bytes(&options.content, &options.spawn_kit, shared.payload().len()));
    let server = match Server::start(options, &shared, &mob_spawns, &key, &data) {
        Ok(server) => server,
        Err(error) => {
            eprintln!("mork-server: cannot start on {}: {error}", options.listen);
            return ExitCode::FAILURE;
        }
    };
    println!("listening {}", server.local_addr());
    if std::io::stdout().flush().is_err() {
        return ExitCode::FAILURE;
    }
    server.stop_on_ctrl_c();
    server.wait();
    match server.stop() {
        Ok(stats) => {
            println!("{stats}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("mork-server: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn a_misspelt_flag_is_an_error() {
        assert!(reject_unknown(&args(&["--sessions", "1", "--link-seed", "3"])).is_ok());
        assert!(reject_unknown(&args(&["--session", "1"])).is_err());
    }
}
