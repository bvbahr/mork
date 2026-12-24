//! `look-models`: what the look study's low-poly models cost the GPU (task/look-study, never merged). One
//! client a session walks its camera through the samples of a tour (`client/src/look_tour.h`): each view
//! without the look, with the look and no figures, and with them. The models cost the last less the second.

use std::fmt::Write as _;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::frames::Sync;
use crate::layout::{Layout, Variant};
use crate::process::Supervisor;
use crate::run::common::{Failure, finish_client, refuse_without_display, report_err, require_unpacked_assets};
use crate::run::gate::{self, Shot, StampedRun};
use crate::server::{DataDir, Server, ServerOptions};
use crate::window::{Assets, DisplayTarget, PlayerFolder, WindowClient, WindowOptions};
use crate::{Done, Exit, runs, sys, verdict};

/// The look as chosen (client/look/play.sh), unless `MORK_LOOK` names other parts.
const PARTS: &str = "facets,tufts,torch-facing,shadow,sky,haze,bloom,tone,warm-worn,actor,trees";
/// Frames timed and warmed a sample, unless `MORK_LOOK_TOUR_FRAMES` says `<timed> <warm>`.
const FRAMES: (u32, u32) = (240, 30);
/// The reference machine's GPU budget for the whole frame, p99 (D-CBCY4M2MH23FPM7A).
const FRAME_BUDGET_MS: f64 = 14.0;
const CLIENT_GUARD: Duration = Duration::from_mins(15);
/// A server outlives its client by its idle timeout.
const SERVER_GUARD: Duration = Duration::from_mins(16);
/// The server and the client make the world's clearing the models stand on.
const CLEARING: (&str, &str) = ("MORK_LOOK_GENTLE", "yard");

/// The clearing's middle in the world, metres, and the yaw its scenes are written about
/// (client/look/yard.mjs).
const MIDDLE: (f64, f64) = (55.0, 165.0);
const YAW_DEGREES: f64 = -40.0;
/// Metres: a standing eye over the clearing's ground, and what it looks at.
const EYE_Y: f64 = -6.8;
const TARGET_Y: f64 = -7.4;

/// Where the camera stands: metres toward the viewer from the clearing's middle, looking at the middle of
/// what stands `centre` metres toward them.
#[derive(Clone, Copy)]
struct Camera {
    name: &'static str,
    ahead: f64,
    centre: f64,
}

/// A few steps in front of the models, and all of them at some 30 m: of the scenes about the clearing's
/// middle, and of those that stand 14 m toward the viewer.
const YARD: [Camera; 2] =
    [Camera { name: "near", ahead: 11.0, centre: 0.0 }, Camera { name: "far", ahead: 30.0, centre: 0.0 }];
const ITEMS: [Camera; 2] =
    [Camera { name: "near", ahead: 19.0, centre: 14.0 }, Camera { name: "far", ahead: 37.5, centre: 14.0 }];

/// A scene, `client/look/scenes/<name>.bin`, and where it is seen from.
struct Scene {
    name: &'static str,
    cameras: &'static [Camera; 2],
}

const DAY: &[Scene] = &[
    Scene { name: "place", cameras: &YARD },
    Scene { name: "rural", cameras: &YARD },
    Scene { name: "utility", cameras: &YARD },
    Scene { name: "military", cameras: &YARD },
    Scene { name: "cars", cameras: &ITEMS },
    Scene { name: "gear", cameras: &ITEMS },
    Scene { name: "arms", cameras: &ITEMS },
];
const NIGHT: &[Scene] = &[Scene { name: "rural-night", cameras: &YARD }];

/// What a sample draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drawn {
    /// The plain client's view, with no look and no figures.
    Plain,
    /// The look with the scene's figures left out.
    Bare,
    Full,
}

struct Sample {
    drawn: Drawn,
    scene: &'static str,
    camera: Camera,
    torch: bool,
    night: bool,
}

impl Sample {
    /// The view it is of, as the table names it.
    fn view(&self) -> String {
        format!("{}-{}{}", self.scene, self.camera.name, if self.torch { "-torch" } else { "" })
    }

