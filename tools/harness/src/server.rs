//! Supervised `mork-server` and headless `mork-client` lifecycle: starting a server and waiting
//! for its `listening` line, ending it and checking its `sessions:` counts, cleaning up its
//! temporary `-data` folder on drop, and joining a headless player.

use std::fs;
use std::net::UdpSocket;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use crate::Exit;
use crate::layout::{DATA_SUFFIX, Layout, Variant};
use crate::process::{LineWait, Process, WaitOutcome, read_log};

/// How long a server has to print its `listening <addr>` line.
pub const SERVER_START_TIMEOUT: Duration = Duration::from_secs(10);

/// A loopback address for a server that another is to follow at the same one: a free port below those the kernel
/// hands out by itself (from 32768 on, `ip_local_port_range`), so nothing that starts between the two is given it.
/// Processes with neighbouring ids begin their search far from one another.
pub fn kept_address() -> Result<String, Exit> {
    const FIRST: u32 = 20_000;
    const PORTS: u32 = 12_000;
    let begin = std::process::id() % PORTS * 7919;
    (0..PORTS)
        .map(|n| format!("127.0.0.1:{}", FIRST + (begin + n) % PORTS))
        .find(|address| UdpSocket::bind(address).is_ok())
        .ok_or_else(|| Exit::fail(format!("FAIL: no port from {FIRST} on is free for {PORTS} ports")))
}

/// Expected session counts on a server's `sessions:` summary line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sessions {
    pub started: u32,
    pub clean: u32,
    pub declined: u32,
    pub lost: u32,
}

/// Where a server stores its world and key data.
pub enum DataDir {
    /// Created beside the server log with the `-data` suffix and removed on drop.
    Temporary,
    /// Caller-managed directory (not removed on drop).
    Provided(PathBuf),
}

/// Parameters for starting a supervised server.
pub struct ServerOptions<'a> {
    pub variant: Variant,
    pub log: &'a Path,
    pub content: &'a Path,
    pub sessions: u32,
    pub listen: &'a str,
    pub data: DataDir,
    pub guard: Duration,
    /// Further arguments, appended after those the server is always given (link impairment, say).
    pub extra_args: &'a [&'a str],
}

/// A temporary directory removed on drop (placed after `Process` on `Server` so the server is
/// stopped and reaped before its data folder is deleted).
struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A running `mork-server` owned by the supervisor. Dropping it stops the server and removes any
/// temporary data directory it created.
pub struct Server {
    process: Process,
    log: PathBuf,
    address: String,
    guard: Duration,
    started: Instant,
    #[allow(dead_code)] // Held for its Drop implementation, after `process` drops.
    temp_data: Option<TempDir>,
}

impl Server {
    /// The server's command: its program, then `options`' arguments in the order the server is
    /// always given them, then `options.extra_args`.
    fn command(layout: &Layout, options: &ServerOptions<'_>, data_dir: &Path) -> Command {
        let mut command = Layout::command(options.variant, &layout.server_binary(options.variant));
        command
            .arg("--listen")
            .arg(options.listen)
            .arg("--sessions")
            .arg(options.sessions.to_string())
            .arg("--content")
            .arg(options.content)
            .arg("--data")
            .arg(data_dir)
            .args(options.extra_args);
        command
    }

    /// Starts the server, empties its log first, and waits up to `SERVER_START_TIMEOUT` for its
    /// `listening <addr>` line. On failure, stops the process and returns the log in the error.
    pub fn start(layout: &Layout, options: &ServerOptions<'_>) -> Result<Self, Exit> {
        let (data_dir, temp_data) = match &options.data {
            DataDir::Temporary => {
                let dir = temp_data_dir(options.log)?;
                (dir.clone(), Some(TempDir(dir)))
            }
            DataDir::Provided(dir) => (dir.clone(), None),
        };
        let mut command = Self::command(layout, options, &data_dir);
        let started = Instant::now();
        let mut process = Process::spawn_logged(&mut command, options.log)?;
        let waited = process.wait_for_line(options.log, SERVER_START_TIMEOUT, |line| {
            line.strip_prefix("listening ").and_then(|rest| rest.split_whitespace().next()).map(str::to_owned)
        })?;
        match waited {
            LineWait::Found(address) => {
                Ok(Self { process, log: options.log.to_owned(), address, guard: options.guard, started, temp_data })
            }
            LineWait::ProcessEnded { log } => {
                Err(Exit::fail(format!("server did not start (exited early); log:\n{log}")))
            }
            LineWait::TimedOut { log } => {
                Err(Exit::fail(format!("server did not start within {SERVER_START_TIMEOUT:?}; log:\n{log}")))
            }
        }
    }

