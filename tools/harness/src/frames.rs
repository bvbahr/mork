//! Frame run judgement: window void reasons, reported-line and memory gates, GPU untimed-frame
//! limits, synced and unsynced frame-interval gates (`D-5Z5Q2DZOX7OJWKY5`), session-held shot
//! checks, and light-check coverage (`D-XDQ52J3CWCCNGQVL`).
//!
//! Called in-process by `run/frame_run.rs` for the frame check, evidence and measured runs.

use std::fs;
use std::io::Write;
use std::path::Path;

use crate::report::{CheckViewpoint, ClientReport, SessionState, Shot, first_window_in};
use crate::{Done, Exit, runs, verdict, window};

/// Frames the GPU may leave untimed, in percent: the first, and those whose results were still out
/// when the client shut down, are a handful of a run's hundreds.
pub const UNTIMED_PERCENT_LIMIT: u64 = 5;

/// How much slower than the refresh, or than the work in them, the frames may come at their median,
/// in tenths.
pub const INTERVAL_TENTHS_LIMIT: u64 = 15;

/// What presenting an unsynced frame may add to its interval beyond `INTERVAL_TENTHS_LIMIT`, in
/// microseconds: a cost per frame that neither the GPU's timer nor the main thread's CPU counts,
/// set from the reference machine's measured cost with margin, and far below a 120 fps frame
/// limiter's cap (`D-5Z5Q2DZOX7OJWKY5`).
pub const PRESENT_ALLOWANCE_US: u64 = 2000;

/// An unsynced run whose work takes at most this much of a refresh, in tenths, must bring its
/// frames in at most `UNSYNCED_INTERVAL_TENTHS` of one: a wait on the refresh would hold them to a
/// whole one.
pub const UNSYNCED_WORK_TENTHS: u64 = 8;
pub const UNSYNCED_INTERVAL_TENTHS: u64 = 9;

/// Marks every frame run reports; a missing one is an instrument that went quiet.
pub const REPORTED_MARKS: &[&str] = &[
    "launch-to-main",
    "settings-load",
    "launch-to-main-end",
    "launch-to-init",
    "content-seed",
    "content-footprint",
    "content-load",
    "scene-build",
    "launch-to-init-end",
    "launch-to-first-frame",
    "connect-to-joined",
    "connect-to-first-chunk",
    "connect-to-near-meshed",
    "connect-to-playable",
];

/// Frozen memory blocks every frame run reports.
pub const REPORTED_FROZEN_MEMORY: &[&str] = &["process", "ui", "content", "session"];

/// Timings every frame run reports (taken on every frame, or every frame a session is held).
pub const REPORTED_TIMINGS: &[&str] = &[
    "gpu",
    "gpu-upload",
    "gpu-actors",
    "gpu-terrain",
    "gpu-land",
    "gpu-window",
    "terrain-upload",
    "terrain-pages",
    "terrain-cull",
    "frame",
    "frame-interval",
    "draw",
    "visit",
    "pump",
    "actors-pump",
    "actors-script",
    "actors-upload",
    "ui",
];

/// Timings taken only when there is work for them: a whole-visit run always has some (meshing,
/// worker jobs and UI script loading), while a measured window held on a still view may not.
pub const REPORTED_ON_WORK_TIMINGS: &[&str] = &["mesh-job", "worker-job", "ui-script"];

/// Timings echoed in the run summary whenever the client logged them, without requiring them on
/// runs that do no work of that kind (such as daytime runs with no flashlight beam box).
pub const REPORTED_OPTIONAL_TIMINGS: &[&str] = &["cone-job"];

/// Beam exposure lines required of a run whose definition asks for them (`beam_exposure`).
pub const REPORTED_EXPOSURE: &[&str] = &["beam-exposure all", "beam-exposure gpu-terrain", "beam-exposure gpu p99"];

/// Whether a frame run measured a `window` or a whole visit of `ticks`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Window,
    Ticks,
}

/// Whether the run waited on the display refresh (`synced`) or turned it off (`unsynced`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sync {
    Synced,
    Unsynced,
}

/// What each picture of a run must hold, beside the terrain that every one must.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pictured {
    Terrain,
    /// `needs: actors`: the run's pictures are of actors.
    Actors,
}

/// Options for judging a finished frame run.
pub struct JudgeOptions<'a> {
    pub name: &'a str,
    pub stamp: &'a Path,
    pub client_status: u8,
    pub client_log: &'a Path,
    pub server_log: &'a Path,
    pub mode: Mode,
    pub sync: Sync,
    pub render_path: &'a str,
    pub eyes: bool,
    pub pictured: Pictured,
    /// The names of the viewpoints of the run's content set, none of a run that shoots from its eyes.
    pub viewpoints: &'a [String],
    pub check: bool,
    pub check_needs: &'a [&'a str],
    /// The least pixels of a kind that every viewpoint must have judged.
    pub check_floors: &'a [(&'a str, u64)],
    pub on_work_timings: &'a [&'a str],
    /// Whether the run's flashlights are judged by what they cost: it reports `REPORTED_EXPOSURE`.
    pub beam_exposure: bool,
}

/// Judges a frame run in the live environment (`MORK_DISPLAY`, `MORK_SOFTWARE_RENDER`,
/// `MORK_MEASURE_LOCK`, `TEST_OTHERS_PERCENT`, and `xrandr`).
pub fn judge(options: &JudgeOptions<'_>, out: &mut dyn Write) -> Done {
    let entry = *runs::lookup(options.name)?;
    let (display, software_render) = runs::env_display();
    let lock = std::env::var("MORK_MEASURE_LOCK").unwrap_or_default();
    judge_with(
        options,
        entry,
        &display,
        software_render,
        &lock,
        &|| verdict::setting("TEST_OTHERS_PERCENT"),
        &window::display_refresh_hz,
        out,
    )
}

