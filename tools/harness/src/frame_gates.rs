//! What a measured frame run must show on top of the frames' own gates (`src/frames.rs`), read off
//! its client's `ClientReport`: a walk that walked, builds that were predicted, builds that were
//! asked. Each gate returns the words of its failure, which the run reports as a frame gate's.
//!
//! Its text is the client's report lines' (`capi/src/walk_report.rs`, `client/src/window_main.c`),
//! which `capi`'s agreement tests hold to these gates.

use std::io::Write;

use serde_json::Value;

use crate::report::{ClientReport, CracksDrawn, WindowReport};

/// The most cracks a client holds (`core/src/cracks.rs`).
const CRACKS_HELD: u64 = 64;

/// The rows a walk is charged in: the stamp and replay, the rebase, and the frame whole.
const WALK_ROWS: [&str; 3] = ["pump", "actors-script", "frame"];

/// What a `walk` run must show: that the windowed player walked more than `least_path_m` metres by
/// the server's own word, that at least `least` of its replays were compared and at least `least`
/// steps taken while it did, and that the rows the walk is charged in were counted on at least
/// `least` frames.
pub fn walk(report: &ClientReport, least: u64, least_path_m: f64) -> Result<(), String> {
    let moving = report.walk_moving.as_ref().ok_or("the client reported no walk")?;
    if moving.path_m <= least_path_m {
        return Err(format!(
            "the server's word has the player walk {:.3} m, at most {least_path_m} m: it stood still",
            moving.path_m
        ));
    }
    for (what, counted) in [("comparable", moving.counts.comparable), ("steps", moving.counts.steps)] {
        if counted < least {
            return Err(format!("the walk counted {counted} {what} while it moved, fewer than {least}"));
        }
    }
    for row in WALK_ROWS {
        let counted = report.timings.get(row).map_or(0, |timing| timing.counted);
        if counted < least {
            return Err(format!(
                "the {row} row counted {counted} frames, fewer than the {least} a walk of this visit takes"
            ));
        }
    }
    Ok(())
}

/// What a `build` run must show: that the windowed player predicted at least one build, had at
/// least one build outcome land and ran at least one overlay job in the settled window.
pub fn build(report: &ClientReport) -> Result<(), String> {
    let builds = report.builds_predicted.as_ref().ok_or("the client reported no predicted builds")?;
    if builds.judged_landed < 1 {
        return Err(format!("the client predicted {} builds in the visit, fewer than 1", builds.judged_landed));
    }
    if builds.outcomes_landed < 1 {
        return Err(format!(
            "the client had {} build outcomes land in the visit, fewer than 1",
            builds.outcomes_landed
        ));
    }
    if builds.overlays < 1 {
        return Err(format!("the client ran {} overlay jobs in the visit, fewer than 1", builds.overlays));
    }
    Ok(())
}

/// What a `dig` run must show: that its client said how many builds it asked of the server, which
/// is written to `out` as the client said it.
pub fn builds_asked(report: &ClientReport, out: &mut dyn Write) -> Result<(), String> {
    let asked = report.builds_asked.ok_or("the client reported no `builds:` line")?;
    writeln!(out, "builds: {asked} asked of the server").map_err(|error| error.to_string())
}

/// The client left, gave its session's block back and joined again `rejoins` times, and was playable in the last.
pub fn rejoined(report: &ClientReport, rejoins: u64) -> Result<(), String> {
    if report.rejoins != rejoins {
        return Err(format!("the client gave a session's block back {} times, not {rejoins}", report.rejoins));
    }
    match report.marks.get("rejoin-to-playable") {
        Some(_) => Ok(()),
        None => Err("no rejoin came to be playable".into()),
    }
}

/// What a border walk measured, beside that it walked (`walk`): the player turned back, and after the join a square
/// was made, chunks of a left square were let go, and frames were filed under each.
pub fn border_walked(report: &ClientReport) -> Result<(), String> {
    let shuttle = report.shuttle;
    for (seen, missing) in [
        (shuttle.turned_back, "the player never turned back"),
        (shuttle.made_in > 0, "no square was made after the join"),
        (shuttle.let_go > 0, "no chunk of a left square was let go"),
        (shuttle.making_frames > 0, "no frame was filed under a square being made"),
        (shuttle.letting_frames > 0, "no frame was filed under a left square's chunks let go"),
    ] {
        if !seen {
            return Err(missing.into());
        }
    }
    Ok(())
}

/// What the client drew of cracks in every frame it counted: the measured window's, where one opened.
fn cracks_drawn(report: &ClientReport) -> Result<CracksDrawn, String> {
    let drawn = report.cracks_drawn.ok_or("the client reported no `cracks:` line")?;
    match &report.window {
        Some(WindowReport::Opened(window)) if window.frames != drawn.frames => Err(format!(
            "the client counted its cracked runs over {} frames of a measured window of {}",
            drawn.frames, window.frames
        )),
        _ => Ok(drawn),
    }
}

/// What the standing frame must show, that terrain without cracks pays nothing for them: no frame drew a cracked run,
/// nor held a crack in the grids, which is all a ladder's crack shows in, its runs not being counted.
pub fn uncracked(report: &ClientReport) -> Result<(), String> {
    let drawn = cracks_drawn(report)?;
    for (what, most) in [("cracked runs", drawn.runs.1), ("cracks", drawn.cracks.1)] {
        if most > 0 {
            return Err(format!("the client drew {most} {what} in a frame of a run with no crack"));
        }
    }
    Ok(())
}

/// What a run that times cracks must show: in every frame cracked runs drawn, of at least `chunks` chunks, and all the
/// cracks a client holds in the grids.
pub fn cracked(report: &ClientReport, chunks: u64) -> Result<(), String> {
    let drawn = cracks_drawn(report)?;
    for (what, fewest, least) in [
        ("cracked runs", drawn.runs.0, 1),
        ("cracked chunks", drawn.chunks.0, chunks),
        ("cracks", drawn.cracks.0, CRACKS_HELD),
    ] {
        if fewest < least {
            return Err(format!("a frame drew {fewest} {what}, fewer than {least}"));
        }
    }
    Ok(())
}

/// What a run that times struck plants must show: in every frame at least `plants` of them drawn struck, and one drawn
/// as aimed at.
pub fn struck(report: &ClientReport, plants: u64) -> Result<(), String> {
    let drawn = report.struck_drawn.ok_or("the client reported no `struck:` line")?;
    if let Some(WindowReport::Opened(window)) = &report.window
        && window.frames != drawn.frames
    {
        return Err(format!(
            "the client counted its struck plants over {} frames of a measured window of {}",
            drawn.frames, window.frames
        ));
    }
    if drawn.plants.0 < plants {
        return Err(format!("a frame drew {} struck plants, fewer than {plants}", drawn.plants.0));
    }
    if drawn.aimed < drawn.frames {
        return Err(format!("{} of {} frames drew no plant as aimed at", drawn.frames - drawn.aimed, drawn.frames));
    }
    Ok(())
}

