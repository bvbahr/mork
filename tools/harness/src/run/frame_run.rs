//! Frame check and evidence runs (`doll-grounded`, `glow*`, `sky-*`, `darkened-*`,
//! `coarse-look-*`): definitions in the harness's run table (`runs.rs`) and their supervised
//! runner over `run::gate`, `server::{Server, Player}`, `window::WindowClient` and
//! `frames::judge`.

use std::cell::Cell;
use std::fs;
use std::io::Write;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::ExitStatus;
use std::time::Duration;

use crate::frames::{self, JudgeOptions, Mode, Sync};
use crate::layout::{Layout, Variant};
use crate::process::{self, Supervisor, WaitOutcome};
use crate::report::{CheckViewpoint, ClientReport};
use crate::run::gate::{self, Shot, StampedRun};
use crate::run::guards::{ClientTiming, SLOWEST_DRAWN_FRAME, ServerTiming, client_guard, server_guard, visit_span};
use crate::server::{DataDir, Player, SEATED_TICKS, Server, ServerOptions};
use crate::window::{self, Assets, DisplayTarget, ViewTiming, WindowClient, WindowOptions};
use crate::{Done, Exit, runs, sys, verdict};

/// Light-check requirements for a check run (`D-XDQ52J3CWCCNGQVL`, `D-YFHP4XFISQ2KNXGW`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Check {
    pub needs: &'static [&'static str],
    pub darken: Option<&'static str>,
}

/// Static definition of a frame check or evidence run in `runs::TABLE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameRun {
    pub set: &'static str,
    pub ticks: u64,
    pub seats: &'static [&'static [&'static str]],
    pub client_args: &'static [&'static str],
    pub check: Option<Check>,
}

const IDLE: &[&str] = &[];
const CAVE_WALK: &[&str] = &["--hold", "forward", "--pace", "0.3"];
const HAND_1: &[&str] = &["--hand", "1"];

const BASE: FrameRun = FrameRun { set: "", ticks: 300, seats: &[], client_args: &[], check: None };

pub const DOLL_GROUNDED: FrameRun = FrameRun { set: "doll-grounded", seats: &[IDLE], ..BASE };

pub const GLOW: FrameRun = FrameRun {
    set: "glow",
    seats: &[IDLE],
    check: Some(Check { needs: &["carried", "actors"], darken: None }),
    ..BASE
};
pub const GLOW_UNLIT: FrameRun =
    FrameRun { set: "glow-unlit", seats: &[IDLE], check: Some(Check { needs: &["actors"], darken: None }), ..BASE };
pub const GLOW_CAVE: FrameRun = FrameRun {
    set: "glow-cave",
    seats: &[CAVE_WALK],
    check: Some(Check { needs: &["carried", "actors"], darken: None }),
    ..BASE
};
pub const GLOW_CAVE_UNLIT: FrameRun = FrameRun {
    set: "glow-cave-unlit",
    seats: &[CAVE_WALK],
    check: Some(Check { needs: &["actors"], darken: None }),
    ..BASE
};
pub const GLOW_CAVE_DAY: FrameRun = FrameRun {
    set: "glow-cave-day",
    ticks: 600,
    seats: &[CAVE_WALK],
    check: Some(Check { needs: &["carried", "actors"], darken: None }),
    ..BASE
};
pub const GLOW_HAND: FrameRun = FrameRun {
    set: "glow-hand",
    seats: &[HAND_1],
    check: Some(Check { needs: &["carried", "actors"], darken: None }),
    ..BASE
};
// Two seats: the first holds the flashlight and the second stands in its cone so actor pixels are beamed.
pub const GLOW_BEAM: FrameRun = FrameRun {
    set: "glow-beam",
    seats: &[HAND_1, IDLE],
    check: Some(Check { needs: &["beamed", "actors"], darken: None }),
    ..BASE
};
pub const GLOW_BEAM_COARSE: FrameRun = FrameRun {
    set: "glow-beam-coarse",
    seats: &[HAND_1, IDLE],
    check: Some(Check { needs: &["beamed", "coarse-beamed", "actors"], darken: None }),
    ..BASE
};
pub const GLOW_BEAM_OWN: FrameRun = FrameRun {
    set: "glow-beam-own",
    client_args: HAND_1,
    check: Some(Check { needs: &["beamed", "actors"], darken: None }),
    ..BASE
};
pub const GLOW_BEAM_OWN_COARSE: FrameRun = FrameRun {
    set: "glow-beam-coarse",
    client_args: HAND_1,
    check: Some(Check { needs: &["beamed", "coarse-beamed", "actors"], darken: None }),
    ..BASE
};

