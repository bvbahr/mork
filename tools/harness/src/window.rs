//! Windowed client supervision: virtual X server (`Xvfb -displayfd`) owned and reaped by the
//! supervisor, real display wake/sleep check (`xset`), display mode and refresh (`xrandr`),
//! render-path text, `gpus at launch:` line, `window-close`, the no-assets working folder, and
//! window-specific content spans (`view.json` and play holds) fed into `run::guards`.

use std::fmt;
use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::frames::Sync;
use crate::layout::Layout;
use crate::process::{LineWait, Process, WaitOutcome, read_log};
use crate::run::guards::{ClientTiming, ServerTiming, read_json, ticks_span};
use crate::{Exit, sys};

/// How the frames of a window under a virtual X server reach a screen, as a stamp names it.
pub const XVFB_RENDER_PATH: &str = "window under Xvfb";

/// Mechanism limit for Xvfb to open its display and write its number on `-displayfd`.
const XVFB_START_TIMEOUT: Duration = Duration::from_secs(10);

/// Mechanism limit for short X11 helper tools (`window-close`).
const WINDOW_CLOSE_TIMEOUT: Duration = Duration::from_secs(10);

/// Poll cadence while reading Xvfb's `-displayfd` pipe.
const PIPE_POLL: Duration = Duration::from_millis(10);

/// Descriptor number passed to `Xvfb -displayfd`.
const XVFB_DISPLAY_FD: libc::c_int = 3;

/// The title `client-window` sets on its X11 window (`client/src/window_main.c`).
const WINDOW_TITLE: &str = "mork";

/// The names of the viewpoints of the compiled set in `content_dir`, in the order its camera flies them.
pub fn viewpoint_names(content_dir: &Path) -> Result<Vec<String>, String> {
    let view_path = content_dir.join("view.json");
    let view: Value = serde_json::from_str(
        &fs::read_to_string(&view_path)
            .map_err(|error| format!("harness: reading {}: {error}", view_path.display()))?,
    )
    .map_err(|error| format!("harness: parsing {}: {error}", view_path.display()))?;
    let (_, viewpoints, _) = camera_path_span(&view, &view_path)?;
    viewpoints
        .iter()
        .map(|vp| {
            vp.get("name")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .ok_or_else(|| format!("harness: viewpoint missing or non-string name in {}", view_path.display()))
        })
        .collect()
}

/// Camera and measurement spans read from a compiled content set's `view.json`, fed into
/// `run::guards` alongside `ClientTiming` and `ServerTiming`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewTiming {
    pub camera_path: Duration,
    pub measure_span: Option<Duration>,
    pub viewpoints: u32,
    pub check_settle_frames: u32,
}

impl ViewTiming {
    /// Reads `view.json` from a compiled content folder.
    pub fn read(content_dir: &Path) -> Result<Self, String> {
        let view_path = content_dir.join("view.json");
        let view = read_json(&view_path)?;
        let (camera_path, viewpoints, check_settle_frames) = camera_path_span(&view, &view_path)?;
        let measure_span = measure_window_span(viewpoints, &view_path)?;
        let viewpoint_count = u32::try_from(viewpoints.len())
            .map_err(|_| format!("harness: too many camera.viewpoints in {}", view_path.display()))?;
        Ok(Self { camera_path, measure_span, viewpoints: viewpoint_count, check_settle_frames })
    }

    /// How long a viewpoint-flying windowed visit stays, before its waits on the server and
    /// `GUARD_MARGIN`: its ticks, then the camera path, then the measured window, which do not
    /// overlap. The visit is playable no later than its ticks' deadline, the camera starts flying
    /// once it is playable, and the measured window opens once the camera holds the last viewpoint
    /// (`client/src/window_main.c`, `client/src/measure.h`).
    pub fn visit_stay(&self, ticks: u64, tick_hz: u32) -> Duration {
        ticks_span(ticks, tick_hz)
            .saturating_add(self.camera_path)
            .saturating_add(self.measure_span.unwrap_or_default())
    }

    /// Additional span for a light-check run: each viewpoint may wait up to
    /// `check_settle_frames` frames at `frame` per frame to settle.
    pub fn check_settle_span(&self, frame: Duration) -> Duration {
        frame.saturating_mul(self.viewpoints.saturating_mul(self.check_settle_frames))
    }
}

/// How long `window-play` holds a played client after it becomes playable: the time the content's
/// visit ticks take, rounded up to whole seconds, plus one second for frames that would leave.
pub fn play_hold(client: ClientTiming, server: ServerTiming) -> Duration {
    Duration::from_secs(client.visit_ticks.div_ceil(u64::from(server.tick_hz)) + 1)
}

