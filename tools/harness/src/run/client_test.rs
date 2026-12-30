//! Drives the headless C client against a real server: `harness run client-test <linux|asan|windows>`.
//! Every scenario here tests how a session starts, runs and ends, so each runs on `test` or an
//! overlay of it (D-AMIDXHPWYNKEHYTE), with every process guard derived from its content set plus
//! `guards::GUARD_MARGIN`.

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::identity;
use crate::layout::{DATA_SUFFIX, Layout, PLAYER_SUFFIX, Variant, wine_command, wine_path};
use crate::process::{DEFAULT_GRACE, Process, Supervisor, WaitOutcome, read_log};
use crate::report::parse_frozen_memory;
use crate::run::guards::{
    ClientTiming, GUARD_MARGIN, ServerTiming, client_guard, no_join_client_guard, server_guard, server_span,
    ticks_span, visit_span, visit_waits,
};
use crate::server::{
    DataDir, Player, SEATED_TICKS, SERVER_START_TIMEOUT, Server, ServerOptions, Sessions, kept_address,
};
use crate::{Done, Exit};

/// The waits of a headless client's whole visit: it joins, listens for its ticks, then leaves. A
/// client that only joins (crashed, killed or held seated) waits once.
const VISIT_WAITS: u32 = visit_waits(false);

/// Short visit length passed via `--ticks` for the session lifecycle checks.
const VISIT_TICKS: u64 = 10;

/// Temporary directory removed on drop so failed or signalled runs leave no server data behind.
struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Keeps a content set's directory and parsed timings together so every scenario's process args
/// and hang guards come from the same set.
struct ContentSet {
    path: PathBuf,
    client: ClientTiming,
    server: ServerTiming,
}

fn single_visit_server_guard(server: ServerTiming, client: ClientTiming, ticks: u64) -> Duration {
    let span = visit_span(VISIT_WAITS, client.visit_timeout, ticks_span(ticks, server.tick_hz));
    server_guard(&[span], server.idle_timeout)
}

fn fetched_server_guard(server: ServerTiming, client: ClientTiming, ticks: u64) -> Duration {
    let span = visit_span(VISIT_WAITS, client.visit_timeout, ticks_span(ticks, server.tick_hz));
    server_guard(&[span, span], server.idle_timeout)
}

fn abrupt_server_span(server: ServerTiming, client: ClientTiming, ticks: u64) -> Duration {
    let crash = visit_span(1, client.visit_timeout, Duration::ZERO);
    let killed = visit_span(1, client.visit_timeout, Duration::ZERO);
    let survivor = visit_span(VISIT_WAITS, client.visit_timeout, ticks_span(ticks, server.tick_hz));
    server_span(&[crash, killed, survivor], server.idle_timeout)
}

fn abrupt_server_guard(server: ServerTiming, client: ClientTiming, ticks: u64) -> Duration {
    abrupt_server_span(server, client, ticks).saturating_add(GUARD_MARGIN)
}

fn full_server_guard(
    full: ServerTiming,
    changed: ServerTiming,
    abrupt: ServerTiming,
    client: ClientTiming,
    ticks: u64,
) -> Duration {
    let seated = visit_span(1, client.visit_timeout, Duration::ZERO);
    let unseated = visit_span(VISIT_WAITS, client.visit_timeout, ticks_span(ticks, full.tick_hz));
    let changed_client = visit_span(VISIT_WAITS, client.visit_timeout, ticks_span(ticks, changed.tick_hz));
    let abrupt_span = abrupt_server_span(abrupt, client, ticks);
    // Full stays up across scenarios 8-10, so its span covers the two inner server starts and
    // changed_server's stop grace in addition to the spanned visits; scenario 9 makes no join
    // attempt and adds no content span.
    server_guard(
        &[seated, unseated, SERVER_START_TIMEOUT, changed_client, DEFAULT_GRACE, SERVER_START_TIMEOUT, abrupt_span],
        full.idle_timeout,
    )
}