pub const SKY_DAY: FrameRun = FrameRun { set: "day", check: Some(Check { needs: &["lit"], darken: None }), ..BASE };
pub const SKY_NIGHT: FrameRun = FrameRun { set: "night", check: Some(Check { needs: &["lit"], darken: None }), ..BASE };
pub const SKY_DAY_ENCLOSED: FrameRun =
    FrameRun { set: "day-enclosed", check: Some(Check { needs: &[], darken: None }), ..BASE };
pub const SKY_NIGHT_ENCLOSED: FrameRun =
    FrameRun { set: "night-enclosed", check: Some(Check { needs: &[], darken: None }), ..BASE };

pub const DARKENED_TERRAIN: FrameRun =
    FrameRun { set: "day", check: Some(Check { needs: &[], darken: Some("terrain") }), ..BASE };
pub const DARKENED_ACTORS: FrameRun =
    FrameRun { set: "glow", seats: &[IDLE], check: Some(Check { needs: &[], darken: Some("actors") }), ..BASE };

// Seats an idle player so the unchecked visit holds its session across the flight, and runs 1200 ticks to cover five holds plus travels.
pub const COARSE_LOOK_48: FrameRun = FrameRun { set: "coarse-look-48", ticks: 1200, seats: &[IDLE], ..BASE };
pub const COARSE_LOOK_32: FrameRun = FrameRun { set: "coarse-look-32", ticks: 1200, seats: &[IDLE], ..BASE };

/// Content-derived hang guards for a frame run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FrameGuards {
    client: Duration,
    seat_join: Duration,
    server: Duration,
}

/// What set a frame run's non-zero body status, used to verify a darkened run failed for its
/// client's own exit alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cause {
    None,
    Client,
    Other,
}

fn compute_guards(def: &FrameRun, client: ClientTiming, server: ServerTiming, view: ViewTiming) -> FrameGuards {
    let mut stay = view.viewpoint_span(def.ticks, server.tick_hz);
    if def.check.is_some() {
        stay = stay.saturating_add(view.check_settle_span(SLOWEST_DRAWN_FRAME));
    }
    let client_g = client_guard(1, client.visit_timeout, stay);
    let seat_join = client_guard(1, client.visit_timeout, Duration::ZERO);
    let mut spanned = vec![visit_span(1, client.visit_timeout, Duration::ZERO); def.seats.len()];
    spanned.push(visit_span(1, client.visit_timeout, stay));
    if !def.seats.is_empty() {
        spanned.push(process::DEFAULT_GRACE);
    }
    let server_g = server_guard(&spanned, server.idle_timeout);
    FrameGuards { client: client_g, seat_join, server: server_g }
}

fn client_args(def: &FrameRun, shot_png: &Path, viewpoints_dir: &Path, address: &str) -> Vec<String> {
    let mut args = vec![
        "--ui-clicks".to_owned(),
        "trust".to_owned(),
        "--shot".to_owned(),
        shot_png.to_string_lossy().into_owned(),
        "--viewpoint-shots".to_owned(),
        viewpoints_dir.to_string_lossy().into_owned(),
    ];
    if let Some(check) = def.check {
        args.push("--check-light".to_owned());
        if let Some(darken) = check.darken {
            args.push("--check-darken".to_owned());
            args.push(darken.to_owned());
        }
    }
    for &arg in def.client_args {
        args.push(arg.to_owned());
    }
    args.push("--ticks".to_owned());
    args.push(def.ticks.to_string());
    args.push(address.to_owned());
    args
}