fn camera_path_span<'a>(view: &'a Value, view_path: &Path) -> Result<(Duration, &'a [Value], u32), String> {
    let camera = view
        .get("camera")
        .and_then(Value::as_object)
        .ok_or_else(|| format!("harness: missing camera in {}", view_path.display()))?;
    let travel_ms = camera
        .get("travel_ms")
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("harness: missing or non-integer camera.travel_ms in {}", view_path.display()))?;
    let check_settle_frames = camera
        .get("check_settle_frames")
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .ok_or_else(|| {
            format!("harness: missing or non-integer camera.check_settle_frames in {}", view_path.display())
        })?;
    let viewpoints = camera
        .get("viewpoints")
        .and_then(Value::as_array)
        .filter(|vps| !vps.is_empty())
        .ok_or_else(|| format!("harness: missing or empty camera.viewpoints in {}", view_path.display()))?;
    let mut total_ms = 0u64;
    for vp in viewpoints {
        let hold_ms = vp
            .get("hold_ms")
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("harness: viewpoint missing or non-integer hold_ms in {}", view_path.display()))?;
        total_ms = total_ms.saturating_add(hold_ms);
    }
    let travels = u64::try_from(viewpoints.len().saturating_sub(1)).unwrap_or(u64::MAX);
    total_ms = total_ms.saturating_add(travels.saturating_mul(travel_ms));
    Ok((Duration::from_millis(total_ms), viewpoints.as_slice(), check_settle_frames))
}

fn measure_window_span(viewpoints: &[Value], view_path: &Path) -> Result<Option<Duration>, String> {
    let Some(measure) = viewpoints.last().and_then(|vp| vp.get("measure")).filter(|m| !m.is_null()) else {
        return Ok(None);
    };
    let warmup_ms = measure
        .get("warmup_ms")
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("harness: missing or non-integer measure.warmup_ms in {}", view_path.display()))?;
    let longest_ms = measure
        .get("longest_ms")
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("harness: missing or non-integer measure.longest_ms in {}", view_path.display()))?;
    Ok(Some(Duration::from_millis(warmup_ms.saturating_add(longest_ms.saturating_mul(2)))))
}

/// The active mode of an X display's first output, as `xrandr --current` marks it with `*`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayMode {
    pub resolution: String,
    pub refresh_hz: String,
}

impl fmt::Display for DisplayMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at {} Hz", self.resolution, self.refresh_hz)
    }
}

/// Parses the active mode (`*`) on the first output from `xrandr --current` output.
pub fn parse_xrandr_mode(xrandr_output: &str) -> Option<DisplayMode> {
    for line in xrandr_output.lines() {
        let mut fields = line.split_whitespace();
        let Some(resolution) = fields.next() else { continue };
        for token in fields {
            if token.contains('*') {
                let refresh = token.trim_end_matches(['*', '+']);
                if !refresh.is_empty() {
                    return Some(DisplayMode { resolution: resolution.to_owned(), refresh_hz: refresh.to_owned() });
                }
            }
        }
    }
    None
}

/// Queries the active mode on X display `display` via `xrandr --current`; `None` when `xrandr`
/// fails or reports no active mode.
pub fn query_display_mode(display: &str) -> Option<DisplayMode> {
    let output = Command::new("xrandr").arg("--current").env("DISPLAY", display).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_xrandr_mode(&stdout)
}

/// Text for the active mode slot in the render-path line.
pub fn display_mode_text(mode: Option<&DisplayMode>) -> String {
    mode.map_or_else(|| "unknown".to_owned(), ToString::to_string)
}

/// Returns the refresh rate of `display`'s active mode.
pub fn display_refresh_hz(display: &str) -> Option<String> {
    query_display_mode(display).map(|mode| mode.refresh_hz)
}

/// Whether `xset q` reports the monitor is asleep (`Off`, `Standby` or `Suspend`).
pub fn monitor_is_sleeping(xset_q: &str) -> bool {
    xset_q.lines().any(|line| {
        let trimmed = line.trim();
        trimmed.contains("Monitor is Off")
            || trimmed.contains("Monitor is Standby")
            || trimmed.contains("Monitor is Suspend")
    })
}

