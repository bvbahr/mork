//! The windowed client's UI, on joins that end before the world and, for the devtools, in it, under
//! a virtual X server: `harness run window-ui`. The client presses the base UI mod's buttons as a
//! player would, through the UI's input, and shoots each screen it presses one on into the run's
//! `window-ui-shots` folder. Every process guard is derived from compiled content plus
//! `guards::GUARD_MARGIN`.

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::frames::Sync;
use crate::layout::{Layout, Variant};
use crate::picture::{Picture, Rgb};
use crate::process::{Supervisor, WaitOutcome, read_log};
use crate::report::{ClientReport, parse_frozen_memory};
use crate::run::guards::{
    ClientTiming, SLOWEST_UI_REFRESH_HZ, ServerTiming, client_guard, no_join_client_guard, read_json, server_guard,
    session_slots, ticks_span, visit_attempts, visit_span,
};
use crate::server::{DataDir, Server, ServerOptions, Sessions, kept_address};
use crate::window::{Assets, DisplayTarget, PlayerFolder, WindowClient, WindowOptions};
use crate::{Done, Exit, sys};

/// Short visit length passed via `--ticks` for the UI scenarios.
const VISIT_TICKS: u64 = 10;

/// Scripted `--ui-clicks` for each joining scenario; shared between the client arguments and
/// `Guards::derive` so a scenario's clicks and its attempt count cannot disagree.
const DECLINED_CLICKS: &str = "trust,retry,quit";
/// The pane's runs see from the player's eyes, looking down at the ground about them, so that their shots show the
/// world the choices change behind the pane, and the mark on the block in reach. The run short of memory looks down
/// too, seen from a viewpoint.
const LOOK_DOWN: &str = "-0.15";
/// After the devtools' keys, the view settings pane: Tab to the nearer view distance, then to a finer coarse step and
/// the nearest fog, each pressed with Space, and close it.
const TRUSTED_CLICKS: &str = "leave,retry,trust,key:devtools,key:F,key:F,key:N,key:N,key:devtools,\
     key:view,key:tab,key:space,key:tab,key:tab,key:space,key:tab,key:tab,key:tab,key:space,key:view";
/// The restart on the same player folder, walking forward from the start: fly, look at the pane, take the default view
/// distance, stand and close it, so that the client rejoins; then look at the pane again. Standing waits, so that the
/// player is well away from where they were put first; the close waits for them to have stopped, so that where they
/// leave is where the server has them; and the pane's next opening waits, so that the rejoined world has come in before
/// the pane is over it.
const RESTART_CLICKS: &str = "key:devtools,key:F,key:devtools,key:view,key:tab,key:tab,key:space,stand@60,\
     key:view@120,key:view@60,key:escape";
/// The least the restarted player has walked, in metres, when they rejoin.
const RESTART_WALKED_METRES: f64 = 2.0;
/// The most they go on, in metres, from standing to leaving: a flyer glides on to a stop.
const RESTART_STOPPING_METRES: f64 = 2.0;
/// The most the rejoined player is from where they left, in metres, across and upwards: a voxel.
const REJOIN_OFF_METRES: f64 = 0.5;
/// The most they are below it. A character comes back walking, so one who left in flight falls until the client
/// first shows them and asks for flight again, the further the slower the host. The script's flight ends at a step
/// 26 m out, over ground 2 m below the height it sets out at.
const REJOIN_FALL_METRES: f64 = 2.0;
/// The height of that ground, on the base set's seed: nobody is put below it, however high they left.
const REJOIN_FLOOR_METRES: f64 = -16.5;
/// The restart's joins of the server: the first, and the rejoin's leave and join.
const RESTART_WAITS: u32 = 3;
const CHANGED_CLICKS: &str = "quit";
const UNFORGOTTEN_CLICKS: &str = "known-server,forget,quit";
const FORGET_CLICKS: &str = "known-server,back,known-server,forget,retry,trust,key:devtools,key:F,key:escape";
const UNUSABLE_CLICKS: &str = "quit";
/// The key is pressed in the world, where its shot holds the notice, once the ground the player looks at is drawn.
const SHORT_MEMORY_CLICKS: &str = "trust,key:devtools@20";
const REFUSED_STORE_CLICKS: &str = "trust,quit";
/// Frames the refused join's screens are held up: the server must have ended while the failure is still read.
const REFUSED_STORE_HOLD_FRAMES: u64 = 300;

/// Content-derived hang guards for every server and windowed client in `window-ui`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Guards {
    declined_client: Duration,
    declined_server: Duration,
    trusted_client: Duration,
    restart_client: Duration,
    trusted_server: Duration,
    short_memory_client: Duration,
    refused_store_client: Duration,
    changed_client: Duration,
    unforgotten_client: Duration,
    forget_client: Duration,
    changed_server: Duration,
    unusable_client: Duration,
    unusable_server: Duration,
    no_join_client: Duration,
}

impl Guards {
    fn derive(
        base_client: ClientTiming,
        base_server: ServerTiming,
        skewed_server: ServerTiming,
        svd_client: ClientTiming,
        playtest_server: ServerTiming,
    ) -> Self {
        let declined_attempts = visit_attempts(DECLINED_CLICKS);
        let declined_span = visit_span(declined_attempts, base_client.visit_timeout, Duration::ZERO);
        let declined_client = client_guard(declined_attempts, base_client.visit_timeout, Duration::ZERO);
        let declined_server = server_guard(&[declined_span], skewed_server.idle_timeout);

        let trusted_attempts = visit_attempts(TRUSTED_CLICKS);
        let trusted_stay = ticks_span(VISIT_TICKS, base_server.tick_hz);
        let trusted_span = visit_span(trusted_attempts, svd_client.visit_timeout, trusted_stay);
        let trusted_client = client_guard(trusted_attempts, svd_client.visit_timeout, trusted_stay);
        // The restart's held keys are held at the slowest refresh.
        let restart_stay = trusted_stay.saturating_add(ticks_span(held_frames(RESTART_CLICKS), SLOWEST_UI_REFRESH_HZ));
        let restart_span = visit_span(RESTART_WAITS, svd_client.visit_timeout, restart_stay);
        let restart_client = client_guard(RESTART_WAITS, svd_client.visit_timeout, restart_stay);
        // The trusted server serves the restart, the short and the refused joins after the trusted one.
        let short_attempts = visit_attempts(SHORT_MEMORY_CLICKS);
        let short_stay =
            trusted_stay.saturating_add(ticks_span(held_frames(SHORT_MEMORY_CLICKS), SLOWEST_UI_REFRESH_HZ));
        let short_span = visit_span(short_attempts, svd_client.visit_timeout, short_stay);
        let short_memory_client = client_guard(short_attempts, svd_client.visit_timeout, short_stay);
        let refused_attempts = visit_attempts(REFUSED_STORE_CLICKS);
        let refused_held = ticks_span(REFUSED_STORE_HOLD_FRAMES * 2, SLOWEST_UI_REFRESH_HZ);
        let refused_span = visit_span(refused_attempts, svd_client.visit_timeout, refused_held);
        let refused_store_client = client_guard(refused_attempts, svd_client.visit_timeout, refused_held);
        let trusted_server =
            server_guard(&[trusted_span, restart_span, short_span, refused_span], base_server.idle_timeout);

        let changed_attempts = visit_attempts(CHANGED_CLICKS);
        let changed_span = visit_span(changed_attempts, base_client.visit_timeout, Duration::ZERO);
        let changed_client = client_guard(changed_attempts, base_client.visit_timeout, Duration::ZERO);
        let unforgotten_attempts = visit_attempts(UNFORGOTTEN_CLICKS);
        let unforgotten_span = visit_span(unforgotten_attempts, base_client.visit_timeout, Duration::ZERO);
        let unforgotten_client = client_guard(unforgotten_attempts, base_client.visit_timeout, Duration::ZERO);
        let forget_attempts = visit_attempts(FORGET_CLICKS);
        let forget_stay = ticks_span(VISIT_TICKS, playtest_server.tick_hz);
        let forget_span = visit_span(forget_attempts, svd_client.visit_timeout, forget_stay);
        let forget_client = client_guard(forget_attempts, svd_client.visit_timeout, forget_stay);
        // `changed` serves three windowed clients in turn on one session, so its guard covers all
        // three spans in order plus one margin.
        let changed_server = server_guard(&[changed_span, unforgotten_span, forget_span], playtest_server.idle_timeout);

        let unusable_attempts = visit_attempts(UNUSABLE_CLICKS);
        let unusable_span = visit_span(unusable_attempts, base_client.visit_timeout, Duration::ZERO);
        let unusable_client = client_guard(unusable_attempts, base_client.visit_timeout, Duration::ZERO);
        let unusable_server = server_guard(&[unusable_span], base_server.idle_timeout);

        let no_join_client = no_join_client_guard();

        Self {
            declined_client,
            declined_server,
            trusted_client,
            restart_client,
            trusted_server,
            short_memory_client,
            refused_store_client,
            changed_client,
            unforgotten_client,
            forget_client,
            changed_server,
            unusable_client,
            unusable_server,
            no_join_client,
        }
    }
}

