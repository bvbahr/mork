//! The table of named runs: every measurement, evidence run, check and trial offered through
//! `bundle-run.sh`, with whether it measures, whether it draws and whether the results store keeps
//! it (`deploy.sh`, `scenarios-store.sh`).
//!
//! One source answers both `bundle-run.sh` (`harness runs --list|--measurements|--drawn|--recorded`),
//! `budget.sh`'s `budget_run_measures` (`harness runs measures <run>`) and the gate in-process
//! (`verdict.rs`, `wait.rs`), so moving a run in or out of the measurements moves its wait, its lock,
//! its verdict and its logs check together.

use std::io::Write;

use crate::run::frame_run::{self, FrameRun};
use crate::run::visit_run::{self, VisitRun};
use crate::{Done, Exit, verdict};

/// How a run in `TABLE` executes: through a shell script (until moved) or directly in the harness
/// as a frame check/evidence run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Script,
    Frames(&'static FrameRun),
    Visits(&'static VisitRun),
}

/// One named run in the table: its name, whether it is a measurement, whether it opens a window to
/// draw (so `MORK_SOFTWARE_RENDER=1` without `MORK_DISPLAY` draws it in software, which measures
/// nothing of the GPU, and without either it is refused), whether the results store keeps it, and
/// how it runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub name: &'static str,
    pub measures: bool,
    pub drawn: bool,
    pub recorded: bool,
    pub how: How,
}

impl Run {
    const fn entry(name: &'static str, measures: bool, drawn: bool, recorded: bool) -> Self {
        Self { name, measures, drawn, recorded, how: How::Script }
    }

    const fn frames(name: &'static str, def: &'static FrameRun) -> Self {
        Self { name, measures: false, drawn: true, recorded: false, how: How::Frames(def) }
    }

    /// A drawn evidence run of visits the harness runs itself.
    const fn visits(name: &'static str, def: &'static VisitRun) -> Self {
        Self { name, measures: false, drawn: true, recorded: false, how: How::Visits(def) }
    }

    /// A drawn measurement of visits the harness runs itself, not kept in the results store.
    const fn measured_visits(name: &'static str, def: &'static VisitRun) -> Self {
        Self { name, measures: true, drawn: true, recorded: false, how: How::Visits(def) }
    }

    /// A frame measurement the harness runs itself: drawn, and not kept in the results store.
    const fn measured_frames(name: &'static str, def: &'static FrameRun) -> Self {
        Self { name, measures: true, drawn: true, recorded: false, how: How::Frames(def) }
    }

    /// Whether this run measures in the environment given (`MORK_DISPLAY`, and whether
    /// `MORK_SOFTWARE_RENDER=1`): a measurement measures unless it draws and is drawn in software,
    /// which measures nothing of the GPU; evidence and checks measure nothing.
    pub fn measures_in(self, display: &str, software_render: bool) -> verdict::Measures {
        if !self.measures || (self.drawn && display.is_empty() && software_render) {
            verdict::Measures::Nothing
        } else {
            verdict::Measures::Yes
        }
    }
}

