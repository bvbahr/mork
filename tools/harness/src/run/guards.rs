//! Hang guards derived from compiled content plus one named margin, so a content retune moves
//! every scenario's deadlines with it instead of duplicating numbers in code.

use std::fs;
use std::path::Path;
use std::time::Duration;

use serde_json::Value;

/// Process startup, teardown and scheduling headroom added once to every content-derived process
/// guard, sized for Wine and `ASan` on a loaded host.
pub const GUARD_MARGIN: Duration = Duration::from_secs(30);

/// Slowest frame a software-rendered check run is allowed when sizing its light-check settle
/// window: a local llvmpipe glow run at 1280x720 had `frame-interval [wall]` p99 about 168 ms and
/// max 186 ms, so 1 s is more than 5x the worst seen.
pub const SLOWEST_DRAWN_FRAME: Duration = Duration::from_secs(1);

/// Timing fields read from a compiled content set's `client.json`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClientTiming {
    pub visit_ticks: u64,
    pub visit_timeout: Duration,
}

/// Timing fields read from a compiled content set's `server.json`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServerTiming {
    pub tick_hz: u32,
    pub idle_timeout: Duration,
}

impl ClientTiming {
    pub fn read(content_dir: &Path) -> Result<Self, String> {
        let path = content_dir.join("client.json");
        let root = read_json(&path)?;
        let visit_ticks = require_u64(&root, &["visit", "ticks"], &path)?;
        let timeout_ms = require_u64(&root, &["visit", "timeout_ms"], &path)?;
        if timeout_ms == 0 {
            return Err(format!("{}: visit.timeout_ms must be at least 1", path.display()));
        }
        Ok(Self { visit_ticks, visit_timeout: Duration::from_millis(timeout_ms) })
    }
}

impl ServerTiming {
    pub fn read(content_dir: &Path) -> Result<Self, String> {
        let path = content_dir.join("server.json");
        let root = read_json(&path)?;
        let tick_hz_raw = require_u64(&root, &["tick_hz"], &path)?;
        let tick_hz = u32::try_from(tick_hz_raw)
            .ok()
            .filter(|&hz| hz > 0)
            .ok_or_else(|| format!("{}: tick_hz {tick_hz_raw} must be in 1..={}", path.display(), u32::MAX))?;
        let idle_timeout_ms = require_u64(&root, &["idle_timeout_ms"], &path)?;
        Ok(Self { tick_hz, idle_timeout: Duration::from_millis(idle_timeout_ms) })
    }
}

/// The slots of the drawn-actors table a client of `client_dir`'s content holds against a server of
/// `server_dir`'s: its own crowd (`world.actors`) and as many of the server's actors (`capacity.actors`) as
/// its `world.remote_actors` allows, as capi's `Drawn` takes them. A client that draws none holds none.
pub fn session_slots(client_dir: &Path, server_dir: &Path) -> Result<u64, String> {
    let (client_path, server_path) = (client_dir.join("client.json"), server_dir.join("server.json"));
    let (client, server) = (read_json(&client_path)?, read_json(&server_path)?);
    let crowd = require_u64(&client, &["world", "actors"], &client_path)?;
    let remotes = require_u64(&client, &["world", "remote_actors"], &client_path)?;
    let announced = require_u64(&server, &["capacity", "actors"], &server_path)?;
    Ok(crowd + remotes.min(announced))
}

/// Wall span of `ticks` at `tick_hz`, rounded up to whole milliseconds.
pub const fn ticks_span(ticks: u64, tick_hz: u32) -> Duration {
    Duration::from_millis(ticks.saturating_mul(1000).div_ceil(tick_hz as u64))
}

/// The waits of a whole visit (`client/src/visit.c`): the join, then the leave; with `--settle` the
/// wait to settle and the reset after it come between.
pub const fn visit_waits(settles: bool) -> u32 {
    if settles { 4 } else { 2 }
}

/// Content-derived span of a client visit before adding `GUARD_MARGIN`: `waits` timeouts of the
/// visit on the server plus its stay `span`. A whole visit waits twice (join and leave) and two
/// more under `--settle` (the settle and its reset); a seat that only joins waits once.
pub fn visit_span(waits: u32, visit_timeout: Duration, span: Duration) -> Duration {
    visit_timeout.saturating_mul(waits).saturating_add(span)
}