fn run_xset(display: &str, args: &[&str]) -> Result<std::process::Output, Exit> {
    let output = Command::new("xset")
        .args(args)
        .env("DISPLAY", display)
        .output()
        .map_err(|error| Exit::fail(format!("could not wake X display {display}: {error}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr.trim();
        let message = if detail.is_empty() {
            format!("could not wake X display {display}")
        } else {
            format!("could not wake X display {display}\n{detail}")
        };
        return Err(Exit::fail(message));
    }
    Ok(output)
}

/// A screen that has gone to sleep holds presentation to about once a second, so its frames would
/// measure the sleep: wake it, and fail if it stays asleep.
pub fn wake_display(display: &str) -> Result<(), Exit> {
    run_xset(display, &["dpms", "force", "on"])?;
    run_xset(display, &["s", "reset"])?;
    let query = run_xset(display, &["q"])?;
    let stdout = String::from_utf8_lossy(&query.stdout);
    if monitor_is_sleeping(&stdout) {
        return Err(Exit::fail(format!("X display {display} stays asleep")));
    }
    Ok(())
}

/// Reads the first `display: ...` line the client logged (`client/src/display.c`) via the shared
/// report reader (`report.rs`).
pub fn parse_display_line(client_log: &str) -> Option<&str> {
    crate::report::first_display_in(client_log)
}

/// The render-path prefix before the client's own `display:` line.
pub fn base_render_path(display: Option<&str>, mode: Option<&DisplayMode>) -> String {
    match display {
        Some(display) => format!("window on X display {display}, mode {}", display_mode_text(mode)),
        None => XVFB_RENDER_PATH.to_owned(),
    }
}

/// Combines the base render path with what the client reported on its `display:` line.
pub fn format_render_path(base: &str, client_log: &str) -> String {
    let found = parse_display_line(client_log).unwrap_or("the client said nothing of the display");
    format!("{base}; {found}")
}

/// Formats the `gpus at launch:` line from `/sys/class/drm/renderD*`: whether each GPU slept as a client
/// launched, by its render node, its vendor and its runtime power state, as the kernel gives them. A first
/// frame's whole span from launch holds the GPU's wake, which the part's order alone does not prove it met
/// (scenarios.sh). It is not `gpu ...`, the start of the client's own line that the stamp names the GPU by.
pub fn gpu_power_line() -> String {
    gpu_power_line_in(Path::new("/sys/class/drm"))
}

/// Testable core of `gpu_power_line`, reading `renderD*` entries from `drm_dir`.
pub fn gpu_power_line_in(drm_dir: &Path) -> String {
    let mut names: Vec<String> = fs::read_dir(drm_dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            name.starts_with("renderD").then_some(name)
        })
        .collect();
    names.sort();
    let mut nodes = Vec::new();
    for name in names {
        let node = drm_dir.join(&name);
        let Ok(status) = fs::read_to_string(node.join("device/power/runtime_status")) else {
            continue;
        };
        let vendor = fs::read_to_string(node.join("device/vendor"))
            .map(|text| text.trim().to_owned())
            .ok()
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| "unknown".to_owned());
        nodes.push(format!("{name} {vendor} {}", status.trim()));
    }
    let summary = if nodes.is_empty() { "unknown".to_owned() } else { nodes.join(", ") };
    // Not `gpu ...`, the start of the client's own line that the stamp names the GPU by.
    format!("gpus at launch: {summary}")
}

/// A supervised `Xvfb` instance started with `-displayfd` on a pipe. Dropping it stops and reaps
/// Xvfb (9da745b's lesson, now by ownership).
pub struct Xvfb {
    #[allow(dead_code)] // Held for its Drop implementation, which stops and reaps Xvfb.
    process: Process,
    display: String,
}

impl Xvfb {
    /// Starts a virtual X server and waits for the display number it writes once it accepts
    /// connections.
    pub fn start(xvfb_log: &Path) -> Result<Self, Exit> {
        let (read_fd, write_fd) = sys::pipe_nonblocking_read()?;
        let mut command = Command::new("Xvfb");
        command.args(["-displayfd", "3", "-screen", "0", "3840x2160x24", "-nolisten", "tcp"]);
        sys::inherit_fd(&mut command, write_fd.as_raw_fd(), XVFB_DISPLAY_FD);
        let mut process = Process::spawn_logged(&mut command, xvfb_log)?;
        // Close the parent's write end immediately so EOF arrives if Xvfb exits without writing.
        drop(write_fd);

        let mut reader = File::from(read_fd);
        let mut said = String::new();
        let mut buf = [0u8; 64];
        let started = Instant::now();
        loop {
            if let Some(sig) = sys::caught_signal() {
                process.stop();
                return Err(sys::signal_exit(sig));
            }
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(count) => {
                    said.push_str(&String::from_utf8_lossy(&buf[..count]));
                    if said.contains('\n') {
                        break;
                    }
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => {}
                Err(error) => {
                    process.stop();
                    return Err(Exit::fail(format!("harness: reading Xvfb displayfd failed: {error}")));
                }
            }
            if started.elapsed() >= XVFB_START_TIMEOUT {
                break;
            }
            thread::sleep(PIPE_POLL);
        }
        let number = said.trim();
        if number.is_empty() || !number.chars().all(|c| c.is_ascii_digit()) {
            process.stop();
            let log = read_log(xvfb_log);
            return Err(Exit::fail(format!("the virtual X server did not start:\n{log}")));
        }
        Ok(Self { process, display: format!(":{number}") })
    }