/// Every named run, in the order `bundle-run.sh --list` prints them. The frame check and
/// evidence runs and the frame measurements (`How::Frames`) run directly through
/// `harness run <name>` (`run/frame_run.rs`), as do the visit runs (`How::Visits`,
/// `run/visit_run.rs`); the rest are `How::Script`: glue over the parts that run, which
/// `the_script_runs_are_a_closed_list_that_draws_exactly_when_a_part_draws` holds to a closed list.
///
/// `doll-grounded`, `pitch`, `walkers`, `action` and `first-person` are evidence of the doll (its
/// size against the world, its pitch, its gait as others see it, its strike, itself seen from its
/// eyes); `cracks-look` and `cracks-look-night` of the cracks of damaged blocks; `sky-day` and
/// `sky-night` of the sky at noon and at midnight, `sky-day-enclosed` and `sky-night-enclosed` of
/// an unlit tunnel then; `glow` and `glow-unlit` of a player by night with
/// the glowstick and without, `glow-cave` and `glow-cave-unlit` the same in a hollow under rock,
/// `glow-cave-day` `glow-cave` by day in fog, `glow-hand` of a player that took a dimmer glowstick
/// into its hand, `glow-roof` of one with the glowstick on a roof of slants and `glow-slates` of one on
/// its trim, `glow-beam` one that took the
/// flashlight (`glow-beam-own` the windowed client's own, both also over coarser terrain);
/// `wood-light` and `wood-light-beam` of a wood by day and by night in a flashlight, and `wood-light-lamp` of a tree
/// and a rock beside a standing lamp by night, and `yard-light`, `yard-light-night` and `yard-light-lamp` of the ground
/// along a house's walls by day, by night and by a glowstick, `tunnel-lamp` of a road's tunnel by one, and `still-light`
/// of the still view it is given and `still-marks` of one with marks of damage, their light judged by the never-darker
/// check; `darkened-terrain`, `darkened-actors`, `darkened-plants`, `darkened-plants-beam` and
/// `darkened-plants-lamp` of that check failing a picture darkened on purpose, the last two by a
/// flashlight and by lamps that leave the plants dark; and `coarse-look-48` and `coarse-look-32` of
/// the terrain by day with its coarse rings from 48 and 96 m and from 32 and 64 m.
pub const TABLE: &[Run] = &[
    // Measured scenarios, kept in the results store (scenarios-store.sh).
    Run::entry("scenarios", true, true, true),
    Run::entry("scenario-world", true, false, true),
    // Frame measurements.
    Run::measured_frames("frame", &frame_run::FRAME),
    Run::measured_frames("frame-unsynced", &frame_run::FRAME_UNSYNCED),
    Run::measured_frames("frame-players", &frame_run::FRAME_PLAYERS),
    Run::measured_frames("frame-eyes", &frame_run::FRAME_EYES),
    Run::measured_frames("frame-walk", &frame_run::FRAME_WALK),
    Run::measured_frames("frame-build", &frame_run::FRAME_BUILD),
    Run::measured_frames("frame-beam", &frame_run::FRAME_BEAM),
    Run::measured_frames("frame-beam-night", &frame_run::FRAME_BEAM_NIGHT),
    Run::measured_frames("frame-beam-glow", &frame_run::FRAME_BEAM_GLOW),
    Run::measured_frames("frame-beams", &frame_run::FRAME_BEAMS),
    Run::measured_frames("frame-beams-coarse", &frame_run::FRAME_BEAMS_COARSE),
    Run::measured_frames("frame-beam-near", &frame_run::FRAME_BEAM_NEAR),
    Run::measured_frames("frame-beam-glow-near", &frame_run::FRAME_BEAM_GLOW_NEAR),
    Run::measured_frames("frame-wall", &frame_run::FRAME_WALL),
    Run::measured_frames("frame-cracks-wall", &frame_run::FRAME_CRACKS_WALL),
    Run::measured_frames("frame-cracks-scattered", &frame_run::FRAME_CRACKS_SCATTERED),
    Run::measured_frames("frame-struck-near", &frame_run::FRAME_STRUCK_NEAR),
    Run::measured_frames("frame-struck-near-night", &frame_run::FRAME_STRUCK_NEAR_NIGHT),
    Run::measured_frames("frame-struck-wood", &frame_run::FRAME_STRUCK_WOOD),
    Run::measured_frames("frame-struck-wood-night", &frame_run::FRAME_STRUCK_WOOD_NIGHT),
    Run::measured_frames("horde-d256-night-lit", &frame_run::HORDE_D256_NIGHT_LIT),
    Run::measured_frames("crowd", &frame_run::CROWD),
    Run::measured_frames("chase", &frame_run::CHASE),
    Run::measured_frames("crowd-d128", &frame_run::CROWD_D128),
    Run::measured_frames("crowd-d128-night", &frame_run::CROWD_D128_NIGHT),
    Run::measured_frames("crowd-d256", &frame_run::CROWD_D256),
    Run::measured_frames("crowd-d256-night", &frame_run::CROWD_D256_NIGHT),
    Run::measured_frames("crowd-d256-near", &frame_run::CROWD_D256_NEAR),
    Run::measured_frames("crowd-d256-night-near", &frame_run::CROWD_D256_NIGHT_NEAR),
    Run::measured_frames("crowd-d256-night-near-lit", &frame_run::CROWD_D256_NIGHT_NEAR_LIT),
    Run::measured_frames("crowd-d128-told", &frame_run::CROWD_D128_TOLD),
    Run::measured_frames("new-ground-d256-night-lit", &frame_run::NEW_GROUND_D256_NIGHT_LIT),
    Run::measured_frames("crowd-d256-told-near", &frame_run::CROWD_D256_TOLD_NEAR),
    Run::measured_frames("crowd-d256-told-night-near-lit", &frame_run::CROWD_D256_TOLD_NIGHT_NEAR_LIT),
    Run::measured_frames("town-street-night-lit", &frame_run::TOWN_STREET_NIGHT_LIT),
    Run::measured_frames("town-street-walk", &frame_run::TOWN_STREET_WALK),
    Run::measured_frames("town-street-walk-1080", &frame_run::TOWN_STREET_WALK_1080),
    Run::measured_frames("village-walk", &frame_run::VILLAGE_WALK),
    Run::measured_frames("border-walk", &frame_run::BORDER_WALK),
    Run::measured_frames("join-quit", &frame_run::JOIN_QUIT),
    // Drawn evidence and checks.
    Run::frames("doll-grounded", &frame_run::DOLL_GROUNDED),
    Run::frames("pitch", &frame_run::PITCH),
    Run::frames("walkers", &frame_run::WALKERS),
    Run::frames("action", &frame_run::ACTION),
    Run::visits("first-person", &visit_run::FIRST_PERSON),
    Run::frames("sky-day", &frame_run::SKY_DAY),
    Run::frames("sky-night", &frame_run::SKY_NIGHT),
    Run::frames("sky-day-enclosed", &frame_run::SKY_DAY_ENCLOSED),
    Run::frames("sky-night-enclosed", &frame_run::SKY_NIGHT_ENCLOSED),
    Run::frames("glow", &frame_run::GLOW),
    Run::frames("glow-unlit", &frame_run::GLOW_UNLIT),
    Run::frames("glow-cave", &frame_run::GLOW_CAVE),
    Run::frames("glow-cave-unlit", &frame_run::GLOW_CAVE_UNLIT),
    Run::frames("glow-cave-day", &frame_run::GLOW_CAVE_DAY),
    Run::frames("glow-hand", &frame_run::GLOW_HAND),
    Run::frames("glow-roof", &frame_run::GLOW_ROOF),
    Run::frames("glow-slates", &frame_run::GLOW_SLATES),
    Run::frames("glow-beam", &frame_run::GLOW_BEAM),
    Run::frames("glow-beam-own", &frame_run::GLOW_BEAM_OWN),
    Run::frames("glow-beam-coarse", &frame_run::GLOW_BEAM_COARSE),
    Run::frames("glow-beam-own-coarse", &frame_run::GLOW_BEAM_OWN_COARSE),
    Run::frames("cracks-look", &frame_run::CRACKS_LOOK),
    Run::frames("cracks-look-night", &frame_run::CRACKS_LOOK_NIGHT),
    Run::frames("coarse-look-48", &frame_run::COARSE_LOOK_48),
    Run::frames("coarse-look-32", &frame_run::COARSE_LOOK_32),
    Run::frames("wood-light", &frame_run::WOOD_LIGHT),
    Run::frames("wood-light-beam", &frame_run::WOOD_LIGHT_BEAM),
    Run::frames("wood-light-lamp", &frame_run::WOOD_LIGHT_LAMP),
    Run::frames("yard-light", &frame_run::YARD_LIGHT),
    Run::frames("yard-light-night", &frame_run::YARD_LIGHT_NIGHT),
    Run::frames("yard-light-lamp", &frame_run::YARD_LIGHT_LAMP),
    Run::frames("tunnel-lamp", &frame_run::TUNNEL_LAMP),
    Run::frames("still-light", &frame_run::STILL_LIGHT),
    Run::frames("still-marks", &frame_run::STILL_MARKS),
    Run::frames("darkened-terrain", &frame_run::DARKENED_TERRAIN),
    Run::frames("darkened-actors", &frame_run::DARKENED_ACTORS),
    Run::frames("darkened-plants", &frame_run::DARKENED_PLANTS),
    Run::frames("darkened-plants-beam", &frame_run::DARKENED_PLANTS_BEAM),
    Run::frames("darkened-plants-lamp", &frame_run::DARKENED_PLANTS_LAMP),
    // Other drawn measurements.
    Run::measured_frames("dig", &frame_run::DIG),
    Run::measured_visits("ui-screen", &visit_run::UI_SCREEN),
    Run::measured_visits("shot", &visit_run::SHOT),
    // Headless check and world measurement.
    Run::entry("client-test", false, false, false),
    Run::entry("world", true, false, false),
    // Trials.
    Run::entry("trial-actors", true, true, false),
    Run::entry("trial-view", true, true, false),
    Run::entry("trial-players", true, false, false),
];

