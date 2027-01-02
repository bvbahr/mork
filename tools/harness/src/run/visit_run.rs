//! Visit runs: the evidence and measurement runs of a windowed client that joins a server of its own
//! as a player does, one server and one client a visit (`first-person`, `ui-screen`, `shot`). Their
//! definitions are in the harness's run table (`runs.rs`) and their supervised runner is over
//! `run::gate`, `server::Server` and `window::WindowClient`, as the frames runner is.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::frames::{self, Pictured, Sync};
use crate::layout::{Layout, Variant};
use crate::process::Supervisor;
use crate::report::ClientReport;
use crate::run::common::{Failure, finish_client, refuse_without_display, report_err, require_unpacked_assets};
use crate::run::frame_run::{STANDING_TICKS, is_count};
use crate::run::gate::{self, Shot, StampedRun};
use crate::run::guards::{
    ClientTiming, ProcessGuards, ServerTiming, client_guard, held_screen_guards, server_guard, visit_span, visit_waits,
};
use crate::server::{DataDir, Server, ServerOptions, Sessions};
use crate::window::{Assets, DisplayTarget, PlayerFolder, ViewTiming, WindowClient, WindowOptions};
use crate::{Done, Exit, runs, sys, verdict};

/// What the windowed client is asked to shoot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capture {
    None,
    /// The window, to the file the run's words name (`--shot`).
    Window,
    /// The world from its player's eyes, the window beside it (`--shot` and `--eyes`).
    Eyes,
}

/// The words a run takes after its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Words {
    None,
    /// `[frames]`: the frames each screen is held for.
    Frames,
    /// `[png]`: the file the window is shot to.
    Png,
}

impl Words {
    const fn usage(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Frames => " [frames]",
            Self::Png => " [png]",
        }
    }
}

/// What a run must show of its visits' client logs once its verdict has not voided it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    /// Every visit shot from its eyes while its session held.
    Eyes,
    /// The client's join was declined, it quit from that screen and reported the UI's frames.
    UiScreen,
    /// The window's file was written.
    Shot,
}

/// One visit of a run: a server and a windowed client that joins it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Visit {
    /// Names the visit's logs and files when the run has several.
    pub name: Option<&'static str>,
    /// Server ticks the client is asked for with `--ticks`, none for the visit of its content.
    pub ticks: Option<u64>,
    pub args: &'static [&'static str],
}

/// Static definition of a visit run in `runs::TABLE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisitRun {
    /// The content sets the server and the client run on.
    pub server_set: &'static str,
    pub client_set: &'static str,
    /// The client's `--ui-clicks`.
    pub clicks: &'static str,
    pub capture: Capture,
    /// The visits, in order: the run stops at the first that fails.
    pub visits: &'static [Visit],
    pub words: Words,
    /// The sessions each visit's server counts, when the run knows them.
    pub expected: Option<Sessions>,
    pub check: Check,
}

const WHOLE_VISIT: &[Visit] = &[Visit { name: None, ticks: None, args: &[] }];

const fn looking(name: &'static str, ticks: u64, args: &'static [&'static str]) -> Visit {
    Visit { name: Some(name), ticks: Some(ticks), args }
}

/// The doll seen from its own eyes, in the poses of the pitch, gait and action scripts.
pub const FIRST_PERSON: VisitRun = VisitRun {
    server_set: "first-person",
    client_set: "first-person",
    clicks: "trust",
    capture: Capture::Eyes,
    visits: &[
        looking("ahead", 60, &["--pitch", "0"]),
        looking("down", 60, &["--pitch", "-0.2"]),
        looking("steepest", 60, &["--pitch", "-0.24"]),
        looking("airborne", 50, &["--pitch", "-0.2", "--hold", "jump"]),
        looking("walking", 50, &["--pitch", "-0.22", "--hold", "forward", "--pace", "0.3"]),
        looking("running", 50, &["--pitch", "-0.2", "--hold", "forward,turn-left"]),
        looking("digging", 60, &["--break-every", "7"]),
        looking("placing", 60, &["--place-every", "7", "--break-every", "10"]),
    ],
    words: Words::None,
    expected: None,
    check: Check::Eyes,
};

/// The UI screens of a join the server's content declines, held for `[frames]` frames each: the UI's
/// frame cost on the display's refresh.
pub const UI_SCREEN: VisitRun = VisitRun {
    server_set: "skewed",
    client_set: "base",
    clicks: "trust,quit",
    capture: Capture::None,
    visits: WHOLE_VISIT,
    words: Words::Frames,
    expected: Some(Sessions { started: 1, clean: 0, declined: 1, lost: 0 }),
    check: Check::UiScreen,
};

/// One window shot of the base content's visit, `shot [png]`.
pub const SHOT: VisitRun = VisitRun {
    server_set: "base",
    client_set: "base",
    clicks: "trust",
    capture: Capture::Window,
    visits: WHOLE_VISIT,
    words: Words::Png,
    expected: None,
    check: Check::Shot,
};

/// Where `shot` writes its window when its words name no file: in the checkout's own out folder,
/// beside its stamp, where bundle-run.sh's shot goes too. The build root is the host's, and another
/// checkout's shot would replace it there.
const DEFAULT_SHOT: &str = "shots/visit.png";

/// The file a run that shoots its window writes it to.
fn shot_png(def: &VisitRun, asked: &Asked, layout: &Layout) -> Option<PathBuf> {
    (def.capture == Capture::Window).then(|| asked.png.clone().unwrap_or_else(|| layout.out.join(DEFAULT_SHOT)))
}

/// What a run's words ask for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    pub frames: Option<u64>,
    pub png: Option<PathBuf>,
}