/// Testable core of `judge`, taking the display, lock, load limit and refresh-rate lookup as
/// explicit inputs instead of reading process environment variables or spawning `xrandr`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn judge_with(
    options: &JudgeOptions<'_>,
    entry: runs::Run,
    display: &str,
    software_render: bool,
    lock: &str,
    others: &dyn Fn() -> Result<f64, Exit>,
    refresh_hz: &dyn Fn(&str) -> Option<String>,
    out: &mut dyn Write,
) -> Done {
    let client_text = fs::read_to_string(options.client_log).unwrap_or_default();
    let void_why = if options.mode == Mode::Window {
        first_window_in(&client_text).and_then(|window| window.void_reason()).unwrap_or_default()
    } else {
        String::new()
    };

    let stamp_text = fs::read_to_string(options.stamp)?;
    out.write_all(stamp_text.as_bytes())?;
    write_summary_lines(&client_text, options.on_work_timings, out)?;
    writeln!(out, "server:")?;
    if let Ok(server_text) = fs::read_to_string(options.server_log) {
        for line in server_text.lines() {
            if !line.starts_with("listening ") {
                writeln!(out, "{line}")?;
            }
        }
    }

    verdict::run_verdict_for(
        entry,
        options.stamp,
        &void_why,
        options.render_path,
        display,
        software_render,
        lock,
        others,
        out,
    )?;

    if options.client_status != 0 {
        let trimmed = client_text.trim_end_matches('\n');
        return Err(Exit { status: options.client_status, said: (!trimmed.is_empty()).then(|| trimmed.to_owned()) });
    }

    gates(options, &client_text, display, refresh_hz, out).map_err(|why| frames_fail(&why, &client_text))
}

pub(crate) fn frames_fail(why: &str, client_text: &str) -> Exit {
    let trimmed = client_text.trim_end_matches('\n');
    let said = if trimmed.is_empty() { why.to_owned() } else { format!("{why}\n{trimmed}") };
    Exit::fail(said)
}

/// Prints the summary lines from the client log in the order the shell's judge once printed
/// them: headline lines first, then reported marks, memory, timings, untimed frames and exposure.
fn write_summary_lines(client_text: &str, on_work_timings: &[&str], out: &mut dyn Write) -> io::Result<()> {
    for line in client_text.lines() {
        if is_headline_line(line) {
            writeln!(out, "{line}")?;
        }
    }
    for line in client_text.lines() {
        if is_reported_line(line, on_work_timings) {
            writeln!(out, "{line}")?;
        }
    }
    Ok(())
}

use std::io;

fn is_headline_line(line: &str) -> bool {
    const PREFIXES: &[&str] =
        &["display: ", "window: ", "actors: ", "check: ", "walk moving: ", "walk stationary: ", "builds predicted: "];
    PREFIXES.iter().any(|prefix| line.starts_with(prefix))
}

fn is_reported_line(line: &str, on_work_timings: &[&str]) -> bool {
    if line.starts_with("untimed gpu frames:") {
        return true;
    }
    if REPORTED_EXPOSURE.iter().any(|prefix| line.starts_with(prefix)) {
        return true;
    }
    if let Some(rest) = line.strip_prefix("mark ")
        && let Some((name, _)) = rest.split_once(':')
    {
        return REPORTED_MARKS.contains(&name);
    }
    if let Some(rest) = line.strip_prefix("memory ")
        && let Some((block, _)) = rest.split_once(" frozen:")
    {
        return REPORTED_FROZEN_MEMORY.contains(&block);
    }
    if let Some(rest) = line.strip_prefix("timing ")
        && let Some((name, _)) = rest.split_once(" [")
    {
        return REPORTED_TIMINGS.contains(&name)
            || REPORTED_ON_WORK_TIMINGS.contains(&name)
            || REPORTED_OPTIONAL_TIMINGS.contains(&name)
            || on_work_timings.contains(&name);
    }
    false
}

/// All gates a frame run's log must pass once its verdict has not voided it.
pub fn gates(
    options: &JudgeOptions<'_>,
    client_text: &str,
    display: &str,
    refresh_hz: &dyn Fn(&str) -> Option<String>,
    out: &mut dyn Write,
) -> Result<(), String> {
    let report = ClientReport::read(client_text)?;
    if options.mode == Mode::Window && report.window.is_none() {
        return Err("the client reported no window".into());
    }
    for &mark in REPORTED_MARKS {
        if !report.marks.contains_key(mark) {
            return Err(format!("the client did not report 'mark {mark}:'"));
        }
    }
    for &block in REPORTED_FROZEN_MEMORY {
        if !report.frozen_memory.contains_key(block) {
            return Err(format!("the client did not report 'memory {block} frozen:'"));
        }
    }
    for &timing_name in REPORTED_TIMINGS {
        if !report.timings.contains_key(timing_name) {
            return Err(format!("the client did not report 'timing {timing_name} ['"));
        }
    }
    for &timing_name in options.on_work_timings {
        if !report.timings.contains_key(timing_name) {
            return Err(format!("the client did not report 'timing {timing_name} ['"));
        }
    }
    if options.beam_exposure {
        for &exposure in REPORTED_EXPOSURE {
            if !report.beam_exposure.iter().any(|line| line.starts_with(exposure)) {
                return Err(format!("the client did not report '{exposure}'"));
            }
        }
    }
    let untimed = report.untimed_gpu.ok_or_else(|| "the client did not report 'untimed gpu frames:'".to_owned())?;
    if report.memory.and_then(|memory| memory.resident).is_none() {
        return Err("the client did not report its memory at exit as the harness reads it".into());
    }

    let gpu_counted = report.timings["gpu"].counted;
    if u128::from(gpu_counted) + u128::from(untimed.untimed) > u128::from(untimed.frames) {
        return Err(format!(
            "the GPU timed {gpu_counted} frames and left {} untimed, of only {}",
            untimed.untimed, untimed.frames
        ));
    }
    if u128::from(untimed.untimed) * 100 > u128::from(untimed.frames) * u128::from(UNTIMED_PERCENT_LIMIT) {
        return Err(format!(
            "the GPU left {} of {} frames untimed, past {UNTIMED_PERCENT_LIMIT}%",
            untimed.untimed, untimed.frames
        ));
    }

    if !display.is_empty() {
        let hz_str = refresh_hz(display)
            .ok_or_else(|| format!("xrandr does not say the refresh rate of X display {display}"))?;
        let hz: f64 =
            hz_str.parse().map_err(|_| format!("xrandr does not say the refresh rate of X display {display}"))?;
        if options.sync == Sync::Synced {
            let interval_us = report.timings["frame-interval"].p50[0];
            #[allow(clippy::cast_precision_loss)]
            let within = (interval_us as f64) * hz <= 1e6 * (INTERVAL_TENTHS_LIMIT as f64) / 10.0;
            if !within {
                return Err(format!(
                    "frames came every {interval_us} us at their median, slower than {INTERVAL_TENTHS_LIMIT} tenths \
                     of a {hz_str} Hz refresh"
                ));
            }
        } else {
            // Upper bounds throughout, so neither side of a comparison is given its bucket's slack.
            let interval_us = report.timings["frame-interval"].p50[1];
            // The slower of the GPU's frame, its uploads included, and the main thread's.
            let work_us = report.timings["gpu"].p50[1].max(report.timings["frame"].p50[1]);
            unsynced_gates(interval_us, work_us, hz, &hz_str, out)?;
        }
    }

    check_held(&report, options.eyes, options.pictured, options.viewpoints)?;
    if options.check {
        check_light(&report, options.check_needs, options.check_floors)?;
    }
    Ok(())
}