/// Which slice of `TABLE` `harness runs` prints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    All,
    Measurements,
    Drawn,
    Recorded,
}

impl List {
    pub fn parse(flag: &str) -> Result<Self, Exit> {
        match flag {
            "--list" => Ok(Self::All),
            "--measurements" => Ok(Self::Measurements),
            "--drawn" => Ok(Self::Drawn),
            "--recorded" => Ok(Self::Recorded),
            _ => Err(Exit::usage()),
        }
    }

    fn includes(self, run: Run) -> bool {
        match self {
            Self::All => true,
            Self::Measurements => run.measures,
            Self::Drawn => run.drawn,
            Self::Recorded => run.recorded,
        }
    }
}

/// Looks up a run by name in `TABLE`.
pub fn find(name: &str) -> Option<&'static Run> {
    TABLE.iter().find(|run| run.name == name)
}

/// Looks up a run by name, exiting 2 when it is not in `TABLE`.
pub fn lookup(name: &str) -> Result<&'static Run, Exit> {
    find(name).ok_or_else(|| Exit {
        status: 2,
        said: Some(format!("harness runs: unknown run '{name}'; harness runs --list names the runs")),
    })
}

/// The display environment that decides whether a drawn measurement measures: `MORK_DISPLAY` and
/// whether `MORK_SOFTWARE_RENDER=1`.
pub fn env_display() -> (String, bool) {
    let display = std::env::var("MORK_DISPLAY").unwrap_or_default();
    let software = std::env::var("MORK_SOFTWARE_RENDER").ok().as_deref() == Some("1");
    (display, software)
}

