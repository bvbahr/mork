//! `harness run play [--content <dir>] [--slot <name>] [--fresh]`: a person's session in the
//! windowed client on the display of their own shell, against a server the harness starts on the
//! base content (or `--content <dir>` when given). It is no run of the table: nothing of it is
//! stamped, judged or guarded, for a person plays as long as they please. The world and the player
//! it keeps are the run folder's (partitioned per `--slot`), so the next session finds what the
//! last one left unless `--fresh` clears the world.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::frames::Sync;
use crate::layout::{Layout, Variant};
use crate::process::{Supervisor, WaitOutcome, read_log};
use crate::run::common::{exit_status_code, require_unpacked_assets};
use crate::run::guards::{GUARD_MARGIN, ServerTiming};
use crate::server::{DataDir, Server, ServerOptions};
use crate::window::{self, Assets, DisplayTarget, PlayerFolder, WindowClient, WindowOptions};
use crate::{Done, Exit};

/// The content set a person plays on when `--content` is not given.
const SET: &str = "base";

const USAGE: &str = "usage: harness run play [--content <dir>] [--slot <name>] [--fresh]";

/// Parsed options for `harness run play`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Args {
    content: Option<PathBuf>,
    slot: Option<String>,
    fresh: bool,
}

/// A slot name is a single lowercase identifier component so it cannot escape `run_dir`.
/// Underscore is allowed alongside `-` so callers can join hyphenated names without colliding.
fn is_valid_slot(name: &str) -> bool {
    let mut bytes = name.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    (first.is_ascii_lowercase() || first.is_ascii_digit())
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

fn usage_err() -> Exit {
    Exit { status: 2, said: Some(USAGE.to_owned()) }
}

fn parse_args(words: &[&str]) -> Result<Args, Exit> {
    let mut args = Args::default();
    let mut i = 0;
    while i < words.len() {
        match words[i] {
            "--content" => {
                let Some(dir) = words.get(i + 1).filter(|dir| !dir.is_empty()) else {
                    return Err(usage_err());
                };
                if args.content.is_some() {
                    return Err(usage_err());
                }
                args.content = Some(PathBuf::from(dir));
                i += 2;
            }
            "--slot" => {
                let Some(slot) = words.get(i + 1) else {
                    return Err(usage_err());
                };
                if args.slot.is_some() {
                    return Err(usage_err());
                }
                if !is_valid_slot(slot) {
                    return Err(Exit {
                        status: 2,
                        said: Some(format!(
                            "play: invalid --slot '{slot}' (expected lowercase letters, digits, '-' and '_')"
                        )),
                    });
                }
                args.slot = Some((*slot).to_owned());
                i += 2;
            }
            "--fresh" => {
                args.fresh = true;
                i += 1;
            }
            _ => return Err(usage_err()),
        }
    }
    Ok(args)
}

/// Where a session keeps its logs, its world and its player, in the run folder.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Plan {
    server_log: PathBuf,
    client_log: PathBuf,
    data: PathBuf,
    player: PathBuf,
}

impl Plan {
    fn for_slot(run_dir: &Path, slot: Option<&str>) -> Self {
        match slot {
            None => Self {
                server_log: run_dir.join("play-server.log"),
                client_log: run_dir.join("play-client.log"),
                data: run_dir.join("play-server-data"),
                player: run_dir.join("play-player"),
            },
            Some(slot) => Self {
                server_log: run_dir.join(format!("play-{slot}-server.log")),
                client_log: run_dir.join(format!("play-{slot}-client.log")),
                data: run_dir.join(format!("play-{slot}-server-data")),
                player: run_dir.join(format!("play-{slot}-player")),
            },
        }
    }

    fn data(&self) -> DataDir {
        DataDir::Provided(self.data.clone())
    }

    fn player(&self) -> PlayerFolder {
        PlayerFolder::Kept(self.player.clone())
    }
}

/// Resolves the compiled content directory, either from `--content` or the checkout's default set.
fn resolve_content(layout: &Layout, explicit: Option<&Path>) -> Result<PathBuf, String> {
    match explicit {
        Some(dir) if dir.is_dir() => Ok(dir.to_path_buf()),
        Some(dir) => Err(format!("play: content folder not found at {}", dir.display())),
        None => layout.content_dir(SET),
    }
}

