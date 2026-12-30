//! The server binary.
//!
//! `mork-server [--content DIR] [--data DIR] [--listen ADDR] [--sessions N] [--link-latency-ms N]
//!  [--link-loss-permille N] [--link-rate-kbit N [--link-queue-ms N]] [--link-seed N] [--secret-seed N]`
//!
//! `mork-server characters list|remove "FINGERPRINT" [--content DIR] [--data DIR]` lists, or removes
//! by whole fingerprint (quoted: its text has spaces), the characters of a stopped server's world,
//! so that a full table of kept characters can take a new player again. It refuses while a server
//! holds the world.
//!
//! At creation the secret seed is drawn at random unless `--secret-seed` or `MORK_SECRET_SEED`
//! gives it. On restart both seeds come from the saved world.
//!
//! The data folder holds the saved world and the server's key, made on the first run,
//! which players pin the server by (D-PGXHPDFUMPM7NPDX), so it must outlive every restart.
//!
//! Prints what it is (its key, build, content, devtools grant and block) as it starts, `listening ADDR` once it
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
use std::sync::Arc;
use std::time::Duration;

use mork_core::announcement::MorkAnnouncement;
use mork_core::content::{HerdSeed, MobSpawn, ServerLocal, SharedContent};
use mork_core::identity::BuildId;
use mork_core::net::LinkConditions;
use mork_core::net::trust::Credential;
use mork_server::operator::{ListedCharacter, list_characters, remove_character};
use mork_server::{Server, ServerOptions};

/// The build this server announces, read here so that a new commit compiles this binary and no
/// library below it (`identity::BuildId`).
const BUILD: BuildId = BuildId::stamped(option_env!("MORK_BUILD_ID"));

const DEFAULT_CONTENT: &str = "content";
const DEFAULT_DATA: &str = "data";
/// The server's key, in its data folder.
const SERVER_KEY: &str = "server.key";
const FLAGS: [&str; 10] = [
    "--content",
    "--data",
    "--listen",
    "--sessions",
    "--link-latency-ms",
    "--link-loss-permille",
    "--link-rate-kbit",
    "--link-queue-ms",
    "--link-seed",
    "--secret-seed",
];
const SECRET_SEED_VARIABLE: &str = "MORK_SECRET_SEED";
/// The flags of `mork-server characters`, which loads content and opens a world and starts nothing.
const OPERATOR_FLAGS: [&str; 2] = ["--content", "--data"];
const CHARACTERS_USAGE: &str = "usage: mork-server characters list|remove \"FINGERPRINT\" [--content DIR] [--data DIR]";

/// Why a command did not complete: a command line the program refuses, which exits 2, or a
/// failure of what it was asked to do, which exits 1.
#[derive(Debug, PartialEq, Eq)]
enum Failure {
    Usage(String),
    Failed(String),
}

impl Failure {
    fn exit(self) -> ExitCode {
        let (why, code) = match self {
            Self::Usage(why) => (why, 2),
            Self::Failed(why) => (why, 1),
        };
        eprintln!("mork-server: {why}");
        ExitCode::from(code)
    }
}

/// The value after `flag`, parsed; `None` when the flag is absent.
fn option<T: FromStr>(args: &[String], flag: &str) -> Result<Option<T>, String> {
    let Some(at) = args.iter().position(|arg| arg == flag) else {
        return Ok(None);
    };
    args.get(at + 1).and_then(|value| value.parse().ok()).map(Some).ok_or_else(|| format!("{flag} needs a valid value"))
}

/// Every option takes a value, so the arguments are flag and value pairs; a misspelt flag is an
/// error rather than a silently ignored one.
fn reject_unknown(args: &[String], flags: &[&str]) -> Result<(), String> {
    match args.chunks(2).find(|pair| !flags.contains(&pair[0].as_str())) {
        Some(pair) => Err(format!("unknown argument '{}'", pair[0])),
        None => Ok(()),
    }
}