/// What the words after the run's name ask, refused with exit 2 and the run's usage when they do not
/// read as its `Words`.
pub fn resolve(name: &str, def: &VisitRun, words: &[&str]) -> Result<Asked, Exit> {
    let usage = || Exit { status: 2, said: Some(format!("usage: harness run {name}{}", def.words.usage())) };
    match (def.words, words) {
        (Words::None | Words::Png, []) => Ok(Asked::default()),
        (Words::Frames, []) => Ok(Asked { frames: Some(STANDING_TICKS), png: None }),
        (Words::Frames, [word]) if is_count(word) => match word.parse::<u64>() {
            Ok(frames) if frames > 0 => Ok(Asked { frames: Some(frames), png: None }),
            _ => Err(usage()),
        },
        (Words::Png, [png]) if !png.is_empty() => Ok(Asked { frames: None, png: Some(PathBuf::from(png)) }),
        _ => Err(usage()),
    }
}

/// The guards of a visit of content's own length or of `visit.ticks`: the client waits twice on the
/// server (to join and to leave) and stays as the frames runner's visit does with no seat to join.
pub fn visit_guards_of(visit: &Visit, client: ClientTiming, server: ServerTiming, view: ViewTiming) -> ProcessGuards {
    let stay = view.visit_stay(visit.ticks.unwrap_or(client.visit_ticks), server.tick_hz);
    let waits = visit_waits(false);
    ProcessGuards {
        client: client_guard(waits, client.visit_timeout, stay),
        server: server_guard(&[visit_span(waits, client.visit_timeout, stay)], server.idle_timeout),
    }
}

/// The logs of one visit: a run of one visit names them for the run, a run of several for each visit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisitLogs {
    pub visit: Option<&'static str>,
    pub client: PathBuf,
    pub server: PathBuf,
}

impl VisitLogs {
    fn of(run_dir: &Path, name: &str, visit: &Visit) -> Self {
        let (client, server) = match visit.name {
            Some(visit) => (format!("{name}-{visit}.log"), format!("{name}-{visit}-server.log")),
            None => (format!("{name}-client.log"), format!("{name}-server.log")),
        };
        Self { visit: visit.name, client: run_dir.join(client), server: run_dir.join(server) }
    }
}

/// What the preflight settled for the body: the content sets, each visit's guards and the file the
/// window is shot to.
struct Ready {
    server_content: PathBuf,
    client_content: PathBuf,
    guards: Vec<ProcessGuards>,
    png: Option<PathBuf>,
}

fn preflight(entry: runs::Run, def: &VisitRun, asked: &Asked, layout: &Layout) -> Result<Ready, Exit> {
    let name = entry.name;
    let (display, software) = runs::env_display();
    refuse_without_display(name, entry.drawn, &display, software)?;
    let server_content = layout.content_dir(def.server_set).map_err(Exit::fail)?;
    let client_content = layout.content_dir(def.client_set).map_err(Exit::fail)?;
    let client = ClientTiming::read(&client_content).map_err(Exit::fail)?;
    let server = ServerTiming::read(&server_content).map_err(Exit::fail)?;
    let guards = if let Some(frames) = asked.frames {
        vec![held_screen_guards(def.clicks, frames, client, server); def.visits.len()]
    } else {
        let view = ViewTiming::read(&client_content).map_err(Exit::fail)?;
        def.visits.iter().map(|visit| visit_guards_of(visit, client, server, view)).collect()
    };
    require_unpacked_assets(name, layout)?;
    let png = shot_png(def, asked, layout);
    if let Some(parent) = png.as_deref().and_then(Path::parent) {
        fs::create_dir_all(parent)?;
    }
    Ok(Ready { server_content, client_content, guards, png })
}

