//! The windowed client as a player plays it, under a virtual X server: `harness run window-play`.
//! Given neither `--shot` nor `--ticks`, the visit stays in the world once playable and sees from
//! the player's eyes until its window is closed, ending clean and writing a play profile that
//! `profile.rs` reads in-process. `--ticks 0` is a scenario run checked first.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crate::frames::Sync;
use crate::layout::{Layout, Variant};
use crate::process::{LineWait, Process, Supervisor, WaitOutcome, read_log};
use crate::profile;
use crate::report::{self, SessionState, Shot};
use crate::run::guards::{
    ClientTiming, GUARD_MARGIN, ServerTiming, client_guard, no_join_client_guard, server_guard, visit_span,
};
use crate::server::{DataDir, Server, ServerOptions, Sessions};
use crate::window::{Assets, DisplayTarget, PlayerFolder, ViewTiming, WindowClient, WindowOptions, play_hold};
use crate::{Done, Exit};

fn parse_heard_ticks(line: &str) -> Option<u64> {
    let rest = line.strip_prefix("heard ")?;
    let (count, tail) = rest.split_once(" ticks, up to server tick ")?;
    if tail.is_empty() {
        return None;
    }
    count.parse().ok()
}

fn has_positive_heap_allocations(rendered: &str) -> bool {
    rendered.lines().any(|line| {
        line.strip_prefix("heap: ")
            .and_then(|rest| rest.split_once(" allocations").map(|(count, _)| count))
            .and_then(|count| count.parse::<u64>().ok())
            .is_some_and(|count| count > 0)
    })
}

pub fn run(out: &mut dyn Write) -> Done {
    Supervisor::run(|| run_supervised(out))
}

fn run_supervised(out: &mut dyn Write) -> Done {
    let layout = Layout::from_env().map_err(Exit::fail)?;
    fs::create_dir_all(&layout.run_dir)?;

    // The software renderer draws the base set's view distance a few frames a second, so the
    // client plays on the base set with only the view distance made short, as window-smoke does.
    let base = layout.content_dir("base").map_err(Exit::fail)?;
    let short_view_distance = layout.content_dir("short-view-distance").map_err(Exit::fail)?;
    let base_server = ServerTiming::read(&base).map_err(Exit::fail)?;
    let svd_client = ClientTiming::read(&short_view_distance).map_err(Exit::fail)?;
    let svd_view = ViewTiming::read(&short_view_distance).map_err(Exit::fail)?;

    let ticks = svd_client.visit_ticks;
    let hold = play_hold(svd_client, base_server);
    let hold_seconds = hold.as_secs();

    let refused_guard = no_join_client_guard();
    let ticks0_stay = svd_view.visit_stay(ticks, base_server.tick_hz);
    let ticks0_span = visit_span(1, svd_client.visit_timeout, ticks0_stay);
    let ticks0_guard = client_guard(1, svd_client.visit_timeout, ticks0_stay);
    let played_span = visit_span(1, svd_client.visit_timeout, hold);
    let played_guard = client_guard(1, svd_client.visit_timeout, hold);
    let server_guard = server_guard(&[ticks0_span, played_span], base_server.idle_timeout);

    check_refused_viewpoints(&layout, refused_guard)?;

    // Two sessions: the scenario given --ticks 0, then the played client.
    let server_log = layout.run_dir.join("window-play-server.log");
    let server = Server::start(
        &layout,
        &ServerOptions {
            variant: Variant::Linux,
            log: &server_log,
            content: &base,
            sessions: 2,
            listen: "127.0.0.1:0",
            data: DataDir::Temporary,
            guard: server_guard,
            extra_args: &[],
        },
    )?;
    let address = server.address().to_owned();

    run_ticks_zero(&layout, &short_view_distance, &address, ticks, ticks0_guard)?;
    let (playable, play_log) = run_played_visit(&layout, &short_view_distance, &address, hold, played_guard)?;
    let profile_read = check_play_profile(&layout, &play_log)?;

    // Both sessions ended with a goodbye: the scenario's as its visit left, the played one's as
    // its window closed.
    server.end(Some(Sessions { started: 2, clean: 2, declined: 0, lost: 0 }))?;
    writeln!(
        out,
        "ok: the window client given --ticks 0 flew the viewpoints; the played one stayed in the world, in the \
         player's eyes, playable after {playable}, held {hold_seconds} s, and ended clean at its window's close, its \
         profile read by the harness ({})",
        profile_read.display()
    )?;
    Ok(())
}