/// That in no frame of its measured window the client left any counted actor out of what it submitted: the gates
/// that count actors before the renderer culls would pass a cheaper frame for it.
fn none_left_out(report: &ClientReport, prefix: &str, whose: &str) -> Result<(), String> {
    let (_, most, _) =
        spread(report, prefix)?.ok_or_else(|| format!("the client reported no `{}` line", prefix.trim_end()))?;
    if most > 0 {
        return Err(format!("the client submitted {most} {whose}"));
    }
    Ok(())
}

/// The fewest and the most actors the client drew in a frame, from its count over the whole measured window: a count
/// over part of it could pass over the frames that fall short.
fn window_drawn(report: &ClientReport) -> Result<(u64, u64), String> {
    let Some(WindowReport::Opened(window)) = &report.window else {
        return Err("the client reported no measured window".to_owned());
    };
    let (fewest, most, over) =
        spread(report, "actors: window drawn ")?.ok_or("the client reported no `actors: window drawn` line")?;
    let ["over", frames, "frames"] = over[..] else { return Err(unreadable(&over.join(" "))) };
    let frames: u64 = frames.parse().map_err(|_| unreadable(frames))?;
    if frames != window.frames {
        return Err(format!(
            "the client counted its actors over {frames} frames of a measured window of {}",
            window.frames
        ));
    }
    Ok((fewest, most))
}

/// What a run of a server's crowd must show: that the client drew all `expected` actors the server told in every frame
/// of its measured window (the fewest and the most both, `actors: window drawn <fewest> to <most> over <n> frames`) and
/// in its last upload (`actors: <n> drawn, ...`), where a told actor missed or one too many for part of the window
/// would pass a frame budget unseen; and that in none it left an actor on the picture out of what it submitted. How
/// many of a told crowd the picture holds, no framing says.
pub fn drawn(report: &ClientReport, expected: u64) -> Result<(), String> {
    let (fewest, most) = window_drawn(report)?;
    if fewest != expected || most != expected {
        return Err(format!(
            "the client drew {fewest} to {most} actors over its measured window, not the {expected} the server told"
        ));
    }
    let line = report
        .actors
        .iter()
        .find(|line| line.contains(" drawn, "))
        .ok_or("the client reported no `actors: <n> drawn` line")?;
    let last = line
        .strip_prefix("actors: ")
        .and_then(|rest| rest.split_once(" drawn, "))
        .and_then(|(count, _)| count.parse::<u64>().ok())
        .ok_or_else(|| unreadable(line))?;
    if last != expected {
        return Err(format!("the client drew {last} actors in its last upload, not the {expected} the server told"));
    }
    none_left_out(report, "actors: window left out ", "actors too few in a frame: they stand on the picture")
}

/// What `world.crowd_bands` frames a run's crowd to, read off its content: how many of the crowd are drawn at each
/// level of the kinds' meshes, and how many are posed every pump and how many once in `every`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Framing {
    /// The crowd's actors at each level, level 0 first.
    levels: Vec<u64>,
    near: u64,
    far: u64,
    every: u64,
    /// The players' dolls the run stands beside the crowd, and how many of them are known to stand in the nearest band.
    dolls: u64,
    nearest_dolls: u64,
    /// The crowd's actors that the run's picture holds in every frame, by the level they are drawn at: each farther
    /// band's share in front of the eye.
    in_front: Vec<u64>,
}

/// The whole number `value` is, read at `what` of client.json.
fn number(value: &Value, what: &str) -> Result<u64, String> {
    value.as_u64().ok_or_else(|| format!("client.json gives no whole number at {what}"))
}

impl Framing {
    /// The client's own crowd as client.json's parsed `client` frames it, beside the run's count of players, each
    /// drawn as a doll wherever the server has it.
    pub fn read(client: &Value, dolls: u64) -> Result<Self, String> {
        let crowd = number(&client["world"]["actors"], "world.actors")?;
        Ok(Self { dolls, ..Self::laid(client, crowd)? })
    }

    /// A crowd of `crowd` the server tells, placed in the bands `client` frames, beside `dolls` players who stand
    /// at the eye or a few metres before it, in the nearest band.
    pub fn told(client: &Value, crowd: u64, dolls: u64) -> Result<Self, String> {
        Ok(Self { dolls, nearest_dolls: dolls, ..Self::laid(client, crowd)? })
    }

    /// The bands of `crowd` actors and no doll, refused when the content frames no crowd or misses a value. The core
    /// lays the bands out (`core/src/content/crowd.rs`): a band's share is rounded down of the shares so far, its
    /// actors are drawn at the level of the last start at or under its near end, and posed less often from the far
    /// pose's distance.
    fn laid(client: &Value, crowd: u64) -> Result<Self, String> {
        let world = &client["world"];
        let percent = world["crowd_bands"]["percent"].as_array().ok_or("client.json has no world.crowd_bands")?;
        if percent.is_empty() {
            return Err("world.crowd_bands.percent is empty: the content frames no crowd".to_owned());
        }
        let starts = world["actor_lod"]
            .as_array()
            .ok_or("client.json has no world.actor_lod")?
            .iter()
            .map(|level| number(&level["from_m"], "world.actor_lod[].from_m"))
            .collect::<Result<Vec<_>, _>>()?;
        let far_from = number(&world["actor_pose"]["far_from_m"], "world.actor_pose.far_from_m")?;
        let every = number(&world["actor_pose"]["every"], "world.actor_pose.every")?.max(1);
        let mut distances = starts.clone();
        distances.extend((every > 1).then_some(far_from));
        distances.sort_unstable();
        distances.dedup();
        if percent.len() != distances.len() + 1 {
            return Err(format!(
                "world.crowd_bands.percent has {} shares for the {} bands of the distances {distances:?} m",
                percent.len(),
                distances.len() + 1
            ));
        }
        let front = number(&world["crowd_bands"]["front_percent"], "world.crowd_bands.front_percent")?;
        let none = vec![0; starts.len() + 1];
        let mut framing =
            Self { levels: none.clone(), near: 0, far: 0, every, dolls: 0, nearest_dolls: 0, in_front: none };
        let (mut shares, mut before) = (0, 0);
        for (from, share) in std::iter::once(0).chain(distances).zip(percent) {
            shares += number(share, "world.crowd_bands.percent[]")?;
            let upto = crowd * shares / 100;
            let count = upto - before;
            before = upto;
            let level = starts.iter().filter(|&&start| start <= from).count();
            framing.levels[level] += count;
            // The nearest band starts at the eye, where a walker's circle can carry it out of view; the core
            // stands the share in front of each farther one far enough off that none leaves it.
            if from > 0 {
                framing.in_front[level] += count * front / 100;
            }
            if every > 1 && from >= far_from {
                framing.far += count;
            } else {
                framing.near += count;
            }
        }
        Ok(framing)
    }
}