/// The content the `--content` folder holds, shared and the server's own.
fn load_content(args: &[String]) -> Result<(SharedContent, ServerLocal), String> {
    let folder = option::<PathBuf>(args, "--content")?.unwrap_or_else(|| PathBuf::from(DEFAULT_CONTENT));
    let shared = SharedContent::load(&folder).map_err(|error| error.to_string())?;
    let local = ServerLocal::load(&folder, &shared).map_err(|error| error.to_string())?;
    Ok((shared, local))
}

/// The server's options, shared content, resolved mob spawns, and resolved herd seeds.
fn options(args: &[String]) -> Result<(ServerOptions, SharedContent, Vec<MobSpawn>, Vec<HerdSeed>), String> {
    reject_unknown(args, &FLAGS)?;
    let (shared, ServerLocal { server, mob_spawns, herd_seeds, ramp_cap }) = load_content(args)?;
    let content = server.config();
    let listen = option(args, "--listen")?.unwrap_or_else(|| SocketAddr::from(([0, 0, 0, 0], content.port)));
    let latency = Duration::from_millis(option(args, "--link-latency-ms")?.unwrap_or(0));
    let loss = f64::from(option::<u32>(args, "--link-loss-permille")?.unwrap_or(0)) / 1000.0;
    let seed = option(args, "--link-seed")?.unwrap_or(0);
    let rate_kbit = option(args, "--link-rate-kbit")?.unwrap_or(0);
    let queue_ms = option(args, "--link-queue-ms")?.unwrap_or(0);
    let link = LinkConditions::new(latency, loss, seed)
        .ok_or("the link conditions are out of range")?
        .with_rate_kbit(rate_kbit)
        .with_queue_ms(queue_ms);
    let secret_seed = match option(args, "--secret-seed")? {
        Some(seed) => seed,
        None => environment_seed()?.unwrap_or_else(random_seed),
    };
    let options = ServerOptions {
        listen,
        content,
        blocks: shared.table(),
        toughness: shared.toughness(),
        worldgen: shared.worldgen(),
        map: shared.map().map(Arc::new),
        plants: shared.plants().map(Arc::new),
        habitus_table: shared.actors().habitus_table(),
        sight_table: shared.actors().sight_table(),
        hunt_table: shared.actors().hunt_table(),
        wander_table: shared.actors().wander_table(),
        hearing_table: shared.actors().hearing_table(),
        herd_table: shared.actors().herd_table(),
        player_strike: shared.actors().player_strike(),
        game_time_at_start_ms: u64::from(shared.time().day().start_ms()),
        day: shared.time().day(),
        item_lights: shared.items().wielded_lights(),
        ramp_cap,
        stage_ticks: 0,
        spawn_kit: shared.items().spawn_kit(),
        link: Some(link),
        stop_after_sessions: option(args, "--sessions")?,
        secret_seed,
        announcement: MorkAnnouncement::of_this_build(&shared, BUILD),
        log: |line| println!("{line}"),
    };
    Ok((options, shared, mob_spawns, herd_seeds))
}

fn data_folder(args: &[String]) -> Result<PathBuf, String> {
    Ok(option::<PathBuf>(args, "--data")?.unwrap_or_else(|| PathBuf::from(DEFAULT_DATA)))
}

/// The server's key from its data folder, made there on the first run.
fn server_key(args: &[String]) -> Result<(Credential, PathBuf), String> {
    let data = data_folder(args)?;
    let key = Credential::load_or_create(&data.join(SERVER_KEY)).map_err(|error| error.to_string())?;
    Ok((key, data))
}