/// Where a run's visits write what they shoot.
struct Written<'a> {
    name: &'a str,
    run_dir: &'a Path,
    png: Option<&'a Path>,
}

/// The windowed client's arguments for `visit`.
fn client_args(
    def: &VisitRun,
    visit: &Visit,
    frames: Option<u64>,
    shots: &Written<'_>,
    address: &str,
    measures: bool,
) -> Vec<String> {
    let path = |path: &Path| path.to_string_lossy().into_owned();
    let mut args = vec!["--ui-clicks".to_owned(), def.clicks.to_owned()];
    match def.capture {
        Capture::None => {}
        Capture::Window => {
            args.extend(["--shot".to_owned(), shots.png.map(path).expect("a window shot has its file")]);
        }
        Capture::Eyes => {
            let visit = visit.name.unwrap_or(shots.name);
            let window = shots.run_dir.join(format!("{}-{visit}-window.png", shots.name));
            let eyes = shots.run_dir.join(shots.name).join(format!("{visit}.png"));
            args.extend(["--shot".to_owned(), path(&window), "--eyes".to_owned(), path(&eyes)]);
        }
    }
    if measures {
        args.push("--shade-async".to_owned());
    }
    if let Some(frames) = frames {
        args.extend(["--ui-hold".to_owned(), frames.to_string()]);
    }
    if let Some(ticks) = visit.ticks {
        args.extend(["--ticks".to_owned(), ticks.to_string()]);
    }
    args.extend(visit.args.iter().map(|&arg| arg.to_owned()));
    args.push(address.to_owned());
    args
}

/// What a body does of one run: its definition, the preflight's settlings, what it was asked and
/// where it writes.
struct Body<'a> {
    layout: &'a Layout,
    def: &'a VisitRun,
    asked: &'a Asked,
    ready: &'a Ready,
    logs: &'a [VisitLogs],
    shots: Written<'a>,
    measures: bool,
    failure: &'a Failure,
}

impl Body<'_> {
    /// Runs the visits in order and stops at the first that fails or at a signal. The shot's render
    /// path is the first visit's.
    fn run(&self) -> Shot {
        let mut shot = Shot { status: 0, render_path: String::new() };
        if self.def.capture == Capture::Eyes
            && let Err(err) = self.make_eyes_folder()
        {
            report_err(err.into(), &mut shot.status, self.failure);
            return shot;
        }
        let mut first_render_path = None;
        for (index, visit) in self.def.visits.iter().enumerate() {
            if sys::caught_signal().is_some() || shot.status != 0 {
                break;
            }
            self.visit(index, visit, &mut shot);
            first_render_path.get_or_insert_with(|| shot.render_path.clone());
        }
        shot.render_path = first_render_path.unwrap_or_default();
        shot
    }

    /// The folder the eyes' files are written to, emptied of an earlier run's.
    fn make_eyes_folder(&self) -> io::Result<()> {
        let folder = self.shots.run_dir.join(self.shots.name);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder)
    }

    /// One visit: its server, the client that joins it, and the server's end.
    fn visit(&self, index: usize, visit: &Visit, shot: &mut Shot) {
        let (logs, guards) = (&self.logs[index], self.ready.guards[index]);
        let server = match Server::start(
            self.layout,
            &ServerOptions {
                variant: Variant::Linux,
                log: &logs.server,
                content: &self.ready.server_content,
                sessions: 1,
                listen: "127.0.0.1:0",
                data: DataDir::Temporary,
                guard: guards.server,
                extra_args: &[],
            },
        ) {
            Ok(server) => server,
            Err(err) => return report_err(err, &mut shot.status, self.failure),
        };

        let args = client_args(self.def, visit, self.asked.frames, &self.shots, server.address(), self.measures);
        let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
        match WindowClient::start(
            self.layout,
            &WindowOptions {
                log: &logs.client,
                content: &self.ready.client_content,
                assets: Assets::Default,
                display: DisplayTarget::from_env(),
                player: PlayerFolder::Fresh,
                args: &arg_refs,
                sync: Sync::Synced,
            },
        ) {
            Ok(client) => finish_client(client, guards.client, "", shot, self.failure),
            Err(err) => report_err(err, &mut shot.status, self.failure),
        }
        if shot.status != 0 && shot.status != 124 && sys::caught_signal().is_none() {
            let log = fs::read_to_string(&logs.client).unwrap_or_default();
            self.failure.say(format!("the client failed with status {}:\n{}", shot.status, log.trim_end()));
        }

        if shot.status == 0 && sys::caught_signal().is_none() {
            if let Err(err) = server.end(self.def.expected) {
                report_err(err, &mut shot.status, self.failure);
            }
        } else {
            server.stop();
        }
    }
}