/// An actors line's `<fewest> to <most>` and the words after them.
type Spread<'a> = (u64, u64, Vec<&'a str>);

fn unreadable(line: &str) -> String {
    format!("the client's actors line is unreadable: {line}")
}

/// The actors line that starts with `prefix`, its `<fewest> to <most>` and the words after them.
fn spread<'a>(report: &'a ClientReport, prefix: &str) -> Result<Option<Spread<'a>>, String> {
    let Some(line) = report.actors.iter().find(|line| line.starts_with(prefix)) else { return Ok(None) };
    let mut words = line[prefix.len()..].split(' ');
    match (words.next().map(str::parse), words.next(), words.next().map(str::parse)) {
        (Some(Ok(fewest)), Some("to"), Some(Ok(most))) => Ok(Some((fewest, most, words.collect()))),
        _ => Err(unreadable(line)),
    }
}

/// What part of the framing's nearest band a beam must light in every frame of `lit`'s window, a quarter: the band
/// stands mostly in the 90 degrees before the eye and a flashlight's cone takes 60 of them, so a beam turned at the
/// horde lights about half of it, and one beside it next to none.
const LIT_PART: u64 = 4;

/// That in every frame of the window a beam lit at least `least` nearest-level actors, and the renderer submitted
/// every one of those lit.
fn beamed_window(report: &ClientReport, least: u64, nearest_band: Option<u64>) -> Result<(), String> {
    let (fewest, most, _) =
        spread(report, "actors: window beamed ")?.ok_or("the client reported no `actors: window beamed` line")?;
    if fewest < least {
        return Err(match nearest_band {
            Some(near) => format!(
                "a beam lit {fewest} to {most} of the crowd drawn nearest in a frame, not at least {least} of the \
                 nearest band's {near}"
            ),
            None => {
                format!("a beam lit {fewest} to {most} of the actors drawn nearest in a frame, not at least {least}")
            }
        });
    }
    none_left_out(
        report,
        "actors: window beamed-left-out ",
        "lit actors too few in a frame: a beam lights their middle in the nearest band",
    )
}

/// What a run of a lit crowd must show besides `framed`: that in every frame of the window a beam lit at least a
/// quarter of the framing's nearest band, as the client counted from the actors it drew and the beam's drawn box, and
/// that it submitted every one of those lit.
pub fn lit(report: &ClientReport, framing: &Framing) -> Result<(), String> {
    let near = framing.levels[0];
    beamed_window(report, near.div_ceil(LIT_PART), Some(near))
}

/// The most GPU time a run's frames may take at p99, in microseconds: the frame whole, its terrain pass, and
/// what makes the window of the world's picture, the UI among it, in the window the run asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GpuBudget {
    pub frame_us: u64,
    pub terrain_us: u64,
    pub window_us: u64,
    pub window: Window,
}

/// The window a budgeted run draws in, which its window's pass goes by: the copy of the world's picture costs by the
/// pixels it writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    /// 1920x1080, the size the owner's limit is for (D-CBCY4M2MH23FPM7A). The run fails in a much smaller one. Where a
    /// desktop's bars take their lines, the pass reads a little low: 2.05 ms in the town's street at 1029 lines, 2.14 at
    /// all 1080.
    FullHd,
    /// 1280x720, which no limit of the owner's is for. The larger window's holds here too, as a pass over it in the
    /// smaller window is over it in the larger, but it would hide a pass grown by half: `SMALL_WINDOW_US` is said beside.
    Small,
}

/// What the window's pass took at p99 in a 1280x720 window on the reference machine, in microseconds (1,480 to 1,510 in
/// the town's street by day and by night, 2026-12-29), for a reader to see it grow. It is nobody's limit, so no run
/// fails by it.
const SMALL_WINDOW_US: u64 = 1_500;

/// The size a `Window::FullHd` run asks for, and the lines of it that a desktop's bars may keep: the reference machine's
/// keep 51.
const FULL_HD: [u32; 2] = [1_920, 1_080];
const BAR_LINES: u32 = 64;

/// Says the size the window of a `Window::FullHd` run came up in and, `judged`, fails one smaller than asked for by more
/// than a desktop's bars. A client that did not say its size is a broken instrument on any machine.
fn full_hd(report: &ClientReport, judged: bool, out: &mut dyn Write) -> Result<(), String> {
    let display =
        report.display.as_ref().ok_or("the client did not say its window's size, so its pass is not judged")?;
    let (width, height) = (display.width, display.height);
    let [full_width, full_height] = FULL_HD;
    if judged && (width < full_width || height + BAR_LINES < full_height) {
        return Err(format!(
            "the window came up {width}x{height}, too small for the {full_width}x{full_height} its budget is for"
        ));
    }
    writeln!(out, "budget: the window is {width}x{height}, of {full_width}x{full_height} asked for")
        .map_err(|error| format!("writing the budget failed: {error}"))
}

/// What the GPU may take of the trees, the rocks and the terrain together at p99, in microseconds, should trees count
/// to the terrain's share. The owner has not said so, and no run fails by it.
const LAND_US: u64 = 7_000;
/// The actors' share of the GPU at p99, in microseconds (D-CBCY4M2MH23FPM7A), as a trial's `actors.gpu-share` reads
/// it: the actors' pass and the frame's uploads. A horde at arm's length is over it (B-P7NVUMM65PAO6QLC), so a run says
/// what it took and does not fail by it.
const ACTORS_US: u64 = 4_000;

/// What the GPU took of a pass at p99, in microseconds: the bucket's upper bound, as every budget reads a percentile
/// (scenarios/mod.rs). A pass it never timed is a broken instrument.
fn gpu_p99(report: &ClientReport, part: &str, name: &str) -> Result<u64, String> {
    let timing = report.timings.get(name).filter(|timing| timing.counted > 0);
    Ok(timing.ok_or_else(|| format!("the GPU timed no {part}, so its budget is not judged"))?.p99[1])
}

/// Says what the run took of `most` and holds it to that on the reference machine, `judged`: what another machine took
/// is a data point. A pass the GPU never timed is a broken instrument on any. The land and the actors are said and hold no run.
pub fn within_budget(report: &ClientReport, most: GpuBudget, judged: bool, out: &mut dyn Write) -> Result<(), String> {
    let written = |done: std::io::Result<()>| done.map_err(|error| format!("writing the budget failed: {error}"));
    let land = gpu_p99(report, "land", "gpu-land")?;
    written(writeln!(
        out,
        "budget: the GPU took {land} us of trees and terrain at p99, beside {LAND_US} us, unjudged"
    ))?;
    let actors = gpu_p99(report, "actors", "gpu-actors")? + gpu_p99(report, "upload", "gpu-upload")?;
    written(writeln!(
        out,
        "budget: the GPU took {actors} us of actors and uploads at p99, beside {ACTORS_US} us, unjudged"
    ))?;
    match most.window {
        Window::FullHd => full_hd(report, judged, out)?,
        Window::Small => {
            let window = gpu_p99(report, "window", "gpu-window")?;
            written(writeln!(
                out,
                "budget: the GPU took {window} us of a small window at p99, beside {SMALL_WINDOW_US} us, unjudged"
            ))?;
        }
    }
    for (part, of, name, most) in [
        ("frame", "a frame", "gpu", most.frame_us),
        ("terrain", "the terrain", "gpu-terrain", most.terrain_us),
        ("window", "the window", "gpu-window", most.window_us),
    ] {
        let p99 = gpu_p99(report, part, name)?;
        if judged && p99 > most {
            return Err(format!("the GPU took {p99} us of {of} at p99, over its budget of {most} us"));
        }
        let unjudged = if judged { "" } else { ", which only the reference machine is held to" };
        written(writeln!(out, "budget: the GPU took {p99} us of {of} at p99, of {most} us{unjudged}"))?;
    }
    Ok(())
}

