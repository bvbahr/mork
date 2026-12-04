//! The server binary.
//!
//! `mork-server [--content DIR] [--listen ADDR] [--sessions N] [--link-latency-ms N]
//!  [--link-loss-permille N] [--link-seed N]`
//!
//! Prints `listening ADDR` once it accepts, and its counters when it stops: on Ctrl-C, or after
//! `--sessions` sessions have ended.

#![forbid(unsafe_code)]

use std::io::Write;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::str::FromStr;
use std::time::Duration;

use mork_core::content::{Content, ServerContent};
use mork_core::net::LinkConditions;
use mork_server::{Server, ServerOptions};

const DEFAULT_CONTENT: &str = "content";
const FLAGS: [&str; 6] =
    ["--content", "--listen", "--sessions", "--link-latency-ms", "--link-loss-permille", "--link-seed"];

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

fn options(args: &[String]) -> Result<ServerOptions, String> {
    reject_unknown(args)?;
    let folder = option::<PathBuf>(args, "--content")?.unwrap_or_else(|| PathBuf::from(DEFAULT_CONTENT));
    let content = ServerContent::load(&folder).map_err(|error| error.to_string())?;
    let listen = option(args, "--listen")?.unwrap_or_else(|| SocketAddr::from(([0, 0, 0, 0], content.port)));
    let latency = Duration::from_millis(option(args, "--link-latency-ms")?.unwrap_or(0));
    let loss = f64::from(option::<u32>(args, "--link-loss-permille")?.unwrap_or(0)) / 1000.0;
    let seed = option(args, "--link-seed")?.unwrap_or(0);
    let link = LinkConditions::new(latency, loss, seed).ok_or("the link conditions are out of range")?;
    Ok(ServerOptions { listen, content, link: Some(link), stop_after_sessions: option(args, "--sessions")? })
}

fn main() -> ExitCode {
    mork_core::panic_hook::install(None);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let options = match options(&args) {
        Ok(options) => options,
        Err(why) => {
            eprintln!("mork-server: {why}");
            return ExitCode::from(2);
        }
    };
    let server = match Server::start(options) {
        Ok(server) => server,
        Err(error) => {
            eprintln!("mork-server: cannot listen on {}: {error}", options.listen);
            return ExitCode::FAILURE;
        }
    };
    println!("listening {}", server.local_addr());
    if std::io::stdout().flush().is_err() {
        return ExitCode::FAILURE;
    }
    server.stop_on_ctrl_c();
    server.wait();
    println!("{}", server.stop());
    ExitCode::SUCCESS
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
