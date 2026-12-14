//! Drives the headless C client against a real server: `harness run client-test <linux|asan|windows>`.
//! S1 keeps the session scenarios on their existing sets with named guard constants (S2 moves them
//! to test content and derives guards from content).

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::layout::{DATA_SUFFIX, Layout, PLAYER_SUFFIX, Variant, wine_command, wine_path};
use crate::process::{Process, Supervisor, WaitOutcome, read_log};
use crate::server::{DataDir, Player, Server, ServerOptions, Sessions};
use crate::{Done, Exit};

/// Per-process hang guard kept as a named constant in S1 until S2 derives guards from content.
const GUARD: Duration = Duration::from_secs(60);

/// Guard for the `full` server, which stays alive across the scenarios that follow it until S2.
const FULL_SERVER_GUARD: Duration = Duration::from_secs(180);

/// Temporary directory removed on drop so failed or signalled runs leave no server data behind.
struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Context<'a> {
    layout: Layout,
    variant: Variant,
    run_dir: PathBuf,
    worlds: TempDir,
    base: PathBuf,
    short_view_distance: PathBuf,
    out: &'a mut dyn Write,
}

impl Context<'_> {
    fn player(&self, name: &str) -> PathBuf {
        self.run_dir.join("spieler-äö-日本").join(format!("{name}{PLAYER_SUFFIX}"))
    }

    fn start_server(
        &self,
        name: &str,
        sessions: u32,
        content: &Path,
        listen: &str,
        guard: Duration,
    ) -> Result<Server, Exit> {
        let log = self.run_dir.join(format!("server-{name}.log"));
        let data = self.worlds.0.join(name);
        Server::start(
            &self.layout,
            &ServerOptions {
                variant: self.variant,
                log: &log,
                content,
                sessions,
                listen,
                data: DataDir::Provided(data),
                guard,
            },
        )
    }

    fn run_client_raw(
        &self,
        binary: &Path,
        content: &Path,
        player_dir: &Path,
        extra_args: &[&str],
        address: &str,
        log: &Path,
    ) -> Result<std::process::ExitStatus, Exit> {
        let mut command = Layout::command(self.variant, binary);
        command.arg("--content").arg(content).arg("--player").arg(player_dir).args(extra_args).arg(address);
        let mut process = Process::spawn_logged(&mut command, log)?;
        match process.wait_within(GUARD)? {
            WaitOutcome::Exited(status) => Ok(status),
            WaitOutcome::TimedOut => {
                let text = read_log(log);
                Err(Exit::fail(format!("FAIL: client timed out after {GUARD:?} ({}):\n{text}", log.display())))
            }
        }
    }

    fn run_client(&self, name: &str, address: &str, extra_args: &[&str]) -> Result<PathBuf, Exit> {
        let log = self.run_dir.join(format!("client-{name}.log"));
        let status = self.run_client_raw(
            &self.layout.client_binary(self.variant),
            &self.short_view_distance,
            &self.player(name),
            extra_args,
            address,
            &log,
        )?;
        let text = read_log(&log);
        if !status.success() {
            return Err(Exit::fail(format!("FAIL: client {name} ({status}):\n{text}")));
        }
        if !text.lines().any(|line| line.starts_with("visit-result OK")) {
            return Err(Exit::fail(format!("FAIL: client {name} did not report OK:\n{text}")));
        }
        Ok(log)
    }

    fn visit(&mut self, name: &str, extra_args: &[&str]) -> Result<(String, Option<String>, PathBuf), Exit> {
        let server = self.start_server(name, 1, &self.base, "127.0.0.1:0", GUARD)?;
        let addr = server.address().to_owned();
        let log = self.run_client(name, &addr, extra_args)?;
        let key = server.logged_key();
        server.end(Some(Sessions { started: 1, clean: 1, declined: 0, lost: 0 }))?;
        writeln!(self.out, "ok: {name}")?;
        Ok((addr, key, log))
    }
}

fn is_hex16(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_non_empty_file(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.len() > 0)
}

pub fn run(variant: Variant, out: &mut dyn Write) -> Done {
    Supervisor::run(|| run_inner(variant, out))
}