/// What a run by the light of a flashlight must show: that in every frame it counted a beam was listed for what the
/// client drew (`beam-exposure all (published/listed:frames): <p>/<l>:<n> ...`), as a hand that holds no light, or a
/// beam that reaches nothing in view, leaves a cheaper frame.
pub fn beamed(report: &ClientReport) -> Result<(), String> {
    const ALL: &str = "beam-exposure all (published/listed:frames):";
    let line = report
        .beam_exposure
        .iter()
        .find_map(|line| line.strip_prefix(ALL))
        .ok_or_else(|| format!("the client reported no `{ALL}` line"))?;
    let (mut lit, mut dark) = (0u64, 0u64);
    for word in line.split_whitespace() {
        let (listed, frames) = word
            .split_once(':')
            .and_then(|(beams, frames)| {
                let (_, listed) = beams.split_once('/')?;
                Some((listed.parse::<u64>().ok()?, frames.parse::<u64>().ok()?))
            })
            .ok_or_else(|| unreadable(line))?;
        *(if listed == 0 { &mut dark } else { &mut lit }) += frames;
    }
    if lit == 0 || dark > 0 {
        return Err(format!("no beam was listed in {dark} frames, and one in {lit}"));
    }
    Ok(())
}

/// What part of the window's frames the horde must have arrived in, a tenth: so many cannot all fall outside p99, which
/// leaves out a hundredth.
const ARRIVED_PART: u64 = 10;

/// What a run of a lit server-told horde must show: `drawn` for all `expected` actors, and that in every frame of the
/// window a beam lit at least `least_beamed` nearest-level actors with none of those lit left out, and that in a tenth
/// of its frames nine in ten of the horde had come to the player, as the client counted: a horde still on its way is
/// not the picture measured.
pub fn drawn_lit(report: &ClientReport, expected: u64, least_beamed: u64) -> Result<(), String> {
    drawn(report, expected)?;
    beamed_window(report, least_beamed, None)?;
    let (_, most, with) =
        spread(report, "actors: window arrived ")?.ok_or("the client reported no `actors: window arrived` line")?;
    let ["with", "9", "in", "10", "over", frames, "frames"] = with[..] else {
        return Err(unreadable(&with.join(" ")));
    };
    let frames: u64 = frames.parse().map_err(|_| unreadable(frames))?;
    let Some(WindowReport::Opened(window)) = &report.window else {
        return Err("the client reported no measured window".to_owned());
    };
    let least = window.frames.div_ceil(ARRIVED_PART);
    if frames < least {
        return Err(format!(
            "nine in ten of the horde had come to the player in {frames} frames, not at least {least} (at most {most} \
             in one)"
        ));
    }
    Ok(())
}

/// What a run of a framed crowd must show: that the client counted its actors in every frame of its measured window,
/// and that in each it drew the framed crowd and the run's dolls, the framing's count at each level, and posed the
/// framing's share afresh, the near every frame and the far once in `every`. The dolls stand where the server has
/// them and so may add to any level and to those posed, but for those known to stand nearest, which do.
///
/// Those counts are taken before the renderer culls. Of what it submits, the client must have left none on the
/// picture out, and must have submitted at least the framing's share in front of the eye past the nearest band, so
/// that a camera that shows no horde does not pass. The crowd behind the eye is rightly culled.
pub fn framed(report: &ClientReport, framing: &Framing) -> Result<(), String> {
    let (fewest, most) = window_drawn(report)?;
    let Framing { near, far, every, dolls, nearest_dolls, .. } = *framing;
    let whole = near + far + dolls;
    if fewest != whole || most != whole {
        return Err(format!(
            "the client drew {fewest} to {most} actors, not the run's {whole} in every frame: the framed crowd of {} \
             and {dolls} dolls",
            near + far
        ));
    }
    for (level, &framed) in framing.levels.iter().enumerate() {
        let (fewest, most) = spread(report, &format!("actors: window level {level} drawn "))?
            .map_or((0, 0), |(fewest, most, _)| (fewest, most));
        let least = framed + if level == 0 { nearest_dolls } else { 0 };
        let at_most = least + dolls - nearest_dolls;
        if fewest < least || most > at_most {
            return Err(format!(
                "the client drew {fewest} to {most} actors at level {level}, not within {least} to {at_most}: the \
                 framing stands {framed} there beside {dolls} dolls"
            ));
        }
    }
    let (fewest, most, _) =
        spread(report, "actors: window posed ")?.ok_or("the client reported no `actors: window posed` line")?;
    let least = near + far / every + nearest_dolls;
    let at_most = near + far.div_ceil(every) + dolls;
    if fewest < least || most > at_most {
        return Err(format!(
            "the client posed {fewest} to {most} actors a frame, not within {least} to {at_most}: the framing stands \
             {near} posed every frame and {far} once in {every}"
        ));
    }
    none_left_out(report, "actors: window left out ", "actors too few in a frame: they stand on the picture")?;
    let (fewest, most, _) =
        spread(report, "actors: window submitted ")?.ok_or("the client reported no `actors: window submitted` line")?;
    let in_view: u64 = framing.in_front.iter().sum();
    if fewest < in_view {
        return Err(format!(
            "the client submitted {fewest} to {most} actors a frame, fewer than the {in_view} the framing stands in \
             front of the eye past the nearest band"
        ));
    }
    Ok(())
}

/// How many of a told horde's zombies must walk in every frame, in percent: as many as of the client's own crowd,
/// where a fifth stands (`STANDING_SHARE` in `capi/src/crowd.rs`).
const WALKING_PERCENT: u64 = 80;