/// Checks that the client shot its viewpoints (or from its eyes when `eyes` is true) while its
/// session was held, and that none of the pictures is of nothing: each by itself draws terrain, and where the run's
/// are `Pictured::Actors` an actor, so that no good picture hides an empty one. `viewpoints` are those of the
/// content set the run was on: each was shot, as a picture that is missing says nothing of what it would hold.
pub fn check_held(report: &ClientReport, eyes: bool, pictured: Pictured, viewpoints: &[String]) -> Result<(), String> {
    for shot in &report.shots {
        let (of, drawn) = match shot {
            Shot::Viewpoint { name, drawn, .. } => (format!("viewpoint {name}"), drawn),
            Shot::Eyes { drawn, .. } => ("the shot from the eyes".to_owned(), drawn),
            Shot::Ui { .. } => continue,
        };
        if drawn.terrain_runs == 0 {
            return Err(format!("{of} drew no terrain"));
        }
        if pictured == Pictured::Actors && drawn.actors == 0 {
            return Err(format!("{of} drew no actor, in a run whose pictures are of actors"));
        }
    }
    if eyes {
        if !report.shots.iter().any(|shot| matches!(shot, Shot::Eyes { session: SessionState::Held, .. })) {
            return Err("the client did not shoot from its eyes while its session held".into());
        }
        return Ok(());
    }
    if !report.shots.iter().any(|shot| matches!(shot, Shot::Viewpoint { .. })) {
        return Err("the client shot no viewpoint".into());
    }
    let shot = |wanted: &String| {
        report.shots.iter().any(|shot| matches!(shot, Shot::Viewpoint { name, .. } if name == wanted))
    };
    if let Some(missing) = viewpoints.iter().find(|wanted| !shot(wanted)) {
        return Err(format!("viewpoint {missing} was not shot"));
    }
    if report.shots.iter().any(|shot| matches!(shot, Shot::Viewpoint { session: SessionState::Ended, .. })) {
        return Err("a viewpoint was shot after the session ended, its actors placed about an earlier eye".into());
    }
    Ok(())
}

/// Checks that the light check judged every viewpoint shot, each by its name and once, covered every required pixel kind in some viewpoint, and
/// judged in each of them at least what `floors` asks of a kind
/// (`D-XDQ52J3CWCCNGQVL`).
pub fn check_light(report: &ClientReport, needs: &[&str], floors: &[(&str, u64)]) -> Result<(), String> {
    let mut shots: Vec<&str> = report
        .shots
        .iter()
        .filter_map(|shot| match shot {
            Shot::Viewpoint { name, .. } => Some(name.as_str()),
            Shot::Eyes { .. } | Shot::Ui { .. } => None,
        })
        .collect();
    let mut judged: Vec<&str> = report
        .checks
        .iter()
        .filter_map(|check| match check {
            CheckViewpoint::Judged { name, .. } => Some(name.as_str()),
            CheckViewpoint::Unjudged { .. } => None,
        })
        .collect();
    shots.sort_unstable();
    judged.sort_unstable();
    if judged != shots {
        return Err(format!(
            "the light check judged the viewpoints [{}], and those shot are [{}]",
            judged.join(", "),
            shots.join(", ")
        ));
    }
    for &need in needs {
        let total: u64 = report
            .checks
            .iter()
            .filter_map(|check| match check {
                CheckViewpoint::Judged { counts, .. } => Some(counts.get(need).copied().unwrap_or(0)),
                CheckViewpoint::Unjudged { .. } => None,
            })
            .sum();
        if total == 0 {
            return Err(format!("the light check judged no {need} pixel in any viewpoint"));
        }
    }
    for check in &report.checks {
        let CheckViewpoint::Judged { name, counts } = check else { continue };
        for &(kind, floor) in floors {
            let judged = counts.get(kind).copied().unwrap_or(0);
            if judged < floor {
                return Err(format!(
                    "the light check judged {judged} {kind} pixels in viewpoint {name}, under {floor}"
                ));
            }
        }
    }
    Ok(())
}

