//! What a measured frame run must show on top of the frames' own gates (`src/frames.rs`), read off
//! its client's `ClientReport`: a walk that walked, builds that were predicted, builds that were
//! asked. Each gate returns the words of its failure, which the run reports as a frame gate's.
//!
//! Its text is the client's report lines' (`capi/src/walk_report.rs`, `client/src/window_main.c`),
//! which `capi`'s agreement tests hold to these gates.

use std::io::Write;

use crate::report::ClientReport;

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

/// What a run of a server's crowd must show: that the client drew all `expected` actors the server told in every frame
/// of its measured window (the fewest and the most both, `actors: window drawn <fewest> to <most> over <n> frames`) and
/// in its last upload (`actors: <n> drawn, ...`), where a told actor missed or one too many for part of the window
/// would pass a frame budget unseen.
pub fn drawn(report: &ClientReport, expected: u64) -> Result<(), String> {
    let unreadable = |line: &str| format!("the client's actors line is unreadable: {line}");
    let line = report
        .actors
        .iter()
        .find(|line| line.starts_with("actors: window drawn "))
        .ok_or("the client reported no `actors: window drawn` line")?;
    let (fewest, most) = line
        .strip_prefix("actors: window drawn ")
        .and_then(|rest| rest.split_once(" to "))
        .and_then(|(fewest, rest)| {
            Some((fewest.parse::<u64>().ok()?, rest.split_once(" over ")?.0.parse::<u64>().ok()?))
        })
        .ok_or_else(|| unreadable(line))?;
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
    if last == expected {
        Ok(())
    } else {
        Err(format!("the client drew {last} actors in its last upload, not the {expected} the server told"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::{BuildsReport, WalkCounts, WalkMoving};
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
            ..ClientReport::default()
        };
        let last = "actors: 128 drawn, 306588 vertices, 114240 triangles, 2 draws, 6400 bones";
        let few = "actors: 127 drawn, 0 vertices, 0 triangles, 0 draws, 0 bones";
        let all = report(&[last, "actors: kind 2 drawn 126", "actors: window drawn 128 to 128 over 3316 frames"]);
        assert_eq!(drawn(&all, 128), Ok(()));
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
            drawn(&report(&[few, "actors: window drawn 128 to 128 over 9 frames"]), 128),
            Err("the client drew 127 actors in its last upload, not the 128 the server told".to_owned())
        );
        assert_eq!(drawn(&report(&[last]), 128), Err("the client reported no `actors: window drawn` line".to_owned()));
        assert_eq!(
            drawn(&report(&["actors: window drawn 128 to 128 over 9 frames"]), 128),
            Err("the client reported no `actors: <n> drawn` line".to_owned())
        );
        assert_eq!(
            drawn(&report(&["actors: window drawn many to 128 over 9 frames"]), 128),
            Err("the client's actors line is unreadable: actors: window drawn many to 128 over 9 frames".to_owned())
        );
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
}