/// What a run of a framed horde the server tells must show: `framed`, with the players at the eye, and in every frame
/// of the window, of each level past the nearest, at least the framing's share in front of the eye submitted, and of
/// the horde, `WALKING_PERCENT` carried over the ground. Nothing scripts such a horde: it is only where the server
/// puts it, and one that stands costs the client less than one that walks.
pub fn told_framed(report: &ClientReport, framing: &Framing) -> Result<(), String> {
    framed(report, framing)?;
    for (level, &in_front) in framing.in_front.iter().enumerate().filter(|&(_, &in_front)| in_front > 0) {
        let line = format!("actors: window level {level} submitted ");
        let (fewest, most, _) =
            spread(report, &line)?.ok_or_else(|| format!("the client reported no `{}` line", line.trim_end()))?;
        if fewest < in_front {
            return Err(format!(
                "the client submitted {fewest} to {most} actors a frame at level {level}, fewer than the {in_front} \
                 the framing stands in front of the eye there"
            ));
        }
    }
    let (fewest, most, _) =
        spread(report, "actors: window carried ")?.ok_or("the client reported no `actors: window carried` line")?;
    let horde = framing.near + framing.far;
    let walking = (horde * WALKING_PERCENT).div_ceil(100);
    if fewest < walking {
        return Err(format!(
            "the client carried {fewest} to {most} zombies over the ground in a frame, not at least {walking} of the \
             {horde}"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::{BuildsReport, Shuttle, WalkCounts, WalkMoving, Window};
    use crate::timing::Timing;

    fn timing(counted: u64) -> Timing {
        Timing { p50: [1, 2], p95: [1, 2], p99: [1, 2], max: 3, mean: 2, counted }
    }

    fn walked(path_m: f64, comparable: u64, steps: u64, rows: u64) -> ClientReport {
        let mut report = ClientReport::default();
        let counts = WalkCounts { comparable, steps, ..WalkCounts::default() };
        report.walk_moving = Some(WalkMoving { path_m, counts, ..WalkMoving::default() });
        for row in ["pump", "actors-script", "frame"] {
            report.timings.insert(row.to_owned(), timing(rows));
        }
        report
    }

    fn built(judged_landed: u64, outcomes_landed: u64, overlays: u64) -> ClientReport {
        ClientReport {
            builds_predicted: Some(BuildsReport {
                judged_landed,
                outcomes_landed,
                overlays,
                ..BuildsReport::default()
            }),
            ..ClientReport::default()
        }
    }

    #[test]
    fn a_border_walk_wants_a_turn_back_a_square_made_chunks_let_go_and_frames_filed_under_both() {
        let shuttle = Shuttle { turned_back: true, made_in: 1, let_go: 1, making_frames: 1, letting_frames: 1 };
        let judged = |shuttle| border_walked(&ClientReport { shuttle, ..ClientReport::default() });
        let refused = |shuttle, why: &str| assert_eq!(judged(shuttle), Err(why.to_owned()));
        assert_eq!(judged(shuttle), Ok(()));
        refused(Shuttle { turned_back: false, ..shuttle }, "the player never turned back");
        refused(Shuttle { made_in: 0, ..shuttle }, "no square was made after the join");
        refused(Shuttle { let_go: 0, ..shuttle }, "no chunk of a left square was let go");
        refused(Shuttle { making_frames: 0, ..shuttle }, "no frame was filed under a square being made");
        refused(Shuttle { letting_frames: 0, ..shuttle }, "no frame was filed under a left square's chunks let go");
    }

    #[test]
    fn the_walk_gate_wants_a_walk_that_moved_and_was_compared_over_enough_frames() {
        assert_eq!(walk(&walked(3.5, 60, 60, 60), 60, 1.0), Ok(()), "counts of exactly least pass");
        assert_eq!(walk(&ClientReport::default(), 60, 1.0), Err("the client reported no walk".to_owned()));
        assert_eq!(
            walk(&walked(1.0, 60, 60, 60), 60, 1.0),
            Err("the server's word has the player walk 1.000 m, at most 1 m: it stood still".to_owned()),
            "a path of exactly 1 m is too short"
        );
        assert_eq!(
            walk(&walked(3.5, 59, 60, 60), 60, 1.0),
            Err("the walk counted 59 comparable while it moved, fewer than 60".to_owned())
        );
        assert_eq!(
            walk(&walked(3.5, 60, 20, 60), 60, 1.0),
            Err("the walk counted 20 steps while it moved, fewer than 60".to_owned())
        );
        let mut thin = walked(3.5, 60, 60, 60);
        thin.timings.insert("actors-script".to_owned(), timing(7));
        assert_eq!(
            walk(&thin, 60, 1.0),
            Err("the actors-script row counted 7 frames, fewer than the 60 a walk of this visit takes".to_owned())
        );
        thin.timings.remove("actors-script");
        assert_eq!(
            walk(&thin, 60, 1.0),
            Err("the actors-script row counted 0 frames, fewer than the 60 a walk of this visit takes".to_owned())
        );
    }

    #[test]
    fn the_build_gate_wants_a_predicted_build_its_outcome_and_an_overlay() {
        assert_eq!(build(&built(1, 1, 1)), Ok(()));
        assert_eq!(build(&ClientReport::default()), Err("the client reported no predicted builds".to_owned()));
        assert_eq!(build(&built(0, 1, 1)), Err("the client predicted 0 builds in the visit, fewer than 1".to_owned()));
        assert_eq!(
            build(&built(1, 0, 1)),
            Err("the client had 0 build outcomes land in the visit, fewer than 1".to_owned())
        );
        assert_eq!(build(&built(1, 1, 0)), Err("the client ran 0 overlay jobs in the visit, fewer than 1".to_owned()));
    }

    #[test]
    fn the_drawn_gate_wants_every_told_actor_drawn_in_every_frame_of_the_window_and_the_last_upload() {
        let report = |lines: &[&str]| ClientReport {
            actors: lines.iter().map(|&line| line.to_owned()).collect(),
            window: Some(WindowReport::Opened(Window { frames: 3316, ..Window::default() })),
            ..ClientReport::default()
        };
        let last = "actors: 128 drawn, 306588 vertices, 114240 triangles, 2 draws, 6400 bones";
        let few = "actors: 127 drawn, 0 vertices, 0 triangles, 0 draws, 0 bones";
        let window = "actors: window drawn 128 to 128 over 3316 frames";
        let all = report(&[last, "actors: kind 2 drawn 126", window, "actors: window left out 0 to 0"]);
        assert_eq!(drawn(&all, 128), Ok(()));
        assert_eq!(
            drawn(&report(&[last, window, "actors: window left out 0 to 1"]), 128),
            Err("the client submitted 1 actors too few in a frame: they stand on the picture".to_owned())
        );
        assert_eq!(
            drawn(&report(&[last, window]), 128),
            Err("the client reported no `actors: window left out` line".to_owned())
        );
        assert_eq!(
            drawn(&all, 129),
            Err("the client drew 128 to 128 actors over its measured window, not the 129 the server told".to_owned())
        );
        // A shortfall in the middle of the window that recovered by its last frame is refused.
        assert_eq!(
            drawn(&report(&[last, "actors: window drawn 97 to 128 over 3316 frames"]), 128),
            Err("the client drew 97 to 128 actors over its measured window, not the 128 the server told".to_owned())
        );
        assert_eq!(
            drawn(&report(&[last, "actors: window drawn 128 to 129 over 3316 frames"]), 128),
            Err("the client drew 128 to 129 actors over its measured window, not the 128 the server told".to_owned())
        );
        assert_eq!(
            drawn(&report(&[few, window]), 128),
            Err("the client drew 127 actors in its last upload, not the 128 the server told".to_owned())
        );
        assert_eq!(drawn(&report(&[last]), 128), Err("the client reported no `actors: window drawn` line".to_owned()));
        let short = "actors: window drawn 128 to 128 over 3315 frames";
        assert_eq!(
            drawn(&report(&[last, short, "actors: window left out 0 to 0"]), 128),
            Err("the client counted its actors over 3315 frames of a measured window of 3316".to_owned()),
            "a count one frame short"
        );
        let unwindowed = ClientReport { window: None, ..all };
        assert_eq!(drawn(&unwindowed, 128), Err("the client reported no measured window".to_owned()));
        assert_eq!(drawn(&report(&[window]), 128), Err("the client reported no `actors: <n> drawn` line".to_owned()));
        assert_eq!(
            drawn(&report(&["actors: window drawn many to 128 over 9 frames"]), 128),
            Err("the client's actors line is unreadable: actors: window drawn many to 128 over 9 frames".to_owned())
        );
    }

    /// client.json of a client whose own crowd is `actors`, as the near sets frame it.
    fn near_client(actors: u64) -> Value {
        serde_json::json!({ "world": {
            "actors": actors,
            "actor_lod": [{ "from_m": 20 }, { "from_m": 35 }],
            "actor_pose": { "far_from_m": 35, "every": 2 },
            "crowd_bands": { "percent": [50, 30, 20], "front_percent": 80 },
        }})
    }

    #[test]
    fn a_crowd_is_framed_by_its_content_s_bands_and_a_grid_is_refused() {
        // Past the nearest band, in front: four fifths of 77 and of 51.
        let expected = Framing {
            levels: vec![127, 77, 51],
            near: 204,
            far: 51,
            every: 2,
            dolls: 1,
            nearest_dolls: 0,
            in_front: vec![0, 61, 40],
        };
        assert_eq!(Framing::read(&near_client(255), 1), Ok(expected));
        let grid = serde_json::json!({ "world": { "actors": 255, "crowd_bands": { "percent": [] } } });
        assert_eq!(
            Framing::read(&grid, 1),
            Err("world.crowd_bands.percent is empty: the content frames no crowd".to_owned())
        );
    }

    #[test]
    fn the_framing_gate_wants_the_whole_framed_crowd_in_every_frame_of_the_window_and_fails_the_grid() {
        // By day the crowd holds a doll and the run stands one; by night the run stands two.
        let framing = Framing::read(&near_client(255), 1).expect("framed");
        let report = |counted: u64, drawn: u64, levels: [(u64, u64); 3], posed: (u64, u64)| {
            let mut actors = vec![format!("actors: window drawn {drawn} to {drawn} over {counted} frames")];
            for (level, (fewest, most)) in levels.into_iter().enumerate().filter(|(_, (_, most))| *most > 0) {
                actors.push(format!("actors: window level {level} drawn {fewest} to {most}"));
            }
            // The view leaves out those behind the eye, rightly.
            actors.push("actors: window submitted 200 to 202".to_owned());
            actors.push("actors: window left out 0 to 0".to_owned());
            actors.push(format!("actors: window posed {} to {}", posed.0, posed.1));
            let window = WindowReport::Opened(Window { frames: 1200, ..Window::default() });
            ClientReport { actors, window: Some(window), ..ClientReport::default() }
        };
        let near = [(128, 128), (77, 77), (51, 51)];
        assert_eq!(framed(&report(1200, 256, near, (229, 231)), &framing), Ok(()), "the player's own doll at level 0");
        assert_eq!(
            framed(&report(1, 256, near, (229, 231)), &framing),
            Err("the client counted its actors over 1 frames of a measured window of 1200".to_owned()),
            "one good frame of a window"
        );
        let night = Framing::read(&near_client(254), 2).expect("framed");
        assert_eq!(
            framed(&report(1200, 254, [(127, 127), (76, 76), (51, 51)], (228, 229)), &night),
            Err("the client drew 254 to 254 actors, not the run's 256 in every frame: the framed crowd of 254 and 2 \
                 dolls"
                .to_owned()),
            "a night without its dolls"
        );
        // The far framing: everybody at the last level, half of them posed a frame.
        assert_eq!(
            framed(&report(1200, 256, [(0, 0), (0, 0), (256, 256)], (128, 128)), &framing),
            Err(
                "the client drew 0 to 0 actors at level 0, not within 127 to 128: the framing stands 127 there beside \
                 1 dolls"
                    .to_owned()
            )
        );
        assert_eq!(
            framed(&report(1200, 256, [(128, 128), (76, 77), (51, 52)], (229, 231)), &framing),
            Err("the client drew 76 to 77 actors at level 1, not within 77 to 78: the framing stands 77 there beside \
                 1 dolls"
                .to_owned()),
            "one that crossed a level in the window"
        );
        for (posed, what) in [((255, 256), "every actor posed every frame"), ((0, 231), "a frame that posed none")] {
            assert_eq!(
                framed(&report(1200, 256, near, posed), &framing),
                Err(format!(
                    "the client posed {} to {} actors a frame, not within 229 to 231: the framing stands 204 posed \
                     every frame and 51 once in 2",
                    posed.0, posed.1
                )),
                "{what}"
            );
        }
        assert!(framed(&ClientReport::default(), &framing).unwrap_err().contains("no measured window"));
        // What the renderer submits: the picture's own count, and the floor of the framing.
        let cut = |line: &str, to: &str| {
            let mut report = report(1200, 256, near, (229, 231));
            let at = report.actors.iter().position(|held| held.starts_with(line)).expect("the line");
            if to.is_empty() {
                report.actors.remove(at);
            } else {
                to.clone_into(&mut report.actors[at]);
            }
            framed(&report, &framing)
        };
        let submitted = "actors: window submitted ";
        assert_eq!(cut(submitted, "actors: window submitted 101 to 202"), Ok(()), "exactly the floor");
        assert_eq!(
            cut(submitted, "actors: window submitted 100 to 202"),
            Err("the client submitted 100 to 202 actors a frame, fewer than the 101 the framing stands in front of \
                 the eye past the nearest band"
                .to_owned()),
            "one frame one short of the floor"
        );
        assert_eq!(
            cut("actors: window left out ", "actors: window left out 0 to 1"),
            Err("the client submitted 1 actors too few in a frame: they stand on the picture".to_owned()),
            "one short of the picture, over the floor"
        );
        assert_eq!(cut(submitted, ""), Err("the client reported no `actors: window submitted` line".to_owned()));
        assert_eq!(
            cut("actors: window left out ", ""),
            Err("the client reported no `actors: window left out` line".to_owned())
        );
    }

    /// The horde of 254 the server tells beside two players, framed as the near sets frame it.
    fn told_horde() -> Framing {
        Framing::told(&near_client(0), 254, 2).expect("framed")
    }

    /// What an actors line counts: its words up to `<fewest> to <most>`.
    fn named(line: &str) -> &str {
        let (words, _most) = line.split_once(" to ").expect("a spread");
        words.rsplit_once(' ').expect("a spread").0
    }

    /// The log of a right run of `told_horde` by night, the lines that count what those of `changed` do put as they say.
    fn told_report(changed: &[&str]) -> ClientReport {
        let lines = [
            "actors: window drawn 256 to 256 over 1200 frames",
            "actors: window level 0 drawn 129 to 129",
            "actors: window level 1 drawn 76 to 76",
            "actors: window level 2 drawn 51 to 51",
            "actors: window level 0 submitted 90 to 110",
            "actors: window level 1 submitted 60 to 62",
            "actors: window level 2 submitted 40 to 41",
            "actors: window submitted 190 to 213",
            "actors: window left out 0 to 0",
            "actors: window posed 230 to 231",
            "actors: window carried 204 to 240",
            "actors: window beamed 32 to 60",
            "actors: window beamed-left-out 0 to 0",
        ];
        let actors = lines.map(|line| {
            let to = changed.iter().find(|to| named(to) == named(line));
            (*to.unwrap_or(&line)).to_owned()
        });
        for to in changed {
            assert!(actors.iter().any(|line| line == to), "no line counts what {to:?} does");
        }
        let window = WindowReport::Opened(Window { frames: 1200, ..Window::default() });
        ClientReport { actors: actors.to_vec(), window: Some(window), ..ClientReport::default() }
    }

    #[test]
    fn a_told_horde_is_framed_with_its_players_at_the_eye() {
        let expected = Framing {
            levels: vec![127, 76, 51],
            near: 203,
            far: 51,
            every: 2,
            dolls: 2,
            nearest_dolls: 2,
            in_front: vec![0, 60, 40],
        };
        assert_eq!(told_horde(), expected);
        assert_eq!(told_framed(&told_report(&[]), &told_horde()), Ok(()));
        assert_eq!(lit(&told_report(&[]), &told_horde()), Ok(()));
    }

    #[test]
    fn the_told_framing_gate_fails_for_each_thing_that_is_wrong_alone() {
        let wrong = [
            (
                &["actors: window drawn 255 to 256 over 1200 frames"][..],
                "the client drew 255 to 256 actors, not the run's 256 in every frame",
                "one actor too few in a frame",
            ),
            (
                &["actors: window level 0 drawn 128 to 129", "actors: window level 1 drawn 76 to 77"],
                "the client drew 128 to 129 actors at level 0, not within 129 to 129",
                "one zombie crossed from the nearest band into the next",
            ),
            (
                &["actors: window level 1 drawn 75 to 76", "actors: window level 2 drawn 51 to 52"],
                "the client drew 75 to 76 actors at level 1, not within 76 to 76",
                "one zombie crossed from the second band into the last",
            ),
            (
                &["actors: window posed 229 to 231"],
                "the client posed 229 to 231 actors a frame, not within 230 to 231",
                "one posed too few",
            ),
            (
                &["actors: window posed 230 to 232"],
                "the client posed 230 to 232 actors a frame, not within 230 to 231",
                "one posed too many",
            ),
            (
                &["actors: window level 0 submitted 129 to 129", "actors: window level 1 submitted 59 to 62"],
                "the client submitted 59 to 62 actors a frame at level 1, fewer than the 60",
                "one submitted too few at the second level",
            ),
            (
                &["actors: window level 0 submitted 129 to 129", "actors: window level 2 submitted 39 to 41"],
                "the client submitted 39 to 41 actors a frame at level 2, fewer than the 40",
                "one submitted too few at the last level",
            ),
            (
                &["actors: window left out 0 to 1"],
                "the client submitted 1 actors too few in a frame: they stand on the picture",
                "one on the picture left out",
            ),
            (
                &["actors: window carried 203 to 240"],
                "the client carried 203 to 240 zombies over the ground in a frame, not at least 204 of the 254",
                "one walks too few",
            ),
        ];
        for (changed, why, what) in wrong {
            let said = told_framed(&told_report(changed), &told_horde()).expect_err(what);
            assert!(said.starts_with(why), "{what}: {said}");
        }
        for missing in ["actors: window carried ", "actors: window level 1 submitted "] {
            let mut report = told_report(&[]);
            report.actors.retain(|line| !line.starts_with(missing));
            assert_eq!(
                told_framed(&report, &told_horde()),
                Err(format!("the client reported no `{}` line", missing.trim_end()))
            );
        }
        // The client counts zombies alone (`near_lit`): with 31 of them a player's doll in the beam makes no 32nd.
        let dim = told_report(&["actors: window beamed 31 to 60"]);
        assert_eq!(told_framed(&dim, &told_horde()), Ok(()), "the beam is `lit`'s to judge");
        assert_eq!(
            lit(&dim, &told_horde()),
            Err("a beam lit 31 to 60 of the crowd drawn nearest in a frame, not at least 32 of the nearest band's 127"
                .to_owned())
        );
        let hidden = told_report(&["actors: window beamed-left-out 0 to 1"]);
        assert!(lit(&hidden, &told_horde()).is_err(), "a lit zombie left out");
    }

    #[test]
    fn the_beamed_gate_wants_a_beam_listed_in_every_frame() {
        let gate = |frames: &str| {
            beamed(&ClientReport {
                beam_exposure: vec![format!("beam-exposure all (published/listed:frames): {frames}")],
                ..ClientReport::default()
            })
        };
        assert_eq!(gate("0/0:0 1/1:1200"), Ok(()));
        assert_eq!(gate("0/0:3 1/1:1197"), Err("no beam was listed in 3 frames, and one in 1197".to_owned()));
        assert_eq!(gate("0/0:0 1/0:1 1/1:9"), Err("no beam was listed in 1 frames, and one in 9".to_owned()));
        assert_eq!(gate("0/0:0"), Err("no beam was listed in 0 frames, and one in 0".to_owned()));
        assert!(gate("0/0").is_err(), "a word that is no count");
        assert!(beamed(&ClientReport::default()).is_err(), "no line");
    }

    #[test]
    fn the_lit_gate_wants_a_quarter_of_the_nearest_band_beamed_in_every_frame() {
        let framing = told_horde();
        let lines = |lines: &[&str]| ClientReport {
            actors: lines.iter().map(|&line| line.to_owned()).collect(),
            ..ClientReport::default()
        };
        let report = |beamed: &str| lines(&[beamed, "actors: window beamed-left-out 0 to 0"]);
        assert_eq!(lit(&report("actors: window beamed 32 to 60"), &framing), Ok(()));
        // Only the lit count short: the others are as a right run has them.
        assert_eq!(
            lit(
                &lines(&[
                    "actors: window submitted 200 to 202",
                    "actors: window left out 0 to 0",
                    "actors: window beamed 32 to 60",
                    "actors: window beamed-left-out 0 to 1",
                ]),
                &framing
            ),
            Err("the client submitted 1 lit actors too few in a frame: a beam lights their middle in the nearest band"
                .to_owned())
        );
        assert_eq!(
            lit(&lines(&["actors: window beamed 32 to 60"]), &framing),
            Err("the client reported no `actors: window beamed-left-out` line".to_owned())
        );
        assert_eq!(
            lit(&report("actors: window beamed 0 to 60"), &framing),
            Err("a beam lit 0 to 60 of the crowd drawn nearest in a frame, not at least 32 of the nearest band's 127"
                .to_owned()),
            "one frame the beam missed"
        );
        assert_eq!(
            lit(&ClientReport::default(), &framing),
            Err("the client reported no `actors: window beamed` line".to_owned())
        );
    }

    #[test]
    fn the_drawn_lit_gate_wants_all_told_drawn_enough_beamed_in_every_frame_and_the_horde_arrived_in_a_tenth() {
        // `drawn_lit` of a client that drew all 249 and reported these lines besides.
        let judged = |lines: &[&str]| {
            let drawn = [
                "actors: 249 drawn, 0 vertices, 0 triangles, 2 draws, 0 bones",
                "actors: window drawn 249 to 249 over 1200 frames",
                "actors: window left out 0 to 0",
            ];
            let report = ClientReport {
                actors: drawn.iter().chain(lines).map(|&line| line.to_owned()).collect(),
                window: Some(WindowReport::Opened(Window { frames: 1200, ..Window::default() })),
                ..ClientReport::default()
            };
            drawn_lit(&report, 249, 32)
        };
        let (beamed, none_out) = ("actors: window beamed 32 to 90", "actors: window beamed-left-out 0 to 0");
        let arrived = "actors: window arrived 0 to 230 with 9 in 10 over 120 frames";
        assert_eq!(judged(&[beamed, none_out, arrived]), Ok(()));
        assert_eq!(
            judged(&["actors: window beamed 31 to 90", none_out, arrived]),
            Err("a beam lit 31 to 90 of the actors drawn nearest in a frame, not at least 32".to_owned())
        );
        assert_eq!(
            judged(&[beamed, "actors: window beamed-left-out 0 to 1", arrived]),
            Err("the client submitted 1 lit actors too few in a frame: a beam lights their middle in the nearest band"
                .to_owned())
        );
        assert_eq!(
            judged(&[beamed, none_out, "actors: window arrived 0 to 230 with 9 in 10 over 119 frames"]),
            Err("nine in ten of the horde had come to the player in 119 frames, not at least 120 (at most 230 in one)"
                .to_owned())
        );
        assert_eq!(
            judged(&[beamed, none_out, "actors: window arrived 0 to 230"]),
            Err("the client's actors line is unreadable: ".to_owned())
        );
        assert_eq!(judged(&[beamed, none_out]), Err("the client reported no `actors: window arrived` line".to_owned()));
    }

    #[test]
    fn the_builds_asked_gate_says_the_line_and_fails_without_it() {
        let mut out = Vec::new();
        let report = ClientReport { builds_asked: Some(37), ..ClientReport::default() };
        assert_eq!(builds_asked(&report, &mut out), Ok(()));
        assert_eq!(String::from_utf8(out).unwrap(), "builds: 37 asked of the server\n");

        let mut out = Vec::new();
        assert_eq!(
            builds_asked(&ClientReport::default(), &mut out),
            Err("the client reported no `builds:` line".to_owned())
        );
        assert_eq!(String::from_utf8(out).unwrap(), "");
    }

    #[test]
    fn the_cracks_gates_read_the_clients_line_and_want_every_frame() {
        let of = |line: &str| ClientReport::read(line).unwrap();
        let none = of("cracks: 0 to 0 runs, 0 to 0 chunks, 0 to 0 cracks drawn over 90 frames");
        let full = of("cracks: 2 to 300 runs, 64 to 90 chunks, 64 to 64 cracks drawn over 90 frames");
        assert_eq!(uncracked(&none), Ok(()));
        assert_eq!(cracked(&full, 64), Ok(()));
        assert_eq!(uncracked(&full), Err("the client drew 300 cracked runs in a frame of a run with no crack".into()));
        let ladder = of("cracks: 0 to 0 runs, 0 to 0 chunks, 0 to 1 cracks drawn over 90 frames");
        assert_eq!(uncracked(&ladder), Err("the client drew 1 cracks in a frame of a run with no crack".into()));
        for (line, why) in [
            ("0 to 9 runs, 64 to 64 chunks, 64 to 64", "a frame drew 0 cracked runs, fewer than 1"),
            ("9 to 9 runs, 63 to 64 chunks, 64 to 64", "a frame drew 63 cracked chunks, fewer than 64"),
            ("9 to 9 runs, 64 to 64 chunks, 63 to 64", "a frame drew 63 cracks, fewer than 64"),
        ] {
            let report = of(&format!("cracks: {line} cracks drawn over 90 frames"));
            assert_eq!(cracked(&report, 64), Err(why.to_owned()));
        }
        let missing = Err("the client reported no `cracks:` line".to_owned());
        assert_eq!(uncracked(&ClientReport::default()), missing);
        assert_eq!(cracked(&ClientReport::default(), 1), missing);
        let short = of(
            "window: 91 frames over 1000 ms, 91 fps\ncracks: 0 to 0 runs, 0 to 0 chunks, 0 to 0 cracks drawn over 90 frames",
        );
        assert_eq!(
            uncracked(&short),
            Err("the client counted its cracked runs over 90 frames of a measured window of 91".to_owned())
        );
        assert!(ClientReport::read("cracks: many").is_err(), "a line that does not read fails the run");
    }

    #[test]
    fn the_struck_gate_wants_every_frame_to_draw_them_and_one_aimed_at() {
        let of = |line: &str| ClientReport::read(line).unwrap();
        assert_eq!(struck(&of("struck: 2 to 3 plants, one aimed at in 90 of 90 frames"), 2), Ok(()));
        for (line, why) in [
            ("struck: 1 to 2 plants, one aimed at in 90 of 90 frames", "a frame drew 1 struck plants, fewer than 2"),
            ("struck: 2 to 2 plants, one aimed at in 89 of 90 frames", "1 of 90 frames drew no plant as aimed at"),
            (
                "window: 91 frames over 1000 ms, 91 fps\nstruck: 2 to 2 plants, one aimed at in 90 of 90 frames",
                "the client counted its struck plants over 90 frames of a measured window of 91",
            ),
        ] {
            assert_eq!(struck(&of(line), 2), Err(why.to_owned()));
        }
        assert_eq!(struck(&ClientReport::default(), 2), Err("the client reported no `struck:` line".to_owned()));
        assert!(ClientReport::read("struck: many").is_err(), "a line that does not read fails the run");
    }
}