/// Temporarily removes write permission from a directory (`chmod a-w`) and restores its original
/// mode on drop so a failed or signalled run never leaves a player folder unwritable.
struct ReadOnlyDir {
    path: PathBuf,
    original_mode: u32,
}

impl ReadOnlyDir {
    fn lock(path: &Path) -> Result<Self, Exit> {
        let original_mode = fs::metadata(path)?.permissions().mode();
        fs::set_permissions(path, fs::Permissions::from_mode(original_mode & !0o222))?;
        Ok(Self { path: path.to_owned(), original_mode })
    }
}

impl Drop for ReadOnlyDir {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.path, fs::Permissions::from_mode(self.original_mode));
    }
}

fn fail(why: impl std::fmt::Display, log: &str) -> Exit {
    Exit::fail(format!("FAIL: {why}:\n{log}"))
}

/// Holds the visit's whole log to the shared report reader (`report.rs`, PILLARS.md Agreements), so that a line
/// `client/src` prints for drawing and the reader cannot disagree unseen, and requires the frozen session's
/// actors record with the table `slots` that the visit's server and crowd give: the visit has assets, so it
/// draws.
fn check_report(log: &str, slots: u64) -> Result<(), String> {
    let report = ClientReport::read(log).map_err(|why| format!("the visit's log did not parse ({why})"))?;
    match report.session_actors {
        Some(actors) if actors.slots == slots && actors.bytes > 0 => Ok(()),
        Some(actors) => Err(format!(
            "the session's actors table holds {} slots over {} bytes, not {slots} slots over some bytes",
            actors.slots, actors.bytes
        )),
        None => Err(format!("the log has no memory session actors record, for {slots} slots")),
    }
}

/// The trusted visit's pane took a nearer view distance, another coarse step and another fog, within the session it
/// held, so it was kept and no rejoin happened.
fn check_pane_choices(log: &str) -> Result<(), String> {
    let chosen: Vec<&str> = log.lines().filter(|line| line.starts_with("view settings: chose ")).collect();
    let expected = [
        "view settings: chose distance offer 1",
        "view settings: chose coarse offer 1",
        "view settings: chose fog offer 1",
    ];
    if chosen != expected {
        return Err(format!("the pane's keys did not choose as pressed: {}", chosen.join(";")));
    }
    if !log.lines().any(|line| line.starts_with("view settings: kept in ")) {
        return Err("closing the pane did not keep the choice".into());
    }
    if log.lines().any(|line| line.starts_with("rejoin")) {
        return Err("a choice within the session's view distance rejoined".into());
    }
    Ok(())
}

/// The actors' arrays are frozen once, at some bytes, before the first session's block, and those bytes are in the
/// footprints both sessions are frozen at: apart from the session's own block, each comes to the footprints before
/// the arrays and the arrays.
fn check_frozen_over_rejoin(log: &str) -> Result<(), String> {
    let frozen: Vec<_> = log.lines().filter_map(parse_frozen_memory).collect();
    let arrays = frozen.iter().filter(|(block, _)| *block == "actors").count();
    let first_session = frozen.iter().position(|(block, _)| *block == "session").unwrap_or(frozen.len());
    let at = frozen[..first_session].iter().position(|(block, _)| *block == "actors");
    let (1, Some(at)) = (arrays, at) else {
        return Err(format!("the actors' arrays were frozen {arrays} times, not once before the first session"));
    };
    let bytes = frozen[at].1.block_bytes;
    if bytes == 0 {
        return Err("the actors' arrays were frozen at no bytes".into());
    }
    let with_arrays = at.checked_sub(1).map_or(0, |before| frozen[before].1.footprints_bytes).saturating_add(bytes);
    let apart: Vec<u64> = frozen
        .iter()
        .filter(|(block, _)| *block == "session")
        .map(|(_, at)| at.footprints_bytes.saturating_sub(at.block_bytes))
        .collect();
    match apart[..] {
        [first, second] if first == with_arrays && second == with_arrays => Ok(()),
        _ => Err(format!(
            "apart from their own blocks the sessions' footprints are not the {with_arrays} bytes with the actors' \
             arrays: {apart:?}"
        )),
    }
}