/// The lines of a screen run's client log that its run reports, in the order the log has them.
fn is_ui_screen_line(line: &str) -> bool {
    ["display: ", "memory ui frozen:", "timing frame [", "timing ui [", "timing ui-script ["]
        .iter()
        .any(|prefix| line.starts_with(prefix))
}

/// The UI screen run's own gates, on its client's log: the join was declined, the client quit from
/// that screen and reported the UI's memory and timings.
pub fn check_ui_screen(text: &str) -> Result<(), String> {
    if !text.lines().any(|line| line.starts_with("declined: ")) {
        return Err("the client's join was not declined".into());
    }
    if !text.lines().any(|line| line == "ui: the player quit") {
        return Err("the client did not quit from the screen".into());
    }
    let report = ClientReport::read(text)?;
    if !report.frozen_memory.contains_key("ui") {
        return Err("the client did not report 'memory ui frozen:'".into());
    }
    for timing in ["frame", "ui", "ui-script"] {
        if !report.timings.contains_key(timing) {
            return Err(format!("the client did not report 'timing {timing} ['"));
        }
    }
    Ok(())
}

/// The first-person run's own gate, on each visit's client log: it shot from its eyes while its
/// session held, and the picture holds terrain and the doll. A visit's failure is told with its name and its log.
pub fn check_first_person(visits: &[(&str, &str)]) -> Result<(), String> {
    for &(visit, text) in visits {
        ClientReport::read(text)
            .and_then(|report| frames::check_held(&report, true, Pictured::Actors, &[]))
            .map_err(|why| format!("{visit}: {why}\n{}", text.trim_end()))?;
    }
    Ok(())
}

/// The window shot of a run that shoots it: its file was written.
fn check_shot(png: &Path) -> Result<(), String> {
    match fs::metadata(png) {
        Ok(meta) if meta.is_file() && meta.len() > 0 => Ok(()),
        _ => Err(format!("the client wrote no shot to {}", png.display())),
    }
}

/// What the judge reads of one run.
pub struct Judging<'a> {
    pub entry: runs::Run,
    pub def: &'a VisitRun,
    pub stamp: &'a Path,
    pub logs: &'a [VisitLogs],
    pub png: Option<&'a Path>,
    pub display: &'a str,
    pub software: bool,
    pub lock: &'a str,
    pub others: &'a dyn Fn() -> Result<f64, Exit>,
}

fn client_texts(logs: &[VisitLogs]) -> Vec<(&'static str, String)> {
    logs.iter()
        .map(|log| (log.visit.unwrap_or_default(), fs::read_to_string(&log.client).unwrap_or_default()))
        .collect()
}

/// Prints what the run reports of a visit that went through, under its stamp.
fn write_reported(judging: &Judging<'_>, out: &mut dyn Write) -> io::Result<()> {
    let texts = client_texts(judging.logs);
    match judging.def.check {
        Check::UiScreen => {
            for line in texts.iter().flat_map(|(_, text)| text.lines()).filter(|line| is_ui_screen_line(line)) {
                writeln!(out, "{line}")?;
            }
        }
        Check::Eyes => {
            for (visit, text) in &texts {
                for line in text.lines().filter(|line| line.starts_with("shot: eyes")) {
                    writeln!(out, "{visit}: {line}")?;
                }
            }
            let name = judging.entry.name;
            if let Some(run_dir) = judging.logs.first().and_then(|log| log.client.parent()) {
                writeln!(out, "{name}: shots in {}", run_dir.join(name).display())?;
            }
        }
        Check::Shot => {}
    }
    Ok(())
}