#[allow(clippy::too_many_arguments)]
fn map_darkened(
    darken: &str,
    judged: Done,
    cause: Cause,
    options: &JudgeOptions<'_>,
    client_text: &str,
    display: &str,
    refresh_hz: &dyn Fn(&str) -> Option<String>,
    out: &mut dyn Write,
) -> Done {
    let exit = match judged {
        Ok(()) => {
            return Err(Exit::fail(format!("the light check passed a run whose {darken} was darkened on purpose")));
        }
        Err(exit) => exit,
    };
    if exit.status == 2 || exit.status == verdict::VOID || exit.status >= 128 {
        return Err(exit);
    }
    let fail = |why: &str| {
        Err(Exit::fail(format!(
            "the darkened run failed (status {}), but not for a darker pixel alone: {why}",
            exit.status
        )))
    };
    if exit.status != 1 {
        return fail("the client did not exit with status 1");
    }
    if cause != Cause::Client {
        return fail("the failure did not come from the client's own exit alone");
    }
    if let Err(why) = frames::gates(options, client_text, display, refresh_hz, out) {
        return fail(&why);
    }
    if !client_text.lines().any(|line| line == "visit-result OK") {
        return fail("the client log has no 'visit-result OK' line");
    }
    let report = match ClientReport::read(client_text) {
        Ok(report) => report,
        Err(why) => return fail(&why),
    };
    let has_darker = report.checks.iter().any(|check| match check {
        CheckViewpoint::Judged { counts, .. } => counts.get("darker").copied().unwrap_or(0) > 0,
        CheckViewpoint::Unjudged { .. } => false,
    });
    if !has_darker {
        return fail("no viewpoint reported a darker pixel");
    }
    let other_failure = client_text.lines().any(|line| {
        line.starts_with("check: viewpoint ")
            && line.contains(": fails, ")
            && !line.ends_with(": fails, a pixel drawn darker than the sim")
    });
    if other_failure {
        return fail("a viewpoint failed for a reason other than a darker pixel");
    }
    writeln!(out, "darkened: the light check failed the run whose {darken} was darkened")?;
    Ok(())
}

fn exit_status_code(status: ExitStatus) -> u8 {
    if let Some(code) = status.code() {
        u8::try_from(code).unwrap_or(1)
    } else if let Some(sig) = status.signal() {
        u8::try_from(128 + sig).unwrap_or(1)
    } else {
        1
    }
}

fn report_err(err: Exit, status: &mut u8, cause: &Cell<Cause>) {
    if sys::caught_signal().is_none() {
        if let Some(said) = err.said {
            eprintln!("{said}");
        }
        *status = err.status;
        cause.set(Cause::Other);
    }
}

pub fn run(entry: runs::Run, def: &FrameRun, out: &mut dyn Write) -> Done {
    Supervisor::run(|| run_supervised(entry, def, out))
}

struct Settled {
    content: std::path::PathBuf,
    guards: FrameGuards,
}

fn settle_frame_run(entry: runs::Run, def: &FrameRun, layout: &Layout) -> Result<Settled, Exit> {
    let name = entry.name;
    let (display, software) = runs::env_display();
    if entry.drawn && display.is_empty() && !software {
        return Err(Exit {
            status: 2,
            said: Some(format!(
                "{name} draws on a real display: set MORK_DISPLAY, or MORK_SOFTWARE_RENDER=1 for a software run"
            )),
        });
    }
    let content = layout.content_dir(def.set).map_err(Exit::fail)?;
    let client_timing = ClientTiming::read(&content).map_err(Exit::fail)?;
    let server_timing = ServerTiming::read(&content).map_err(Exit::fail)?;
    let view_timing = ViewTiming::read(&content).map_err(Exit::fail)?;
    let guards = compute_guards(def, client_timing, server_timing, view_timing);
    let assets_dir = layout.assets_dir();
    if !assets_dir.join(".unpacked").is_file() {
        return Err(Exit::fail(format!(
            "{name}: no unpacked assets in {}; mise run assets unpacks them",
            assets_dir.display()
        )));
    }
    Ok(Settled { content, guards })
}