/// The gates an unsynced run's frames pass on a real display (`D-5Z5Q2DZOX7OJWKY5`), given the
/// median frame interval and the slower of GPU and main-thread work, in microseconds.
pub fn unsynced_gates(
    interval_us: u64,
    work_us: u64,
    refresh_hz: f64,
    refresh_hz_str: &str,
    out: &mut dyn Write,
) -> Result<(), String> {
    if u128::from(interval_us) * 10
        > u128::from(work_us) * u128::from(INTERVAL_TENTHS_LIMIT) + u128::from(PRESENT_ALLOWANCE_US) * 10
    {
        return Err(format!(
            "frames came every {interval_us} us at their median, slower than {INTERVAL_TENTHS_LIMIT} tenths of the \
             {work_us} us of work in them and {PRESENT_ALLOWANCE_US} us of presenting"
        ));
    }
    // Heavier work hides the wait, and the run says so.
    #[allow(clippy::cast_precision_loss)]
    let light_work = (work_us as f64) * refresh_hz * 10.0 <= 1e6 * (UNSYNCED_WORK_TENTHS as f64);
    if light_work {
        #[allow(clippy::cast_precision_loss)]
        let beats_refresh = (interval_us as f64) * refresh_hz * 10.0 <= 1e6 * (UNSYNCED_INTERVAL_TENTHS as f64);
        if !beats_refresh {
            return Err(format!(
                "frames came every {interval_us} us at their median, not faster than a {refresh_hz_str} Hz refresh: \
                 the wait on it was not turned off"
            ));
        }
        writeln!(out, "unsynced: frames beat the {refresh_hz_str} Hz refresh")
            .map_err(|error| format!("writing unsynced verdict failed: {error}"))?;
    } else {
        writeln!(
            out,
            "unsynced: the {work_us} us of work fills most of a {refresh_hz_str} Hz refresh, so the frames cannot \
             show the wait was off"
        )
        .map_err(|error| format!("writing unsynced verdict failed: {error}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::Drawn;
    use crate::stamp::tests::{RADEON, with, work};
    use crate::verdict::VOID;
    use crate::verdict::tests::judged_stamp;
    use std::fmt::Write as _;
    use std::path::PathBuf;

    const LLVMPIPE: &str = "gpu vendor Mesa | renderer llvmpipe (LLVM 19.1.7, 256 bits) | version 4.5 (Core Profile) Mesa 25.0.7-2+deb13u1";

    /// Builds a well-formed client log with every reported line, `untimed` of 100 GPU frames
    /// untimed, and optional extra lines (such as `shot:` or `check:` lines).
    fn frames_log(window_line: Option<&str>, untimed: u64, memory_exit: Option<&str>, extra: &str) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "{RADEON}");
        let _ = writeln!(out, "display: x11, compositor off, window manager none, window 1280x720");
        if let Some(line) = window_line {
            let _ = writeln!(out, "{line}");
        }
        for &mark in REPORTED_MARKS {
            let _ = writeln!(out, "mark {mark}: 1.000 ms");
        }
        for &block in REPORTED_FROZEN_MEMORY {
            let _ =
                writeln!(out, "memory {block} frozen: block 1024 bytes, footprints 4096 bytes, resident 8192 bytes");
        }
        for &name in REPORTED_TIMINGS {
            let counted = if name == "gpu" { 10 } else { 100 };
            let _ = writeln!(
                out,
                "timing {name} [wall]: p50 100..200 p95 200..300 p99 300..400 max 500 mean 150 us, {counted} counted"
            );
        }
        let _ = writeln!(out, "untimed gpu frames: {untimed} of 100");
        if let Some(mem) = memory_exit {
            let _ = writeln!(out, "{mem}");
        }
        out.push_str(extra);
        out
    }

    fn stamp_with_line(folder: &Path, name: &str, base: &Path, key: &str, line: &str) -> PathBuf {
        let path = folder.join(name);
        fs::write(&path, with(&fs::read_to_string(base).unwrap(), key, &[line])).unwrap();
        path
    }

    struct JudgeCase<'a> {
        run: &'a str,
        stamp: &'a Path,
        client_log: &'a str,
        client_status: u8,
        display: &'a str,
        eyes: bool,
    }

    fn run_judged(folder: &Path, id: &str, case: &JudgeCase<'_>) -> (u8, String, String) {
        let client_path = folder.join(format!("{id}-client.log"));
        let server_path = folder.join(format!("{id}-server.log"));
        fs::write(&client_path, case.client_log).unwrap();
        fs::write(&server_path, "").unwrap();
        let options = JudgeOptions {
            name: case.run,
            stamp: case.stamp,
            client_status: case.client_status,
            client_log: &client_path,
            server_log: &server_path,
            mode: Mode::Window,
            sync: Sync::Unsynced,
            render_path: "window on X display :0",
            eyes: case.eyes,
            pictured: Pictured::Terrain,
            viewpoints: &[],
            check: false,
            check_needs: &[],
            check_floors: &[],
            on_work_timings: &[],
            beam_exposure: false,
        };
        let entry = *runs::find(case.run).unwrap();
        let mut out = Vec::new();
        let result =
            judge_with(&options, entry, case.display, false, "", &|| Ok(7.0), &|_| Some("60".into()), &mut out);
        let stdout = String::from_utf8(out).unwrap();
        match result {
            Ok(()) => (0, stdout, String::new()),
            Err(exit) => (exit.status, stdout, exit.said.unwrap_or_default()),
        }
    }

    fn assert_judged(folder: &Path, id: &str, want: u8, wanted_line: &str, case: &JudgeCase<'_>) {
        let (status, stdout, stderr) = run_judged(folder, id, case);
        let combined = format!("{stdout}{stderr}");
        assert_eq!(status, want, "{id}: exited {status}, not {want}:\n{combined}");
        assert!(
            combined.lines().any(|line| line.starts_with(wanted_line)),
            "{id}: did not say '{wanted_line}':\n{combined}"
        );
        if want != VOID {
            assert!(!combined.contains(" is void, "), "{id}: unexpectedly said void:\n{combined}");
        }
    }

    /// Void verdicts take precedence over client and gate failures on measurements; a software
    /// renderer on a named display is refused before either.
    #[test]
    fn frame_judge_voids_measurements_before_client_or_gate_failures() {
        let folder = work("frames-void-precedence");
        let counts = judged_stamp(&folder, "counts.stamp", "performance", 6.8);
        let busy = judged_stamp(&folder, "busy.stamp", "performance", 28.16);
        let power_changed = stamp_with_line(
            &folder,
            "power-changed.stamp",
            &counts,
            "power",
            "power unknown: it changed during the run, from 'profile balanced, on AC' to 'profile performance, on battery'",
        );
        let llvmpipe_busy = stamp_with_line(&folder, "llvmpipe-busy.stamp", &busy, "gpu", LLVMPIPE);
        let mem = Some("memory at exit: resident 123 bytes; gpu memory unknown");
        let whole = frames_log(Some("window: 1200 frames over 20000 ms, 60 fps"), 50, mem, "");
        let short = frames_log(Some("window: 900 frames over 60000 ms, 15 fps; short of 300 frames"), 50, mem, "");

        let cases = [
            ("holds-fails-gate", 1, "the GPU left 50 of 100 frames untimed", &counts, &whole, 0),
            (
                "power-changed-fails-gate",
                VOID,
                "frame is void, neither pass nor fail: its stamp does not hold; run it again",
                &power_changed,
                &whole,
                0,
            ),
            (
                "short-window-fails-gate",
                VOID,
                "frame is void, neither pass nor fail: its measured window closed short of 300 frames; run it again",
                &counts,
                &short,
                0,
            ),
            (
                "power-changed-client-failed",
                VOID,
                "frame is void, neither pass nor fail: its stamp does not hold; run it again",
                &power_changed,
                &whole,
                124,
            ),
            (
                "short-window-client-failed",
                VOID,
                "frame is void, neither pass nor fail: its measured window closed short of 300 frames; run it again",
                &counts,
                &short,
                124,
            ),
            ("holds-client-failed", 124, "other processes used ", &counts, &whole, 124),
            (
                "llvmpipe-named-display-loaded-client-failed",
                2,
                "frame drew with a software renderer on X display :0",
                &llvmpipe_busy,
                &whole,
                124,
            ),
            (
                "measured-loaded-fails-gate",
                VOID,
                "frame is void, neither pass nor fail: other processes used more than 7 % of the machine's CPU; run it again",
                &busy,
                &whole,
                0,
            ),
        ];
        for (id, want, wanted_line, stamp, client_log, client_status) in cases {
            assert_judged(
                &folder,
                id,
                want,
                wanted_line,
                &JudgeCase { run: "frame", stamp, client_log, client_status, display: ":0", eyes: false },
            );
        }
    }

    /// Evidence runs measure nothing: they are never voided on a loaded host or short window,
    /// fail on their own client or gate status, and are still refused on a named display drawn by
    /// a software renderer (while allowed off any display).
    #[test]
    fn frame_judge_leaves_evidence_unjudged_and_enforces_software_renderer_rules() {
        let folder = work("frames-evidence");
        let counts = judged_stamp(&folder, "counts.stamp", "performance", 6.8);
        let busy = judged_stamp(&folder, "busy.stamp", "performance", 28.16);
        let llvmpipe = stamp_with_line(&folder, "llvmpipe.stamp", &counts, "gpu", LLVMPIPE);
        let mem = Some("memory at exit: resident 123 bytes; gpu memory unknown");
        let win = Some("window: 1200 frames over 20000 ms, 60 fps");
        let whole = frames_log(win, 50, mem, "");
        let short = frames_log(Some("window: 900 frames over 60000 ms, 15 fps; short of 300 frames"), 50, mem, "");
        let held = frames_log(
            win,
            2,
            mem,
            "shot: viewpoint near, 10 runs of 64 quads drawn, 1 actors submitted, session held\n",
        );

        let cases = [
            ("evidence-loaded-fails-gate", 1, "the GPU left 50 of 100 frames untimed", &busy, &whole, 0, ":0"),
            ("evidence-loaded-client-failed", 124, "window: 1200 frames", &busy, &whole, 124, ":0"),
            (
                "evidence-short-window-fails-gate",
                1,
                "doll-grounded is not judged, as it measures nothing: its measured window closed short",
                &counts,
                &short,
                0,
                ":0",
            ),
            (
                "evidence-llvmpipe-named-display",
                2,
                "doll-grounded drew with a software renderer on X display :0",
                &llvmpipe,
                &held,
                0,
                ":0",
            ),
            ("evidence-llvmpipe-off-display", 0, "window: 1200 frames", &llvmpipe, &held, 0, ""),
        ];
        for (id, want, wanted_line, stamp, client_log, client_status, display) in cases {
            assert_judged(
                &folder,
                id,
                want,
                wanted_line,
                &JudgeCase { run: "doll-grounded", stamp, client_log, client_status, display, eyes: false },
            );
        }
    }

    /// Each picture is judged by itself: one empty picture among good ones fails the run, and is named.
    #[test]
    fn a_picture_of_nothing_fails_whatever_the_others_hold() {
        let shot = |name: &str, terrain_runs, actors| {
            let drawn = Drawn { terrain_runs, actors };
            Shot::Viewpoint { name: name.into(), session: SessionState::Held, drawn }
        };
        let judged = |shots: Vec<Shot>, pictured| {
            check_held(&ClientReport { shots, ..ClientReport::default() }, false, pictured, &[])
        };
        let good = || shot("near", 10, 1);
        assert_eq!(judged(vec![good(), shot("far", 10, 0)], Pictured::Terrain), Ok(()));
        assert_eq!(
            judged(vec![good(), shot("sky", 0, 1), good()], Pictured::Terrain),
            Err("viewpoint sky drew no terrain".to_owned())
        );
        assert_eq!(
            judged(vec![good(), shot("bare", 10, 0), good()], Pictured::Actors),
            Err("viewpoint bare drew no actor, in a run whose pictures are of actors".to_owned())
        );
        let two = ["near".to_owned(), "far".to_owned()];
        let report = ClientReport { shots: vec![good()], ..ClientReport::default() };
        assert_eq!(check_held(&report, false, Pictured::Actors, &two[..1]), Ok(()));
        assert_eq!(check_held(&report, false, Pictured::Actors, &two), Err("viewpoint far was not shot".to_owned()));
        let eyes = |terrain_runs| Shot::Eyes { session: SessionState::Held, drawn: Drawn { terrain_runs, actors: 1 } };
        let report = ClientReport { shots: vec![eyes(10), eyes(0)], ..ClientReport::default() };
        assert_eq!(
            check_held(&report, true, Pictured::Actors, &[]),
            Err("the shot from the eyes drew no terrain".to_owned())
        );
    }

    /// Every counted frame run must report its resident memory at exit and shoot its viewpoints
    /// (or from its eyes when `eyes` is set) while its session is held.
    #[test]
    fn frame_judge_enforces_memory_at_exit_and_held_shots() {
        let folder = work("frames-held-and-memory");
        let counts = judged_stamp(&folder, "counts.stamp", "performance", 6.8);
        let mem = Some("memory at exit: resident 123 bytes; gpu memory unknown");
        let win = Some("window: 1200 frames over 20000 ms, 60 fps");
        let held_shot = "shot: viewpoint near, 10 runs of 64 quads drawn, 1 actors submitted, session held\n";

        let unshot = frames_log(win, 2, mem, "");
        let held = frames_log(win, 2, mem, held_shot);
        let ended = frames_log(
            win,
            2,
            mem,
            &format!("{held_shot}shot: viewpoint far, 10 runs of 64 quads drawn, 1 actors submitted, session ended\n"),
        );
        let silent = frames_log(win, 2, None, held_shot);
        let unread = frames_log(win, 2, Some("memory at exit: resident unknown; gpu memory 5 bytes"), held_shot);
        let eyes_held = frames_log(
            win,
            2,
            mem,
            "shot: eyes, 6539 runs of 16 quads drawn, 1 actors submitted, 1 builds asked, the last 210 ms before, session held\n",
        );
        let eyes_ended = frames_log(
            win,
            2,
            mem,
            "shot: eyes, 6539 runs of 16 quads drawn, 1 actors submitted, 1 builds asked, the last 210 ms before, session ended\n",
        );

        let cases = [
            ("viewpoint-held", 0, "window: 1200 frames", &held, false),
            ("missing-memory-at-exit", 1, "the client did not report its memory at exit", &silent, false),
            ("unread-resident-memory", 1, "the client did not report its memory at exit", &unread, false),
            ("shot-no-viewpoint", 1, "the client shot no viewpoint", &unshot, false),
            ("shot-viewpoint-after-session-ended", 1, "a viewpoint was shot after the session ended", &ended, false),
            ("eyes-shot-held", 0, "window: 1200 frames", &eyes_held, true),
            ("eyes-shot-missing", 1, "the client did not shoot from its eyes while its session held", &unshot, true),
            (
                "eyes-shot-after-session-ended",
                1,
                "the client did not shoot from its eyes while its session held",
                &eyes_ended,
                true,
            ),
        ];
        for (id, want, wanted_line, client_log, eyes) in cases {
            assert_judged(
                &folder,
                id,
                want,
                wanted_line,
                &JudgeCase { run: "doll-grounded", stamp: &counts, client_log, client_status: 0, display: "", eyes },
            );
        }
    }

    /// Unsynced frame gates allow a bounded presenting cost (`D-5Z5Q2DZOX7OJWKY5`), catch frame
    /// limiters and active vsync on light work, and report when heavy work fills most of a refresh.
    #[test]
    fn unsynced_gates_allow_presenting_cost_and_catch_limiters_and_vsync() {
        let check = |interval: u64, work_us: u64| -> Result<String, String> {
            let mut out = Vec::new();
            unsynced_gates(interval, work_us, 60.0, "60", &mut out)?;
            Ok(String::from_utf8(out).unwrap())
        };
        let slower = format!("slower than {INTERVAL_TENTHS_LIMIT} tenths of the 575 us of work in them");

        // Light work a presenting cost behind, on an integrated GPU (887 vs 575).
        assert!(check(887, 575).unwrap().contains("unsynced: frames beat the 60 Hz refresh"));
        // Light work a presenting cost behind, on a Radeon (3551 vs 2495).
        assert!(check(3551, 2495).unwrap().contains("unsynced: frames beat the 60 Hz refresh"));
        // A 120 fps frame limiter over light work on a 60 Hz screen.
        let err = check(8333, 575).unwrap_err();
        assert!(err.contains(&format!("frames came every 8333 us at their median, {slower}")), "{err}");
        // Just past and right at the work's share plus the presenting allowance.
        let past = 575 * INTERVAL_TENTHS_LIMIT / 10 + PRESENT_ALLOWANCE_US + 1;
        let err = check(past, 575).unwrap_err();
        assert!(err.contains(&format!("frames came every {past} us at their median, {slower}")), "{err}");
        assert!(check(past - 1, 575).unwrap().contains("unsynced: frames beat the 60 Hz refresh"));

        // Light work held to the refresh (wait on vsync not turned off).
        let err = check(16_000, 12_000).unwrap_err();
        assert!(err.contains("not faster than a 60 Hz refresh: the wait on it was not turned off"), "{err}");
        // Heavy work filling most of a 60 Hz refresh cannot prove the wait was off.
        assert!(check(16_000, 14_000).unwrap().contains(
            "unsynced: the 14000 us of work fills most of a 60 Hz refresh, so the frames cannot show the wait was off"
        ));
    }

    #[test]
    fn ticks_mode_requires_work_timings_including_worker_job() {
        let mem = Some("memory at exit: resident 123 bytes; gpu memory unknown");
        let work_timings = "\
timing mesh-job [thread cpu]: p50 10..20 p95 20..30 p99 30..40 max 50 mean 15 us, 10 counted
timing worker-job [thread cpu]: p50 10..20 p95 20..30 p99 30..40 max 50 mean 15 us, 10 counted
timing ui-script [thread cpu]: p50 10..20 p95 20..30 p99 30..40 max 50 mean 15 us, 10 counted
shot: viewpoint near, 10 runs of 64 quads drawn, 1 actors submitted, session held
";
        let options = JudgeOptions {
            name: "frame-players",
            stamp: Path::new("unused"),
            client_status: 0,
            client_log: Path::new("unused"),
            server_log: Path::new("unused"),
            mode: Mode::Ticks,
            sync: Sync::Unsynced,
            render_path: "",
            eyes: false,
            pictured: Pictured::Terrain,
            viewpoints: &[],
            check: false,
            check_needs: &[],
            check_floors: &[],
            on_work_timings: REPORTED_ON_WORK_TIMINGS,
            beam_exposure: false,
        };
        let full = frames_log(None, 2, mem, work_timings);
        gates(&options, &full, "", &|_| None, &mut Vec::new()).unwrap();

        let without_worker_job = full.replace(
            "timing worker-job [thread cpu]: p50 10..20 p95 20..30 p99 30..40 max 50 mean 15 us, 10 counted\n",
            "",
        );
        let err = gates(&options, &without_worker_job, "", &|_| None, &mut Vec::new()).unwrap_err();
        assert_eq!(err, "the client did not report 'timing worker-job ['");
    }

    #[test]
    fn beam_exposure_is_asked_by_the_definition_not_the_name() {
        let mem = Some("memory at exit: resident 123 bytes; gpu memory unknown");
        let work_timings = "\
timing mesh-job [thread cpu]: p50 10..20 p95 20..30 p99 30..40 max 50 mean 15 us, 10 counted
timing worker-job [thread cpu]: p50 10..20 p95 20..30 p99 30..40 max 50 mean 15 us, 10 counted
timing ui-script [thread cpu]: p50 10..20 p95 20..30 p99 30..40 max 50 mean 15 us, 10 counted
shot: viewpoint near, 10 runs of 64 quads drawn, 1 actors submitted, session held
";
        let without = frames_log(None, 2, mem, work_timings);
        let with = format!(
            "{without}beam-exposure all (published/listed:frames): 0/0:100\n\
             beam-exposure gpu-terrain p99 tail of 100 timed (published/listed:ns): 0/0:10\n\
             beam-exposure gpu p99 tail of 100 timed (published/listed:ns): 0/0:10\n"
        );
        let options = JudgeOptions {
            name: "frame-beams",
            stamp: Path::new("unused"),
            client_status: 0,
            client_log: Path::new("unused"),
            server_log: Path::new("unused"),
            mode: Mode::Ticks,
            sync: Sync::Unsynced,
            render_path: "",
            eyes: false,
            pictured: Pictured::Terrain,
            viewpoints: &[],
            check: false,
            check_needs: &[],
            check_floors: &[],
            on_work_timings: REPORTED_ON_WORK_TIMINGS,
            beam_exposure: false,
        };
        gates(&options, &without, "", &|_| None, &mut Vec::new()).unwrap();

        let plain = JudgeOptions { name: "frame-players", beam_exposure: true, ..options };
        let err = gates(&plain, &without, "", &|_| None, &mut Vec::new()).unwrap_err();
        assert_eq!(err, "the client did not report 'beam-exposure all'");
        gates(&plain, &with, "", &|_| None, &mut Vec::new()).unwrap();
    }

    #[test]
    fn on_work_list_overrides_default_requirements() {
        let mem = Some("memory at exit: resident 123 bytes; gpu memory unknown");
        let extra = "\
timing mesh-job [thread cpu]: p50 10..20 p95 20..30 p99 30..40 max 50 mean 15 us, 10 counted
timing worker-job [thread cpu]: p50 10..20 p95 20..30 p99 30..40 max 50 mean 15 us, 10 counted
shot: viewpoint near, 10 runs of 64 quads drawn, 1 actors submitted, session held
";
        let log = frames_log(None, 2, mem, extra);
        let default_options = JudgeOptions {
            name: "frame-players",
            stamp: Path::new("unused"),
            client_status: 0,
            client_log: Path::new("unused"),
            server_log: Path::new("unused"),
            mode: Mode::Ticks,
            sync: Sync::Unsynced,
            render_path: "",
            eyes: false,
            pictured: Pictured::Terrain,
            viewpoints: &[],
            check: false,
            check_needs: &[],
            check_floors: &[],
            on_work_timings: REPORTED_ON_WORK_TIMINGS,
            beam_exposure: false,
        };
        let err = gates(&default_options, &log, "", &|_| None, &mut Vec::new()).unwrap_err();
        assert_eq!(err, "the client did not report 'timing ui-script ['");

        let without_ui_script = JudgeOptions { on_work_timings: &["mesh-job", "worker-job"], ..default_options };
        gates(&without_ui_script, &log, "", &|_| None, &mut Vec::new()).unwrap();

        let window_log = frames_log(Some("window: 1200 frames over 20000 ms, 60 fps"), 2, mem, extra);
        let window_with_work = JudgeOptions { mode: Mode::Window, ..without_ui_script };
        gates(&window_with_work, &window_log, "", &|_| None, &mut Vec::new()).unwrap();
    }

    #[test]
    fn light_check_requires_every_viewpoint_judged_and_each_needed_kind_present() {
        let log = "\
shot: viewpoint a, 10 runs of 64 quads drawn, 1 actors submitted, session held
shot: viewpoint b, 10 runs of 64 quads drawn, 1 actors submitted, session held
check: viewpoint a, 100 samples, 90 judged, 40 lit, 10 carried, 0 beamed, 5 actors, 0 coarse, 0 coarse-beamed, 10 skipped, 0 outside, 0 darker, 0 bad-records, 7 bounded, 0 brighter, 0 slopes, worst 0.000 levels at voxel (0, 0, 0), 1.0 ms over 2 frames
check: viewpoint b, 100 samples, 90 judged, 40 lit, 0 carried, 12 beamed, 0 actors, 3 coarse, 2 coarse-beamed, 10 skipped, 0 outside, 0 darker, 0 bad-records, 7 bounded, 0 brighter, 0 slopes, worst 0.000 levels at voxel (0, 0, 0), 1.0 ms over 2 frames
";
        let report = ClientReport::read(log).unwrap();
        check_light(&report, &["carried", "beamed", "coarse-beamed", "actors"], &[]).unwrap();

        let missing_need = check_light(&report, &["carried", "bogus"], &[]).unwrap_err();
        assert_eq!(missing_need, "the light check judged no bogus pixel in any viewpoint");
        // A floor is asked of each viewpoint, not of all together: `a` alone has the ten carried ones.
        check_light(&report, &[], &[("judged", 90), ("bounded", 7)]).unwrap();
        let too_few = check_light(&report, &[], &[("carried", 10)]).unwrap_err();
        assert_eq!(too_few, "the light check judged 0 carried pixels in viewpoint b, under 10");
        // As a frame meant to show a roof of slants, and showing walls beside them alone.
        let none_shown = check_light(&report, &["carried"], &[("slopes", 1)]).unwrap_err();
        assert_eq!(none_shown, "the light check judged 0 slopes pixels in viewpoint a, under 1");

        let unjudged = ClientReport::read(&log.replace(
            "check: viewpoint b, 100 samples, 90 judged, 40 lit, 0 carried, 12 beamed, 0 actors, 3 coarse, 2 coarse-beamed, 10 skipped, 0 outside, 0 darker, 0 bad-records, 7 bounded, 0 brighter, 0 slopes, worst 0.000 levels at voxel (0, 0, 0), 1.0 ms over 2 frames",
            "check: viewpoint b never settled in 60 frames",
        ))
        .unwrap();
        assert_eq!(
            check_light(&unjudged, &["carried"], &[]).unwrap_err(),
            "the light check judged the viewpoints [a], and those shot are [a, b]"
        );
        // As many judged as shot, but one of them twice and the other never.
        let twice = ClientReport::read(&log.replace("check: viewpoint b", "check: viewpoint a")).unwrap();
        assert_eq!(
            check_light(&twice, &["carried"], &[]).unwrap_err(),
            "the light check judged the viewpoints [a, a], and those shot are [a, b]"
        );
    }

    #[test]
    fn synced_gate_and_gpu_count_bounds_reject_violations() {
        let mem = Some("memory at exit: resident 123 bytes; gpu memory unknown");
        let shot = "shot: viewpoint near, 10 runs of 64 quads drawn, 1 actors submitted, session held\n";
        let log = frames_log(Some("window: 1200 frames over 20000 ms, 60 fps"), 2, mem, shot);
        let options = JudgeOptions {
            name: "frame",
            stamp: Path::new("unused"),
            client_status: 0,
            client_log: Path::new("unused"),
            server_log: Path::new("unused"),
            mode: Mode::Window,
            sync: Sync::Synced,
            render_path: "window on X display :0",
            eyes: false,
            pictured: Pictured::Terrain,
            viewpoints: &[],
            check: false,
            check_needs: &[],
            check_floors: &[],
            on_work_timings: &[],
            beam_exposure: false,
        };
        gates(&options, &log, ":0", &|_| Some("60.00".into()), &mut Vec::new()).unwrap();

        // Median interval 30000 us > 15 tenths of 60 Hz (25000 us).
        let slow =
            log.replace("timing frame-interval [wall]: p50 100..200", "timing frame-interval [wall]: p50 30000..31000");
        let err = gates(&options, &slow, ":0", &|_| Some("60.00".into()), &mut Vec::new()).unwrap_err();
        assert!(err.contains("slower than 15 tenths of a 60.00 Hz refresh"), "{err}");

        // gpu counted (10) + untimed (95) > 100 frames.
        let over_counted = frames_log(Some("window: 1200 frames over 20000 ms, 60 fps"), 95, mem, shot);
        let err = gates(&options, &over_counted, "", &|_| None, &mut Vec::new()).unwrap_err();
        assert_eq!(err, "the GPU timed 10 frames and left 95 untimed, of only 100");
    }

    #[test]
    fn optional_timings_are_echoed_when_present_and_not_required_when_absent() {
        let cone =
            "timing cone-job [thread cpu]: p50 400..420 p95 400..420 p99 400..420 max 410 mean 410 us, 1 counted";
        let mem = Some("memory at exit: resident 123 bytes; gpu memory unknown");
        let shot = "shot: viewpoint near, 10 runs of 64 quads drawn, 1 actors submitted, session held\n";
        let with_cone =
            frames_log(Some("window: 1200 frames over 20000 ms, 60 fps"), 2, mem, &format!("{cone}\n{shot}"));
        let without_cone = frames_log(Some("window: 1200 frames over 20000 ms, 60 fps"), 2, mem, shot);
        let mut echoed = Vec::new();
        write_summary_lines(&with_cone, &[], &mut echoed).unwrap();
        assert!(String::from_utf8(echoed).unwrap().lines().any(|line| line == cone));
        let options = JudgeOptions {
            name: "frame",
            stamp: Path::new("unused"),
            client_status: 0,
            client_log: Path::new("unused"),
            server_log: Path::new("unused"),
            mode: Mode::Window,
            sync: Sync::Unsynced,
            render_path: "",
            eyes: false,
            pictured: Pictured::Terrain,
            viewpoints: &[],
            check: false,
            check_needs: &[],
            check_floors: &[],
            on_work_timings: &[],
            beam_exposure: false,
        };
        gates(&options, &with_cone, "", &|_| None, &mut Vec::new()).unwrap();
        gates(&options, &without_cone, "", &|_| None, &mut Vec::new()).unwrap();
    }
}