/// A run for play flies no viewpoints, so one asked for their shots is refused at its command line.
fn check_refused_viewpoints(layout: &Layout, guard: Duration) -> Done {
    let refused_log = layout.run_dir.join("window-play-refused.log");
    let mut refused_cmd = Command::new(layout.window_client_binary());
    refused_cmd.arg("--viewpoint-shots").arg(layout.run_dir.join("no-viewpoints")).arg("127.0.0.1:1");
    let mut refused = Process::spawn_logged(&mut refused_cmd, &refused_log)?;
    let refused_outcome = refused.wait_within(guard)?;
    let refused_text = read_log(&refused_log);
    let refused_ok = matches!(refused_outcome, WaitOutcome::Exited(status) if status.code() == Some(2))
        && refused_text.lines().any(|line| line.starts_with("--viewpoint-shots needs --shot or --ticks"));
    if !refused_ok {
        return Err(Exit::fail(format!(
            "FAIL: a run for play asked for viewpoint shots ended with {refused_outcome:?}:\n{refused_text}"
        )));
    }
    Ok(())
}

/// `--ticks 0` with viewpoint shots and no `--shot`: accepted, hears the content's ticks, leaves,
/// and flies the viewpoints without the player's eyes. Given no `--shot` it stays open after, and
/// is closed.
fn run_ticks_zero(layout: &Layout, content: &Path, address: &str, ticks: u64, guard: Duration) -> Done {
    let ticks0_log = layout.run_dir.join("window-play-ticks-0-client.log");
    let viewpoints = layout.run_dir.join("window-play-ticks-0-viewpoints");
    let _ = fs::remove_dir_all(&viewpoints);
    fs::create_dir_all(&viewpoints)?;
    let viewpoints_arg = viewpoints.to_string_lossy().into_owned();
    let mut ticks0 = WindowClient::start(
        layout,
        &WindowOptions {
            log: &ticks0_log,
            content,
            assets: Assets::None,
            display: DisplayTarget::Xvfb,
            player: PlayerFolder::Fresh,
            args: &["--ui-clicks", "trust", "--ticks", "0", "--viewpoint-shots", &viewpoints_arg, address],
            sync: Sync::Synced,
        },
    )?;
    let waited = ticks0.wait_for_line(guard, |line| {
        matches!(report::parse_shot(line), Some(Shot::Viewpoint { session: SessionState::Ended, .. })).then_some(())
    })?;
    if !matches!(waited, LineWait::Found(())) {
        let text = ticks0.read_log();
        return Err(Exit::fail(format!(
            "FAIL: the client given --ticks 0 shot no viewpoint after its session:\n{text}"
        )));
    }
    let ticks0_text = ticks0.read_log();
    let heard = ticks0_text.lines().find_map(parse_heard_ticks);
    if heard.is_none_or(|count| count < ticks) {
        return Err(Exit::fail(format!(
            "FAIL: the client given --ticks 0 did not hear the content's {ticks} ticks:\n{ticks0_text}"
        )));
    }
    if ticks0_text.lines().any(|line| line.starts_with("camera: the player's eyes")) {
        return Err(Exit::fail(format!(
            "FAIL: the camera of the client given --ticks 0 went to the player's eyes:\n{ticks0_text}"
        )));
    }
    if ticks0_text.lines().any(|line| line.starts_with("FAIL: ")) {
        return Err(Exit::fail(format!("FAIL: the visit of the client given --ticks 0 failed:\n{ticks0_text}")));
    }
    close_and_wait(layout, ticks0)
}