struct RunPaths<'a> {
    name: &'a str,
    server_log: &'a Path,
    client_log: &'a Path,
    shot_png: &'a Path,
    viewpoints_dir: &'a Path,
}

fn run_window_client(
    layout: &Layout,
    def: &FrameRun,
    paths: &RunPaths<'_>,
    settled: &Settled,
    address: &str,
    shot: &mut Shot,
    cause: &Cell<Cause>,
) {
    let _ = fs::remove_dir_all(paths.viewpoints_dir);
    if let Err(err) = fs::create_dir_all(paths.viewpoints_dir) {
        report_err(err.into(), &mut shot.status, cause);
        return;
    }
    let cargs = client_args(def, paths.shot_png, paths.viewpoints_dir, address);
    let carg_refs: Vec<&str> = cargs.iter().map(String::as_str).collect();
    match WindowClient::start(
        layout,
        &WindowOptions {
            log: paths.client_log,
            content: &settled.content,
            assets: Assets::Default,
            display: DisplayTarget::from_env(),
            args: &carg_refs,
        },
    ) {
        Ok(client) => match client.finish(settled.guards.client) {
            Ok((WaitOutcome::Exited(st), rp)) => {
                shot.render_path = rp;
                shot.status = exit_status_code(st);
                if shot.status == 1 {
                    cause.set(Cause::Client);
                } else if shot.status != 0 {
                    cause.set(Cause::Other);
                }
            }
            Ok((WaitOutcome::TimedOut, rp)) => {
                shot.render_path = rp;
                shot.status = 124;
                cause.set(Cause::Other);
                if sys::caught_signal().is_none() {
                    eprintln!("the client outlived its guard of {} s", settled.guards.client.as_secs());
                }
            }
            Err(err) => report_err(err, &mut shot.status, cause),
        },
        Err(err) => report_err(err, &mut shot.status, cause),
    }
}

fn run_body(layout: &Layout, def: &FrameRun, paths: &RunPaths<'_>, settled: &Settled, cause: &Cell<Cause>) -> Shot {
    let mut shot = Shot { status: 0, render_path: String::new() };
    if sys::caught_signal().is_some() {
        return shot;
    }

    let sessions = u32::try_from(def.seats.len() + 1).expect("seat count fits u32");
    let server = match Server::start(
        layout,
        &ServerOptions {
            variant: Variant::Linux,
            log: paths.server_log,
            content: &settled.content,
            sessions,
            listen: "127.0.0.1:0",
            data: DataDir::Temporary,
            guard: settled.guards.server,
        },
    ) {
        Ok(server) => server,
        Err(err) => {
            report_err(err, &mut shot.status, cause);
            return shot;
        }
    };

    let mut seats = Vec::with_capacity(def.seats.len());
    for (idx, seat_args) in def.seats.iter().enumerate() {
        if sys::caught_signal().is_some() {
            break;
        }
        let seat_log = layout.run_dir.join(format!("{}-seat-{}.log", paths.name, idx + 1));
        let player_dir = Layout::player_folder(&seat_log);
        let mut args: Vec<&str> = seat_args.to_vec();
        args.extend_from_slice(&["--ticks", SEATED_TICKS]);
        match Player::join(
            layout,
            Variant::Linux,
            &seat_log,
            &player_dir,
            &settled.content,
            server.address(),
            &args,
            settled.guards.seat_join,
        ) {
            Ok(player) => seats.push(player),
            Err(err) => {
                report_err(err, &mut shot.status, cause);
                break;
            }
        }
    }

    if shot.status == 0 && sys::caught_signal().is_none() {
        run_window_client(layout, def, paths, settled, server.address(), &mut shot, cause);
    }

    if sys::caught_signal().is_none() && seats.iter_mut().any(|seat| !seat.playing()) {
        eprintln!("a seated player left before the shots were taken, so the frames after it left lack it");
        if shot.status == 0 {
            shot.status = 1;
        }
        cause.set(Cause::Other);
    }

    drop(seats);
    if shot.status == 0 && sys::caught_signal().is_none() {
        if let Err(err) = server.end(None) {
            report_err(err, &mut shot.status, cause);
        }
    } else {
        server.stop();
    }

    shot
}