    fn label(&self) -> String {
        match self.drawn {
            // Shared by every scene seen from the camera.
            Drawn::Plain => {
                let cameras = if self.camera.centre == 0.0 { "yard" } else { "items" };
                let night = if self.night { "-night" } else { "" };
                format!("plain-{cameras}{night}-{}{}", self.camera.name, if self.torch { "-torch" } else { "" })
            }
            Drawn::Bare => format!("bare-{}", self.view()),
            Drawn::Full => format!("full-{}", self.view()),
        }
    }

    /// The tour's line (`client/src/look_tour.h`).
    fn line(&self, figures: &Path) -> String {
        let (s, c) = YAW_DEGREES.to_radians().sin_cos();
        let at = |ahead: f64| (MIDDLE.0 + s * ahead, MIDDLE.1 + c * ahead);
        let (eye, target) = (at(self.camera.ahead), at(self.camera.centre));
        let figures = match self.drawn {
            Drawn::Plain => "-".to_owned(),
            _ => figures.display().to_string(),
        };
        format!(
            "sample {} {figures} {} {} {:.3} {EYE_Y} {:.3} {:.3} {TARGET_Y} {:.3}",
            self.label(),
            u8::from(self.drawn == Drawn::Full),
            u8::from(self.torch),
            eye.0,
            eye.1,
            target.0,
            target.1
        )
    }
}

/// One server and one client: a content set, with the look or without it.
struct Session {
    name: &'static str,
    set: &'static str,
    look: bool,
    samples: Vec<Sample>,
}

fn sessions() -> Vec<Session> {
    let mut all = Vec::new();
    for (names, set, scenes, night, torches) in [
        (["day-plain", "day-look"], "look-day", DAY, false, &[false][..]),
        (["night-plain", "night-look"], "look-tour-night", NIGHT, true, &[false, true][..]),
    ] {
        let mut plain: Vec<Sample> = Vec::new();
        let mut look = Vec::new();
        for scene in scenes {
            for &camera in scene.cameras {
                for &torch in torches {
                    let sample = |drawn| Sample { drawn, scene: scene.name, camera, torch, night };
                    if !plain.iter().any(|seen| seen.label() == sample(Drawn::Plain).label()) {
                        plain.push(sample(Drawn::Plain));
                    }
                    // Back to back, so that the two see one state of the machine.
                    look.extend([sample(Drawn::Bare), sample(Drawn::Full)]);
                }
            }
        }
        all.push(Session { name: names[0], set, look: false, samples: plain });
        all.push(Session { name: names[1], set, look: true, samples: look });
    }
    all
}

/// The figures a scene's file places: the draws it is to make (`client/src/look.c`, `load_figures`).
// The file holds the count as a float, a small whole number.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn placed(figures: &Path) -> Result<u32, String> {
    let mut head = [0u8; 16];
    fs::File::open(figures)
        .and_then(|mut file| file.read_exact(&mut head))
        .map_err(|error| format!("look-models: cannot read {}: {error}", figures.display()))?;
    let placed = f32::from_le_bytes([head[12], head[13], head[14], head[15]]);
    if placed >= 1.0 { Ok(placed as u32) } else { Err(format!("look-models: {} places nothing", figures.display())) }
}

/// A sample's line of the client's log: mean and p99 in µs.
#[derive(Debug, PartialEq)]
struct Taken {
    frames: u32,
    frame: (f64, f64),
    terrain: (f64, f64),
    figures: (f64, f64),
    draws: u32,
    triangles: u64,
    vertices: u64,
    meshed: (u32, u32),
    held: bool,
}

fn taken(log: &str, label: &str) -> Option<Taken> {
    let prefix = format!("look-tour: {label} ");
    let words: Vec<&str> = log.lines().find_map(|line| line.strip_prefix(&prefix))?.split_whitespace().collect();
    let [
        "frames",
        frames,
        "frame",
        frame_mean,
        frame_p99,
        "terrain",
        terrain_mean,
        terrain_p99,
        "figures",
        figures_mean,
        figures_p99,
        "drawn",
        draws,
        triangles,
        vertices,
        "chunks",
        meshed,
        chunks,
        "session",
        session,
    ] = words.as_slice()
    else {
        return None;
    };
    let pair = |mean: &str, p99: &str| Some((mean.parse().ok()?, p99.parse().ok()?));
    Some(Taken {
        frames: frames.parse().ok()?,
        frame: pair(frame_mean, frame_p99)?,
        terrain: pair(terrain_mean, terrain_p99)?,
        figures: pair(figures_mean, figures_p99)?,
        draws: draws.parse().ok()?,
        triangles: triangles.parse().ok()?,
        vertices: vertices.parse().ok()?,
        meshed: (meshed.parse().ok()?, chunks.parse().ok()?),
        held: *session == "held",
    })
}