/// The judge: the stamp, what the run reports, the verdict, then how the body failed or the gates of
/// the run on its logs. A run the machine spoiled is void, and tells nothing of how it failed.
pub fn judge_with(
    judging: &Judging<'_>,
    shot: &Shot,
    failure: &Failure,
    told: &mut dyn Write,
    out: &mut dyn Write,
) -> Done {
    out.write_all(fs::read_to_string(judging.stamp)?.as_bytes())?;
    if shot.status == 0 {
        write_reported(judging, out)?;
    }
    verdict::run_verdict_for(
        judging.entry,
        judging.stamp,
        "",
        &shot.render_path,
        judging.display,
        judging.software,
        judging.lock,
        judging.others,
        out,
    )?;
    failure.tell_to(told);
    if shot.status != 0 {
        return Err(Exit::status(shot.status));
    }

    let texts = client_texts(judging.logs);
    match judging.def.check {
        Check::UiScreen => {
            let text = &texts[0].1;
            check_ui_screen(text).map_err(|why| frames::frames_fail(&why, text))
        }
        Check::Eyes => {
            let visits: Vec<(&str, &str)> = texts.iter().map(|(visit, text)| (*visit, text.as_str())).collect();
            check_first_person(&visits).map_err(Exit::fail)
        }
        Check::Shot => {
            let png = judging.png.expect("a window shot has its file");
            check_shot(png).map_err(Exit::fail)?;
            writeln!(out, "shot: {}", png.display())?;
            Ok(())
        }
    }
}

/// Runs `entry` on what its `words` ask for, refusing words its definition does not take before
/// anything is made.
pub fn run(entry: runs::Run, def: &VisitRun, words: &[&str], out: &mut dyn Write) -> Done {
    let asked = resolve(entry.name, def, words)?;
    Supervisor::run(|| run_supervised(entry, def, &asked, out))
}