/// Guard for a client process: its `visit_span` plus `GUARD_MARGIN`.
pub fn client_guard(waits: u32, visit_timeout: Duration, span: Duration) -> Duration {
    visit_span(waits, visit_timeout, span).saturating_add(GUARD_MARGIN)
}

/// Guard for a client that exits before making any network or join attempt.
pub const fn no_join_client_guard() -> Duration {
    GUARD_MARGIN
}

/// Content-derived span of a server before adding `GUARD_MARGIN`: the sum of the spans it covers
/// in order, plus the server set's `idle_timeout`.
pub fn server_span(spanned: &[Duration], idle_timeout: Duration) -> Duration {
    spanned.iter().copied().fold(Duration::ZERO, Duration::saturating_add).saturating_add(idle_timeout)
}

/// Spawn-to-exit guard for a server process: its `server_span` plus one `GUARD_MARGIN`, so
/// multi-visit servers do not stack one margin per visit.
pub fn server_guard(spanned: &[Duration], idle_timeout: Duration) -> Duration {
    server_span(spanned, idle_timeout).saturating_add(GUARD_MARGIN)
}

/// Counts the join/forget timeout attempts a `--ui-clicks` script makes: the initial join plus
/// each `retry` (another join) and `forget` (`client/src/visit.c#visit_forget` arms a fresh
/// `visit_timeout_ms` deadline).
pub fn visit_attempts(ui_clicks: &str) -> u32 {
    ui_clicks
        .split(',')
        .filter(|&click| matches!(click, "retry" | "forget"))
        .fold(1u32, |attempts, _| attempts.saturating_add(1))
}

/// The slowest refresh a display the screens are held on is expected to have, in frames a second.
/// `SLOWEST_DRAWN_FRAME`, a software-drawn check frame's cost, would hold the default run's guard for
/// minutes.
pub const SLOWEST_UI_REFRESH_HZ: u32 = 30;

/// The guards of a run's client and of the server it joins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProcessGuards {
    pub client: Duration,
    pub server: Duration,
}

/// The guards of a client that joins as its `ui_clicks` script says and holds each of the screens its
/// clicks press on for `frames` frames, at the slowest refresh the run expects.
pub fn held_screen_guards(ui_clicks: &str, frames: u64, client: ClientTiming, server: ServerTiming) -> ProcessGuards {
    let attempts = visit_attempts(ui_clicks);
    let screens = u64::try_from(ui_clicks.split(',').count()).unwrap_or(u64::MAX);
    let held = ticks_span(frames.saturating_mul(screens), SLOWEST_UI_REFRESH_HZ);
    ProcessGuards {
        client: client_guard(attempts, client.visit_timeout, held),
        server: server_guard(&[visit_span(attempts, client.visit_timeout, held)], server.idle_timeout),
    }
}

pub(crate) fn read_json(path: &Path) -> Result<Value, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("cannot parse {}: {error}", path.display()))
}