/// `mork-server characters list|remove "FINGERPRINT" [--content DIR] [--data DIR]`: what an operator
/// does to the characters of a stopped server's world (`mork_server::operator`). `remove` takes the
/// fingerprint as `list` prints it, in one argument.
fn characters(args: &[String]) -> Result<(), Failure> {
    let usage = |why: &str| Failure::Usage(why.to_owned());
    let (verb, rest) = args.split_first().ok_or_else(|| usage(CHARACTERS_USAGE))?;
    let (fingerprint, flags) = match (verb.as_str(), rest) {
        ("list", flags) => (None, flags),
        ("remove", [fingerprint, flags @ ..]) => (Some(fingerprint), flags),
        _ => return Err(usage(CHARACTERS_USAGE)),
    };
    reject_unknown(flags, &OPERATOR_FLAGS).map_err(Failure::Usage)?;
    let data = data_folder(flags).map_err(Failure::Usage)?;
    let (shared, local) = load_content(flags).map_err(Failure::Usage)?;
    let content = local.server.config();
    let keep_after = content.players.keep_character_after_s;
    let failed = |error: std::io::Error| Failure::Failed(error.to_string());
    let show = |character: &ListedCharacter| {
        let status = if character.kept_for_good { "kept" } else { "replaceable" };
        println!("{}  played {} s  {status}", character.player, character.played_s);
    };
    match fingerprint {
        None => {
            let listed = list_characters(&shared, &content, &data).map_err(failed)?;
            listed.iter().for_each(show);
            println!(
                "{} of {} characters; kept after {keep_after} s played",
                listed.len(),
                content.capacity.characters
            );
        }
        Some(fingerprint) => {
            let removed = remove_character(&shared, &content, &data, fingerprint).map_err(failed)?;
            print!("removed ");
            show(&removed);
        }
    }
    Ok(())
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
    if let Some((_, operator_args)) = args.split_first().filter(|(first, _)| *first == "characters") {
        return characters(operator_args).map_or_else(Failure::exit, |()| ExitCode::SUCCESS);
    }
    let (options, shared, mob_spawns, herd_seeds) = match options(&args) {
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
    println!("devtools grant {}", options.content.devtools.grant.word());
    println!(
        "block {} bytes",
        mork_server::block_bytes(
            &options.content,
            &options.habitus_table,
            &options.hunt_table,
            &options.herd_table,
            &options.spawn_kit,
            shared.payload().len(),
            options.stage_ticks,
            options.new_ground(),
        )
    );
    let listen = options.listen;
    let server = match Server::start(options, &shared, &mob_spawns, &herd_seeds, &key, &data) {
        Ok(server) => server,
        Err(error) => {
            eprintln!("mork-server: cannot start on {listen}: {error}");
            return ExitCode::FAILURE;
        }
    };
    println!("listening {}", server.local_addr());
    if std::io::stdout().flush().is_err() {
        return ExitCode::FAILURE;
    }
    server.stop_on_ctrl_c();
    server.wait();
    server.stop_and_report()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn the_characters_command_wants_a_known_verb_and_removal_a_fingerprint() {
        let usage = Err(Failure::Usage(CHARACTERS_USAGE.to_owned()));
        for words in [&[][..], &["purge"], &["remove"]] {
            assert_eq!(characters(&args(words)), usage, "{words:?}");
        }
    }

    #[test]
    fn the_characters_command_takes_only_the_content_and_the_data_folder() {
        for words in [&["list", "--listen", "127.0.0.1:0"][..], &["remove", "x", "--secret-seed", "1"]] {
            let Err(Failure::Usage(why)) = characters(&args(words)) else { panic!("{words:?}") };
            assert!(why.starts_with("unknown argument"), "{words:?}: {why}");
        }
        assert_eq!(
            characters(&args(&["list", "--data"])),
            Err(Failure::Usage("--data needs a valid value".to_owned())),
            "a flag without its value is refused before any content is read"
        );
        let missing = ["list", "--content", "/nonexistent-mork-content"];
        assert!(matches!(characters(&args(&missing)), Err(Failure::Usage(_))), "content that does not load");
    }

    #[test]
    fn a_failure_exits_two_for_the_command_line_and_one_for_the_work() {
        assert_eq!(Failure::Usage(String::new()).exit(), ExitCode::from(2));
        assert_eq!(Failure::Failed(String::new()).exit(), ExitCode::from(1));
    }

    #[test]
    fn a_misspelt_flag_is_an_error() {
        assert!(
            reject_unknown(
                &args(&["--sessions", "1", "--link-seed", "3", "--link-rate-kbit", "500", "--link-queue-ms", "250"]),
                &FLAGS
            )
            .is_ok()
        );
        assert!(reject_unknown(&args(&["--session", "1"]), &FLAGS).is_err());
    }
}