/// Prepares the server world folder, clearing it first when `--fresh` is requested.
fn prepare_world(data: &Path, fresh: bool) -> Result<(), Exit> {
    if fresh {
        match fs::remove_dir_all(data) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    fs::create_dir_all(data)?;
    Ok(())
}

/// What the client is given: the server to join, and the key the harness, which started it, vouches for.
fn client_args<'a>(address: &'a str, key: &'a str) -> [&'a str; 3] {
    [address, "--trust-key", key]
}

/// Plays, refusing invalid arguments or a session with no display of the person's own before
/// anything is made.
pub fn run(words: &[&str], out: &mut dyn Write) -> Done {
    let args = parse_args(words)?;
    let display = window::inherited_display(std::env::var("DISPLAY").ok())?;
    Supervisor::run(|| play(display, &args, out))
}

fn play(display: String, args: &Args, out: &mut dyn Write) -> Done {
    let layout = Layout::from_env().map_err(Exit::fail)?;
    require_unpacked_assets("play", &layout)?;
    let content = resolve_content(&layout, args.content.as_deref()).map_err(Exit::fail)?;
    let server_timing = ServerTiming::read(&content).map_err(Exit::fail)?;
    let plan = Plan::for_slot(&layout.run_dir, args.slot.as_deref());
    prepare_world(&plan.data, args.fresh)?;

    let server = Server::start(
        &layout,
        &ServerOptions {
            variant: Variant::Linux,
            log: &plan.server_log,
            content: &content,
            sessions: 1,
            listen: "127.0.0.1:0",
            data: plan.data(),
            // A person ends the session: the server is asked to end once they have.
            guard: Duration::MAX,
            extra_args: &[],
        },
    )?;
    writeln!(
        out,
        "play: world kept in {}, player in {}, client log in {}",
        plan.data.display(),
        plan.player.display(),
        plan.client_log.display()
    )?;

    // The session's server is the harness's own, so its key is vouched for: a fresh loopback port
    // each session would otherwise ask to trust it every time.
    let Some(key) = server.logged_key() else {
        server.stop();
        return Err(Exit::fail("the server logged no key to vouch for"));
    };
    let args = client_args(server.address(), &key);
    let client = WindowClient::start(
        &layout,
        &WindowOptions {
            log: &plan.client_log,
            content: &content,
            assets: Assets::Default,
            display: DisplayTarget::Inherited(display),
            player: plan.player(),
            args: &args,
            sync: Sync::Synced,
        },
    )?;
    let (outcome, _) = client.finish(Duration::MAX)?;
    match outcome {
        WaitOutcome::Exited(status) if status.success() => {
            server.end_within(server_timing.idle_timeout.saturating_add(GUARD_MARGIN), None)
        }
        WaitOutcome::Exited(status) => {
            server.stop();
            let log = read_log(&plan.client_log);
            Err(Exit { status: exit_status_code(status), said: Some(format!("the client failed ({status}):\n{log}")) })
        }
        WaitOutcome::TimedOut => Err(Exit::fail("the session ran past a guard it was given none of")),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::scratch::Scratch;
    use crate::server::DataDir;
    use crate::window::PlayerFolder;

    #[test]
    fn play_keeps_its_world_its_player_and_the_persons_display() {
        let run_dir = Path::new("run");
        let plan = Plan::for_slot(run_dir, None);
        assert_eq!(plan.server_log, run_dir.join("play-server.log"));
        assert_eq!(plan.client_log, run_dir.join("play-client.log"));
        assert!(
            matches!(plan.data(), DataDir::Provided(dir) if dir == run_dir.join("play-server-data")),
            "the server's world is kept in the run's folder"
        );
        assert_eq!(plan.player(), PlayerFolder::Kept(run_dir.join("play-player")));

        // The client joins the server it was started beside, vouching for the key that server logged.
        assert_eq!(client_args("127.0.0.1:1", "ab"), ["127.0.0.1:1", "--trust-key", "ab"]);

        // The display is the shell's own, not the measuring display.
        assert_eq!(window::inherited_display(Some(":1".into())).unwrap(), ":1");
        assert_eq!(window::inherited_display(None).unwrap_err().status, 2);
    }

    #[test]
    fn play_parses_content_slot_and_fresh_flags_and_isolates_slots() {
        assert_eq!(parse_args(&[]).unwrap(), Args { content: None, slot: None, fresh: false });
        assert_eq!(
            parse_args(&["--content", "/tmp/set", "--slot", "alpha_main", "--fresh"]).unwrap(),
            Args { content: Some(PathBuf::from("/tmp/set")), slot: Some("alpha_main".to_owned()), fresh: true }
        );
        assert_eq!(
            parse_args(&["--fresh", "--slot", "red-fox_base", "--content", "dir"]).unwrap(),
            Args { content: Some(PathBuf::from("dir")), slot: Some("red-fox_base".to_owned()), fresh: true }
        );
        assert_eq!(
            parse_args(&["--fresh", "--slot", "red_fox-base", "--content", "dir"]).unwrap(),
            Args { content: Some(PathBuf::from("dir")), slot: Some("red_fox-base".to_owned()), fresh: true }
        );

        for bad in [
            &["--unknown"][..],
            &["extra"][..],
            &["--content"][..],
            &["--content", ""][..],
            &["--content", "a", "--content", "b"][..],
            &["--slot"][..],
            &["--slot", ""][..],
            &["--slot", "../escape"][..],
            &["--slot", "a/b"][..],
            &["--slot", "Alpha"][..],
            &["--slot", "-dash"][..],
            &["--slot", "_under"][..],
            &["--slot", "a", "--slot", "b"][..],
        ] {
            assert_eq!(parse_args(bad).unwrap_err().status, 2, "expected usage exit for {bad:?}");
        }

        let run_dir = Path::new("run");
        let red_fox = Plan::for_slot(run_dir, Some("red-fox_base"));
        let red = Plan::for_slot(run_dir, Some("red_fox-base"));
        assert_eq!(red_fox.server_log, run_dir.join("play-red-fox_base-server.log"));
        assert_eq!(red_fox.client_log, run_dir.join("play-red-fox_base-client.log"));
        assert_eq!(red_fox.data, run_dir.join("play-red-fox_base-server-data"));
        assert_eq!(red_fox.player, run_dir.join("play-red-fox_base-player"));
        assert_ne!(red_fox.data, red.data);
        assert_ne!(red_fox.player, red.player);
    }

    #[test]
    fn play_fresh_clears_only_world_and_explicit_content_is_checked() {
        let scratch = Scratch::new("harness-play-fresh");
        let run_dir = scratch.join("run");
        let plan = Plan::for_slot(&run_dir, Some("alpha-main"));

        // Fresh on a non-existent world creates it cleanly.
        prepare_world(&plan.data, true).unwrap();
        assert!(plan.data.is_dir());

        fs::write(plan.data.join("world.db"), "save").unwrap();
        fs::create_dir_all(&plan.player).unwrap();
        fs::write(plan.player.join("known_servers"), "trusted").unwrap();

        // Without --fresh, the world stays intact.
        prepare_world(&plan.data, false).unwrap();
        assert_eq!(fs::read_to_string(plan.data.join("world.db")).unwrap(), "save");

        // With --fresh, the world is wiped and recreated empty while the player folder stays.
        prepare_world(&plan.data, true).unwrap();
        assert!(plan.data.is_dir());
        assert!(!plan.data.join("world.db").exists());
        assert_eq!(fs::read_to_string(plan.player.join("known_servers")).unwrap(), "trusted");

        let layout = Layout { out: scratch.join("out"), cargo: scratch.join("cargo"), run_dir, measured_view: None };
        let content_dir = scratch.join("private-set");
        let err = resolve_content(&layout, Some(&content_dir)).unwrap_err();
        assert!(err.contains("content folder not found"), "{err}");
        fs::create_dir_all(&content_dir).unwrap();
        assert_eq!(resolve_content(&layout, Some(&content_dir)).unwrap(), content_dir);
    }
}
