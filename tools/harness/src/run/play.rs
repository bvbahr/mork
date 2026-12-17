//! `harness run play`: a person's session in the windowed client on the display of their own shell,
//! against a server the harness starts on the base content. It is no run of the table: nothing of it
//! is stamped, judged or guarded, for a person plays as long as they please. The world and the
//! player it keeps are the run folder's, so the next session finds what the last one left.

use std::fs;
use std::io::Write;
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

/// The content set a person plays on.
const SET: &str = "base";

/// Where a session keeps its logs, its world and its player, in the run folder.
struct Plan {
    server_log: PathBuf,
    client_log: PathBuf,
    data: PathBuf,
    player: PathBuf,
}

impl Plan {
    fn in_run_dir(run_dir: &Path) -> Self {
        Self {
            server_log: run_dir.join("play-server.log"),
            client_log: run_dir.join("play-client.log"),
            data: run_dir.join("play-server-data"),
            player: run_dir.join("play-player"),
        }
    }

    fn data(&self) -> DataDir {
        DataDir::Provided(self.data.clone())
    }

    fn player(&self) -> PlayerFolder {
        PlayerFolder::Kept(self.player.clone())
    }
}

/// What the client is given: the server to join, and the key the harness, which started it, vouches for.
fn client_args<'a>(address: &'a str, key: &'a str) -> [&'a str; 3] {
    [address, "--trust-key", key]
}

/// Plays, refusing a session with no display of the person's own, or with words, before anything is
/// made.
pub fn run(words: &[&str], out: &mut dyn Write) -> Done {
    if !words.is_empty() {
        return Err(Exit { status: 2, said: Some("usage: harness run play".to_owned()) });
    }
    let display = window::inherited_display(std::env::var("DISPLAY").ok())?;
    Supervisor::run(|| play(display, out))
}

fn play(display: String, out: &mut dyn Write) -> Done {
    let layout = Layout::from_env().map_err(Exit::fail)?;
    require_unpacked_assets("play", &layout)?;
    let content = layout.content_dir(SET).map_err(Exit::fail)?;
    let server_timing = ServerTiming::read(&content).map_err(Exit::fail)?;
    let plan = Plan::in_run_dir(&layout.run_dir);
    fs::create_dir_all(&plan.data)?;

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
    use crate::server::DataDir;
    use crate::window::PlayerFolder;

    #[test]
    fn play_keeps_its_world_its_player_and_the_persons_display() {
        let run_dir = Path::new("run");
        let plan = Plan::in_run_dir(run_dir);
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
}