/// What a session's client must have said for its figures to be believed; `draws` are the draws of each
/// full sample's figures.
fn gates(session: &Session, log: &str, timed: u32, draws: &dyn Fn(&str) -> u32) -> Result<(), String> {
    let name = session.name;
    let settled = log.lines().any(|line| line == "look: facets settled");
    if session.look != settled {
        return Err(format!("{name}: the look was {} on", if settled { "" } else { "not" }));
    }
    for sample in &session.samples {
        let label = sample.label();
        let got = taken(log, &label).ok_or_else(|| format!("{name}: no whole line for {label}"))?;
        // The GPU timer may leave a frame untimed.
        if got.frames < timed - timed / 10 {
            return Err(format!("{label}: {} frames timed of {timed}", got.frames));
        }
        if !got.held {
            return Err(format!("{label}: the session had ended"));
        }
        if got.frame.0 <= 0.0 || got.terrain.0 <= 0.0 {
            return Err(format!("{label}: the GPU timer gave nothing"));
        }
        let expected = if sample.drawn == Drawn::Full { draws(sample.scene) } else { 0 };
        if got.draws != expected || (expected > 0) != (got.triangles > 0) {
            return Err(format!("{label}: {} figures drawn of {expected}, {} triangles", got.draws, got.triangles));
        }
    }
    let done = format!("look-tour: done {}", session.samples.len());
    if !log.lines().any(|line| line == done) {
        return Err(format!("{name}: the tour did not end ('{done}')"));
    }
    Ok(())
}

fn ms(us: (f64, f64)) -> String {
    format!("{:5.2} {:5.2}", us.0 / 1000.0, us.1 / 1000.0)
}

/// The table: each view's three samples, and the models' cost, the full less the bare.
fn table(sessions: &[Session], logs: &[String]) -> String {
    let mut text = String::from(
        "look-models: GPU ms, mean and p99; models = full less bare; figures = the span round their draws alone\n\
         view                     | frame plain | frame bare  | frame full  | terrain plain/bare/full               \
         | models       | figures     | draws triangles vertices | meshed\n",
    );
    let find = |label: &str| logs.iter().find_map(|log| taken(log, label));
    for session in sessions.iter().filter(|session| session.look) {
        for full in session.samples.iter().filter(|sample| sample.drawn == Drawn::Full) {
            let like = |drawn| Sample { drawn, ..*full }.label();
            let (Some(plain), Some(bare), Some(with)) =
                (find(&like(Drawn::Plain)), find(&like(Drawn::Bare)), find(&full.label()))
            else {
                continue;
            };
            let models = (with.frame.0 - bare.frame.0, with.frame.1 - bare.frame.1);
            let _ = writeln!(
                text,
                "{:24} | {} | {} | {} | {} / {} / {} | {} | {} | {:5} {:9} {:8} | {}/{}",
                full.view(),
                ms(plain.frame),
                ms(bare.frame),
                ms(with.frame),
                ms(plain.terrain),
                ms(bare.terrain),
                ms(with.terrain),
                ms(models),
                ms(with.figures),
                with.draws,
                with.triangles,
                with.vertices,
                with.meshed.0,
                with.meshed.1,
            );
            if full.scene == "place" {
                let _ = writeln!(
                    text,
                    "look-models: the place {}: whole frame p99 {:.2} ms of {FRAME_BUDGET_MS} with models, {:.2} \
                     without",
                    full.camera.name,
                    with.frame.1 / 1000.0,
                    bare.frame.1 / 1000.0
                );
            }
        }
    }
    text
}

struct Preflight {
    scenes: PathBuf,
    contents: Vec<PathBuf>,
    frames: (u32, u32),
    parts: String,
}