struct Context<'a> {
    layout: Layout,
    variant: Variant,
    run_dir: PathBuf,
    worlds: TempDir,
    out: &'a mut dyn Write,
}

impl Context<'_> {
    fn content(&self, set: &str) -> Result<ContentSet, Exit> {
        let path = self.layout.content_dir(set).map_err(Exit::fail)?;
        let client = ClientTiming::read(&path).map_err(Exit::fail)?;
        let server = ServerTiming::read(&path).map_err(Exit::fail)?;
        Ok(ContentSet { path, client, server })
    }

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
                extra_args: &[],
            },
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn run_client_raw(
        &self,
        binary: &Path,
        content: &Path,
        player_dir: &Path,
        extra_args: &[&str],
        address: &str,
        log: &Path,
        guard: Duration,
    ) -> Result<std::process::ExitStatus, Exit> {
        let mut command = Layout::command(self.variant, binary);
        command.arg("--content").arg(content).arg("--player").arg(player_dir).args(extra_args).arg(address);
        let mut process = Process::spawn_logged(&mut command, log)?;
        match process.wait_within(guard)? {
            WaitOutcome::Exited(status) => Ok(status),
            WaitOutcome::TimedOut => {
                let text = read_log(log);
                Err(Exit::fail(format!("FAIL: client timed out after {guard:?} ({}):\n{text}", log.display())))
            }
        }
    }

    fn run_client(
        &self,
        name: &str,
        content: &Path,
        address: &str,
        extra_args: &[&str],
        guard: Duration,
    ) -> Result<PathBuf, Exit> {
        let log = self.run_dir.join(format!("client-{name}.log"));
        let status = self.run_client_raw(
            &self.layout.client_binary(self.variant),
            content,
            &self.player(name),
            extra_args,
            address,
            &log,
            guard,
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

    fn visit(
        &mut self,
        name: &str,
        listen: &str,
        server_set: &str,
        client_set: &str,
        ticks: u64,
        extra_args: &[&str],
    ) -> Result<(String, Option<String>, PathBuf), Exit> {
        let server_content = self.content(server_set)?;
        let client_content = self.content(client_set)?;
        let c_guard = client_guard(
            VISIT_WAITS,
            client_content.client.visit_timeout,
            ticks_span(ticks, server_content.server.tick_hz),
        );
        let s_guard = single_visit_server_guard(server_content.server, client_content.client, ticks);
        let server = self.start_server(name, 1, &server_content.path, listen, s_guard)?;
        let addr = server.address().to_owned();
        let ticks_arg = ticks.to_string();
        let mut args = vec!["--ticks", ticks_arg.as_str()];
        args.extend_from_slice(extra_args);
        let log = self.run_client(name, &client_content.path, &addr, &args, c_guard)?;
        let key = server.logged_key();
        server.end(Some(Sessions { started: 1, clean: 1, declined: 0, lost: 0 }))?;
        writeln!(self.out, "ok: {name}")?;
        Ok((addr, key, log))
    }
}

/// A client that loads its own content and then the server's in its place gives the first block back before it
/// sizes and freezes the second: each content line counts the process block and that content's, and no other.
fn check_ledger_replaced(log: &str) -> Result<(), String> {
    let frozen: Vec<_> = log.lines().filter_map(parse_frozen_memory).collect();
    let block = |name| frozen.iter().filter(move |(named, _)| *named == name).map(|(_, frozen)| frozen);
    let process = block("process").next().ok_or("no process block was frozen")?.block_bytes;
    let contents = block("content").count();
    if contents != 2 {
        return Err(format!("{contents} content blocks were frozen, not the client's own and then the server's"));
    }
    match block("content").find(|content| content.footprints_bytes != process + content.block_bytes) {
        Some(content) => Err(format!(
            "with a content block of {} bytes the footprints are {}, not it and the process block's {process}",
            content.block_bytes, content.footprints_bytes
        )),
        None => Ok(()),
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

    let mut ctx = Context { layout, variant, run_dir, worlds: TempDir(worlds_path), out };
    let visit_ticks_arg = VISIT_TICKS.to_string();

    // 1. No content loaded: a client whose header carries another digest stops before loading content.
    let mismatch_log = ctx.run_dir.join("client-other-digest.log");
    let status = ctx.run_client_raw(
        &ctx.layout.other_digest_client_binary(variant),
        &ctx.run_dir.join("no-content"),
        &ctx.player("other-digest"),
        &["--ticks", &visit_ticks_arg],
        "127.0.0.1:9",
        &mismatch_log,
        no_join_client_guard(),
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

    // 2. Clean visit (`test` server, `test-short-view-distance` client); its player trusts this
    // server for the changed-key scenario below.
    let (trusted_addr, trusted_key, _) =
        ctx.visit("clean", &kept_address()?, "test", "test-short-view-distance", VISIT_TICKS, &[])?;
    if !is_non_empty_file(&ctx.player("clean").join("player.key")) {
        return Err(Exit::fail(format!("FAIL: no key in {}", ctx.player("clean").display())));
    }
    let trusted_key = trusted_key
        .filter(|k| !k.is_empty())
        .ok_or_else(|| Exit::fail("FAIL: the clean visit's server did not log its key"))?;

    // 3. Conditioned visit over a slow and lossy link (`test` server, `test-short-view-distance` client).
    ctx.visit(
        "conditioned",
        "127.0.0.1:0",
        "test",
        "test-short-view-distance",
        VISIT_TICKS,
        &["--latency-ms", "20", "--loss-permille", "200", "--seed", "7"],
    )?;

    // 4. Hand past the kit is dropped once the player is in the world (`test` server,
    // `test-short-view-distance` client).
    let (_, _, hand_log) = ctx.visit(
        "hand-past-the-kit",
        "127.0.0.1:0",
        "test",
        "test-short-view-distance",
        VISIT_TICKS,
        &["--hand", "8"],
    )?;
    let hand_text = read_log(&hand_log);
    let dropped_hand = hand_text.lines().any(|line| {
        line.strip_prefix("walk: slot 8 is past this world's kit of ")
            .and_then(|rest| rest.strip_suffix(" slots: the hand stays"))
            .is_some_and(|digits| digits.bytes().all(|b| b.is_ascii_digit()))
    });
    if !dropped_hand {
        return Err(Exit::fail(format!("FAIL: the client did not drop a hand past the kit:\n{hand_text}")));
    }

    // 5. Windows only: non-ASCII APPDATA without --player (`test` server, `test-short-view-distance` client).
    if variant == Variant::Windows {
        let server_set = ctx.content("test")?;
        let client_set = ctx.content("test-short-view-distance")?;
        let c_guard = client_guard(
            VISIT_WAITS,
            client_set.client.visit_timeout,
            ticks_span(VISIT_TICKS, server_set.server.tick_hz),
        );
        let s_guard = single_visit_server_guard(server_set.server, client_set.client, VISIT_TICKS);
        let appdata = ctx.run_dir.join("benutzer-äö-日本");
        fs::create_dir_all(&appdata)?;
        let server = ctx.start_server("appdata", 1, &server_set.path, "127.0.0.1:0", s_guard)?;
        let appdata_w = wine_path(&appdata).map_err(Exit::fail)?;
        let client_w = wine_path(&ctx.layout.client_binary(variant)).map_err(Exit::fail)?;
        let svd_w = wine_path(&client_set.path).map_err(Exit::fail)?;
        let cmd_line = format!(
            "set APPDATA={appdata_w}&& {client_w} --content {svd_w} --ticks {VISIT_TICKS} {}",
            server.address()
        );
        let log = ctx.run_dir.join("client-appdata.log");
        let mut command = wine_command();
        command.env("LC_ALL", "C.UTF-8").args(["cmd", "/c", &cmd_line]);
        let mut process = Process::spawn_logged(&mut command, &log)?;
        let status = match process.wait_within(c_guard)? {
            WaitOutcome::Exited(status) => status,
            WaitOutcome::TimedOut => {
                return Err(Exit::fail(format!(
                    "FAIL: client appdata timed out after {c_guard:?}:\n{}",
                    read_log(&log)
                )));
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

    // 6. A server of other content (`test-skewed` server, `test-short-view-distance` client),
    // fetched once and cached for the second visit.
    let fetched_server_set = ctx.content("test-skewed")?;
    let fetched_client_set = ctx.content("test-short-view-distance")?;
    let fetched_visit_guard = client_guard(
        VISIT_WAITS,
        fetched_client_set.client.visit_timeout,
        ticks_span(VISIT_TICKS, fetched_server_set.server.tick_hz),
    );
    let fetched_guard = fetched_server_guard(fetched_server_set.server, fetched_client_set.client, VISIT_TICKS);
    let fetched_server = ctx.start_server("fetched", 2, &fetched_server_set.path, "127.0.0.1:0", fetched_guard)?;
    let fetched_addr = fetched_server.address().to_owned();
    let fetched_log_path = fetched_server.log().to_owned();
    // Both ends say the build they are: the name the build recorded beside them, which each shipped
    // program reads for itself (`identity::BuildId`), so one that forgot would say it was never stamped.
    let recorded = identity::built(&[&ctx.layout.client_identity(variant), &ctx.layout.server_identity(variant)])?;
    let build = identity::name_of(&recorded).ok_or_else(|| Exit::fail("FAIL: the build's identity gives no name"))?;
    let client_line = format!("client: build {build}, ");
    let server_line = format!("server: build {build}, content 0x");
    for visit in ["first", "second"] {
        let log = ctx.run_dir.join(format!("client-fetched-{visit}.log"));
        let status = ctx.run_client_raw(
            &ctx.layout.client_binary(variant),
            &fetched_client_set.path,
            &ctx.player("fetched"),
            &["--ticks", &visit_ticks_arg],
            &fetched_addr,
            &log,
            fetched_visit_guard,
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
        if !text.lines().any(|line| line.starts_with(&client_line)) {
            return Err(Exit::fail(format!("FAIL: the client did not say it is build {build}:\n{text}")));
        }
        if !text.lines().any(|line| line.strip_prefix(&server_line).is_some_and(is_hex16)) {
            return Err(Exit::fail(format!(
                "FAIL: the client did not say it joined a server of build {build}:\n{text}"
            )));
        }
        let held_content =
            text.lines().any(|line| line.strip_prefix("holding the server's content 0x").is_some_and(is_hex16));
        if !held_content {
            return Err(Exit::fail(format!("FAIL: the {visit} visit did not hold the server's content:\n{text}")));
        }
        check_ledger_replaced(&text)
            .map_err(|why| Exit::fail(format!("FAIL: the {visit} visit's memory ledger: {why}:\n{text}")))?;
    }
    fetched_server.end(Some(Sessions { started: 2, clean: 2, declined: 0, lost: 0 }))?;
    let fetched_server_text = read_log(&fetched_log_path);
    if !fetched_server_text.lines().any(|line| line.starts_with("content: sent 1 ")) {
        return Err(Exit::fail(format!("FAIL: the server did not send its content once:\n{fetched_server_text}")));
    }
    writeln!(ctx.out, "ok: a server of other content, fetched once")?;

    // 7. Full server: stays running across scenarios 8-10 while its lost seat times out, so its
    // guard sums the spans it covers in order plus its idle timeout and one GUARD_MARGIN. It serves
    // two sessions: the seated one, counted lost, and the unseated one, declined at its hello.
    let full_set = ctx.content("test-one-seat")?;
    let full_client_set = ctx.content("test-short-view-distance")?;
    let seated_join_guard = client_guard(1, full_client_set.client.visit_timeout, Duration::ZERO);
    let unseated_guard = client_guard(
        VISIT_WAITS,
        full_client_set.client.visit_timeout,
        ticks_span(VISIT_TICKS, full_set.server.tick_hz),
    );
    let full_guard = full_server_guard(
        full_set.server,
        ctx.content("test")?.server,
        ctx.content("test-short-idle")?.server,
        full_client_set.client,
        VISIT_TICKS,
    );

    let full_server = ctx.start_server("full", 2, &full_set.path, "127.0.0.1:0", full_guard)?;
    let full_addr = full_server.address().to_owned();
    let full_log_path = full_server.log().to_owned();
    let seated = Player::join(
        &ctx.layout,
        variant,
        &ctx.run_dir.join("client-seated.log"),
        &ctx.player("seated"),
        &full_client_set.path,
        &full_addr,
        &["--ticks", SEATED_TICKS],
        seated_join_guard,
    )?;
    let full_client_log = ctx.run_dir.join("client-full.log");
    let unseated_status = ctx.run_client_raw(
        &ctx.layout.client_binary(variant),
        &full_client_set.path,
        &ctx.player("unseated"),
        &["--ticks", &visit_ticks_arg],
        &full_addr,
        &full_client_log,
        unseated_guard,
    )?;
    seated.kill_now();
    let full_client_text = read_log(&full_client_log);
    if unseated_status.code() != Some(1) {
        return Err(Exit::fail(format!(
            "FAIL: a join to a full server ended with status {unseated_status}, not 1:\n{full_client_text}"
        )));
    }
    if !full_client_text.contains("decline detail: every seat is taken: capacity.players is 1") {
        return Err(Exit::fail(format!("FAIL: the client did not log the decline:\n{full_client_text}")));
    }
    if full_client_text.lines().any(|line| line.starts_with("server: build ")) {
        return Err(Exit::fail(format!(
            "FAIL: the full server announced itself to the client, not declining at the hello:\n{full_client_text}"
        )));
    }

    // 8. Changed server key on the trusted address is refused with both keys shown, though the
    //    launcher vouches for the key it offers: a pin judges before the vouch.
    let changed_set = ctx.content("test")?;
    let changed_client_set = ctx.content("test-short-view-distance")?;
    let changed_client_guard = client_guard(
        VISIT_WAITS,
        changed_client_set.client.visit_timeout,
        ticks_span(VISIT_TICKS, changed_set.server.tick_hz),
    );
    // Stopped explicitly after the refused join; never waited on in Server::end.
    let changed_server = ctx.start_server("changed", 1, &changed_set.path, &trusted_addr, Duration::ZERO)?;
    let changed_addr = changed_server.address().to_owned();
    let changed_key = changed_server.logged_key().unwrap_or_default();
    let changed_client_log = ctx.run_dir.join("client-changed.log");
    let changed_status = ctx.run_client_raw(
        &ctx.layout.client_binary(variant),
        &changed_client_set.path,
        &ctx.player("clean"),
        &["--ticks", &visit_ticks_arg, "--trust-key", &changed_key],
        &changed_addr,
        &changed_client_log,
        changed_client_guard,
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

    // 9. Exposed key permissions (Unix only; stops before joining).
    if variant != Variant::Windows {
        let exposed_client_set = ctx.content("test-short-view-distance")?;
        let exposed = ctx.player("exposed");
        fs::create_dir_all(&exposed)?;
        let exposed_key = exposed.join("player.key");
        fs::copy(ctx.player("clean").join("player.key"), &exposed_key)?;
        fs::set_permissions(&exposed_key, fs::Permissions::from_mode(0o644))?;
        let exposed_log = ctx.run_dir.join("client-exposed.log");
        let exposed_status = ctx.run_client_raw(
            &ctx.layout.client_binary(variant),
            &exposed_client_set.path,
            &exposed,
            &["--ticks", &visit_ticks_arg],
            &trusted_addr,
            &exposed_log,
            no_join_client_guard(),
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

    // 10. Abrupt ends: deliberate crash + SIGKILL, followed by a clean survivor visit.
    let abrupt_set = ctx.content("test-short-idle")?;
    let abrupt_client_set = ctx.content("test-short-view-distance")?;
    let crash_guard = client_guard(1, abrupt_client_set.client.visit_timeout, Duration::ZERO);
    let killed_join_guard = client_guard(1, abrupt_client_set.client.visit_timeout, Duration::ZERO);
    let survivor_guard = client_guard(
        VISIT_WAITS,
        abrupt_client_set.client.visit_timeout,
        ticks_span(VISIT_TICKS, abrupt_set.server.tick_hz),
    );
    let abrupt_guard = abrupt_server_guard(abrupt_set.server, abrupt_client_set.client, VISIT_TICKS);

    let crash_log = ctx.run_dir.join("crash.log");
    let abrupt_server = ctx.start_server("abrupt", 3, &abrupt_set.path, "127.0.0.1:0", abrupt_guard)?;
    let abrupt_addr = abrupt_server.address().to_owned();

    let mut crash_cmd = Layout::command(variant, &ctx.layout.client_binary(variant));
    crash_cmd
        .arg("--content")
        .arg(&abrupt_client_set.path)
        .arg("--player")
        .arg(ctx.player("crash"))
        .arg("--crash-log")
        .arg(&crash_log)
        .arg("--crash-test")
        .arg(&abrupt_addr);
    let mut crash_proc = Process::spawn_quiet(&mut crash_cmd)?;
    match crash_proc.wait_within(crash_guard)? {
        WaitOutcome::Exited(status) if !status.success() => {}
        WaitOutcome::Exited(_) => return Err(Exit::fail("FAIL: the crash test exited cleanly")),
        WaitOutcome::TimedOut => {
            return Err(Exit::fail(format!("FAIL: the crash test timed out after {crash_guard:?}")));
        }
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
        &abrupt_client_set.path,
        &abrupt_addr,
        &["--ticks", SEATED_TICKS],
        killed_join_guard,
    )?;
    killed.kill_now();

    ctx.run_client("survivor", &abrupt_client_set.path, &abrupt_addr, &["--ticks", &visit_ticks_arg], survivor_guard)?;
    abrupt_server.end(Some(Sessions { started: 3, clean: 1, declined: 0, lost: 2 }))?;
    writeln!(ctx.out, "ok: abrupt ends")?;

    // 11. Full server finishes after counting its seated player lost, and the stranger declined.
    full_server.end(Some(Sessions { started: 2, clean: 0, declined: 1, lost: 1 }))?;
    let full_server_text = read_log(&full_log_path);
    if !full_server_text.contains("declined by the server for server_full: every seat is taken: capacity.players is 1")
    {
        return Err(Exit::fail(format!("FAIL: the server did not log which capacity was full:\n{full_server_text}")));
    }
    writeln!(ctx.out, "ok: full server")?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenario_server_guards_match_content_spans_plus_one_margin() {
        let client = ClientTiming { visit_ticks: 20, visit_timeout: Duration::from_secs(30) };
        let standard = ServerTiming { tick_hz: 30, idle_timeout: Duration::from_secs(10) };
        let short_idle = ServerTiming { tick_hz: 30, idle_timeout: Duration::from_secs(2) };

        // A whole visit waits twice (join and leave) on top of its ticks, a join-only span once.
        assert_eq!(single_visit_server_guard(standard, client, VISIT_TICKS), Duration::from_millis(100_334));
        assert_eq!(fetched_server_guard(standard, client, VISIT_TICKS), Duration::from_millis(160_668));
        assert_eq!(abrupt_server_guard(short_idle, client, VISIT_TICKS), Duration::from_millis(152_334));
        assert_eq!(
            full_server_guard(short_idle, standard, short_idle, client, VISIT_TICKS),
            Duration::from_millis(327_002),
        );
    }
}