    pub fn display(&self) -> &str {
        &self.display
    }
}

/// Which X display a windowed client draws on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DisplayTarget {
    /// Virtual X server started and owned by the harness (`MORK_DISPLAY=""`).
    Xvfb,
    /// Real X display named by `MORK_DISPLAY`.
    Real(String),
    /// The display of the person's own shell (`DISPLAY`): left as it is, neither woken nor measured.
    Inherited(String),
}

/// The display of the person's shell, refused with exit 2 when it has none.
pub fn inherited_display(display: Option<String>) -> Result<String, Exit> {
    display.filter(|display| !display.is_empty()).ok_or_else(|| Exit {
        status: 2,
        said: Some("a person's session opens a window on their display: DISPLAY is not set".to_owned()),
    })
}

impl DisplayTarget {
    /// Resolves the display target from the environment so headless runs stay on Xvfb unless a
    /// real display is requested.
    pub fn from_env() -> Self {
        match std::env::var("MORK_DISPLAY") {
            Ok(display) if !display.is_empty() => Self::Real(display),
            _ => Self::Xvfb,
        }
    }
}

/// How the windowed client finds unpacked asset packs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Assets {
    /// Default unpacked assets folder (`layout.assets_dir()`).
    Default,
    /// No `--assets` flag and a fresh empty working directory (`${log%.log}-no-assets`), so no
    /// default `assets` folder is found either.
    None,
    /// Explicit `--assets <path>` (used to verify missing-folder refusal).
    Provided(PathBuf),
}

/// Where the windowed client keeps its player: its keys and the servers it trusts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlayerFolder {
    /// Beside the client's log, emptied at the start: a run's player is a stranger every time.
    Fresh,
    /// This folder, left as it is: a person's player is the same one the next time.
    Kept(PathBuf),
}

impl PlayerFolder {
    fn path(&self, log: &Path) -> PathBuf {
        match self {
            Self::Fresh => Layout::player_folder(log),
            Self::Kept(folder) => folder.clone(),
        }
    }
}

/// Parameters for launching a supervised windowed client (`client-window`).
pub struct WindowOptions<'a> {
    pub log: &'a Path,
    pub content: &'a Path,
    pub assets: Assets,
    pub display: DisplayTarget,
    pub player: PlayerFolder,
    pub args: &'a [&'a str],
    /// Whether the client waits on the display's refresh: `Unsynced` turns that wait off through
    /// Mesa's `vblank_mode`, set on the client's command alone.
    pub sync: Sync,
}

/// A running windowed client owned by the supervisor (along with its `Xvfb`, if any).
/// Field order ensures `process` is stopped and reaped before `xvfb` drops.
pub struct WindowClient {
    process: Process,
    xvfb: Option<Xvfb>,
    display: String,
    log: PathBuf,
    base_render_path: String,
}

impl WindowClient {
    /// The client's command: its program, arguments and environment, but not `DISPLAY`, which
    /// `start` sets once it has woken a real display or started an `Xvfb`. `Assets::None` makes
    /// its working folder here.
    fn command(layout: &Layout, options: &WindowOptions<'_>) -> Result<Command, Exit> {
        let player_dir = options.player.path(options.log);
        let mut command = Command::new(layout.window_client_binary());
        match options.sync {
            Sync::Synced => command.env_remove("vblank_mode"),
            Sync::Unsynced => command.env("vblank_mode", "0"),
        };
        command.arg("--content").arg(options.content).arg("--player").arg(&player_dir);
        match &options.assets {
            Assets::Default => {
                command.arg("--assets").arg(layout.assets_dir());
            }
            Assets::None => {
                let cwd = no_assets_dir(options.log);
                let _ = fs::remove_dir_all(&cwd);
                fs::create_dir_all(&cwd)?;
                command.current_dir(&cwd);
            }
            Assets::Provided(path) => {
                command.arg("--assets").arg(path);
            }
        }
        command.args(options.args);
        Ok(command)
    }