/// Whether the named run measures in this process's environment; exits 2 for an unknown name.
pub fn measures_in_env(name: &str) -> Result<verdict::Measures, Exit> {
    let run = lookup(name)?;
    let (display, software) = env_display();
    Ok(run.measures_in(&display, software))
}

/// Prints the names of the runs selected by `kind`, one per line.
pub fn list(kind: List, out: &mut dyn Write) -> Done {
    for &run in TABLE {
        if kind.includes(run) {
            writeln!(out, "{}", run.name)?;
        }
    }
    Ok(())
}

/// Exits 0 when `name` measures in this process's environment, 1 when it measures nothing, and 2
/// when `name` is not in `TABLE`.
pub fn measures_command(name: &str) -> Done {
    match measures_in_env(name)? {
        verdict::Measures::Yes => Ok(()),
        verdict::Measures::Nothing => Err(Exit::status(1)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stamp::tests::work;
    use crate::verdict::Measures::{Nothing, Yes};
    use crate::wait::{self, Wait};
    use std::collections::BTreeSet;
    use std::fs;
    use std::os::fd::AsRawFd;
    use std::time::Duration;

    #[test]
    fn every_run_in_the_table_is_unique_and_recorded_runs_measure() {
        let mut seen = BTreeSet::new();
        for run in TABLE {
            assert_ne!(run.name, "");
            assert!(seen.insert(run.name), "duplicate run {}", run.name);
            if run.recorded {
                assert!(run.measures, "recorded run {} must measure", run.name);
            }
        }
        assert!(find("frames").is_none());
        assert_eq!(lookup("frames").unwrap_err().status, 2);
    }

    #[test]
    fn the_lists_filter_the_table_by_flag() {
        let listed = |kind| {
            let mut out = Vec::new();
            list(kind, &mut out).unwrap();
            String::from_utf8(out).unwrap().lines().map(str::to_owned).collect::<Vec<_>>()
        };
        assert_eq!(listed(List::All).len(), TABLE.len());
        assert_eq!(listed(List::Recorded), vec!["scenarios", "scenario-world"]);
        let measurements = listed(List::Measurements);
        assert!(measurements.contains(&"frame".to_owned()));
        assert!(measurements.contains(&"world".to_owned()));
        assert!(measurements.contains(&"trial-players".to_owned()));
        assert!(!measurements.contains(&"doll-grounded".to_owned()));
        assert!(!measurements.contains(&"client-test".to_owned()));
        let drawn = listed(List::Drawn);
        assert!(drawn.contains(&"frame".to_owned()));
        assert!(drawn.contains(&"doll-grounded".to_owned()));
        assert!(drawn.contains(&"trial-view".to_owned()));
        assert!(!drawn.contains(&"scenario-world".to_owned()));
        assert!(!drawn.contains(&"world".to_owned()));
        assert!(!drawn.contains(&"client-test".to_owned()));
        assert!(!drawn.contains(&"trial-players".to_owned()));
    }

    /// Every window opens through a table entry: a frames or visits entry draws by construction, and the
    /// script entries left are glue over parts that are held to the parts' own answer, so a part that
    /// starts drawing cannot leave its parent off the drawn list, nor a new drawing script into the table
    /// unclassified.
    #[test]
    fn the_script_runs_are_a_closed_list_that_draws_exactly_when_a_part_draws() {
        use crate::scenarios;
        use crate::trial::plan::Kind;
        use crate::trial::rung;

        let scripts: BTreeSet<&str> = TABLE.iter().filter(|run| run.how == How::Script).map(|run| run.name).collect();
        let classified = BTreeSet::from([
            "scenarios",
            "scenario-world",
            "world",
            "client-test",
            "trial-actors",
            "trial-view",
            "trial-players",
        ]);
        assert_eq!(scripts, classified, "a script run is classified here before it is added to the table");

        let drawn = |name: &str| find(name).unwrap().drawn;
        for scenario in ["scenarios", "scenario-world"] {
            let any_part = scenarios::parts(scenario).unwrap().iter().any(|part| part.drawn());
            assert_eq!(drawn(scenario), any_part, "{scenario} draws exactly when a part of it does");
        }
        for kind in Kind::ALL {
            let rung_run = rung::run_name(kind);
            assert_eq!(
                drawn(&format!("trial-{}", kind.name())),
                find(rung_run).unwrap().drawn,
                "a {} trial draws exactly when its rung's run, {rung_run}, does",
                kind.name()
            );
        }
        assert!(!drawn("world") && !drawn("client-test"), "the world and the headless client draw nothing");

        for run in TABLE.iter().filter(|run| run.how != How::Script) {
            assert!(run.drawn, "{} is a frames or visits run, which draws", run.name);
        }
    }

    #[test]
    fn whether_a_run_measures_follows_the_table_and_the_display_environment() {
        let answer = |name: &str, display: &str, software: bool| find(name).unwrap().measures_in(display, software);
        assert_eq!(answer("frame", ":0", false), Yes);
        assert_eq!(answer("crowd", ":0", true), Yes);
        assert_eq!(answer("doll-grounded", ":0", false), Nothing);
        assert_eq!(answer("pitch", ":0", false), Nothing);
        assert_eq!(answer("frame", "", true), Nothing);
        assert_eq!(answer("doll-grounded", "", true), Nothing);
        assert_eq!(answer("scenario-world", "", false), Yes);
        assert_eq!(answer("scenario-world", "", true), Yes);
        assert_eq!(answer("scenarios", ":0", false), Yes);
        assert_eq!(answer("scenarios", "", true), Nothing);
        assert_eq!(answer("world", "", true), Yes);
        assert_eq!(answer("shot", ":0", false), Yes);
        assert_eq!(answer("shot", "", true), Nothing);
        assert_eq!(answer("client-test", "", false), Nothing);
        assert_eq!(answer("trial-view", ":0", false), Yes);
        assert_eq!(answer("trial-view", "", true), Nothing);
        assert_eq!(answer("trial-actors", "", true), Nothing);
        assert_eq!(answer("trial-players", "", true), Yes);
    }

    /// Taking a run out of the measurements moves its wait, its lock and its verdict together:
    /// `world` in `TABLE` voids off performance on the wait without taking the lock and voids on a
    /// loaded stamp; the same entry with `measures: false` does not wait, still takes the lock
    /// exclusively when given one, and is not judged (replacing `measure-test.sh`'s `reclassed`
    /// cases).
    #[test]
    fn a_run_taken_out_of_the_measurements_neither_waits_nor_is_judged() {
        let folder = work("reclassed");
        let lock = folder.join("measure.lock");
        fs::write(&lock, "").unwrap();
        let mine = fs::File::options().append(true).open(&lock).unwrap();
        let busy = verdict::tests::judged_stamp(&folder, "busy.stamp", "performance", 28.16);

        let world = *find("world").unwrap();
        let wait = Wait::for_test(world.name, 7.0, 0, Some((&lock, mine.as_raw_fd())), Duration::ZERO);
        // Quiet, so that the governor alone can void the wait.
        let mut host = wait::tests::made("powersave", &[0.5]);
        let wait_exit = wait::run_wait_for(world, "", false, &wait, &mut host, &mut Vec::new()).unwrap_err();
        assert_eq!(wait_exit.status, verdict::VOID, "world in measurements voids on wait off performance");
        assert_eq!(crate::lock::held(&lock), crate::lock::Held::None, "void wait did not take the lock");

        let verdict_exit =
            verdict::run_verdict_for(world, &busy, "", "", "", false, "", &|| Ok(7.0), &mut Vec::new()).unwrap_err();
        assert_eq!(verdict_exit.status, verdict::VOID, "world in measurements voids on a loaded stamp");

        let reclassed = Run { measures: false, ..world };
        let mut host = wait::tests::made("powersave", &[50.0]);
        wait::run_wait_for(reclassed, "", false, &wait, &mut host, &mut Vec::new())
            .expect("world taken out of measurements does not wait");
        assert_eq!(
            crate::lock::held(&lock),
            crate::lock::Held::Exclusive,
            "world taken out of measurements still takes the lock exclusively"
        );
        verdict::run_verdict_for(reclassed, &busy, "", "", "", false, "", &|| Ok(7.0), &mut Vec::new())
            .expect("world taken out of measurements is not judged");
    }
}
