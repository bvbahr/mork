//! The windowed client's visit on the base set without unpacked assets, under a virtual X server:
//! `harness run window-smoke`. Content that asks for actors must not make the assets a requirement
//! of every client; one given no `--assets`, with no default folder, leaves the actors out, says
//! so, and visits as before, while one whose `--assets` names no folder does not start.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use crate::frames::Sync;
use crate::layout::{Layout, Variant};
use crate::process::{LineWait, Supervisor, WaitOutcome, read_log};
use crate::report::{self, ClientReport, SessionState, Shot};
use crate::run::guards::{
    ClientTiming, GUARD_MARGIN, ServerTiming, client_guard, no_join_client_guard, server_guard, visit_span,
};
use crate::server::{DataDir, Server, ServerOptions};
use crate::window::{Assets, DisplayTarget, PlayerFolder, ViewTiming, WindowClient, WindowOptions};
use crate::{Done, Exit};

/// Shots after the session that each show another viewpoint: one may be of where the camera stood
/// when the session ended, so the second is the first that shows culling going on.
const ENDED_SHOTS_WANTED: usize = 2;

/// Ticks the short smoke visit listens to before its session ends and viewpoints are flown.
const SMOKE_TICKS: u64 = 10;

fn is_ended_shot(line: &str) -> bool {
    matches!(report::parse_shot(line), Some(Shot::Viewpoint { session: SessionState::Ended, .. }))
}

pub fn run(out: &mut dyn Write) -> Done {
    Supervisor::run(|| run_supervised(out))
}

fn run_supervised(out: &mut dyn Write) -> Done {
    let layout = Layout::from_env().map_err(Exit::fail)?;
    fs::create_dir_all(&layout.run_dir)?;

    let base = layout.content_dir("base").map_err(Exit::fail)?;
    let short_view_distance = layout.content_dir("short-view-distance").map_err(Exit::fail)?;
    let base_server = ServerTiming::read(&base).map_err(Exit::fail)?;
    let svd_client = ClientTiming::read(&short_view_distance).map_err(Exit::fail)?;
    let svd_view = ViewTiming::read(&short_view_distance).map_err(Exit::fail)?;

    let given_guard = no_join_client_guard();
    let visit_stay = svd_view.visit_stay(SMOKE_TICKS, base_server.tick_hz);
    let smoke_span = visit_span(1, svd_client.visit_timeout, visit_stay);
    let visit_guard = client_guard(1, svd_client.visit_timeout, visit_stay);
    // `check_missing_assets` exits before any join attempt and adds no content span.
    let server_guard = server_guard(&[smoke_span], base_server.idle_timeout);

    let server_log = layout.run_dir.join("window-smoke-server.log");
    let server = Server::start(
        &layout,
        &ServerOptions {
            variant: Variant::Linux,
            log: &server_log,
            content: &base,
            sessions: 1,
            listen: "127.0.0.1:0",
            data: DataDir::Temporary,
            guard: server_guard,
            extra_args: &[],
        },
    )?;
    let address = server.address().to_owned();

    check_missing_assets(&layout, &base, &address, given_guard)?;
    run_without_assets(&layout, &short_view_distance, &address, visit_guard)?;

    server.end(None)?;
    writeln!(out, "ok: window client without assets, its viewpoints culled after the session")?;
    Ok(())
}

/// A folder given is held to: one that is not there fails the start, before any connect.
fn check_missing_assets(layout: &Layout, base: &Path, address: &str, guard: Duration) -> Done {
    let given_log = layout.run_dir.join("window-smoke-given-client.log");
    let missing_assets = layout.run_dir.join("no-assets");
    let given = WindowClient::start(
        layout,
        &WindowOptions {
            log: &given_log,
            content: base,
            assets: Assets::Provided(missing_assets),
            display: DisplayTarget::Xvfb,
            player: PlayerFolder::Fresh,
            args: &["--ticks", "10", address],
            sync: Sync::Synced,
        },
    )?;
    let (given_outcome, _) = given.finish(guard)?;
    let given_text = read_log(&given_log);
    match given_outcome {
        WaitOutcome::Exited(status) if !status.success() => {}
        WaitOutcome::Exited(_) => {
            return Err(Exit::fail(format!(
                "FAIL: the window client started with --assets naming no folder:\n{given_text}"
            )));
        }
        WaitOutcome::TimedOut => {
            return Err(Exit::fail(format!(
                "FAIL: the window client with missing --assets timed out after {guard:?}:\n{given_text}"
            )));
        }
    }
    if !given_text
        .lines()
        .any(|line| line.starts_with("--assets ") && line.contains(" is no folder of unpacked assets"))
    {
        return Err(Exit::fail(format!(
            "FAIL: the window client did not say its --assets names no folder:\n{given_text}"
        )));
    }
    Ok(())
}