    /// Empties `options.log` and its player directory, prepares the display (waking `MORK_DISPLAY`
    /// or launching `Xvfb` on `-displayfd`), and spawns `client-window`.
    pub fn start(layout: &Layout, options: &WindowOptions<'_>) -> Result<Self, Exit> {
        let log = options.log;
        if let Some(parent) = log.parent() {
            fs::create_dir_all(parent)?;
        }
        // A client that never ran, or failed before it named its GPU, has drawn nothing: truncate the log
        // before anything that might fail, so that no earlier run's GPU is named for it.
        File::create(log)?;

        prepare_player(options);

        let mut command = Self::command(layout, options)?;
        let (xvfb, display, base_render_path, header) = match &options.display {
            DisplayTarget::Inherited(display) => {
                let base = format!("window on X display {display}");
                (None, display.clone(), base, String::new())
            }
            DisplayTarget::Real(real_display) => {
                wake_display(real_display)?;
                let mode = query_display_mode(real_display);
                let base = base_render_path(Some(real_display), mode.as_ref());
                let header = format!("{}\n", gpu_power_line());
                (None, real_display.clone(), base, header)
            }
            DisplayTarget::Xvfb => {
                let xvfb = Xvfb::start(&xvfb_log_path(log))?;
                let display = xvfb.display().to_owned();
                (Some(xvfb), display, base_render_path(None, None), String::new())
            }
        };

        command.env("DISPLAY", &display);
        let process = Process::spawn_logged_with_header(&mut command, log, &header)?;
        Ok(Self { process, xvfb, display, log: log.to_owned(), base_render_path })
    }

    pub fn log(&self) -> &Path {
        &self.log
    }

    pub fn read_log(&self) -> String {
        read_log(&self.log)
    }

    pub fn render_path(&self) -> String {
        format_render_path(&self.base_render_path, &self.read_log())
    }

    pub fn wait_for_line<T>(
        &mut self,
        deadline: Duration,
        parse: impl FnMut(&str) -> Option<T>,
    ) -> Result<LineWait<T>, Exit> {
        self.process.wait_for_line(&self.log, deadline, parse)
    }

    pub fn wait_for_log<T>(
        &mut self,
        deadline: Duration,
        check: impl FnMut(&str) -> Option<T>,
    ) -> Result<LineWait<T>, Exit> {
        self.process.wait_for_log(&self.log, deadline, check)
    }

    pub fn hold_alive(&mut self, duration: Duration) -> Result<bool, Exit> {
        self.process.hold_alive(duration)
    }

    /// Sends `WM_DELETE_WINDOW` to the client's window (`mork`) on its display using `window-close`.
    pub fn close_window(&self, layout: &Layout) -> Result<(), Exit> {
        let close_log = close_log_path(&self.log);
        let mut command = Command::new(layout.window_close_binary());
        command.arg(WINDOW_TITLE).env("DISPLAY", &self.display);
        let mut close_proc = Process::spawn_logged(&mut command, &close_log)?;
        match close_proc.wait_within(WINDOW_CLOSE_TIMEOUT)? {
            WaitOutcome::Exited(status) if status.success() => Ok(()),
            WaitOutcome::Exited(status) => {
                let detail = read_log(&close_log);
                Err(Exit::fail(format!("window-close failed ({status}): {detail}")))
            }
            WaitOutcome::TimedOut => Err(Exit::fail("window-close timed out")),
        }
    }

    /// Waits for the client to exit within `deadline`, then stops and reaps `Xvfb` (if any) and
    /// returns the exit outcome and final render path.
    pub fn finish(mut self, deadline: Duration) -> Result<(WaitOutcome, String), Exit> {
        let outcome = self.process.wait_within(deadline)?;
        let render = self.render_path();
        drop(self.xvfb.take());
        Ok((outcome, render))
    }
}

/// Empties the player folder of a fresh player, and leaves a kept one as the person left it.
fn prepare_player(options: &WindowOptions<'_>) {
    if options.player == PlayerFolder::Fresh {
        let _ = fs::remove_dir_all(options.player.path(options.log));
    }
}

fn no_assets_dir(log: &Path) -> PathBuf {
    PathBuf::from(format!("{}-no-assets", Layout::log_stem(log).display()))
}

fn xvfb_log_path(log: &Path) -> PathBuf {
    PathBuf::from(format!("{}-xvfb.log", Layout::log_stem(log).display()))
}