fn run_supervised(entry: runs::Run, def: &VisitRun, asked: &Asked, out: &mut dyn Write) -> Done {
    let root = crate::root()?;
    let layout = Layout::from_env().map_err(Exit::fail)?;
    let name = entry.name;
    let stamp = layout.run_dir.join(format!("{name}.stamp"));
    let logs: Vec<VisitLogs> = def.visits.iter().map(|visit| VisitLogs::of(&layout.run_dir, name, visit)).collect();
    let client_id = layout.client_identity(Variant::Linux);
    let server_id = layout.server_identity(Variant::Linux);
    let identity_files = [client_id.as_path(), server_id.as_path()];
    // The preflight refuses a set that is not there, before the stamp that reads it is begun.
    let content = layout.content_root().join(def.server_set);
    let stamped = StampedRun {
        content: &content,
        name,
        root: &root,
        run_dir: &layout.run_dir,
        stamp: &stamp,
        profile: "release",
        identity_files: &identity_files,
        client_log: &logs[0].client,
    };
    let failure = Failure::new();

    let judge = |shot: &Shot, out: &mut dyn Write| -> Done {
        let (display, software) = runs::env_display();
        let lock = std::env::var("MORK_MEASURE_LOCK").unwrap_or_default();
        let png = shot_png(def, asked, &layout);
        let judging = Judging {
            entry,
            def,
            stamp: &stamp,
            logs: &logs,
            png: png.as_deref(),
            display: &display,
            software,
            lock: &lock,
            others: &|| verdict::setting("TEST_OTHERS_PERCENT"),
        };
        judge_with(&judging, shot, &failure, &mut io::stderr(), out)
    };

    gate::run_stamped(
        &stamped,
        || preflight(entry, def, asked, &layout),
        |ready| {
            let shots = Written { name, run_dir: &layout.run_dir, png: ready.png.as_deref() };
            Body {
                layout: &layout,
                def,
                asked,
                ready: &ready,
                logs: &logs,
                shots,
                measures: entry.measures,
                failure: &failure,
            }
            .run()
        },
        judge,
        out,
    )
    // A stamp that cannot be ended returns before the judge: what the body kept is still told, unless
    // the run is void.
    .inspect_err(|exit| failure.tell_unless_void(exit))
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;
    use std::path::PathBuf;
    use std::time::Duration;

    use super::*;
    use crate::run::common::{Cause, Failure};
    use crate::run::frame_run::{self, FrameRun, Length, Shots};
    use crate::run::gate::Shot;
    use crate::run::guards::{ClientTiming, ServerTiming};
    use crate::runs::{self, How};
    use crate::scratch::Scratch;
    use crate::server::Sessions;
    use crate::stamp::tests::{begun, work};
    use crate::window::ViewTiming;
    use crate::{Exit, verdict};

    fn table_entry(name: &str) -> (runs::Run, &'static VisitRun) {
        let entry = *runs::find(name).unwrap_or_else(|| panic!("missing table entry {name}"));
        let How::Visits(def) = entry.how else { panic!("{name} must be How::Visits") };
        (entry, def)
    }

    #[test]
    fn the_visit_run_definitions_match_their_specification() {
        let (entry, first_person) = table_entry("first-person");
        assert!(!entry.measures && entry.drawn && !entry.recorded, "first-person is drawn evidence");
        assert_eq!((first_person.server_set, first_person.client_set), ("first-person", "first-person"));
        assert_eq!(first_person.clicks, "trust");
        assert_eq!(first_person.capture, Capture::Eyes);
        assert_eq!((first_person.words, first_person.check, first_person.expected), (Words::None, Check::Eyes, None));
        let visits: Vec<_> = first_person
            .visits
            .iter()
            .map(|visit| {
                (visit.name.expect("a named visit"), visit.ticks.expect("a visit of ticks"), visit.args.join(" "))
            })
            .collect();
        let spelled = [
            ("ahead", 60, "--pitch 0"),
            ("down", 60, "--pitch -0.2"),
            ("steepest", 60, "--pitch -0.24"),
            ("airborne", 50, "--pitch -0.2 --hold jump"),
            ("walking", 50, "--pitch -0.22 --hold forward --pace 0.3"),
            ("running", 50, "--pitch -0.2 --hold forward,turn-left"),
            ("digging", 60, "--break-every 7"),
            ("placing", 60, "--place-every 7 --break-every 10"),
        ];
        let spelled: Vec<_> = spelled.iter().map(|&(name, ticks, args)| (name, ticks, args.to_owned())).collect();
        assert_eq!(visits, spelled);

        let (entry, ui_screen) = table_entry("ui-screen");
        assert!(entry.measures && entry.drawn && !entry.recorded, "ui-screen is a drawn measurement");
        assert_eq!((ui_screen.server_set, ui_screen.client_set, ui_screen.clicks), ("skewed", "base", "trust,quit"));
        assert_eq!(ui_screen.capture, Capture::None);
        assert_eq!((ui_screen.words, ui_screen.check), (Words::Frames, Check::UiScreen));
        assert_eq!(ui_screen.expected, Some(Sessions { started: 1, clean: 0, declined: 1, lost: 0 }));
        assert_eq!(ui_screen.visits, &[Visit { name: None, ticks: None, args: &[] }]);

        let (entry, shot) = table_entry("shot");
        assert!(entry.measures && entry.drawn && !entry.recorded, "shot is a drawn measurement");
        assert_eq!((shot.server_set, shot.client_set, shot.clicks), ("base", "base", "trust"));
        assert_eq!(shot.capture, Capture::Window);
        assert_eq!((shot.words, shot.check, shot.expected), (Words::Png, Check::Shot, None));
        assert_eq!(shot.visits, &[Visit { name: None, ticks: None, args: &[] }]);

        // Measured visit runs pass --shade-async so picture capture never forces main-thread shading;
        // unmeasured picture runs omit it.
        let png = PathBuf::from("/run/shot.png");
        let run_dir = PathBuf::from("/run");
        for name in ["shot", "ui-screen", "first-person"] {
            let (entry, def) = table_entry(name);
            let shots = Written { name, run_dir: &run_dir, png: (def.capture == Capture::Window).then_some(&png) };
            let args = client_args(def, &def.visits[0], None, &shots, "127.0.0.1:7777", entry.measures);
            assert_eq!(
                args.iter().any(|arg| arg == "--shade-async"),
                entry.measures,
                "{name} passes --shade-async iff it measures"
            );
        }
    }

    #[test]
    fn visit_run_words_resolve_or_refuse() {
        let resolved = |name: &str, words: &[&str]| resolve(name, table_entry(name).1, words);
        let asked = |frames, png: Option<&str>| Asked { frames, png: png.map(PathBuf::from) };
        assert_eq!(resolved("ui-screen", &[]).unwrap(), asked(Some(600), None));
        assert_eq!(resolved("ui-screen", &["10"]).unwrap(), asked(Some(10), None));
        assert_eq!(resolved("shot", &[]).unwrap(), asked(None, None));
        assert_eq!(resolved("shot", &["/tmp/a.png"]).unwrap(), asked(None, Some("/tmp/a.png")));
        assert_eq!(resolved("first-person", &[]).unwrap(), asked(None, None));

        for (name, words) in [
            ("ui-screen", &["ten"][..]),
            ("ui-screen", &["0"]),
            ("ui-screen", &[""]),
            ("ui-screen", &["-1"]),
            ("ui-screen", &["10", "20"]),
            ("shot", &[""]),
            ("shot", &["a.png", "b.png"]),
            ("first-person", &["x"]),
        ] {
            let said = resolved(name, words).unwrap_err();
            assert_eq!(said.status, 2, "{name} {words:?} must be refused with usage");
            assert!(said.said.unwrap().starts_with(&format!("usage: harness run {name}")), "{name} {words:?}");
        }
    }

    #[test]
    fn a_first_person_visit_is_guarded_as_the_frames_runner_guards_an_eyes_visit() {
        let client = ClientTiming { visit_ticks: 20, visit_timeout: Duration::from_secs(30) };
        let server = ServerTiming { tick_hz: 30, idle_timeout: Duration::from_secs(10) };
        let view = ViewTiming {
            camera_path: Duration::from_millis(13_500),
            measure_span: Some(Duration::from_secs(5)),
            viewpoints: 4,
            check_settle_frames: 120,
        };
        // The frames runner's eyes visit with no seat: the visit alone.
        let eyes = FrameRun { seats: &[], shots: Shots::Eyes, ..frame_run::FRAME_EYES };
        for def in ["first-person", "shot"] {
            for visit in table_entry(def).1.visits {
                let ticks = visit.ticks.unwrap_or(client.visit_ticks);
                let framed = frame_run::compute_guards(&eyes, Length::Ticks(ticks), client, server, view);
                let ours = visit_guards_of(visit, client, server, view);
                assert_eq!((ours.client, ours.server), (framed.client, framed.server), "{def} {:?}", visit.name);
            }
        }
    }

    fn timing_line(name: &str) -> String {
        format!("timing {name} [wall]: p50 100..200 p95 200..300 p99 300..400 max 500 mean 150 us, 100 counted\n")
    }

    fn ui_screen_log() -> String {
        let mut text = String::from("display: x11, compositor off, window manager none, window 1280x720\n");
        text.push_str("declined: the server's content wants art your game lacks\nui: the player quit\n");
        text.push_str("memory ui frozen: block 1024 bytes, footprints 4096 bytes, resident 8192 bytes\n");
        for name in ["frame", "ui", "ui-script"] {
            text.push_str(&timing_line(name));
        }
        text
    }

    fn without(text: &str, prefix: &str) -> String {
        text.lines().filter(|line| !line.starts_with(prefix)).fold(String::new(), |mut kept, line| {
            let _ = writeln!(kept, "{line}");
            kept
        })
    }

    #[test]
    fn the_ui_screen_check_wants_its_declined_join_its_quit_and_its_reported_lines() {
        let whole = ui_screen_log();
        check_ui_screen(&whole).expect("a whole log passes");
        check_ui_screen(&without(&whole, "display: ")).expect("the display line is optional here");

        for (gone, named) in [
            ("declined: ", "declined"),
            ("ui: the player quit", "quit"),
            ("memory ui frozen:", "memory ui frozen:"),
            ("timing frame [", "timing frame ["),
            ("timing ui [", "timing ui ["),
            ("timing ui-script [", "timing ui-script ["),
        ] {
            let why = check_ui_screen(&without(&whole, gone)).expect_err(gone);
            assert!(why.contains(named), "a log without '{gone}' is failed naming '{named}': {why}");
        }

        let unread = whole.replace("timing ui [wall]: p50 100..200", "timing ui [wall]: p50 soon");
        let why = check_ui_screen(&unread).expect_err("a known line that does not read");
        assert!(why.contains("timing ui [wall]"), "the strict reader names the line: {why}");
    }

    fn eyes_log(session: &str) -> String {
        format!(
            "shot: eyes, 10 runs of 64 quads drawn, 1 actors submitted, 0 builds asked, the last 100 ms before, session {session}\n"
        )
    }

    #[test]
    fn the_first_person_check_names_the_visit_that_shot_no_held_eyes() {
        let (held, ended) = (eyes_log("held"), eyes_log("ended"));
        let (held, ended) = (held.as_str(), ended.as_str());
        check_first_person(&[("ahead", held), ("down", held)]).expect("every visit shot while its session held");

        let why = check_first_person(&[("ahead", held), ("down", ended), ("steepest", held)]).unwrap_err();
        assert!(why.contains("down") && !why.contains("steepest"), "the visit that did not is named: {why}");
        let why = check_first_person(&[("ahead", held), ("down", "")]).unwrap_err();
        assert!(why.contains("down"), "a visit with no eyes shot is named: {why}");
        let why = check_first_person(&[("ahead", "shot: eyes, soon\n")]).unwrap_err();
        assert!(why.contains("shot: eyes, soon"), "a line that does not read is failed by the strict reader: {why}");
    }

    /// The judge's inputs for a run in `dir`: its stamp ended on `status`, its client log `client_text`.
    struct Judged {
        /// Holds the run's folder, where the stamp and the logs are.
        _dir: Scratch,
        stamp: PathBuf,
        logs: Vec<VisitLogs>,
    }

    fn judged(name: &str, status: u8, client_text: &str) -> Judged {
        let dir = work(name);
        let client = dir.join("ui-screen-client.log");
        // The client named its GPU, as a client that drew does, so its stamp can be ended.
        std::fs::write(&client, format!("gpu vendor Mesa | renderer llvmpipe | version 4.5\n{client_text}")).unwrap();
        let stamp = begun(&dir, "ui-screen.stamp", &[]);
        verdict::stamp_end(&stamp, std::process::id(), status, Some((&client, "window on X display :0"))).unwrap();
        let logs = vec![VisitLogs { visit: None, client, server: dir.join("ui-screen-server.log") }];
        Judged { _dir: dir, stamp, logs }
    }

    fn judge_in(
        run: &Judged,
        display: &str,
        software: bool,
        others: f64,
        shot: &Shot,
        failure: &Failure,
    ) -> (crate::Done, String, String) {
        let (entry, def) = table_entry("ui-screen");
        let judging = Judging {
            entry,
            def,
            stamp: &run.stamp,
            logs: &run.logs,
            png: None,
            display,
            software,
            lock: "",
            others: &move || Ok(others),
        };
        let (mut told, mut out) = (Vec::new(), Vec::new());
        let done = judge_with(&judging, shot, failure, &mut told, &mut out);
        (done, String::from_utf8(told).unwrap(), String::from_utf8(out).unwrap())
    }

    fn failed_body() -> Failure {
        let failure = Failure::new();
        failure.say("server did not start (exited early); log:\ncannot bind".into());
        failure.set(Cause::Other);
        failure
    }

    #[test]
    fn a_failed_visit_body_is_told_after_the_verdict_and_never_checked() {
        let failed = Shot { status: 1, render_path: String::new() };

        // A run that counts: the verdict is said, the kept failure told and the body's status
        // returned, and a stale client log that would pass the check is not read as one.
        let stale = ui_screen_log();
        let run = judged("visit-judge-failed", 1, &stale);
        let (done, told, out) = judge_in(&run, "", true, 0.0, &failed, &failed_body());
        let exit = done.unwrap_err();
        assert_eq!((exit.status, exit.said), (1, None), "the body's status, its words already told");
        assert!(told.contains("server did not start") && told.contains("cannot bind"), "the kept failure: {told}");
        assert!(out.contains("commit "), "the stamp is printed: {out}");
        assert!(
            !out.contains("memory ui frozen") && !out.contains("display: ") && !out.contains("quit"),
            "no check line of a log the body did not write: {out}"
        );

        // A run the machine spoiled is void, and tells nothing of what failed in it.
        let run = judged("visit-judge-void", 1, &stale);
        let (done, told, out) = judge_in(&run, ":0", false, -1.0, &failed, &failed_body());
        assert_eq!(done.unwrap_err().status, verdict::VOID);
        assert_eq!(told, "", "a void run tells nothing of its failure");
        assert!(out.contains("ui-screen is void, neither pass nor fail"), "the verdict is said: {out}");

        // A body that succeeded is checked, its lines printed under the stamp.
        let run = judged("visit-judge-passed", 0, &ui_screen_log());
        let passed = Shot { status: 0, render_path: String::new() };
        let (done, told, out) = judge_in(&run, "", true, 0.0, &passed, &Failure::new());
        done.expect("a whole log passes");
        assert_eq!(told, "");
        assert!(out.contains("memory ui frozen:") && out.contains("timing ui-script ["), "the reported lines: {out}");
        assert!(out.contains("display: x11"), "the display line is printed: {out}");

        // Its check is failed after the verdict, with the log.
        let run = judged("visit-judge-unchecked", 0, &without(&ui_screen_log(), "ui: the player quit"));
        let (done, _, _) = judge_in(&run, "", true, 0.0, &passed, &Failure::new());
        let exit: Exit = done.unwrap_err();
        assert_eq!(exit.status, 1);
        assert!(exit.said.unwrap().contains("the client did not quit from the screen"));
    }
}