/// The played client (no `--ticks`, no `--shot`): becomes playable, stays alive through `hold`,
/// sees from the player's eyes, and ends clean when its window is closed.
fn run_played_visit(
    layout: &Layout,
    content: &Path,
    address: &str,
    hold: Duration,
    guard: Duration,
) -> Result<(String, PathBuf), Exit> {
    let play_log = layout.run_dir.join("window-play-client.log");
    let mut played = WindowClient::start(
        layout,
        &WindowOptions {
            log: &play_log,
            content,
            assets: Assets::None,
            display: DisplayTarget::Xvfb,
            player: PlayerFolder::Fresh,
            args: &["--ui-clicks", "trust", address],
            sync: Sync::Synced,
        },
    )?;
    let playable = match played.wait_for_line(guard, |line| {
        report::parse_mark(line)
            .filter(|(name, _)| *name == "connect-to-playable")
            .and_then(|_| line.split_once(": ").map(|(_, span)| span.to_owned()))
    })? {
        LineWait::Found(span) => span,
        LineWait::ProcessEnded { log: text } | LineWait::TimedOut { log: text } => {
            return Err(Exit::fail(format!("FAIL: the played client did not become playable:\n{text}")));
        }
    };
    if !played.hold_alive(hold)? {
        let text = played.read_log();
        return Err(Exit::fail(format!("FAIL: the played client ended by itself:\n{text}")));
    }
    let pre_close_text = played.read_log();
    if pre_close_text.lines().any(|line| parse_heard_ticks(line).is_some()) {
        return Err(Exit::fail(format!("FAIL: the played client's visit left the world:\n{pre_close_text}")));
    }
    if pre_close_text.lines().any(|line| line.starts_with("FAIL: ")) {
        return Err(Exit::fail(format!("FAIL: the played client's visit failed:\n{pre_close_text}")));
    }
    if !pre_close_text.lines().any(|line| line.starts_with("camera: the player's eyes")) {
        return Err(Exit::fail(format!(
            "FAIL: the played client's camera did not go to the player's eyes:\n{pre_close_text}"
        )));
    }
    close_and_wait(layout, played)?;
    Ok((playable, play_log))
}

/// Reads the profile written as the played client quit through `profile.rs` in-process
/// (PILLARS.md Agreements: `capi/src/{timings,profile}.rs` <-> `tools/harness/src/{timing,profile}.rs`).
fn check_play_profile(layout: &Layout, play_log: &Path) -> Result<PathBuf, Exit> {
    let play_text = read_log(play_log);
    let profile_path = play_text
        .lines()
        .find_map(|line| line.strip_prefix("profile written: "))
        .filter(|path| Path::new(path).is_file())
        .ok_or_else(|| Exit::fail(format!("FAIL: the played client wrote no profile as it quit:\n{play_text}")))?;
    let profile_raw = fs::read_to_string(profile_path).map_err(|error| {
        Exit::fail(format!("FAIL: could not read the played client's profile {profile_path}: {error}"))
    })?;
    let mut rendered_bytes = Vec::new();
    profile::show(profile_path, &profile_raw, &mut rendered_bytes).map_err(|error| {
        Exit::fail(format!(
            "FAIL: the harness could not read the played client's profile {profile_path}: {}",
            error.said.unwrap_or_default()
        ))
    })?;
    let profile_read = layout.run_dir.join("window-play-profile.txt");
    fs::write(&profile_read, &rendered_bytes)?;
    let rendered = String::from_utf8_lossy(&rendered_bytes);
    if !has_positive_heap_allocations(&rendered) {
        return Err(Exit::fail(format!(
            "FAIL: no whole frame of the played client's profile {profile_path} counted an allocation:\n{rendered}"
        )));
    }
    Ok(profile_read)
}

fn close_and_wait(layout: &Layout, client: WindowClient) -> Done {
    let log_path = client.log().to_owned();
    if let Err(error) = client.close_window(layout) {
        let text = client.read_log();
        return Err(Exit::fail(format!(
            "FAIL: the client's window could not be closed ({}):\n{text}",
            error.said.unwrap_or_default()
        )));
    }
    let (outcome, _) = client.finish(GUARD_MARGIN)?;
    match outcome {
        WaitOutcome::Exited(status) if status.success() => Ok(()),
        WaitOutcome::Exited(status) => {
            let text = read_log(&log_path);
            Err(Exit::fail(format!("FAIL: the client ended with status {status} once its window was closed:\n{text}")))
        }
        WaitOutcome::TimedOut => {
            let text = read_log(&log_path);
            Err(Exit::fail(format!("FAIL: the client did not exit once its window was closed:\n{text}")))
        }
    }
}