fn preflight(entry: runs::Run, root: &Path, layout: &Layout, sessions: &[Session]) -> Result<Preflight, Exit> {
    let (display, software) = runs::env_display();
    refuse_without_display(entry.name, entry.drawn, &display, software)?;
    let frames = match std::env::var("MORK_LOOK_TOUR_FRAMES") {
        Ok(said) => said
            .split_once(' ')
            .and_then(|(timed, warm)| Some((timed.parse().ok()?, warm.parse().ok()?)))
            .ok_or_else(|| Exit::fail(format!("look-models: MORK_LOOK_TOUR_FRAMES is '<timed> <warm>', not {said}")))?,
        Err(_) => FRAMES,
    };
    let scenes = root.join("client/look/scenes");
    for scene in DAY.iter().chain(NIGHT) {
        placed(&scenes.join(format!("{}.bin", scene.name))).map_err(Exit::fail)?;
    }
    let contents =
        sessions.iter().map(|session| layout.content_dir(session.set)).collect::<Result<_, _>>().map_err(Exit::fail)?;
    require_unpacked_assets(entry.name, layout)?;
    let parts = std::env::var("MORK_LOOK").unwrap_or_else(|_| PARTS.to_owned());
    Ok(Preflight { scenes, contents, frames, parts })
}

struct Paths {
    shots: PathBuf,
    logs: Vec<PathBuf>,
    client_log: PathBuf,
}

/// One server and one client through `session`'s samples.
fn run_session(
    layout: &Layout,
    session: &Session,
    content: &Path,
    ready: &Preflight,
    paths: &Paths,
    log: &Path,
    failure: &Failure,
) -> Shot {
    let mut shot = Shot { status: 0, render_path: String::new() };
    let tour = log.with_extension("tour");
    let mut lines = format!("frames {} {}\n", ready.frames.0, ready.frames.1);
    for sample in &session.samples {
        let _ = writeln!(lines, "{}", sample.line(&ready.scenes.join(format!("{}.bin", sample.scene))));
    }
    if let Err(err) = fs::write(&tour, lines) {
        report_err(err.into(), &mut shot.status, failure);
        return shot;
    }
    let server_log = log.with_extension("server.log");
    let server = match Server::start_with(
        layout,
        &ServerOptions {
            variant: Variant::Linux,
            log: &server_log,
            content,
            sessions: 1,
            listen: "127.0.0.1:0",
            data: DataDir::Temporary,
            guard: SERVER_GUARD,
            extra_args: &[],
        },
        &[CLEARING],
    ) {
        Ok(server) => server,
        Err(err) => {
            report_err(err, &mut shot.status, failure);
            return shot;
        }
    };
    let png = log.with_extension("png").to_string_lossy().into_owned();
    let (tour, shots) = (tour.to_string_lossy().into_owned(), paths.shots.to_string_lossy().into_owned());
    let env = [
        (CLEARING.0, Some(CLEARING.1)),
        ("MORK_LOOK", session.look.then_some(ready.parts.as_str())),
        ("MORK_LOOK_FIGURES", None),
        ("MORK_LOOK_FIELD", None),
        ("MORK_LOOK_LAB", None),
        ("MORK_LOOK_TOUR", Some(tour.as_str())),
        ("MORK_LOOK_TOUR_SHOTS", Some(shots.as_str())),
    ];
    let args = ["--ui-clicks", "trust", "--shot", png.as_str(), "--ticks", "30", server.address()];
    let options = WindowOptions {
        log,
        content,
        assets: Assets::Default,
        display: DisplayTarget::from_env(),
        player: PlayerFolder::Fresh,
        args: &args,
        sync: Sync::Synced,
    };
    match WindowClient::start_with(layout, &options, &env) {
        Ok(client) => finish_client(client, CLIENT_GUARD, "", &mut shot, failure),
        Err(err) => report_err(err, &mut shot.status, failure),
    }
    if shot.status == 0 && sys::caught_signal().is_none() {
        if let Err(err) = server.end(None) {
            report_err(err, &mut shot.status, failure);
        }
    } else {
        server.stop();
    }
    shot
}

fn run_body(layout: &Layout, sessions: &[Session], ready: &Preflight, paths: &Paths, failure: &Failure) -> Shot {
    let mut all = Shot { status: 0, render_path: String::new() };
    let _ = fs::remove_dir_all(&paths.shots);
    if let Err(err) = fs::create_dir_all(&paths.shots) {
        report_err(err.into(), &mut all.status, failure);
        return all;
    }
    for ((session, content), log) in sessions.iter().zip(&ready.contents).zip(&paths.logs) {
        if sys::caught_signal().is_some() || all.status != 0 {
            break;
        }
        let shot = run_session(layout, session, content, ready, paths, log, failure);
        all.status = shot.status;
        all.render_path = shot.render_path;
    }
    // The stamp names the GPU from the one log it is given.
    let joined: String = paths.logs.iter().filter_map(|log| fs::read_to_string(log).ok()).collect();
    if let Err(err) = fs::write(&paths.client_log, joined) {
        report_err(err.into(), &mut all.status, failure);
    }
    all
}