/// The restart's log: a join at the kept 8 m, a rejoin at the default 16 m with each session's figures, the walk's
/// report and a profile written between them, and the player flying again where they left.
fn check_rejoin(log: &str, slots: u64) -> Result<(), String> {
    let held: Vec<(u64, &str)> = log
        .lines()
        .filter_map(|line| line.strip_prefix("holding a session of "))
        .filter_map(|rest| rest.split_once(" bytes").and_then(|(bytes, rest)| Some((bytes.parse().ok()?, rest))))
        .collect();
    let [(first, kept), (second, longer)] = held[..] else {
        return Err(format!("the client held {} sessions, not two", held.len()));
    };
    if !kept.contains(": 8 m each way")
        || !kept.contains("coarser from 3 m and 5 m")
        || !kept.contains("fog from 4 m to 8 m")
    {
        return Err(format!("the restart did not join with the kept view distance, coarse steps and fog:{kept}"));
    }
    if !longer.contains(": 16 m each way") || !longer.contains("coarser from 6 m and 10 m") || second <= first {
        return Err(format!("the rejoin's session is not the longer one's: {second} bytes after {first}:{longer}"));
    }
    let (before, after) = log
        .split_once("\nrejoining the server for the view distance\n")
        .ok_or("closing the pane on a longer view distance did not rejoin")?;
    check_report(before, slots)?;
    check_report(after, slots)?;
    check_frozen_over_rejoin(log)?;
    let ends = |prefix: &str| {
        let line = log.lines().find_map(|line| line.strip_prefix(prefix))?;
        let place: Vec<f64> = line.split(' ').filter_map(|metres| metres.parse().ok()).collect();
        <[f64; 3]>::try_from(place).ok()
    };
    let started = ends("player: first placed at ").ok_or("the client did not say where it was first placed")?;
    let left = ends("rejoin: left at ").ok_or("the client did not say where it left")?;
    let placed = ends("rejoin: placed at ").ok_or("the client did not say where it was placed")?;
    let stood = ends("player: stood at ").ok_or("the client did not say where it stood")?;
    let went_on = (left[0] - stood[0]).hypot(left[2] - stood[2]);
    if went_on > RESTART_STOPPING_METRES {
        return Err(format!("the player went on {went_on:.2} m from standing at {stood:?} to leaving at {left:?}"));
    }
    let walked = (left[0] - started[0]).hypot(left[2] - started[2]);
    if walked < RESTART_WALKED_METRES {
        return Err(format!("the player walked {walked:.2} m from {started:?} before rejoining at {left:?}"));
    }
    check_placed(left, placed)?;
    let count = |text: &str, prefix: &str| text.lines().filter(|line| line.starts_with(prefix)).count();
    if count(before, "movement: mode fly") != 1 || count(after, "movement: mode fly") != 1 {
        return Err("the player did not fly before the rejoin and again after it".into());
    }
    if count(before, "profile written: ") != 1 || count(before, "walk ") == 0 {
        return Err("the rejoin did not write the walk's report and a profile".into());
    }
    for mark in ["joined", "first-chunk", "playable"] {
        if count(after, &format!("mark rejoin-to-{mark}: ")) != 1
            || count(before, &format!("mark connect-to-{mark}: ")) != 1
        {
            return Err(format!("the rejoin's time to {mark} is not marked apart from the join's"));
        }
    }
    Ok(())
}

/// Whether the rejoin put the player where they left, or below it by no more than they can have fallen since.
fn check_placed(left: [f64; 3], placed: [f64; 3]) -> Result<(), String> {
    let across = [0, 2].iter().any(|&axis| (placed[axis] - left[axis]).abs() > REJOIN_OFF_METRES);
    let rose = placed[1] - left[1] > REJOIN_OFF_METRES;
    let fell = left[1] - placed[1] > REJOIN_FALL_METRES || placed[1] < REJOIN_FLOOR_METRES;
    if across || rose || fell {
        return Err(format!("the player left at {left:?} and was placed at {placed:?}"));
    }
    Ok(())
}

/// The restart's profiles: the rejoin's, and the quit's counted anew for the view distance it ended at.
fn check_profiles(folder: &Path) -> Result<(), String> {
    let unreadable = |error: std::io::Error| format!("{}: {error}", folder.display());
    let mut texts = Vec::new();
    for entry in fs::read_dir(folder).map_err(unreadable)? {
        texts.push(fs::read_to_string(entry.map_err(unreadable)?.path()).map_err(unreadable)?);
    }
    let made =
        |cause: &str| texts.iter().find(|text| text.lines().any(|line| line.strip_prefix("cause ") == Some(cause)));
    let (Some(rejoin), Some(quit), 2) = (made("rejoin"), made("quit"), texts.len()) else {
        return Err(format!("the restart wrote {} profiles, not a rejoin's and a quit's", texts.len()));
    };
    crate::profile::check_counted_anew(rejoin, quit)
}

/// The frames `clicks` holds its steps for, the `@FRAMES` they end in summed.
fn held_frames(clicks: &str) -> u64 {
    clicks.split(',').filter_map(|step| step.split_once('@')?.1.parse::<u64>().ok()).sum()
}

fn require_shot(path: &Path, description: &str, log: &str) -> Done {
    if fs::metadata(path).is_ok_and(|meta| meta.len() > 0) { Ok(()) } else { Err(fail(description, log)) }
}

/// The tools' keys on the open panel switched flight and then noclip on and off, each granted.
fn check_modes(log: &str) -> Result<(), String> {
    let modes: Vec<&str> = log
        .lines()
        .filter(|line| {
            (line.starts_with("devtools: ") && line.contains(" asks for mode")) || line.starts_with("movement: mode")
        })
        .collect();
    let expected = [
        "devtools: flight asks for mode fly",
        "movement: mode fly",
        "devtools: flight asks for mode walk",
        "movement: mode walk",
        "devtools: noclip asks for mode fly_through",
        "movement: mode fly_through",
        "devtools: noclip asks for mode walk",
        "movement: mode walk",
    ];
    if modes == expected {
        return Ok(());
    }
    Err(format!(
        "the tools' keys on the open panel did not switch flight and noclip on and off, each granted: {}",
        modes.join(";")
    ))
}

/// The aimed block's mark as a set's look colours it, opaque in the sets these runs look for it in.
struct MarkColours {
    outline: Rgb,
    side: Rgb,
}

impl MarkColours {
    fn read(content: &Path) -> Result<Self, String> {
        let path = content.join("ui.json");
        let ui = read_json(&path)?;
        let colour = |part: &str| {
            let at = format!("/look/crosshair/block_mark/{part}/colour");
            let channels = ui.pointer(&at).and_then(|value| serde_json::from_value::<Rgb>(value.clone()).ok());
            channels.ok_or_else(|| format!("{}: {at} is no colour", path.display()))
        };
        Ok(Self { outline: colour("outline")?, side: colour("side")? })
    }

    /// From the player's eyes, which look at the ground in reach: the side aimed at in the middle of the picture,
    /// and the outline about it.
    fn check_marked(&self, eyes: &Picture) -> Result<(), String> {
        let (middle, outlined) = (eyes.middle(), eyes.count(self.outline));
        if middle != self.side {
            return Err(format!("the side aimed at is not marked: the middle is {middle:?}, not {:?}", self.side));
        }
        if outlined == 0 {
            return Err(format!("the block aimed at has no outline of {:?}", self.outline));
        }
        Ok(())
    }

    /// From a viewpoint, whose camera aims at nothing, whatever the player's eyes do.
    fn check_unmarked(&self, viewpoint: &Picture) -> Result<(), String> {
        let marked = viewpoint.count(self.outline) + viewpoint.count(self.side);
        if marked == 0 { Ok(()) } else { Err(format!("a viewpoint shows the player's mark, on {marked} pixels")) }
    }
}

fn matches_cache_unusable_line(line: &str, cache_file: &str) -> bool {
    let prefix = format!("the content cache in {cache_file} cannot be written: {cache_file}/content/");
    let Some(rest) = line.strip_prefix(&prefix) else {
        return false;
    };
    let Some(before_paren) = rest.strip_suffix(')') else {
        return false;
    };
    let Some((_, code)) = before_paren.rsplit_once("(os error ") else {
        return false;
    };
    !code.is_empty() && code.bytes().all(|byte| byte.is_ascii_digit())
}