#[allow(clippy::too_many_lines)]
fn run_inner(variant: Variant, out: &mut dyn Write) -> Done {
    let layout = Layout::from_env().map_err(Exit::fail)?;
    let run_dir = layout.run_dir.join(format!("client-{}", variant.as_str()));
    let _ = fs::remove_dir_all(&run_dir);
    fs::create_dir_all(&run_dir)?;
    let worlds_path = run_dir.join(format!("client-test{DATA_SUFFIX}"));
    fs::create_dir_all(&worlds_path)?;
    let base = layout.content_dir("base").map_err(Exit::fail)?;
    let short_view_distance = layout.content_dir("short-view-distance").map_err(Exit::fail)?;

    let mut ctx = Context { layout, variant, run_dir, worlds: TempDir(worlds_path), base, short_view_distance, out };

    // 1. A client whose header carries another digest stops before the core writes anything.
    let mismatch_log = ctx.run_dir.join("client-other-digest.log");
    let status = ctx.run_client_raw(
        &ctx.layout.other_digest_client_binary(variant),
        &ctx.run_dir.join("no-content"),
        &ctx.player("other-digest"),
        &["--ticks", "10"],
        "127.0.0.1:9",
        &mismatch_log,
    )?;
    let said = read_log(&mismatch_log);
    if status.code() != Some(1) {
        return Err(Exit::fail(format!(
            "FAIL: a client with another digest ended with status {status}, not 1:\n{said}"
        )));
    }
    if said.trim_end_matches('\n') != "the core's header carries a different digest from this program's (result 8)" {
        return Err(Exit::fail(format!("FAIL: a client with another digest did more than say so:\n{said}")));
    }
    writeln!(ctx.out, "ok: another digest stops the client first")?;

    // 2. Clean visit; its player trusts this server for the changed-key scenario below.
    let (trusted_addr, trusted_key, _) = ctx.visit("clean", &["--ticks", "10"])?;
    if !is_non_empty_file(&ctx.player("clean").join("player.key")) {
        return Err(Exit::fail(format!("FAIL: no key in {}", ctx.player("clean").display())));
    }
    let trusted_key = trusted_key
        .filter(|k| !k.is_empty())
        .ok_or_else(|| Exit::fail("FAIL: the clean visit's server did not log its key"))?;

    // 3. Conditioned visit over a slow and lossy link.
    ctx.visit("conditioned", &["--ticks", "10", "--latency-ms", "20", "--loss-permille", "200", "--seed", "7"])?;

    // 4. Hand past the kit is dropped once the player is in the world.
    let (_, _, hand_log) = ctx.visit("hand-past-the-kit", &["--ticks", "10", "--hand", "8"])?;
    let hand_text = read_log(&hand_log);
    let dropped_hand = hand_text.lines().any(|line| {
        line.strip_prefix("walk: slot 8 is past this world's kit of ")
            .and_then(|rest| rest.strip_suffix(" slots: the hand stays"))
            .is_some_and(|digits| digits.bytes().all(|b| b.is_ascii_digit()))
    });
    if !dropped_hand {
        return Err(Exit::fail(format!("FAIL: the client did not drop a hand past the kit:\n{hand_text}")));
    }

    // 5. Windows only: non-ASCII APPDATA without --player.
    if variant == Variant::Windows {
        let appdata = ctx.run_dir.join("benutzer-äö-日本");
        fs::create_dir_all(&appdata)?;
        let server = ctx.start_server("appdata", 1, &ctx.base, "127.0.0.1:0", GUARD)?;
        let appdata_w = wine_path(&appdata).map_err(Exit::fail)?;
        let client_w = wine_path(&ctx.layout.client_binary(variant)).map_err(Exit::fail)?;
        let svd_w = wine_path(&ctx.short_view_distance).map_err(Exit::fail)?;
        let cmd_line =
            format!("set APPDATA={appdata_w}&& {client_w} --content {svd_w} --ticks 10 {}", server.address());
        let log = ctx.run_dir.join("client-appdata.log");
        let mut command = wine_command();
        command.env("LC_ALL", "C.UTF-8").args(["cmd", "/c", &cmd_line]);
        let mut process = Process::spawn_logged(&mut command, &log)?;
        let status = match process.wait_within(GUARD)? {
            WaitOutcome::Exited(status) => status,
            WaitOutcome::TimedOut => {
                return Err(Exit::fail(format!("FAIL: client appdata timed out:\n{}", read_log(&log))));
            }
        };
        let text = read_log(&log);
        if !status.success() {
            return Err(Exit::fail(format!("FAIL: client appdata ({status}):\n{text}")));
        }
        if !text.lines().any(|line| line.starts_with("visit-result OK")) {
            return Err(Exit::fail(format!("FAIL: client appdata did not report OK:\n{text}")));
        }
        server.end(Some(Sessions { started: 1, clean: 1, declined: 0, lost: 0 }))?;
        if !is_non_empty_file(&appdata.join("mork").join("player.key")) {
            return Err(Exit::fail(format!("FAIL: no key under the APPDATA {}", appdata.display())));
        }
        writeln!(ctx.out, "ok: APPDATA named in more than ASCII")?;
    }

    // 6. A server of other content, fetched once and cached for the second visit.
    let skewed = ctx.layout.content_dir("skewed").map_err(Exit::fail)?;
    let fetched_server = ctx.start_server("fetched", 2, &skewed, "127.0.0.1:0", GUARD)?;
    let fetched_addr = fetched_server.address().to_owned();
    let fetched_log_path = fetched_server.log().to_owned();
    for visit in ["first", "second"] {
        let log = ctx.run_dir.join(format!("client-fetched-{visit}.log"));
        let status = ctx.run_client_raw(
            &ctx.layout.client_binary(variant),
            &ctx.short_view_distance,
            &ctx.player("fetched"),
            &["--ticks", "10"],
            &fetched_addr,
            &log,
        )?;
        let text = read_log(&log);
        if !status.success() {
            return Err(Exit::fail(format!(
                "FAIL: the {visit} visit to a server of other content ({status}):\n{text}"
            )));
        }
        if !text.lines().any(|line| line.starts_with("visit-result OK")) {
            return Err(Exit::fail(format!("FAIL: the {visit} visit did not report OK:\n{text}")));
        }
        let said_server = text.lines().any(|line| {
            line.strip_prefix("server: build ")
                .and_then(|rest| rest.rsplit_once(", content 0x"))
                .is_some_and(|(_, hex)| is_hex16(hex))
        });
        if !said_server {
            return Err(Exit::fail(format!("FAIL: the client did not say which server it joined:\n{text}")));
        }
        let held_content =
            text.lines().any(|line| line.strip_prefix("holding the server's content 0x").is_some_and(is_hex16));
        if !held_content {
            return Err(Exit::fail(format!("FAIL: the {visit} visit did not hold the server's content:\n{text}")));
        }
    }
    fetched_server.end(Some(Sessions { started: 2, clean: 2, declined: 0, lost: 0 }))?;
    let fetched_server_text = read_log(&fetched_log_path);
    if !fetched_server_text.lines().any(|line| line.starts_with("content: sent 1 ")) {
        return Err(Exit::fail(format!("FAIL: the server did not send its content once:\n{fetched_server_text}")));
    }
    writeln!(ctx.out, "ok: a server of other content, fetched once")?;

    // 7. Full server (one seat): stays running across scenarios 8-10 while its lost seat times out.
    let one_seat = ctx.layout.content_dir("one-seat").map_err(Exit::fail)?;
    let full_server = ctx.start_server("full", 1, &one_seat, "127.0.0.1:0", FULL_SERVER_GUARD)?;
    let full_addr = full_server.address().to_owned();
    let full_log_path = full_server.log().to_owned();
    let seated = Player::join(
        &ctx.layout,
        variant,
        &ctx.run_dir.join("client-seated.log"),
        &ctx.player("seated"),
        &ctx.base,
        &full_addr,
        &["--ticks", "1000000"],
    )?;
    let full_client_log = ctx.run_dir.join("client-full.log");
    let unseated_status = ctx.run_client_raw(
        &ctx.layout.client_binary(variant),
        &ctx.base,
        &ctx.player("unseated"),
        &["--ticks", "10"],
        &full_addr,
        &full_client_log,
    )?;
    seated.kill_now();
    let full_client_text = read_log(&full_client_log);
    if unseated_status.code() != Some(1) {
        return Err(Exit::fail(format!(
            "FAIL: a join to a full server ended with status {unseated_status}, not 1:\n{full_client_text}"
        )));
    }
    if !full_client_text.contains("decline detail: the server refused a new connection") {
        return Err(Exit::fail(format!("FAIL: the client did not log the refusal:\n{full_client_text}")));
    }

    // 8. Changed server key on the trusted address is refused with both keys shown.
    let changed_server = ctx.start_server("changed", 1, &ctx.base, &trusted_addr, GUARD)?;
    let changed_addr = changed_server.address().to_owned();
    let changed_key = changed_server.logged_key().unwrap_or_default();
    let changed_client_log = ctx.run_dir.join("client-changed.log");
    let changed_status = ctx.run_client_raw(
        &ctx.layout.client_binary(variant),
        &ctx.base,
        &ctx.player("clean"),
        &["--ticks", "10"],
        &changed_addr,
        &changed_client_log,
    )?;
    changed_server.stop();
    let changed_text = read_log(&changed_client_log);
    if changed_status.code() != Some(1) {
        return Err(Exit::fail(format!(
            "FAIL: a changed key ended with status {changed_status}, not 1:\n{changed_text}"
        )));
    }
    let told = format!("the server's key changed: it offers {changed_key}, the player trusted {trusted_key}");
    if !changed_text.contains(&told) {
        return Err(Exit::fail(format!(
            "FAIL: the client did not refuse the changed key with both servers' keys as they log them:\n{changed_text}"
        )));
    }
    if changed_text.lines().any(|line| line.starts_with("joined")) {
        return Err(Exit::fail("FAIL: the client joined a server whose key changed"));
    }
    writeln!(ctx.out, "ok: changed key refused")?;

    // 9. Exposed key permissions (Unix only).
    if variant != Variant::Windows {
        let exposed = ctx.player("exposed");
        fs::create_dir_all(&exposed)?;
        let exposed_key = exposed.join("player.key");
        fs::copy(ctx.player("clean").join("player.key"), &exposed_key)?;
        fs::set_permissions(&exposed_key, fs::Permissions::from_mode(0o644))?;
        let exposed_log = ctx.run_dir.join("client-exposed.log");
        let exposed_status = ctx.run_client_raw(
            &ctx.layout.client_binary(variant),
            &ctx.base,
            &exposed,
            &["--ticks", "10"],
            &trusted_addr,
            &exposed_log,
        )?;
        let exposed_text = read_log(&exposed_log);
        if exposed_status.success() {
            return Err(Exit::fail("FAIL: a client with an exposed key ended well"));
        }
        let want = format!(
            "the player's key cannot be used: the key file {} may be read by others than its owner; \
             make it the owner's alone (chmod 600 {})",
            exposed_key.display(),
            exposed_key.display()
        );
        if !exposed_text.contains(&want) {
            return Err(Exit::fail(format!(
                "FAIL: the player was not told how to mend an exposed key:\n{exposed_text}"
            )));
        }
        writeln!(ctx.out, "ok: exposed key named")?;
    }

    // 10. Abrupt ends (deliberate crash + SIGKILL), followed by a clean survivor visit.
    let crash_log = ctx.run_dir.join("crash.log");
    let scenario = ctx.layout.content_dir("scenario").map_err(Exit::fail)?;
    let abrupt_server = ctx.start_server("abrupt", 3, &scenario, "127.0.0.1:0", GUARD)?;
    let abrupt_addr = abrupt_server.address().to_owned();

    let mut crash_cmd = Layout::command(variant, &ctx.layout.client_binary(variant));
    crash_cmd
        .arg("--content")
        .arg(&ctx.base)
        .arg("--player")
        .arg(ctx.player("crash"))
        .arg("--crash-log")
        .arg(&crash_log)
        .arg("--crash-test")
        .arg(&abrupt_addr);
    let mut crash_proc = Process::spawn_quiet(&mut crash_cmd)?;
    match crash_proc.wait_within(GUARD)? {
        WaitOutcome::Exited(status) if !status.success() => {}
        WaitOutcome::Exited(_) => return Err(Exit::fail("FAIL: the crash test exited cleanly")),
        WaitOutcome::TimedOut => return Err(Exit::fail("FAIL: the crash test timed out")),
    }
    let crash_text = read_log(&crash_log);
    if !crash_text.contains("mork-client FATAL") {
        return Err(Exit::fail(format!("FAIL: no crash record in {}", crash_log.display())));
    }
    writeln!(ctx.out, "ok: crash log")?;

    let killed = Player::join(
        &ctx.layout,
        variant,
        &ctx.run_dir.join("client-killed.log"),
        &ctx.player("killed"),
        &ctx.base,
        &abrupt_addr,
        &["--ticks", "1000000"],
    )?;
    killed.kill_now();

    ctx.run_client("survivor", &abrupt_addr, &["--ticks", "10"])?;
    abrupt_server.end(Some(Sessions { started: 3, clean: 1, declined: 0, lost: 2 }))?;
    writeln!(ctx.out, "ok: abrupt ends")?;

    // 11. Full server finishes after counting its seated player lost.
    full_server.end(Some(Sessions { started: 1, clean: 0, declined: 0, lost: 1 }))?;
    let full_server_text = read_log(&full_log_path);
    if !full_server_text.contains("connection refused: capacity.players is 1") {
        return Err(Exit::fail(format!("FAIL: the server did not log which capacity was full:\n{full_server_text}")));
    }
    writeln!(ctx.out, "ok: full server")?;

    Ok(())
}