pub fn run(entry: runs::Run, out: &mut dyn Write) -> Done {
    Supervisor::run(|| run_supervised(entry, out))
}

fn run_supervised(entry: runs::Run, out: &mut dyn Write) -> Done {
    let root = crate::root()?;
    let layout = Layout::from_env().map_err(Exit::fail)?;
    let name = entry.name;
    let sessions = sessions();
    let stamp = layout.run_dir.join(format!("{name}.stamp"));
    let paths = Paths {
        shots: layout.run_dir.join(format!("{name}-shots")),
        logs: sessions.iter().map(|s| layout.run_dir.join(format!("{name}-{}.log", s.name))).collect(),
        client_log: layout.run_dir.join(format!("{name}-client.log")),
    };
    // A log of an earlier run must not be read as this one's.
    for log in &paths.logs {
        let _ = fs::remove_file(log);
    }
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
        client_log: &paths.client_log,
    };
    let failure = Failure::new();
    let timed = std::cell::Cell::new(FRAMES.0);

    let judge = |shot: &Shot, out: &mut dyn Write| -> Done {
        out.write_all(fs::read_to_string(&stamp)?.as_bytes())?;
        let (display, software) = runs::env_display();
        let lock = std::env::var("MORK_MEASURE_LOCK").unwrap_or_default();
        verdict::run_verdict_for(
            entry,
            &stamp,
            "",
            &shot.render_path,
            &display,
            software,
            &lock,
            &|| verdict::setting("TEST_OTHERS_PERCENT"),
            out,
        )?;
        failure.tell();
        let logs: Vec<String> = paths.logs.iter().map(|log| fs::read_to_string(log).unwrap_or_default()).collect();
        out.write_all(table(&sessions, &logs).as_bytes())?;
        if shot.status != 0 {
            let said = logs.iter().rfind(|log| !log.is_empty()).map(|log| log.trim_end().to_owned());
            return Err(Exit { status: shot.status, said });
        }
        let draws = |scene: &str| placed(&root.join(format!("client/look/scenes/{scene}.bin"))).unwrap_or(0);
        for (session, log) in sessions.iter().zip(&logs) {
            gates(session, log, timed.get(), &draws)
                .map_err(|why| Exit::fail(format!("look-models: {why}\n{}", log.trim_end())))?;
        }
        Ok(())
    };

    gate::run_stamped(
        &stamped,
        || {
            let ready = preflight(entry, &root, &layout, &sessions)?;
            timed.set(ready.frames.0);
            Ok(ready)
        },
        |ready| run_body(&layout, &sessions, &ready, &paths, &failure),
        judge,
        out,
    )
    .inspect_err(|exit| failure.tell_unless_void(exit))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A label names one line of one log and one picture.
    #[test]
    fn every_sample_of_the_run_has_its_own_label() {
        let mut labels: Vec<String> = sessions().iter().flat_map(|s| &s.samples).map(Sample::label).collect();
        let all = labels.len();
        labels.sort();
        labels.dedup();
        assert_eq!(labels.len(), all);
    }

    #[test]
    fn a_full_sample_that_drew_nothing_fails_the_session() {
        let sample = Sample { drawn: Drawn::Full, scene: "place", camera: YARD[0], torch: false, night: false };
        let line = |draws: u32, triangles: u32| {
            format!(
                "look: facets settled\nlook-tour: full-place-near frames 240 frame 9 9 terrain 5 5 figures 1 1 drawn \
                 {draws} {triangles} {} chunks 1 1 session held\nlook-tour: done 1\n",
                triangles * 3
            )
        };
        let session = Session { name: "day-look", set: "look-day", look: true, samples: vec![sample] };
        assert_eq!(gates(&session, &line(20, 100), 240, &|_| 20), Ok(()));
        let empty = gates(&session, &line(0, 0), 240, &|_| 20).unwrap_err();
        assert!(empty.contains("0 figures drawn of 20"), "{empty}");
    }
}