fn close_log_path(log: &Path) -> PathBuf {
    PathBuf::from(format!("{}-close.log", Layout::log_stem(log).display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch::Scratch;

    #[test]
    fn xrandr_parser_reads_active_mode_and_strips_markers() {
        let sample = "\
Screen 0: minimum 320 x 200, current 1920 x 1080, maximum 16384 x 16384
HDMI-1 connected primary 1920x1080+0+0 (normal left inverted right x axis y axis) 527mm x 296mm
   1920x1080     60.00*+  50.00    59.94
   1280x720      60.00    50.00
DP-1 connected 2560x1440+1920+0
   2560x1440    144.00*   60.00
";
        let mode = parse_xrandr_mode(sample).expect("first output active mode");
        assert_eq!(mode, DisplayMode { resolution: "1920x1080".into(), refresh_hz: "60.00".into() });
        assert_eq!(display_mode_text(Some(&mode)), "1920x1080 at 60.00 Hz");

        let starred_later = "   1280x720      50.00    60.00*\n";
        let mode = parse_xrandr_mode(starred_later).expect("starred rate in later column");
        assert_eq!(mode, DisplayMode { resolution: "1280x720".into(), refresh_hz: "60.00".into() });

        assert_eq!(parse_xrandr_mode("HDMI-1 disconnected\n"), None);
        assert_eq!(parse_xrandr_mode(""), None);
        assert_eq!(display_mode_text(None), "unknown");
    }

    #[test]
    fn display_line_and_render_path_match_env_sh_text() {
        let log_with = "gpu vendor AMD\ndisplay: x11, compositor off, window manager none, window 1280x720\n";
        assert_eq!(parse_display_line(log_with), Some("x11, compositor off, window manager none, window 1280x720"));
        assert_eq!(parse_display_line("gpu vendor AMD\n"), None);

        let mode = DisplayMode { resolution: "1920x1080".into(), refresh_hz: "60.00".into() };
        let real_base = base_render_path(Some(":0"), Some(&mode));
        assert_eq!(real_base, "window on X display :0, mode 1920x1080 at 60.00 Hz");
        assert_eq!(
            format_render_path(&real_base, log_with),
            "window on X display :0, mode 1920x1080 at 60.00 Hz; x11, compositor off, window manager none, window 1280x720"
        );

        let unknown_base = base_render_path(Some(":1"), None);
        assert_eq!(unknown_base, "window on X display :1, mode unknown");
        assert_eq!(
            format_render_path(&unknown_base, "gpu vendor AMD\n"),
            "window on X display :1, mode unknown; the client said nothing of the display"
        );

        let xvfb_base = base_render_path(None, None);
        assert_eq!(xvfb_base, XVFB_RENDER_PATH);
        assert_eq!(
            format_render_path(&xvfb_base, log_with),
            "window under Xvfb; x11, compositor off, window manager none, window 1280x720"
        );
    }

    #[test]
    fn xset_sleep_check_detects_dpms_states() {
        assert!(monitor_is_sleeping("DPMS (Energy Star):\n  DPMS is Enabled\n  Monitor is Off\n"));
        assert!(monitor_is_sleeping("  Monitor is Standby\n"));
        assert!(monitor_is_sleeping("  Monitor is Suspend\n"));
        assert!(!monitor_is_sleeping("DPMS (Energy Star):\n  DPMS is Enabled\n  Monitor is On\n"));
    }

    struct Work(Scratch);

    impl Work {
        fn new(name: &str) -> Self {
            Self(Scratch::new(&format!("harness-window-{name}")))
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    #[test]
    fn unsynced_client_command_sets_vblank_mode_zero() {
        use std::ffi::OsStr;

        let work = Work::new("command");
        let layout = Layout {
            out: work.path().join("out"),
            cargo: work.path().join("cargo"),
            run_dir: work.path().join("run"),
            measured_view: None,
        };
        let log = work.path().join("client.log");
        let vblank_mode = |sync| {
            let command = WindowClient::command(
                &layout,
                &WindowOptions {
                    log: &log,
                    content: Path::new("content"),
                    assets: Assets::Default,
                    display: DisplayTarget::Xvfb,
                    player: PlayerFolder::Fresh,
                    args: &["--ticks", "5"],
                    sync,
                },
            )
            .unwrap();
            let args: Vec<_> = command.get_args().collect();
            assert!(args.ends_with(&[OsStr::new("--ticks"), OsStr::new("5")]), "{args:?}");
            command.get_envs().find(|(key, _)| *key == "vblank_mode").map(|(_, value)| value.map(OsStr::to_owned))
        };
        assert_eq!(vblank_mode(Sync::Unsynced), Some(Some("0".into())));
        assert_eq!(vblank_mode(Sync::Synced), Some(None), "synced removes it from the inherited environment");
    }

    #[test]
    fn a_kept_player_folder_is_the_clients_own_and_is_not_emptied() {
        use std::ffi::OsStr;

        let work = Work::new("player");
        let layout = Layout {
            out: work.path().join("out"),
            cargo: work.path().join("cargo"),
            run_dir: work.path().join("run"),
            measured_view: None,
        };
        let log = work.path().join("client.log");
        let kept = work.path().join("kept-player");
        let beside_log = Layout::player_folder(&log);
        for folder in [&kept, &beside_log] {
            fs::create_dir_all(folder).unwrap();
            fs::write(folder.join("known_servers"), "127.0.0.1:1 key\n").unwrap();
        }

        let player_of = |player| {
            let options = WindowOptions {
                log: &log,
                content: Path::new("content"),
                assets: Assets::Default,
                display: DisplayTarget::Xvfb,
                player,
                args: &[],
                sync: Sync::Synced,
            };
            let command = WindowClient::command(&layout, &options).unwrap();
            let args: Vec<_> = command.get_args().map(OsStr::to_owned).collect();
            let at = args.iter().position(|arg| arg == "--player").expect("the client is given its player folder");
            let folder = PathBuf::from(&args[at + 1]);
            prepare_player(&options);
            folder
        };
        assert_eq!(player_of(PlayerFolder::Kept(kept.clone())), kept);
        assert!(kept.join("known_servers").is_file(), "the kept folder keeps what the player trusted");
        assert_eq!(player_of(PlayerFolder::Fresh), beside_log);
        assert!(!beside_log.exists(), "a fresh player's folder is emptied at the start");
    }

    #[test]
    fn the_inherited_display_is_the_one_the_harness_was_started_on() {
        assert_eq!(inherited_display(Some(":1".into())).unwrap(), ":1");
        for unset in [None, Some(String::new())] {
            let refused = inherited_display(unset).unwrap_err();
            assert_eq!(refused.status, 2);
            assert!(refused.said.unwrap().contains("DISPLAY"), "the refusal names the variable");
        }
    }

    #[test]
    fn a_visit_stay_adds_ticks_path_and_measured_window() {
        let path = Duration::from_millis(13_500);
        let view = ViewTiming { camera_path: path, measure_span: None, viewpoints: 4, check_settle_frames: 120 };
        assert_eq!(view.visit_stay(300, 30), Duration::from_secs(10) + path);
        let measured = ViewTiming { measure_span: Some(Duration::from_secs(123)), ..view };
        assert_eq!(measured.visit_stay(300, 30), Duration::from_secs(10) + path + Duration::from_secs(123));
    }

    #[test]
    fn gpu_power_reads_sorted_render_nodes_and_handles_missing_files() {
        let work = Work::new("drm");
        let dir = work.path();
        fs::create_dir_all(dir.join("renderD129/device/power")).unwrap();
        fs::create_dir_all(dir.join("renderD128/device/power")).unwrap();
        fs::create_dir_all(dir.join("renderD130/device")).unwrap();
        fs::create_dir_all(dir.join("card0/device/power")).unwrap();

        fs::write(dir.join("renderD128/device/vendor"), "0x1002\n").unwrap();
        fs::write(dir.join("renderD128/device/power/runtime_status"), "active\n").unwrap();
        // renderD129 has runtime_status but no vendor file -> vendor "unknown"
        fs::write(dir.join("renderD129/device/power/runtime_status"), "suspended\n").unwrap();
        // renderD130 lacks runtime_status -> skipped; card0 is not renderD* -> skipped
        fs::write(dir.join("card0/device/power/runtime_status"), "active\n").unwrap();

        assert_eq!(gpu_power_line_in(dir), "gpus at launch: renderD128 0x1002 active, renderD129 unknown suspended");

        let empty = dir.join("empty");
        fs::create_dir_all(&empty).unwrap();
        assert_eq!(gpu_power_line_in(&empty), "gpus at launch: unknown");
    }

    #[test]
    fn view_timing_and_guards_derive_window_deadlines_and_play_hold() {
        use crate::run::guards::{GUARD_MARGIN, client_guard, server_guard, visit_span};

        let work = Work::new("timings");
        let dir = work.path();
        fs::write(dir.join("client.json"), r#"{"visit":{"ticks":20,"timeout_ms":30000}}"#).unwrap();
        fs::write(dir.join("server.json"), r#"{"tick_hz":30,"idle_timeout_ms":10000}"#).unwrap();
        fs::write(
            dir.join("view.json"),
            r#"{"camera":{"travel_ms":2500,"check_settle_frames":120,"viewpoints":[{"hold_ms":1500},{"hold_ms":1500},{"hold_ms":1500},{"hold_ms":1500}]}}"#,
        )
        .unwrap();

        let client = ClientTiming::read(dir).unwrap();
        let server = ServerTiming::read(dir).unwrap();
        let view = ViewTiming::read(dir).unwrap();
        assert_eq!(client, ClientTiming { visit_ticks: 20, visit_timeout: Duration::from_secs(30) });
        assert_eq!(server, ServerTiming { tick_hz: 30, idle_timeout: Duration::from_secs(10) });
        assert_eq!(
            view,
            ViewTiming {
                camera_path: Duration::from_millis(13_500),
                measure_span: None,
                viewpoints: 4,
                check_settle_frames: 120,
            }
        );

        let hold = play_hold(client, server);
        assert_eq!(hold, Duration::from_secs(2));
        let vp_stay = view.visit_stay(10, server.tick_hz);
        assert_eq!(vp_stay, Duration::from_millis(13_500 + 334));

        let vp_span = visit_span(1, client.visit_timeout, vp_stay);
        let vp_guard = client_guard(1, client.visit_timeout, vp_stay);
        assert_eq!(vp_guard, Duration::from_millis(30_000 + 13_834) + GUARD_MARGIN);

        let play_span = visit_span(1, client.visit_timeout, hold);
        let play_guard = client_guard(1, client.visit_timeout, hold);
        assert_eq!(play_guard, Duration::from_secs(32) + GUARD_MARGIN);

        // One margin on the server guard across both visits instead of stacking per visit.
        assert_eq!(
            server_guard(&[vp_span, play_span], server.idle_timeout),
            Duration::from_millis(43_834 + 32_000 + 10_000) + GUARD_MARGIN,
        );

        // Measured last viewpoint (`camera.viewpoints[last].measure`).
        fs::write(
            dir.join("view.json"),
            r#"{"camera":{"travel_ms":2500,"check_settle_frames":120,"viewpoints":[{"hold_ms":1500},{"hold_ms":1500,"measure":{"warmup_ms":3000,"window_ms":20000,"least_frames":1200,"longest_ms":60000}}]}}"#,
        )
        .unwrap();
        let measured = ViewTiming::read(dir).unwrap();
        assert_eq!(measured.measure_span, Some(Duration::from_secs(123)));
        assert_eq!(measured.visit_stay(10, server.tick_hz), Duration::from_millis(5_500 + 123_000 + 334));

        // Null `measure` is treated as unmeasured.
        fs::write(
            dir.join("view.json"),
            r#"{"camera":{"travel_ms":2500,"check_settle_frames":120,"viewpoints":[{"hold_ms":1500,"measure":null}]}}"#,
        )
        .unwrap();
        let unmeasured = ViewTiming::read(dir).unwrap();
        assert_eq!(unmeasured.measure_span, None);
    }

    #[test]
    fn view_timing_rejects_malformed_view_json() {
        let work = Work::new("malformed-view");
        let dir = work.path();

        let bad_cases = [
            ("{}", "missing camera"),
            (
                r#"{"camera":{"travel_ms":"fast","check_settle_frames":120,"viewpoints":[{"hold_ms":1500}]}}"#,
                "camera.travel_ms",
            ),
            (r#"{"camera":{"travel_ms":2500,"viewpoints":[{"hold_ms":1500}]}}"#, "camera.check_settle_frames"),
            (
                r#"{"camera":{"travel_ms":2500,"check_settle_frames":"120","viewpoints":[{"hold_ms":1500}]}}"#,
                "camera.check_settle_frames",
            ),
            (r#"{"camera":{"travel_ms":2500,"check_settle_frames":120,"viewpoints":[]}}"#, "camera.viewpoints"),
            (r#"{"camera":{"travel_ms":2500,"check_settle_frames":120,"viewpoints":[{"hold_ms":"bad"}]}}"#, "hold_ms"),
            (
                r#"{"camera":{"travel_ms":2500,"check_settle_frames":120,"viewpoints":[{"hold_ms":1500,"measure":{"warm_up_ms":3000,"longest_ms":60000}}]}}"#,
                "measure.warmup_ms",
            ),
            (
                r#"{"camera":{"travel_ms":2500,"check_settle_frames":120,"viewpoints":[{"hold_ms":1500,"measure":{"warmup_ms":3000,"longest_ms":"60000"}}]}}"#,
                "measure.longest_ms",
            ),
        ];
        for (json, needle) in bad_cases {
            fs::write(dir.join("view.json"), json).unwrap();
            let said = ViewTiming::read(dir).expect_err(json);
            assert!(said.contains(needle) && said.contains("view.json"), "case {json}: got {said:?}");
        }
    }
}