fn run_supervised(entry: runs::Run, def: &FrameRun, out: &mut dyn Write) -> Done {
    let root = crate::root()?;
    let layout = Layout::from_env().map_err(Exit::fail)?;
    let name = entry.name;
    let stamp = layout.run_dir.join(format!("{name}.stamp"));
    let client_log = layout.run_dir.join(format!("{name}-client.log"));
    let server_log = layout.run_dir.join(format!("{name}-server.log"));
    let shot_png = layout.run_dir.join(format!("{name}.png"));
    let viewpoints_dir = layout.run_dir.join(format!("{name}-viewpoints"));
    let client_id = layout.client_identity(Variant::Linux);
    let server_id = layout.server_identity(Variant::Linux);
    let identity_files = [client_id.as_path(), server_id.as_path()];

    let stamped = StampedRun {
        name,
        root: &root,
        run_dir: &layout.run_dir,
        stamp: &stamp,
        profile: "release",
        identity_files: &identity_files,
        client_log: &client_log,
    };
    let paths = RunPaths {
        name,
        server_log: &server_log,
        client_log: &client_log,
        shot_png: &shot_png,
        viewpoints_dir: &viewpoints_dir,
    };
    let cause = Cell::new(Cause::None);

    let judge = |shot: &Shot, out: &mut dyn Write| -> Done {
        let options = JudgeOptions {
            name,
            stamp: &stamp,
            client_status: shot.status,
            client_log: &client_log,
            server_log: &server_log,
            mode: Mode::Ticks,
            sync: Sync::Synced,
            render_path: &shot.render_path,
            eyes: false,
            check: def.check.is_some(),
            check_needs: def.check.map_or(&[], |c| c.needs),
            on_work_timings: frames::REPORTED_ON_WORK_TIMINGS,
        };
        let judged = frames::judge(&options, out);
        if let Some(darken) = def.check.and_then(|c| c.darken) {
            let client_text = fs::read_to_string(&client_log).unwrap_or_default();
            let (display, _) = runs::env_display();
            map_darkened(
                darken,
                judged,
                cause.get(),
                &options,
                &client_text,
                &display,
                &window::display_refresh_hz,
                out,
            )
        } else {
            judged
        }
    };

    gate::run_stamped(
        &stamped,
        || settle_frame_run(entry, def, &layout),
        |settled| run_body(&layout, def, &paths, &settled, &cause),
        judge,
        out,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run;
    use crate::run::guards::GUARD_MARGIN;
    use crate::runs::How;
    use std::fmt::Write as _;

    struct ExpectedRun {
        name: &'static str,
        def: FrameRun,
    }

    #[test]
    fn all_nineteen_frame_run_definitions_match_their_specification() {
        let chk = |needs: &'static [&'static str], darken: Option<&'static str>| Some(Check { needs, darken });
        let row = |name, set, ticks, seats, client_args, check| ExpectedRun {
            name,
            def: FrameRun { set, ticks, seats, client_args, check },
        };
        let expected = [
            row("doll-grounded", "doll-grounded", 300, &[&[]], &[], None),
            row("glow", "glow", 300, &[&[]], &[], chk(&["carried", "actors"], None)),
            row("glow-unlit", "glow-unlit", 300, &[&[]], &[], chk(&["actors"], None)),
            row("glow-cave", "glow-cave", 300, &[CAVE_WALK], &[], chk(&["carried", "actors"], None)),
            row("glow-cave-unlit", "glow-cave-unlit", 300, &[CAVE_WALK], &[], chk(&["actors"], None)),
            row("glow-cave-day", "glow-cave-day", 600, &[CAVE_WALK], &[], chk(&["carried", "actors"], None)),
            row("glow-hand", "glow-hand", 300, &[HAND_1], &[], chk(&["carried", "actors"], None)),
            row("glow-beam", "glow-beam", 300, &[HAND_1, &[]], &[], chk(&["beamed", "actors"], None)),
            row(
                "glow-beam-coarse",
                "glow-beam-coarse",
                300,
                &[HAND_1, &[]],
                &[],
                chk(&["beamed", "coarse-beamed", "actors"], None),
            ),
            row("glow-beam-own", "glow-beam-own", 300, &[], HAND_1, chk(&["beamed", "actors"], None)),
            row(
                "glow-beam-own-coarse",
                "glow-beam-coarse",
                300,
                &[],
                HAND_1,
                chk(&["beamed", "coarse-beamed", "actors"], None),
            ),
            row("sky-day", "day", 300, &[], &[], chk(&["lit"], None)),
            row("sky-night", "night", 300, &[], &[], chk(&["lit"], None)),
            row("sky-day-enclosed", "day-enclosed", 300, &[], &[], chk(&[], None)),
            row("sky-night-enclosed", "night-enclosed", 300, &[], &[], chk(&[], None)),
            row("darkened-terrain", "day", 300, &[], &[], chk(&[], Some("terrain"))),
            row("darkened-actors", "glow", 300, &[&[]], &[], chk(&[], Some("actors"))),
            row("coarse-look-48", "coarse-look-48", 1200, &[&[]], &[], None),
            row("coarse-look-32", "coarse-look-32", 1200, &[&[]], &[], None),
        ];

        let frames_in_table: Vec<_> = runs::TABLE.iter().filter(|r| matches!(r.how, How::Frames(_))).collect();
        assert_eq!(frames_in_table.len(), expected.len());

        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).expect("repo root");
        for item in &expected {
            let entry = runs::find(item.name).unwrap_or_else(|| panic!("missing table entry {}", item.name));
            assert!(entry.drawn, "{} must be drawn", item.name);
            assert!(!entry.measures, "{} must not measure", item.name);
            let How::Frames(def) = entry.how else {
                panic!("{} must be How::Frames", item.name);
            };
            assert_eq!(*def, item.def, "definition mismatch for {}", item.name);
            let content_file = repo_root.join("content/sets").join(format!("{}.content.ts", def.set));
            assert!(content_file.is_file(), "missing content set file {}", content_file.display());
        }
    }

    #[test]
    fn client_args_match_expected_flags() {
        assert_eq!(
            client_args(
                &GLOW_BEAM_OWN_COARSE,
                Path::new("/run/glow-beam-own-coarse.png"),
                Path::new("/run/glow-beam-own-coarse-viewpoints"),
                "127.0.0.1:7777",
            ),
            vec![
                "--ui-clicks",
                "trust",
                "--shot",
                "/run/glow-beam-own-coarse.png",
                "--viewpoint-shots",
                "/run/glow-beam-own-coarse-viewpoints",
                "--check-light",
                "--hand",
                "1",
                "--ticks",
                "300",
                "127.0.0.1:7777",
            ]
        );
        assert_eq!(
            client_args(
                &DARKENED_ACTORS,
                Path::new("/run/darkened-actors.png"),
                Path::new("/run/darkened-actors-viewpoints"),
                "127.0.0.1:7777",
            ),
            vec![
                "--ui-clicks",
                "trust",
                "--shot",
                "/run/darkened-actors.png",
                "--viewpoint-shots",
                "/run/darkened-actors-viewpoints",
                "--check-light",
                "--check-darken",
                "actors",
                "--ticks",
                "300",
                "127.0.0.1:7777",
            ]
        );
    }

    #[test]
    fn dispatch_refuses_script_runs_and_extra_arguments() {
        let mut out = Vec::new();
        assert_eq!(run::dispatch(&["frame"], &mut out).unwrap_err().status, 2);
        assert_eq!(run::dispatch(&["doll-grounded", "extra"], &mut out).unwrap_err().status, 2);
    }

    #[test]
    fn guard_derivation_counts_check_settle_frames_and_keeps_server_above_client() {
        let client = ClientTiming { visit_ticks: 20, visit_timeout: Duration::from_secs(30) };
        let server = ServerTiming { tick_hz: 30, idle_timeout: Duration::from_secs(10) };
        let view = ViewTiming {
            camera_path: Duration::from_millis(13_500),
            measure_span: None,
            viewpoints: 4,
            check_settle_frames: 120,
        };

        let unchecked = compute_guards(&DOLL_GROUNDED, client, server, view);
        let checked = compute_guards(&GLOW, client, server, view);
        assert_eq!(checked.client.checked_sub(unchecked.client), Some(SLOWEST_DRAWN_FRAME * 480));

        // 0, 1 and 2 seats: server guard is always at least client guard even when idle_timeout < visit_timeout.
        for def in [&SKY_DAY, &GLOW, &GLOW_BEAM] {
            let g = compute_guards(def, client, server, view);
            assert!(g.server >= g.client, "server guard {:?} < client guard {:?} for {}", g.server, g.client, def.set);
        }

        // Exact formula for 2 seats (glow-beam).
        let stay = view.viewpoint_span(GLOW_BEAM.ticks, server.tick_hz) + SLOWEST_DRAWN_FRAME * 480;
        let g2 = compute_guards(&GLOW_BEAM, client, server, view);
        let expected_server = client.visit_timeout * 2
            + (client.visit_timeout + stay)
            + process::DEFAULT_GRACE
            + server.idle_timeout
            + GUARD_MARGIN;
        assert_eq!(g2.server, expected_server);
    }

    fn valid_darkened_log(extra: &str) -> String {
        let mut text = String::new();
        let _ = writeln!(text, "gpu vendor Mesa | renderer llvmpipe | version 4.5");
        let _ = writeln!(text, "display: x11, compositor off, window manager none, window 1280x720");
        for &mark in frames::REPORTED_MARKS {
            let _ = writeln!(text, "mark {mark}: 1.000 ms");
        }
        for &block in frames::REPORTED_FROZEN_MEMORY {
            let _ =
                writeln!(text, "memory {block} frozen: block 1024 bytes, footprints 4096 bytes, resident 8192 bytes");
        }
        for &name in frames::REPORTED_TIMINGS {
            let counted = if name == "gpu" { 98 } else { 100 };
            let _ = writeln!(
                text,
                "timing {name} [wall]: p50 100..200 p95 200..300 p99 300..400 max 500 mean 150 us, {counted} counted"
            );
        }
        for &name in frames::REPORTED_ON_WORK_TIMINGS {
            let _ = writeln!(
                text,
                "timing {name} [wall]: p50 100..200 p95 200..300 p99 300..400 max 500 mean 150 us, 10 counted"
            );
        }
        let _ = writeln!(text, "untimed gpu frames: 2 of 100");
        let _ = writeln!(text, "memory at exit: resident 123 bytes; gpu memory unknown");
        let _ = writeln!(text, "visit-result OK");
        text.push_str(extra);
        text
    }

    fn darkened_options<'a>() -> JudgeOptions<'a> {
        JudgeOptions {
            name: "darkened-actors",
            stamp: Path::new("darkened.stamp"),
            client_status: 1,
            client_log: Path::new("darkened-client.log"),
            server_log: Path::new("darkened-server.log"),
            mode: Mode::Ticks,
            sync: Sync::Synced,
            render_path: "",
            eyes: false,
            check: true,
            check_needs: &[],
            on_work_timings: frames::REPORTED_ON_WORK_TIMINGS,
        }
    }

    #[test]
    fn darkened_mapping_accepts_only_clean_darker_pixel_failures() {
        let options = darkened_options();
        let refresh = |_: &str| Some("60".to_owned());

        // Ok from judge fails.
        let mut out = Vec::new();
        let err = map_darkened("actors", Ok(()), Cause::None, &options, "", "", &refresh, &mut out).unwrap_err();
        assert_eq!(err.status, 1);
        assert!(err.said.unwrap().contains("passed a run whose actors was darkened on purpose"));

        // Status 1 with 0 darker fails.
        let zero_darker = valid_darkened_log(
            "shot: viewpoint a, 10 runs of 64 quads drawn, session held\n\
             check: viewpoint a, 100 samples, 100 judged, 0 skipped, 0 darker, worst 0.0\n",
        );
        let mut out = Vec::new();
        let err =
            map_darkened("actors", Err(Exit::status(1)), Cause::Client, &options, &zero_darker, "", &refresh, &mut out)
                .unwrap_err();
        assert_eq!(err.status, 1);
        assert!(err.said.unwrap().contains("not for a darker pixel alone"));

        // Status 1 with 3 darker, gates passing, visit-result OK, cause Client -> Ok.
        let good = valid_darkened_log(
            "shot: viewpoint a, 10 runs of 64 quads drawn, session held\n\
             check: viewpoint a, 100 samples, 100 judged, 0 skipped, 3 darker, worst -0.2: fails, a pixel drawn darker than the sim\n",
        );
        let mut out = Vec::new();
        map_darkened("actors", Err(Exit::status(1)), Cause::Client, &options, &good, "", &refresh, &mut out).unwrap();
        assert!(
            String::from_utf8(out)
                .unwrap()
                .contains("darkened: the light check failed the run whose actors was darkened")
        );

        // Second viewpoint failing for another reason -> fails.
        let other_reason = valid_darkened_log(
            "shot: viewpoint a, 10 runs of 64 quads drawn, session held\n\
             shot: viewpoint b, 10 runs of 64 quads drawn, session held\n\
             check: viewpoint a, 100 samples, 100 judged, 0 skipped, 3 darker, worst -0.2: fails, a pixel drawn darker than the sim\n\
             check: viewpoint b, 100 samples, 0 judged, 100 skipped, 0 darker, worst 0.0: fails, no pixel judged\n",
        );
        let mut out = Vec::new();
        let err = map_darkened(
            "actors",
            Err(Exit::status(1)),
            Cause::Client,
            &options,
            &other_reason,
            "",
            &refresh,
            &mut out,
        )
        .unwrap_err();
        assert_eq!(err.status, 1);
        assert!(err.said.unwrap().contains("not for a darker pixel alone"));

        // Second viewpoint Unjudged (fails check_light in gates) -> fails.
        let unjudged = valid_darkened_log(
            "shot: viewpoint a, 10 runs of 64 quads drawn, session held\n\
             shot: viewpoint b, 10 runs of 64 quads drawn, session held\n\
             check: viewpoint a, 100 samples, 100 judged, 0 skipped, 3 darker, worst -0.2: fails, a pixel drawn darker than the sim\n\
             check: viewpoint b never settled in 120 frames\n",
        );
        let mut out = Vec::new();
        let err =
            map_darkened("actors", Err(Exit::status(1)), Cause::Client, &options, &unjudged, "", &refresh, &mut out)
                .unwrap_err();
        assert_eq!(err.status, 1);
        assert!(err.said.unwrap().contains("not for a darker pixel alone"));

        // Missing visit-result OK -> fails.
        let no_visit_ok = good.replace("visit-result OK\n", "");
        let mut out = Vec::new();
        let err =
            map_darkened("actors", Err(Exit::status(1)), Cause::Client, &options, &no_visit_ok, "", &refresh, &mut out)
                .unwrap_err();
        assert_eq!(err.status, 1);
        assert!(err.said.unwrap().contains("no 'visit-result OK' line"));

        // Cause Other (e.g. a seat left) -> fails.
        let mut out = Vec::new();
        let err = map_darkened("actors", Err(Exit::status(1)), Cause::Other, &options, &good, "", &refresh, &mut out)
            .unwrap_err();
        assert_eq!(err.status, 1);
        assert!(err.said.unwrap().contains("not for a darker pixel alone"));

        // Statuses 3, 2 and 143 pass through unchanged.
        for status in [verdict::VOID, 2, 143] {
            let mut out = Vec::new();
            let err = map_darkened(
                "actors",
                Err(Exit::status(status)),
                Cause::Client,
                &options,
                &good,
                "",
                &refresh,
                &mut out,
            )
            .unwrap_err();
            assert_eq!(err.status, status);
        }
    }
}