struct ClientRun<'a> {
    name: &'a str,
    content: &'a Path,
    shots_dir: &'a Path,
    extra_args: &'a [&'a str],
    address: &'a str,
    guard: Duration,
    expected_status: i32,
}

struct Context<'a> {
    layout: Layout,
    shots: PathBuf,
    base: PathBuf,
    skewed: PathBuf,
    short_view_distance: PathBuf,
    memory_short: PathBuf,
    view_choices: PathBuf,
    playtest: PathBuf,
    visit_ticks_arg: String,
    guards: Guards,
    /// The slots the trusted visit's drawn-actors table holds (`session_slots`).
    trusted_slots: u64,
    out: &'a mut dyn Write,
}

impl Context<'_> {
    fn serve(&self, name: &str, sessions: u32, listen: &str, content: &Path, guard: Duration) -> Result<Server, Exit> {
        let log = self.layout.run_dir.join(format!("window-ui-{name}-server.log"));
        Server::start(
            &self.layout,
            &ServerOptions {
                variant: Variant::Linux,
                log: &log,
                content,
                sessions,
                listen,
                data: DataDir::Temporary,
                guard,
                extra_args: &[],
            },
        )
    }

    fn run_client(&self, spec: &ClientRun<'_>) -> Result<(PathBuf, String), Exit> {
        let (log, client) = self.start_client(spec)?;
        let text = Self::finish_client(spec, client, &log)?;
        Ok((log, text))
    }

    fn start_client(&self, spec: &ClientRun<'_>) -> Result<(PathBuf, WindowClient), Exit> {
        let log = self.layout.run_dir.join(format!("window-ui-{}-client.log", spec.name));
        let shots_arg = spec.shots_dir.to_string_lossy().into_owned();
        let mut args = Vec::with_capacity(spec.extra_args.len() + 3);
        args.push("--ui-shots");
        args.push(&shots_arg);
        args.extend_from_slice(spec.extra_args);
        args.push(spec.address);

        let client = WindowClient::start(
            &self.layout,
            &WindowOptions {
                log: &log,
                content: spec.content,
                assets: Assets::Default,
                display: DisplayTarget::Xvfb,
                player: PlayerFolder::Fresh,
                args: &args,
                sync: Sync::Synced,
            },
        )?;
        Ok((log, client))
    }

    fn finish_client(spec: &ClientRun<'_>, client: WindowClient, log: &Path) -> Result<String, Exit> {
        let (outcome, _) = client.finish(spec.guard)?;
        let text = read_log(log);
        match outcome {
            WaitOutcome::Exited(status) if status.code() == Some(spec.expected_status) => Ok(text),
            WaitOutcome::Exited(status) => {
                let actual = status.code().map_or_else(|| status.to_string(), |code| code.to_string());
                Err(fail(format!("the client ended with status {actual}, not {}", spec.expected_status), &text))
            }
            WaitOutcome::TimedOut => Err(fail(format!("the client timed out after {:?}", spec.guard), &text)),
        }
    }

    /// The server's content wants an asset pack the client's asset folder lacks, so the client
    /// declines the join at its content stage, each time, for `asset_pack_missing`.
    fn phase_declined(&mut self) -> Done {
        let server = self.serve("declined", 2, "127.0.0.1:0", &self.skewed, self.guards.declined_server)?;
        let (_, log) = self.run_client(&ClientRun {
            name: "declined",
            content: &self.base,
            shots_dir: &self.shots,
            extra_args: &["--ticks", &self.visit_ticks_arg, "--ui-clicks", DECLINED_CLICKS],
            address: server.address(),
            guard: self.guards.declined_client,
            expected_status: 0,
        })?;
        let declined_count =
            log.lines().filter(|line| line.starts_with("declined: ") && line.contains("art your game lacks")).count();
        if declined_count != 2 {
            return Err(fail("the client did not decline twice", &log));
        }
        if !log.lines().any(|line| {
            line.starts_with("the server's content cannot be held here: ") && line.contains("skelly.skewed")
        }) {
            return Err(fail("the client's log does not name the pack it lacks", &log));
        }
        if !log.lines().any(|line| line.starts_with("ui: clicked retry")) {
            return Err(fail("retry was not clicked", &log));
        }
        if !log.lines().any(|line| line.starts_with("retrying the join")) {
            return Err(fail("retry did not join again", &log));
        }
        if !log.lines().any(|line| line.starts_with("ui: the player quit")) {
            return Err(fail("quit did not end the client", &log));
        }
        server.end(Some(Sessions { started: 2, clean: 0, declined: 2, lost: 0 }))?;
        writeln!(self.out, "ok: window UI declined, retried and quit")?;
        Ok(())
    }

    /// The player trusts a new server; once in the world, that visit opens the devtools panel by
    /// the keyboard alone, switches flight and then noclip on and off, and closes it. Returns `(address,
    /// trusting_player)` for the changed-key phases.
    fn phase_trusted(&mut self) -> Result<(String, PathBuf), Exit> {
        let server = self.serve("trusted", 5, &kept_address()?, &self.base, self.guards.trusted_server)?;
        let address = server.address().to_owned();
        let shot_path = self.layout.run_dir.join("window-ui-trusted.png");
        let shot_arg = shot_path.to_string_lossy().into_owned();
        let eyes_path = self.layout.run_dir.join("window-ui-trusted-eyes.png");
        let eyes_arg = eyes_path.to_string_lossy().into_owned();
        // Software rendering draws the base view distance a few frames a second, so in-world
        // visits use `short-view-distance` (L-BYCWSZLDV5GKW3NJ); `--shot` makes the client quit
        // after the visit (L-YRNJK3TXR3K7JSKU).
        let (log_path, log) = self.run_client(&ClientRun {
            name: "trusted",
            content: &self.view_choices,
            shots_dir: &self.shots,
            extra_args: &[
                "--ticks",
                &self.visit_ticks_arg,
                "--ui-clicks",
                TRUSTED_CLICKS,
                "--shot",
                &shot_arg,
                "--eyes",
                &eyes_arg,
                "--pitch",
                LOOK_DOWN,
            ],
            address: &address,
            guard: self.guards.trusted_client,
            expected_status: 0,
        })?;
        let trusting_player = Layout::player_folder(&log_path);

        if !log.lines().any(|line| line.starts_with("not trusting the server's key")) {
            return Err(fail("leaving did not refuse the key", &log));
        }
        let asked_count = log.lines().filter(|line| line.starts_with("the server's key is new to this player")).count();
        if asked_count != 2 {
            return Err(fail("the player was not asked again", &log));
        }
        if !log.lines().any(|line| line.starts_with("trusting the server's key")) {
            return Err(fail("trusting did not take the key", &log));
        }
        if !log.lines().any(|line| line.starts_with("joined")) {
            return Err(fail("the client did not join once it trusted the server", &log));
        }
        check_report(&log, self.trusted_slots).map_err(|why| fail(why, &log))?;
        if !log.lines().any(|line| line.starts_with("ui: devtools panel opened")) {
            return Err(fail("the devtools key did not open the panel", &log));
        }
        check_modes(&log).map_err(|why| fail(why, &log))?;
        if !log.lines().any(|line| line.starts_with("ui: devtools panel closed")) {
            return Err(fail("the devtools key did not close the panel", &log));
        }
        check_pane_choices(&log).map_err(|why| fail(why, &log))?;
        if !read_log(server.log()).lines().any(|line| line == "devtools grant everyone") {
            return Err(fail("the base server did not say it grants its devtools to everyone", &log));
        }
        MarkColours::read(&self.view_choices)
            .and_then(|mark| mark.check_marked(&Picture::read(&eyes_path)?))
            .map_err(|why| fail(why, &log))?;
        self.check_restart(&address, &trusting_player)?;
        self.check_short_memory(&server)?;
        self.check_refused_store(server)?;
        for stage in ["trust", "untrusted"] {
            require_shot(&self.shots.join(format!("{stage}.png")), &format!("no shot of the {stage} screen"), &log)?;
        }
        for shot in ["playing-5-F", "playing-6-F", "playing-7-N", "playing-8-N", "playing-9-devtools"] {
            require_shot(
                &self.shots.join(format!("{shot}.png")),
                &format!("no shot of the devtools panel at {shot}"),
                &log,
            )?;
        }
        writeln!(self.out, "ok: window UI asked to trust, left, was asked again and trusted")?;
        writeln!(
            self.out,
            "ok: window UI marked the block and the side aimed at from the eyes, and from no viewpoint"
        )?;
        writeln!(
            self.out,
            "ok: window UI's view settings pane chose a nearer view, coarse steps and fog, and kept them"
        )?;
        writeln!(
            self.out,
            "ok: window UI's devtools panel opened, switched flight and noclip on and off and closed, by the keyboard alone"
        )?;
        Ok((address, trusting_player))
    }

    /// The trusting player's next start: their kept choice is the session's from the join on. They fly, take the
    /// default view distance, which is past that session, and close the pane, so that the client joins again where
    /// they stood, flying as before.
    fn check_restart(&mut self, address: &str, trusting_player: &Path) -> Done {
        let shots = self.shots.join("restart");
        fs::create_dir_all(&shots)?;
        let shot_arg = self.layout.run_dir.join("window-ui-restart.png").to_string_lossy().into_owned();
        let eyes_arg = self.layout.run_dir.join("window-ui-restart-eyes.png").to_string_lossy().into_owned();
        let player_arg = trusting_player.to_string_lossy().into_owned();
        let (_, log) = self.run_client(&ClientRun {
            name: "restart",
            content: &self.view_choices,
            shots_dir: &shots,
            extra_args: &[
                "--ticks",
                &self.visit_ticks_arg,
                "--ui-clicks",
                RESTART_CLICKS,
                "--eyes",
                &eyes_arg,
                "--pitch",
                LOOK_DOWN,
                "--hold",
                "forward",
                "--player",
                &player_arg,
                "--shot",
                &shot_arg,
            ],
            address,
            guard: self.guards.restart_client,
            expected_status: 0,
        })?;
        check_rejoin(&log, self.trusted_slots).map_err(|why| fail(why, &log))?;
        check_profiles(&trusting_player.join("profiles")).map_err(|why| fail(why, &log))?;
        writeln!(
            self.out,
            "ok: window UI restarted with the choice kept and rejoined for a longer view where it stood"
        )?;
        Ok(())
    }

    /// A client whose budget holds no session of the view distance it asks for joins at a shorter one, and is told
    /// that its memory is why; the shot of the key it then presses holds the notice.
    fn check_short_memory(&mut self, server: &Server) -> Done {
        let shots = self.shots.join("memory-notice");
        fs::create_dir_all(&shots)?;
        let shot_arg = self.layout.run_dir.join("window-ui-memory-notice.png").to_string_lossy().into_owned();
        let (_, log) = self.run_client(&ClientRun {
            name: "memory-notice",
            content: &self.memory_short,
            shots_dir: &shots,
            // `--shot` makes the client quit after the visit.
            extra_args: &[
                "--ticks",
                &self.visit_ticks_arg,
                "--ui-clicks",
                SHORT_MEMORY_CLICKS,
                "--pitch",
                LOOK_DOWN,
                "--shot",
                &shot_arg,
            ],
            address: server.address(),
            guard: self.guards.short_memory_client,
            expected_status: 0,
        })?;
        let told = "view distance in use 16 m by 16 m, the session's 16 m by 16 m, the player's 64 m by 48 m, \
                    kept short by memory";
        if !log.lines().any(|line| line == told) {
            return Err(fail("the client did not join short of its view distance for its memory", &log));
        }
        let notice = shots.join("playing-2-devtools.png");
        require_shot(&notice, "no shot of the memory notice", &log)?;
        MarkColours::read(&self.memory_short)
            .and_then(|mark| mark.check_unmarked(&Picture::read(&notice)?))
            .map_err(|why| fail(why, &log))?;
        writeln!(self.out, "ok: window UI joined short of its view distance and shot the notice saying memory")?;
        Ok(())
    }

    /// A join that ends for the client's own store, as a GPU out of memory ends it, gives its seat back at once:
    /// the server, which ends with its third session, ends while the player still reads the failure. The first
    /// client's refusal of the key cost it no session: its connection closed before one would start.
    fn check_refused_store(&mut self, server: Server) -> Done {
        let shots = self.shots.join("refused-store");
        fs::create_dir_all(&shots)?;
        let hold = REFUSED_STORE_HOLD_FRAMES.to_string();
        let address = server.address().to_owned();
        let spec = ClientRun {
            name: "refused-store",
            content: &self.short_view_distance,
            shots_dir: &shots,
            extra_args: &[
                "--ticks",
                &self.visit_ticks_arg,
                "--ui-clicks",
                REFUSED_STORE_CLICKS,
                "--ui-hold",
                &hold,
                "--refuse-store",
            ],
            address: &address,
            guard: self.guards.refused_store_client,
            expected_status: 0,
        };
        let (log_path, client) = self.start_client(&spec)?;
        server.end(Some(Sessions { started: 5, clean: 5, declined: 0, lost: 0 }))?;
        let then = read_log(&log_path);
        if then.lines().any(|line| line.starts_with("ui: clicked quit")) {
            return Err(fail("the server's seat was free only once the player quit", &then));
        }
        let log = Self::finish_client(&spec, client, &log_path)?;
        if !log.lines().any(|line| line == "FAIL: no room on the GPU for the terrain") {
            return Err(fail("the client did not fail the join for its store", &log));
        }
        require_shot(&shots.join("failed.png"), "no shot of the failed screen", &log)?;
        writeln!(self.out, "ok: window UI gave its seat back as its store was refused")?;
        Ok(())
    }

    /// A new server on the same address with a key of its own, serving the playtest set, which grants
    /// devtools to nobody: the earlier clients are refused before reaching its content, and the third
    /// forgets the old key, trusts afresh, and checks the denied devtools panel.
    fn phase_changed_and_forget(&mut self, address: &str, trusting_player: &Path) -> Done {
        let server = self.serve("changed", 1, address, &self.playtest, self.guards.changed_server)?;
        let player_arg = trusting_player.to_string_lossy().into_owned();
        let known_servers = trusting_player.join("known_servers").to_string_lossy().into_owned();

        self.check_changed_refused(address, &player_arg, &known_servers)?;
        if !sys::is_root() {
            self.check_unforgotten(address, trusting_player, &player_arg, &known_servers)?;
        }
        self.check_forget_and_denied_devtools(address, &player_arg, server)
    }

    /// Plain refusal: the later `--player` is the one the client takes.
    fn check_changed_refused(&mut self, address: &str, player_arg: &str, known_servers: &str) -> Done {
        let (_, log) = self.run_client(&ClientRun {
            name: "changed",
            content: &self.base,
            shots_dir: &self.shots,
            extra_args: &["--ticks", &self.visit_ticks_arg, "--ui-clicks", CHANGED_CLICKS, "--player", player_arg],
            address,
            guard: self.guards.changed_client,
            expected_status: 0,
        })?;
        if !log.lines().any(|line| line.starts_with("the server's key changed: it offers")) {
            return Err(fail("the client did not refuse the changed key", &log));
        }
        if !log.lines().any(|line| line.starts_with("ui: the player quit")) {
            return Err(fail("quit did not end the client", &log));
        }
        if log.lines().any(|line| line.starts_with("joined")) {
            return Err(fail("the client joined a server whose key changed", &log));
        }
        require_shot(&self.shots.join("changed.png"), "no shot of the changed screen", &log)?;
        if !log.contains(known_servers) {
            return Err(fail("the client did not say where the trusted key is kept", &log));
        }
        writeln!(self.out, "ok: window UI refused a changed key")?;
        Ok(())
    }

    /// A key the player cannot forget (read-only player folder): shots go into their own folder so
    /// `shots/changed.png` stays the plain refusal (L-G43VZPUGZADF4NJD).
    fn check_unforgotten(
        &mut self,
        address: &str,
        trusting_player: &Path,
        player_arg: &str,
        known_servers: &str,
    ) -> Done {
        let unforgotten_shots = self.shots.join("unforgotten");
        fs::create_dir_all(&unforgotten_shots)?;
        let log = {
            let _locked = ReadOnlyDir::lock(trusting_player)?;
            let (_, log) = self.run_client(&ClientRun {
                name: "unforgotten",
                content: &self.base,
                shots_dir: &unforgotten_shots,
                extra_args: &[
                    "--ticks",
                    &self.visit_ticks_arg,
                    "--ui-clicks",
                    UNFORGOTTEN_CLICKS,
                    "--player",
                    player_arg,
                ],
                address,
                guard: self.guards.unforgotten_client,
                expected_status: 0,
            })?;
            log
        };
        let needle =
            format!("could not forget the key trusted at {address}: {known_servers} could not be read or written");
        if !log.contains(&needle) {
            return Err(fail("the client did not say the key could not be forgotten", &log));
        }
        if log.lines().any(|line| line.starts_with("forgot the key")) {
            return Err(fail("the client forgot a key it could not write away", &log));
        }
        for stage in ["changed", "known-server", "known-servers-unusable"] {
            require_shot(
                &unforgotten_shots.join(format!("{stage}.png")),
                &format!("no shot of the {stage} screen"),
                &log,
            )?;
        }
        writeln!(self.out, "ok: window UI named the file when a key could not be forgotten")?;
        Ok(())
    }

    /// Forget the old key, trust afresh, and verify devtools are denied and close on Escape.
    fn check_forget_and_denied_devtools(&mut self, address: &str, player_arg: &str, server: Server) -> Done {
        let forget_shots = self.shots.join("forget");
        fs::create_dir_all(&forget_shots)?;
        let shot_path = self.layout.run_dir.join("window-ui-forget.png");
        let shot_arg = shot_path.to_string_lossy().into_owned();
        let (_, log) = self.run_client(&ClientRun {
            name: "forget",
            content: &self.short_view_distance,
            shots_dir: &forget_shots,
            extra_args: &[
                "--ticks",
                &self.visit_ticks_arg,
                "--ui-clicks",
                FORGET_CLICKS,
                "--shot",
                &shot_arg,
                "--player",
                player_arg,
            ],
            address,
            guard: self.guards.forget_client,
            expected_status: 0,
        })?;
        if !log.lines().any(|line| line.starts_with("the server's key changed: it offers")) {
            return Err(fail("the forget client did not meet the changed key", &log));
        }
        let forgot_prefix = format!("forgot the key trusted at {address}");
        if !log.lines().any(|line| line.starts_with(&forgot_prefix)) {
            return Err(fail("the key was not forgotten", &log));
        }
        if !log.lines().any(|line| line.starts_with("the server's key is new to this player")) {
            return Err(fail("the next join did not ask afresh", &log));
        }
        if !log.lines().any(|line| line.starts_with("trusting the server's key")) {
            return Err(fail("trusting after forgetting did not take the key", &log));
        }
        if !log.lines().any(|line| line.starts_with("joined")) {
            return Err(fail("the client did not join once it trusted the server's new key", &log));
        }
        if !log.lines().any(|line| line.starts_with("client: build ") && line.ends_with(", devtools on")) {
            return Err(fail("the client did not say its build and that its devtools are on", &log));
        }
        if !read_log(server.log()).lines().any(|line| line == "devtools grant nobody") {
            return Err(fail("the playtest server did not say it grants its devtools to nobody", &log));
        }
        if !log.lines().any(|line| line.starts_with("ui: devtools panel opened")) {
            return Err(fail("the devtools key did not open the panel", &log));
        }
        if log.lines().any(|line| line.starts_with("devtools: ")) {
            return Err(fail("a denied tool asked for its mode", &log));
        }
        if log.lines().any(|line| line.starts_with("movement: mode fly")) {
            return Err(fail("the player flew on a server that grants flight to nobody", &log));
        }
        if !log.lines().any(|line| line.starts_with("ui: devtools panel closed")) {
            return Err(fail("Escape did not close the panel", &log));
        }
        server.end(Some(Sessions { started: 1, clean: 1, declined: 0, lost: 0 }))?;
        for stage in ["changed", "known-server", "forgotten", "trust"] {
            require_shot(&forget_shots.join(format!("{stage}.png")), &format!("no shot of the {stage} screen"), &log)?;
        }
        for shot in ["playing-8-F", "playing-9-escape"] {
            require_shot(
                &forget_shots.join(format!("{shot}.png")),
                &format!("no shot of the denied devtools panel at {shot}"),
                &log,
            )?;
        }
        writeln!(self.out, "ok: window UI forgot a changed key, was asked afresh and trusted")?;
        writeln!(
            self.out,
            "ok: window UI's devtools panel said flight is not granted, kept it off and closed on Escape"
        )?;
        Ok(())
    }

    /// Damaged `known_servers`: no server can be judged, and the screen names the file to mend.
    fn phase_known_servers_unusable(&mut self, address: &str, trusting_player: &Path) -> Done {
        let server = self.serve("known-servers-unusable", 1, address, &self.base, self.guards.unusable_server)?;
        let known_servers = trusting_player.join("known_servers");
        fs::write(&known_servers, format!("{address} not a key\n"))?;
        let player_arg = trusting_player.to_string_lossy().into_owned();

        let (_, log) = self.run_client(&ClientRun {
            name: "known-servers-unusable",
            content: &self.base,
            shots_dir: &self.shots,
            extra_args: &["--ticks", &self.visit_ticks_arg, "--ui-clicks", UNUSABLE_CLICKS, "--player", &player_arg],
            address,
            guard: self.guards.unusable_client,
            expected_status: 0,
        })?;
        let needle =
            format!("the servers this player trusts could not be read or written: {}", known_servers.display());
        if !log.contains(&needle) {
            return Err(fail("the client did not name the damaged file", &log));
        }
        if log.lines().any(|line| line.starts_with("joined")) {
            return Err(fail("the client joined a server it could not judge", &log));
        }
        require_shot(
            &self.shots.join("known-servers-unusable.png"),
            "no shot of the unusable known servers screen",
            &log,
        )?;
        // No session started; stop and reap the server cleanly (B-T3TEPUFKCBJGZE7B).
        server.stop();
        writeln!(self.out, "ok: window UI named a damaged known servers file")?;
        Ok(())
    }

    /// A player key readable by others: the game does not start, says why, offers to quit, and
    /// ends with status 1 once the player quits. No server is asked.
    fn phase_key_exposed(&mut self, address: &str, trusting_player: &Path) -> Done {
        let key_file = trusting_player.join("player.key");
        fs::set_permissions(&key_file, fs::Permissions::from_mode(0o644))?;
        let player_arg = trusting_player.to_string_lossy().into_owned();

        let (_, log) = self.run_client(&ClientRun {
            name: "key-exposed",
            content: &self.base,
            shots_dir: &self.shots,
            extra_args: &["--ui-clicks", "quit", "--player", &player_arg],
            address,
            guard: self.guards.no_join_client,
            expected_status: 1,
        })?;
        let needle =
            format!("the player's key cannot be used: the key file {} may be read by others", key_file.display());
        if !log.contains(&needle) {
            return Err(fail("the client did not say why the key cannot be used", &log));
        }
        // The cause the player is told, not only the core's words: a swapped cause would show another's text.
        if !log.lines().any(|line| line == "ui: the game did not start: key-exposed") {
            return Err(fail("the client did not tell the player the key is exposed", &log));
        }
        if !log.lines().any(|line| line.starts_with("ui: the player quit")) {
            return Err(fail("quit did not end the client", &log));
        }
        require_shot(&self.shots.join("not-started.png"), "no shot of the not-started screen", &log)?;
        writeln!(self.out, "ok: window UI did not start on a key others may read, said why and quit with status 1")?;
        Ok(())
    }

    /// A cache folder that is a file: the core starts, its seed cannot place the content, and the
    /// game does not start, ending with status 1 once the player quits.
    fn phase_cache_unusable(&mut self, address: &str) -> Done {
        let cache_file = self.layout.run_dir.join("window-ui-cache-file");
        let _ = fs::remove_dir_all(&cache_file);
        fs::write(&cache_file, "not a folder\n")?;
        let cache_shots = self.shots.join("cache-unusable");
        fs::create_dir_all(&cache_shots)?;
        let cache_arg = cache_file.to_string_lossy().into_owned();

        let (_, log) = self.run_client(&ClientRun {
            name: "cache-unusable",
            content: &self.base,
            shots_dir: &cache_shots,
            extra_args: &["--ui-clicks", "quit", "--cache", &cache_arg],
            address,
            guard: self.guards.no_join_client,
            expected_status: 1,
        })?;
        let Some(said) = log.lines().find(|line| matches_cache_unusable_line(line, &cache_arg)) else {
            return Err(fail("the client did not name the cache folder and the system's error", &log));
        };
        writeln!(self.out, "said: {said}")?;
        if !log.lines().any(|line| line.starts_with("ui: the player quit")) {
            return Err(fail("quit did not end the client", &log));
        }
        require_shot(&cache_shots.join("not-started.png"), "no shot of the not-started screen", &log)?;
        writeln!(
            self.out,
            "ok: window UI did not start on a cache folder that cannot be written, said where and why and quit with status 1"
        )?;
        Ok(())
    }
}