/// None given, and no default folder. Close the window once enough post-session viewpoints are
/// shot rather than flying the remaining distant/underground viewpoints that draw nothing at
/// short view distance.
fn run_without_assets(layout: &Layout, short_view_distance: &Path, address: &str, guard: Duration) -> Done {
    let viewpoints = layout.run_dir.join("window-smoke-viewpoints");
    let _ = fs::remove_dir_all(&viewpoints);
    fs::create_dir_all(&viewpoints)?;
    let viewpoints_arg = viewpoints.to_string_lossy().into_owned();

    let log = layout.run_dir.join("window-smoke-client.log");
    let mut client = WindowClient::start(
        layout,
        &WindowOptions {
            log: &log,
            content: short_view_distance,
            assets: Assets::None,
            display: DisplayTarget::Xvfb,
            player: PlayerFolder::Fresh,
            args: &["--ui-clicks", "trust", "--ticks", "10", "--viewpoint-shots", &viewpoints_arg, address],
            sync: Sync::Synced,
        },
    )?;
    let waited = client.wait_for_log(guard, |text| {
        let count = text.lines().filter(|line| is_ended_shot(line)).count();
        (count >= ENDED_SHOTS_WANTED).then_some(count)
    })?;
    match waited {
        LineWait::Found(_) => {}
        LineWait::ProcessEnded { log: text } | LineWait::TimedOut { log: text } => {
            let ended_shots = text.lines().filter(|line| is_ended_shot(line)).count();
            return Err(Exit::fail(format!(
                "FAIL: {ended_shots} viewpoints shot after the session ended, not {ENDED_SHOTS_WANTED}:\n{text}"
            )));
        }
    }
    if let Err(error) = client.close_window(layout) {
        let text = client.read_log();
        return Err(Exit::fail(format!(
            "FAIL: the window client without assets could not be closed ({}):\n{text}",
            error.said.unwrap_or_default()
        )));
    }
    let (outcome, _) = client.finish(GUARD_MARGIN)?;
    let text = read_log(&log);
    match outcome {
        WaitOutcome::Exited(status) if status.success() => {}
        WaitOutcome::Exited(status) => {
            return Err(Exit::fail(format!("FAIL: the window client without assets failed ({status}):\n{text}")));
        }
        WaitOutcome::TimedOut => {
            return Err(Exit::fail(format!(
                "FAIL: the window client without assets did not exit after close:\n{text}"
            )));
        }
    }
    if !text.lines().any(|line| line.starts_with("actors: left out, as there are no unpacked assets")) {
        return Err(Exit::fail(format!("FAIL: the window client did not say it left the actors out:\n{text}")));
    }
    if text.lines().any(|line| line.starts_with("camera: the player's eyes")) {
        return Err(Exit::fail(format!("FAIL: the scenario's camera went to the player's eyes:\n{text}")));
    }
    if text.lines().any(|line| line.starts_with("FAIL: ")) {
        return Err(Exit::fail(format!("FAIL: the visit without assets failed:\n{text}")));
    }

    // Parse the real client log through the shared report reader (`report.rs`), holding
    // `client/src`'s report lines and the reader together (PILLARS.md Agreements).
    let parsed = ClientReport::read(&text)
        .map_err(|why| Exit::fail(format!("FAIL: window-smoke client log did not parse ({why}):\n{text}")))?;
    let join_us = parsed.marks.get("connect-to-playable").copied().flatten();
    if join_us.is_none()
        || parsed.memory.and_then(|memory| memory.resident).is_none()
        || parsed.timings.is_empty()
        || parsed.frozen_memory.is_empty()
        || parsed.untimed_gpu.is_none()
        || parsed.shots.is_empty()
        || parsed.display.is_none()
    {
        return Err(Exit::fail(format!(
            "FAIL: window-smoke client log missed expected report figures (join={join_us:?}, memory={:?}, \
             timings={}, frozen={}, untimed_gpu={:?}, shots={}, display={}):\n{text}",
            parsed.memory,
            parsed.timings.len(),
            parsed.frozen_memory.len(),
            parsed.untimed_gpu,
            parsed.shots.len(),
            parsed.display.is_some()
        )));
    }
    Ok(())
}