    pub fn address(&self) -> &str {
        &self.address
    }

    pub fn log(&self) -> &Path {
        &self.log
    }

    /// Reads the `key <fingerprint>` line the server logged.
    pub fn logged_key(&self) -> Option<String> {
        read_log(&self.log).lines().find_map(|line| line.strip_prefix("key ").map(str::to_owned))
    }

    /// Waits for the server to exit cleanly within the remainder of its spawn-to-exit guard and
    /// checks its `sessions:` line when `expected` is given.
    pub fn end(self, expected: Option<Sessions>) -> Result<(), Exit> {
        let (guard, remaining) = (self.guard, self.guard.saturating_sub(self.started.elapsed()));
        self.end_within_remaining(guard, remaining, expected)
    }

    /// Waits for the server to exit cleanly within `guard` counted from this ask, for a server whose
    /// end is not known when it is started (a person's session), and checks its `sessions:` line when
    /// `expected` is given.
    pub fn end_within(self, guard: Duration, expected: Option<Sessions>) -> Result<(), Exit> {
        self.end_within_remaining(guard, guard, expected)
    }

    fn end_within_remaining(
        mut self,
        guard: Duration,
        remaining: Duration,
        expected: Option<Sessions>,
    ) -> Result<(), Exit> {
        match self.process.wait_within(remaining)? {
            WaitOutcome::Exited(status) if status.success() => {}
            WaitOutcome::Exited(status) => {
                let log = read_log(&self.log);
                return Err(Exit::fail(format!("the server failed ({status}):\n{log}")));
            }
            WaitOutcome::TimedOut => {
                let log = read_log(&self.log);
                return Err(Exit::fail(format!("the server did not end within {guard:?}:\n{log}")));
            }
        }
        if let Some(s) = expected {
            let want =
                format!("sessions: started {} clean {} declined {} lost {}", s.started, s.clean, s.declined, s.lost);
            let log = read_log(&self.log);
            if !log.lines().any(|line| line.starts_with(&want)) {
                return Err(Exit::fail(format!(
                    "the server did not count {} started, {} clean, {} declined, {} lost:\n{log}",
                    s.started, s.clean, s.declined, s.lost
                )));
            }
        }
        Ok(())
    }

    /// Stops and reaps the server immediately (via `Process::drop`, followed by `TempDir::drop`).
    pub fn stop(self) {
        drop(self);
    }
}

/// Visit length passed via `--ticks` for a seated headless player: seated players have no orderly
/// stop and stay connected until the supervisor stops them.
pub const SEATED_TICKS: &str = "1000000";

/// A headless player process joined to a server. Dropping it stops and reaps the process group.
pub struct Player {
    process: Process,
}

impl Player {
    /// Empties `player_dir` and `log`, starts the headless client against `address`, and waits up
    /// to `guard` for a `joined` line.
    #[allow(clippy::too_many_arguments)]
    pub fn join(
        layout: &Layout,
        variant: Variant,
        log: &Path,
        player_dir: &Path,
        content: &Path,
        address: &str,
        extra_args: &[&str],
        guard: Duration,
    ) -> Result<Self, Exit> {
        let _ = fs::remove_dir_all(player_dir);
        let mut command = Layout::command(variant, &layout.client_binary(variant));
        command.arg("--content").arg(content).arg("--player").arg(player_dir).args(extra_args).arg(address);
        let mut process = Process::spawn_logged(&mut command, log)?;
        let waited = process.wait_for_line(log, guard, |line| line.starts_with("joined").then_some(()))?;
        match waited {
            LineWait::Found(()) => Ok(Self { process }),
            LineWait::ProcessEnded { log: text } => {
                Err(Exit::fail(format!("the player logging to {} exited before joining:\n{text}", log.display())))
            }
            LineWait::TimedOut { log: text } => Err(Exit::fail(format!(
                "the player logging to {} did not join within {guard:?}:\n{text}",
                log.display(),
            ))),
        }
    }