pub fn run(out: &mut dyn Write) -> Done {
    Supervisor::run(|| run_supervised(out))
}

fn run_supervised(out: &mut dyn Write) -> Done {
    let layout = Layout::from_env().map_err(Exit::fail)?;
    fs::create_dir_all(&layout.run_dir)?;

    let shots = layout.run_dir.join("window-ui-shots");
    let _ = fs::remove_dir_all(&shots);
    fs::create_dir_all(&shots)?;

    let base = layout.content_dir("base").map_err(Exit::fail)?;
    let skewed = layout.content_dir("skewed").map_err(Exit::fail)?;
    let short_view_distance = layout.content_dir("short-view-distance").map_err(Exit::fail)?;
    let playtest = layout.content_dir("playtest").map_err(Exit::fail)?;
    let memory_short = layout.content_dir("memory-short").map_err(Exit::fail)?;
    let view_choices = layout.content_dir("view-choices").map_err(Exit::fail)?;

    let base_client = ClientTiming::read(&base).map_err(Exit::fail)?;
    let base_server = ServerTiming::read(&base).map_err(Exit::fail)?;
    let skewed_server = ServerTiming::read(&skewed).map_err(Exit::fail)?;
    let svd_client = ClientTiming::read(&short_view_distance).map_err(Exit::fail)?;
    let playtest_server = ServerTiming::read(&playtest).map_err(Exit::fail)?;

    let guards = Guards::derive(base_client, base_server, skewed_server, svd_client, playtest_server);
    let trusted_slots = session_slots(&short_view_distance, &base).map_err(Exit::fail)?;

    let mut ctx = Context {
        layout,
        shots,
        base,
        skewed,
        short_view_distance,
        memory_short,
        view_choices,
        playtest,
        visit_ticks_arg: VISIT_TICKS.to_string(),
        guards,
        trusted_slots,
        out,
    };

    ctx.phase_declined()?;
    let (address, trusting_player) = ctx.phase_trusted()?;
    ctx.phase_changed_and_forget(&address, &trusting_player)?;
    ctx.phase_known_servers_unusable(&address, &trusting_player)?;
    ctx.phase_key_exposed(&address, &trusting_player)?;
    ctx.phase_cache_unusable(&address)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::guards::GUARD_MARGIN;

    #[test]
    fn a_rejoined_player_may_have_fallen_a_little_and_nothing_else() {
        let left = [0.25, -15.22, 25.7];
        let at = |x: f64, y: f64, z: f64| check_placed(left, [x, y, z]);
        assert_eq!(at(0.25, -15.22, 25.7), Ok(()));
        assert_eq!(at(0.25, -15.97, 25.7), Ok(()), "fell while the client was not yet showing the world");
        assert_eq!(at(0.25, -16.5, 25.7), Ok(()), "landed");
        assert_eq!(at(0.75, -15.22, 25.2), Ok(()), "a voxel off");
        assert!(at(0.85, -15.22, 25.7).is_err(), "to the side");
        assert!(at(0.25, -15.22, 26.3).is_err(), "further on");
        assert!(at(0.25, -14.62, 25.7).is_err(), "up");
        assert!(at(0.25, -16.6, 25.7).is_err(), "under the ground");
        let high = [0.25, -12.0, 25.7];
        assert!(check_placed(high, [0.25, -14.1, 25.7]).is_err(), "further down than the fall");
    }

    #[test]
    fn guards_derive_every_client_and_server_deadline_with_one_margin() {
        let base_client = ClientTiming { visit_ticks: 20, visit_timeout: Duration::from_secs(30) };
        let base_server = ServerTiming { tick_hz: 20, idle_timeout: Duration::from_secs(10) };
        let skewed_server = ServerTiming { tick_hz: 30, idle_timeout: Duration::from_secs(12) };
        let svd_client = ClientTiming { visit_ticks: 20, visit_timeout: Duration::from_secs(25) };
        let playtest_server = ServerTiming { tick_hz: 50, idle_timeout: Duration::from_secs(8) };

        let guards = Guards::derive(base_client, base_server, skewed_server, svd_client, playtest_server);

        // declined: 2 attempts (join + retry), no stay.
        assert_eq!(guards.declined_client, Duration::from_secs(60) + GUARD_MARGIN);
        assert_eq!(guards.declined_server, Duration::from_secs(60 + 12) + GUARD_MARGIN);

        // trusted: 2 attempts (join + retry) + 10 ticks at base_server's 20 Hz (500 ms).
        assert_eq!(guards.trusted_client, Duration::from_millis(50_000 + 500) + GUARD_MARGIN);
        // restart: 3 waits (join, leave, rejoin), the stay, and 3 steps held 240 frames at 30 Hz (8 s).
        assert_eq!(guards.restart_client, Duration::from_millis(75_000 + 500 + 8_000) + GUARD_MARGIN);
        // refused-store: 1 attempt, both its screens held 300 frames at the slowest refresh, 30 Hz.
        assert_eq!(guards.refused_store_client, Duration::from_secs(25 + 20) + GUARD_MARGIN);
        // memory-notice: 1 attempt, the trusted visit's stay, and a step held 20 frames at 30 Hz (667 ms).
        assert_eq!(guards.short_memory_client, Duration::from_millis(25_000 + 500 + 667) + GUARD_MARGIN);
        let restart = Duration::from_millis(75_000 + 500 + 8_000);
        let visits =
            Duration::from_millis(50_000 + 500) + restart + Duration::from_millis(26_167) + Duration::from_secs(45);
        assert_eq!(guards.trusted_server, visits + Duration::from_secs(10) + GUARD_MARGIN);

        // changed server covers changed (1 attempt) + unforgotten (2 attempts: join + forget) +
        // forget (3 attempts: join + forget + retry, plus 10 ticks at playtest_server's 50 Hz = 200 ms)
        // + idle timeout + one GUARD_MARGIN.
        assert_eq!(guards.changed_client, Duration::from_secs(30) + GUARD_MARGIN);
        assert_eq!(guards.unforgotten_client, Duration::from_secs(60) + GUARD_MARGIN);
        assert_eq!(guards.forget_client, Duration::from_millis(75_000 + 200) + GUARD_MARGIN);
        assert_eq!(guards.changed_server, Duration::from_millis(30_000 + 60_000 + 75_000 + 200 + 8_000) + GUARD_MARGIN);

        // known-servers-unusable: 1 attempt, no stay.
        assert_eq!(guards.unusable_client, Duration::from_secs(30) + GUARD_MARGIN);
        assert_eq!(guards.unusable_server, Duration::from_secs(30 + 10) + GUARD_MARGIN);

        // key-exposed and cache-unusable make no join attempt.
        assert_eq!(guards.no_join_client, GUARD_MARGIN);
    }

    #[test]
    fn a_visit_that_draws_says_what_its_actors_table_holds() {
        let said =
            "joined\nmemory session actors: 16 slots, 103296 bytes over a session of none\nui: the player quit\n";
        assert_eq!(check_report(said, 16), Ok(()));
        assert!(check_report(said, 12).unwrap_err().contains("holds 16 slots over 103296 bytes, not 12 slots"));
        let none = "joined\nui: the player quit\n";
        assert!(check_report(none, 16).unwrap_err().contains("no memory session actors record"));
        let empty = "memory session actors: 16 slots, 0 bytes over a session of none\n";
        assert!(check_report(empty, 16).unwrap_err().contains("16 slots over 0 bytes"));
        let broken = "memory session actors: 16 slots\n";
        assert!(check_report(broken, 16).unwrap_err().contains("did not parse"), "a known line that does not read");
    }

    #[test]
    fn a_rejoin_freezes_the_actors_arrays_once_and_counts_them_the_same() {
        let line = |block: &str, bytes: u64, footprints: u64| {
            format!("memory {block} frozen: block {bytes} bytes, footprints {footprints} bytes, resident unknown\n")
        };
        let first = line("content", 100, 100) + &line("actors", 10, 110) + &line("session", 50, 160);
        assert_eq!(check_frozen_over_rejoin(&(first.clone() + &line("session", 70, 180))), Ok(()));
        // Counted again at the rejoin, left out of it or of both, frozen at no bytes, or never frozen.
        let again = first.clone() + &line("actors", 10, 120) + &line("session", 70, 190);
        assert!(check_frozen_over_rejoin(&again).unwrap_err().contains("frozen 2 times"));
        let lost = first + &line("session", 70, 170);
        assert!(check_frozen_over_rejoin(&lost).unwrap_err().contains("[110, 100]"));
        let held = line("content", 100, 100) + &line("actors", 10, 110);
        let neither = held + &line("session", 50, 150) + &line("session", 70, 170);
        assert!(check_frozen_over_rejoin(&neither).unwrap_err().contains("[100, 100]"));
        let nothing = line("content", 100, 100) + &line("actors", 0, 100);
        let nothing = nothing + &line("session", 50, 150) + &line("session", 70, 170);
        assert!(check_frozen_over_rejoin(&nothing).unwrap_err().contains("at no bytes"));
        let never = line("session", 50, 150) + &line("session", 70, 170);
        assert!(check_frozen_over_rejoin(&never).unwrap_err().contains("frozen 0 times"));
    }

    #[test]
    fn cache_unusable_line_matcher_requires_folder_and_os_error() {
        let cache = "/tmp/run/window-ui-cache-file";
        assert!(matches_cache_unusable_line(
            "the content cache in /tmp/run/window-ui-cache-file cannot be written: /tmp/run/window-ui-cache-file/content/install/abc.partial: Not a directory (os error 20)",
            cache,
        ));
        assert!(!matches_cache_unusable_line(
            "the content cache in /tmp/run/window-ui-cache-file cannot be written: /tmp/run/window-ui-cache-file/content/install/abc: Not a directory",
            cache,
        ));
        assert!(!matches_cache_unusable_line(
            "the content cache in /other cannot be written: /other/content/x: (os error 20)",
            cache,
        ));
        assert!(!matches_cache_unusable_line(
            "the content cache in /tmp/run/window-ui-cache-file cannot be written: /tmp/run/window-ui-cache-file/content/x (os error abc)",
            cache,
        ));
    }
}