fn require_u64(root: &Value, keys: &[&str], path: &Path) -> Result<u64, String> {
    let mut current = root;
    for &key in keys {
        current = current.get(key).ok_or_else(|| format!("{}: missing {}", path.display(), keys.join(".")))?;
    }
    current.as_u64().ok_or_else(|| format!("{}: {} is not a non-negative integer", path.display(), keys.join(".")))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    struct Work(PathBuf);

    impl Work {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("mork-harness-{}-guards-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("work dir created");
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Work {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn ticks_span_rounds_up_to_milliseconds() {
        assert_eq!(ticks_span(0, 30), Duration::ZERO);
        assert_eq!(ticks_span(10, 30), Duration::from_millis(334));
        assert_eq!(ticks_span(30, 30), Duration::from_secs(1));
        assert_eq!(ticks_span(300, 30), Duration::from_secs(10));
    }

    #[test]
    fn client_and_server_guards_add_one_margin_without_stacking() {
        let visit_timeout = Duration::from_secs(30);
        let stay = ticks_span(10, 30);
        let span = visit_span(1, visit_timeout, stay);
        assert_eq!(span, visit_timeout + stay);

        let one_visit = client_guard(1, visit_timeout, stay);
        assert_eq!(one_visit, span + GUARD_MARGIN);

        let no_join = no_join_client_guard();
        assert_eq!(no_join, GUARD_MARGIN);

        let idle = Duration::from_secs(2);
        assert_eq!(server_span(&[span, span], idle), span + span + idle);
        assert_eq!(server_guard(&[span, span], idle), span + span + idle + GUARD_MARGIN);
    }

    #[test]
    fn a_ui_screen_guard_grows_with_its_held_frames_at_the_slowest_refresh() {
        let client = ClientTiming { visit_ticks: 20, visit_timeout: Duration::from_secs(30) };
        let server = ServerTiming { tick_hz: 30, idle_timeout: Duration::from_secs(2) };

        // One join attempt, then each of the two screens its clicks hold on is held for the frames
        // asked, drawn at the slowest refresh the run expects.
        let held = held_screen_guards("trust,quit", 600, client, server);
        let span = Duration::from_secs(2 * 600 / u64::from(SLOWEST_UI_REFRESH_HZ));
        assert_eq!(held.client, Duration::from_secs(30) + span + GUARD_MARGIN);
        assert_eq!(held.server, Duration::from_secs(30) + span + Duration::from_secs(2) + GUARD_MARGIN);

        let longer = held_screen_guards("trust,quit", 1200, client, server);
        assert_eq!(longer.client.checked_sub(held.client), Some(span), "twice the frames hold twice as long");
        assert!(held_screen_guards("trust,quit", 10, client, server).client < held.client);

        // A retry is another join, and each click holds its screen.
        let retried = held_screen_guards("trust,retry,trust,quit", 600, client, server);
        assert_eq!(retried.client, Duration::from_secs(60) + span * 2 + GUARD_MARGIN);

        // Not at the slowest frame a check run allows (a second): 1200 of those would hold the default
        // run's guard for twenty minutes.
        assert!(held.client < SLOWEST_DRAWN_FRAME * 1200);
    }

    #[test]
    fn a_session_holds_its_crowd_and_the_servers_actors_up_to_the_most_it_draws() {
        let (client, server) = (Work::new("slots-client"), Work::new("slots-server"));
        let (client, server) = (client.path(), server.path());
        let slots = |crowd: u32, most: u32, announced: u32| {
            let world = format!(r#"{{"world":{{"actors":{crowd},"remote_actors":{most}}}}}"#);
            fs::write(client.join("client.json"), world).unwrap();
            fs::write(server.join("server.json"), format!(r#"{{"capacity":{{"actors":{announced}}}}}"#)).unwrap();
            session_slots(client, server)
        };
        assert_eq!(slots(0, 256, 16), Ok(16), "the server's actors, all drawn");
        assert_eq!(slots(4, 8, 16), Ok(12), "the crowd, and the most of the server's");
        assert_eq!(slots(0, 0, 16), Ok(0), "a client that draws none");
        fs::write(client.join("client.json"), r#"{"world":{"actors":0}}"#).unwrap();
        assert!(session_slots(client, server).unwrap_err().contains("world.remote_actors"));
    }

    #[test]
    fn timing_readers_parse_valid_json_and_refuse_missing_or_zero_fields() {
        let work = Work::new("readers");
        let dir = work.path();

        fs::write(dir.join("client.json"), r#"{"visit":{"ticks":20,"timeout_ms":30000}}"#).unwrap();
        fs::write(dir.join("server.json"), r#"{"tick_hz":30,"idle_timeout_ms":2000}"#).unwrap();

        let client = ClientTiming::read(dir).unwrap();
        assert_eq!(client, ClientTiming { visit_ticks: 20, visit_timeout: Duration::from_secs(30) });
        let server = ServerTiming::read(dir).unwrap();
        assert_eq!(server, ServerTiming { tick_hz: 30, idle_timeout: Duration::from_secs(2) });

        fs::write(dir.join("client.json"), r#"{"visit":{"timeout_ms":30000}}"#).unwrap();
        assert!(ClientTiming::read(dir).unwrap_err().contains("visit.ticks"));

        fs::write(dir.join("client.json"), r#"{"visit":{"ticks":20,"timeout_ms":0}}"#).unwrap();
        assert!(ClientTiming::read(dir).unwrap_err().contains("visit.timeout_ms"));

        fs::write(dir.join("server.json"), r#"{"tick_hz":0,"idle_timeout_ms":2000}"#).unwrap();
        assert!(ServerTiming::read(dir).unwrap_err().contains("tick_hz"));

        fs::write(dir.join("server.json"), r#"{"tick_hz":30}"#).unwrap();
        assert!(ServerTiming::read(dir).unwrap_err().contains("idle_timeout_ms"));
    }
}