    /// Ends the player abruptly with `SIGKILL` and reaps it.
    pub fn kill_now(mut self) {
        self.process.kill_now();
    }

    /// Whether the seated player is still running (non-blocking poll).
    pub fn playing(&mut self) -> bool {
        self.process.running()
    }
}

/// Creates a unique temporary server data folder beside `log` ending in `-data`.
fn temp_data_dir(log: &Path) -> Result<PathBuf, Exit> {
    let base = Layout::log_stem(log);
    let pid = std::process::id();
    for attempt in 0..1000u32 {
        let candidate = PathBuf::from(format!("{}-{pid}-{attempt}{DATA_SUFFIX}", base.display()));
        match fs::create_dir(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.into()),
        }
    }
    Err(Exit::fail(format!("harness: could not create a temporary data directory beside {}", log.display())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch::Scratch;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_kept_address_is_free_and_below_the_ports_the_kernel_hands_out() {
        let first = kept_address().unwrap();
        let held = UdpSocket::bind(&first).unwrap();
        let second = kept_address().unwrap();
        assert_ne!(first, second, "a port that is taken is passed over");
        for address in [first, second] {
            let port: u32 = address.strip_prefix("127.0.0.1:").unwrap().parse().unwrap();
            assert!((20_000..32_000).contains(&port), "{address}");
        }
        drop(held);
    }

    #[test]
    fn temporary_server_data_dir_has_data_suffix_and_is_removed_on_drop() {
        let work = Scratch::new("harness-server-temp");
        let out = work.join("out");
        let cargo = work.join("cargo");
        let run_dir = work.join("run");
        fs::create_dir_all(cargo.join("release")).unwrap();
        fs::create_dir_all(out.join("content/base")).unwrap();
        fs::create_dir_all(&run_dir).unwrap();
        let server_bin = cargo.join("release/mork-server");
        fs::write(&server_bin, "#!/bin/sh\necho 'listening 127.0.0.1:4444'\nexec sleep 60\n").unwrap();
        fs::set_permissions(&server_bin, fs::Permissions::from_mode(0o755)).unwrap();

        let layout = Layout { out: out.clone(), cargo, run_dir: run_dir.clone(), measured_view: None };
        let log = run_dir.join("server-temp.log");
        let server = Server::start(
            &layout,
            &ServerOptions {
                variant: Variant::Linux,
                log: &log,
                content: &out.join("content/base"),
                sessions: 1,
                listen: "127.0.0.1:0",
                data: DataDir::Temporary,
                guard: Duration::from_secs(5),
                extra_args: &[],
            },
        )
        .unwrap();
        assert_eq!(server.address(), "127.0.0.1:4444");
        let temp_dir = server.temp_data.as_ref().expect("temporary data dir created").0.clone();
        assert!(temp_dir.to_str().unwrap().ends_with(DATA_SUFFIX));
        assert!(temp_dir.is_dir());
        drop(server);
        assert!(!temp_dir.exists(), "temporary data dir removed on drop");
    }

    /// A server that says it listens and then waits on `gate` before it exits, with a spawn-to-exit
    /// guard of none: past it the moment it is started.
    fn gated_server(work: &Path, gate: &Path) -> (Layout, PathBuf) {
        let out = work.join("out");
        let cargo = work.join("cargo");
        let run_dir = work.join("run");
        fs::create_dir_all(cargo.join("release")).unwrap();
        fs::create_dir_all(out.join("content/base")).unwrap();
        fs::create_dir_all(&run_dir).unwrap();
        let server_bin = cargo.join("release/mork-server");
        fs::write(
            &server_bin,
            format!("#!/bin/sh\necho 'listening 127.0.0.1:4444'\nread x < '{}'\nexit 0\n", gate.display()),
        )
        .unwrap();
        fs::set_permissions(&server_bin, fs::Permissions::from_mode(0o755)).unwrap();
        (Layout { out, cargo, run_dir: run_dir.clone(), measured_view: None }, run_dir.join("gated.log"))
    }

    fn start_gated(layout: &Layout, log: &Path) -> Server {
        Server::start(
            layout,
            &ServerOptions {
                variant: Variant::Linux,
                log,
                content: &layout.out.join("content/base"),
                sessions: 1,
                listen: "127.0.0.1:0",
                data: DataDir::Temporary,
                guard: Duration::ZERO,
                extra_args: &[],
            },
        )
        .unwrap()
    }

    #[test]
    fn a_server_end_asked_late_is_guarded_from_then() {
        use std::io::Write;

        let work = Scratch::new("harness-server-late-end");
        let gate = work.join("gate");
        assert!(Command::new("mkfifo").arg(&gate).status().expect("mkfifo").success());
        let mut hold = fs::File::options().read(true).write(true).open(&gate).expect("fifo");
        let (layout, log) = gated_server(&work, &gate);

        // Its spawn-to-exit guard is spent already: the server still waits, so it does not end.
        let spent = start_gated(&layout, &log);
        let failed = spent.end(None).unwrap_err();
        assert!(failed.said.unwrap().contains("the server did not end within"), "a spent guard fails the end");

        // The same server, asked to end within a guard counted from the ask, ends once it is let go.
        let late = start_gated(&layout, &log);
        writeln!(hold, "go").expect("the server is let go");
        late.end_within(Duration::from_secs(30), None).expect("the server ends within the guard from the ask");
    }

    #[test]
    fn extra_args_follow_the_built_arguments() {
        let layout = Layout {
            out: PathBuf::from("out"),
            cargo: PathBuf::from("cargo"),
            run_dir: PathBuf::from("run"),
            measured_view: None,
        };
        let command = Server::command(
            &layout,
            &ServerOptions {
                variant: Variant::Linux,
                log: Path::new("run/server.log"),
                content: Path::new("content/base"),
                sessions: 3,
                listen: "127.0.0.1:0",
                data: DataDir::Provided(PathBuf::from("data")),
                guard: Duration::from_secs(5),
                extra_args: &["--link-latency-ms", "50"],
            },
            Path::new("data"),
        );
        let args: Vec<_> = command.get_args().map(|arg| arg.to_str().unwrap()).collect();
        assert_eq!(
            args,
            [
                "--listen",
                "127.0.0.1:0",
                "--sessions",
                "3",
                "--content",
                "content/base",
                "--data",
                "data",
                "--link-latency-ms",
                "50"
            ]
        );
    }

    #[test]
    fn player_playing_tracks_whether_a_joined_seat_is_still_running() {
        use std::io::Write;

        let work = Scratch::new("harness-player-playing");
        let out = work.join("out");
        let cargo = work.join("cargo");
        let run_dir = work.join("run");
        fs::create_dir_all(out.join("linux")).unwrap();
        fs::create_dir_all(out.join("content/base")).unwrap();
        fs::create_dir_all(&run_dir).unwrap();

        let gate = work.join("gate");
        let status = Command::new("mkfifo").arg(&gate).status().expect("mkfifo");
        assert!(status.success());
        let mut hold = fs::File::options().read(true).write(true).open(&gate).expect("fifo");

        let client_bin = out.join("linux/client");
        fs::write(&client_bin, format!("#!/bin/sh\necho 'joined seat'\nread x < '{}'\nexit 0\n", gate.display()))
            .unwrap();
        fs::set_permissions(&client_bin, fs::Permissions::from_mode(0o755)).unwrap();

        let layout = Layout { out: out.clone(), cargo, run_dir: run_dir.clone(), measured_view: None };
        let log = run_dir.join("seat-1.log");
        let player_dir = Layout::player_folder(&log);
        let mut player = Player::join(
            &layout,
            Variant::Linux,
            &log,
            &player_dir,
            &out.join("content/base"),
            "127.0.0.1:4444",
            &[],
            Duration::from_secs(5),
        )
        .unwrap();
        assert!(player.playing(), "joined seat should be playing while held");

        writeln!(hold, "go").expect("release seat");
        let started = Instant::now(); // wall: guard
        while player.playing() {
            assert!(started.elapsed() < Duration::from_secs(5), "seat did not exit in time"); // wall: guard
            std::thread::sleep(Duration::from_millis(10)); // wall: pace
        }
        assert!(!player.playing(), "seat should no longer be playing after exit");
    }
}
