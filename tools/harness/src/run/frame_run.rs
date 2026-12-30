//! Frame runs: the check and evidence runs (`doll-grounded`, `glow*`, `sky-*`, `darkened-*`,
//! `coarse-look-*`) and the measured ones (`frame`, `dig`, `frame-players` and the rest of that
//! family): definitions in the harness's run table (`runs.rs`) and their supervised runner over
//! `run::gate`, `server::{Server, Player}`, `window::WindowClient` and `frames::judge`.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use crate::frame_gates;
use crate::frames::{self, JudgeOptions, Mode, Sync};
use crate::layout::{Layout, Variant};
use crate::process::{self, Supervisor};
use crate::report::{CheckViewpoint, ClientReport};
use crate::run::common::{Cause, Failure, finish_client, refuse_without_display, report_err, require_unpacked_assets};
use crate::run::gate::{self, Shot, StampedRun};
use crate::run::guards::{
    ClientTiming, SLOWEST_DRAWN_FRAME, ServerTiming, client_guard, server_guard, visit_span, visit_waits,
};
use crate::server::{DataDir, Player, SEATED_TICKS, Server, ServerOptions};
use crate::trial::DEPLOY_TARGET;
use crate::window::{self, Assets, DisplayTarget, PlayerFolder, ViewTiming, WindowClient, WindowOptions};
use crate::{Done, Exit, runs, sys, verdict};

/// Light-check requirements for a check run (`D-XDQ52J3CWCCNGQVL`, `D-YFHP4XFISQ2KNXGW`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Check {
    /// Kinds of pixel that some viewpoint must have judged.
    pub needs: &'static [&'static str],
    /// Kinds, and how many pixels of each every viewpoint must have judged at least.
    pub floors: &'static [(&'static str, u64)],
    pub darken: Option<&'static str>,
}

/// How long a run's visit listens to the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Length {
    /// Server ticks the client asks for with `--ticks`.
    Ticks(u64),
    /// The visit of its content: the client asks for no ticks and quits once its camera has reached
    /// the last viewpoint, its measured window has closed and it has left.
    Window,
}

impl Length {
    /// The judge's mode for a visit of this length.
    const fn mode(self) -> Mode {
        match self {
            Self::Ticks(_) => Mode::Ticks,
            Self::Window => Mode::Window,
        }
    }

    /// Ticks the client is asked for, none of a window visit.
    const fn ticks(self) -> Option<u64> {
        match self {
            Self::Ticks(ticks) => Some(ticks),
            Self::Window => None,
        }
    }
}

/// What the windowed client shoots: every viewpoint of its content, or the world from its player's
/// eyes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shots {
    Viewpoints,
    Eyes,
}

/// The timings the judge wants only of a visit with work for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnWork {
    /// `frames::REPORTED_ON_WORK_TIMINGS` for a visit of ticks, none for a measured window.
    ByMode,
    Only(&'static [&'static str]),
}

/// What a run must show on top of the judge's gates, read from its client's log once the judge
/// passed (`frame_gates`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunGates {
    None,
    /// The windowed player walked more than `least_path_m` metres, and its replays were compared while it did.
    Walk {
        least_path_m: u32,
    },
    /// As `Walk`, and the walk turned back with the squares' work in its frames (`frame_gates::border_walked`).
    BorderWalk {
        least_path_m: u32,
    },
    /// The windowed player predicted a build, had an outcome land and ran an overlay job.
    Build,
    /// The client reported the builds it asked of the server, which the run prints.
    BuildsAsked,
    /// The client left and joined again this many times (`frame_gates::rejoined`).
    Rejoined(u64),
    /// The client drew this many actors in its last upload: all the server told.
    Drawn(u64),
    /// `Drawn(expected)`, in every frame of the window a beam lit at least `least_beamed` nearest-level actors, and in
    /// a tenth of its frames nine in ten of the horde had come to the player.
    DrawnLit {
        expected: u64,
        least_beamed: u64,
    },
    /// In every frame of the measured window the client drew the levels, and posed the share, that its content frames
    /// its crowd to.
    Framed,
    /// `Framed`, and in every frame of the window a beam lit a share of the framing's nearest band.
    Lit,
    /// `Framed` for a horde of `horde` the server tells, whose players stand in the nearest band: in every frame of
    /// the window the client also submitted each farther band's share in front of the eye and carried at least four
    /// fifths of the horde over the ground, and, when `lit`, a beam lit a share of the nearest band.
    ToldFramed {
        horde: u64,
        lit: bool,
    },
    /// In every frame a beam was listed for what the client drew: the light in the player's hand shone all along.
    Beamed,
    /// In no frame the client drew a cracked run.
    Uncracked,
    /// In every frame the client drew cracked runs of at least `chunks` chunks, with all the cracks it holds.
    Cracked {
        chunks: u64,
    },
    /// In every frame the client drew at least `plants` struck plants, and one as aimed at.
    Struck {
        plants: u64,
    },
}

/// The most GPU time a visit may take on the reference machine, and the content sets of whose visits by a run it is
/// held: a run that takes a set's name holds no other set to a budget made for some.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budgeted {
    pub sets: &'static [&'static str],
    pub most: frame_gates::GpuBudget,
}

/// The words a run takes after its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arguments {
    None,
    /// `[ticks [content set]]`.
    TicksSet,
    /// `[ticks]`.
    Ticks,
    /// `[ticks | content set]`: a count is a visit of that many ticks on the run's set, a name the
    /// window visit of that set.
    TicksOrSet,
    /// `[actors]`: the crowd's size, passed to the client as `--actors`.
    Actors,
}

impl Arguments {
    const fn usage(self) -> &'static str {
        match self {
            Self::None => "",
            Self::TicksSet => " [ticks [content set]]",
            Self::Ticks => " [ticks]",
            Self::TicksOrSet => " [ticks | content set]",
            Self::Actors => " [actors]",
        }
    }
}

/// Whether a word is a whole number, as a count is written.
pub fn is_count(word: &str) -> bool {
    !word.is_empty() && word.bytes().all(|byte| byte.is_ascii_digit())
}

/// Static definition of a frame run in `runs::TABLE`: the check and evidence runs, and the
/// measured ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameRun {
    /// The content set the server and the client run on, unless the run's words name another.
    pub set: &'static str,
    /// How long the visit lasts, unless the run's words say another.
    pub length: Length,
    /// Whether the client waits on the display's refresh.
    pub sync: Sync,
    pub shots: Shots,
    /// Each headless player that joins before the windowed client, as its client arguments.
    pub seats: &'static [&'static [&'static str]],
    /// Arguments of the server beyond those the harness builds.
    pub server_args: &'static [&'static str],
    pub client_args: &'static [&'static str],
    /// Whether the windowed client runs `--settle`, which adds waits to its visit.
    pub settle: bool,
    pub on_work: OnWork,
    /// Whether the judge wants the flashlights' beam exposure lines.
    pub beam_exposure: bool,
    pub gates: RunGates,
    pub budget: Option<Budgeted>,
    pub arguments: Arguments,
    pub check: Option<Check>,
}

/// What a run does once its words are read: the set, the length and the arguments the definition's
/// defaults give way to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Visit {
    pub set: String,
    pub length: Length,
    pub extra_client_args: Vec<String>,
}

/// The run's visit from the words after its name, refused with exit 2 and the run's usage when
/// they do not read as its `Arguments`.
pub fn visit(name: &str, def: &FrameRun, words: &[&str]) -> Result<Visit, Exit> {
    let usage = || Exit { status: 2, said: Some(format!("usage: harness run {name}{}", def.arguments.usage())) };
    let ticks_of = |word: &str| match word.parse::<u64>() {
        Ok(ticks) if is_count(word) && ticks > 0 => Ok(Length::Ticks(ticks)),
        _ => Err(usage()),
    };
    let own = Visit { set: def.set.to_owned(), length: def.length, extra_client_args: Vec::new() };
    match (def.arguments, words) {
        (_, []) => Ok(own),
        (Arguments::TicksSet | Arguments::Ticks, [ticks]) => Ok(Visit { length: ticks_of(ticks)?, ..own }),
        (Arguments::TicksSet, [ticks, set]) if !set.is_empty() => {
            Ok(Visit { set: (*set).to_owned(), length: ticks_of(ticks)?, ..own })
        }
        (Arguments::TicksOrSet, [word]) if is_count(word) => Ok(Visit { length: ticks_of(word)?, ..own }),
        (Arguments::TicksOrSet, [set]) if !set.is_empty() => {
            Ok(Visit { set: (*set).to_owned(), length: Length::Window, ..own })
        }
        (Arguments::Actors, [actors]) if is_count(actors) && actors.parse::<u32>().is_ok() => {
            Ok(Visit { extra_client_args: vec!["--actors".to_owned(), (*actors).to_owned()], ..own })
        }
        _ => Err(usage()),
    }
}

const IDLE: &[&str] = &[];
const CAVE_WALK: &[&str] = &["--hold", "forward", "--pace", "0.3"];
const HAND_1: &[&str] = &["--hand", "1"];
const LAMP_BUILDER: &[&str] = &["--place-every", "30", "--pitch", "-0.15"];

const BASE: FrameRun = FrameRun {
    set: "",
    length: Length::Ticks(300),
    sync: Sync::Synced,
    shots: Shots::Viewpoints,
    seats: &[],
    server_args: &[],
    client_args: &[],
    settle: false,
    on_work: OnWork::ByMode,
    beam_exposure: false,
    gates: RunGates::None,
    budget: None,
    arguments: Arguments::None,
    check: None,
};

pub const DOLL_GROUNDED: FrameRun = FrameRun { set: "doll-grounded", seats: &[IDLE], ..BASE };

// The evidence of the doll as others see it. Each seat is a headless player joining in turn, so that it
// takes the next seat its set frames; the windowed client, the last to join, flies the set's viewpoints
// and shoots them.
//
// Three players hold a pitch each, up, level and down.
pub const PITCH: FrameRun =
    FrameRun { set: "pitch", seats: &[&["--pitch", "0.2"], &["--pitch", "0"], &["--pitch", "-0.2"]], ..BASE };

// (D-CASPI7AZT5UZOQAZ) Six players, each holding the keys of one way of moving: standing, stepping sideways, walking, backing
// away, jumping where it stands and running. A walk is 0.3 of the way, about the doll's walk gait's 1.5 m/s
// of the 5 m/s the keys make all the way. One that goes somewhere also turns, so that it goes round within
// its viewpoint: turning right when backing away, so that it goes round on the side one going forward
// does. The jumper stays where it stands, as a jump's way in the air is not held to a circle.
pub const WALKERS: FrameRun = FrameRun {
    set: "walkers",
    seats: &[
        IDLE,
        &["--hold", "right,turn-left", "--pace", "0.3"],
        &["--hold", "forward,turn-left", "--pace", "0.3"],
        &["--hold", "back,turn-right", "--pace", "0.3"],
        &["--hold", "jump"],
        &["--hold", "forward,turn-left"],
    ],
    ..BASE
};

// Two players build at the ground ahead of them, every few server ticks at differing beats, between them
// a third who stands by.
pub const ACTION: FrameRun = FrameRun {
    set: "action",
    seats: &[
        &["--break-every", "7", "--place-every", "11"],
        &["--pitch", "0"],
        &["--place-every", "7", "--break-every", "10"],
    ],
    ..BASE
};

pub const GLOW: FrameRun = FrameRun {
    set: "glow",
    seats: &[IDLE],
    check: Some(Check { needs: &["carried", "actors"], floors: &[], darken: None }),
    ..BASE
};
pub const GLOW_UNLIT: FrameRun = FrameRun {
    set: "glow-unlit",
    seats: &[IDLE],
    check: Some(Check { needs: &["actors"], floors: &[], darken: None }),
    ..BASE
};
pub const GLOW_CAVE: FrameRun = FrameRun {
    set: "glow-cave",
    seats: &[CAVE_WALK],
    check: Some(Check { needs: &["carried", "actors"], floors: &[], darken: None }),
    ..BASE
};
pub const GLOW_CAVE_UNLIT: FrameRun = FrameRun {
    set: "glow-cave-unlit",
    seats: &[CAVE_WALK],
    check: Some(Check { needs: &["actors"], floors: &[], darken: None }),
    ..BASE
};
pub const GLOW_CAVE_DAY: FrameRun = FrameRun {
    set: "glow-cave-day",
    length: Length::Ticks(600),
    seats: &[CAVE_WALK],
    check: Some(Check { needs: &["carried", "actors"], floors: &[], darken: None }),
    ..BASE
};
pub const GLOW_HAND: FrameRun = FrameRun {
    set: "glow-hand",
    seats: &[HAND_1],
    check: Some(Check { needs: &["carried", "actors"], floors: &[], darken: None }),
    ..BASE
};
/// What each view of `GLOW_ROOF` judges at least, of a frame's 921,600 pixels: about half of what the view that shows
/// fewer of a kind has of it (658,569 slopes, and 13,625 of them brightest by the glowstick).
const GLOW_ROOF_FLOORS: &[(&str, u64)] = &[("slopes", 300_000), ("slopes-carried", 7_000)];
/// The same of `GLOW_SLATES`.
const GLOW_SLATES_FLOORS: &[(&str, u64)] = &[("trims", 300_000)];
// On a roof of slants, close by, which the glowstick on it lights: a view that shows few of their slopes, or few that
// the carried light reaches, proves little of them.
pub const GLOW_ROOF: FrameRun = FrameRun {
    set: "glow-roof",
    seats: &[IDLE],
    check: Some(Check { needs: &["carried", "actors"], floors: GLOW_ROOF_FLOORS, darken: None }),
    ..BASE
};
/// The same roof with its trim on.
pub const GLOW_SLATES: FrameRun = FrameRun {
    set: "glow-slates",
    check: Some(Check { needs: &["carried", "actors"], floors: GLOW_SLATES_FLOORS, darken: None }),
    ..GLOW_ROOF
};
// Two seats: the first holds the flashlight and the second stands in its cone so actor pixels are beamed.
pub const GLOW_BEAM: FrameRun = FrameRun {
    set: "glow-beam",
    seats: &[HAND_1, IDLE],
    check: Some(Check { needs: &["beamed", "actors"], floors: &[], darken: None }),
    ..BASE
};
pub const GLOW_BEAM_COARSE: FrameRun = FrameRun {
    set: "glow-beam-coarse",
    seats: &[HAND_1, IDLE],
    check: Some(Check { needs: &["beamed", "coarse-beamed", "actors"], floors: &[], darken: None }),
    ..BASE
};
pub const GLOW_BEAM_OWN: FrameRun = FrameRun {
    set: "glow-beam-own",
    client_args: HAND_1,
    check: Some(Check { needs: &["beamed", "actors"], floors: &[], darken: None }),
    ..BASE
};
pub const GLOW_BEAM_OWN_COARSE: FrameRun = FrameRun {
    set: "glow-beam-coarse",
    client_args: HAND_1,
    check: Some(Check { needs: &["beamed", "coarse-beamed", "actors"], floors: &[], darken: None }),
    ..BASE
};

pub const SKY_DAY: FrameRun =
    FrameRun { set: "day", check: Some(Check { needs: &["lit"], floors: &[], darken: None }), ..BASE };
pub const SKY_NIGHT: FrameRun =
    FrameRun { set: "night", check: Some(Check { needs: &["lit"], floors: &[], darken: None }), ..BASE };
pub const SKY_DAY_ENCLOSED: FrameRun =
    FrameRun { set: "day-enclosed", check: Some(Check { needs: &[], floors: &[], darken: None }), ..BASE };
pub const SKY_NIGHT_ENCLOSED: FrameRun =
    FrameRun { set: "night-enclosed", check: Some(Check { needs: &[], floors: &[], darken: None }), ..BASE };

// A wood on faceted ground: trees and rocks out to the edge of what is held and past it, by day, and by night in the
// windowed client's own flashlight.
pub const WOOD_LIGHT: FrameRun = FrameRun {
    set: "wood-light",
    check: Some(Check { needs: &["lit", "plants", "plants-unheld"], floors: &[], darken: None }),
    ..BASE
};
/// What its view looks for edges in at least: about half of the pairs of ground beside each other that the flashlight
/// leaves to be judged (6,010). No other view with a flashlight has any.
const WOOD_LIGHT_BEAM_FLOORS: &[(&str, u64)] = &[("ground-pairs", 3_000)];
pub const WOOD_LIGHT_BEAM: FrameRun = FrameRun {
    set: "wood-light-beam",
    check: Some(Check { needs: &["plants", "plants-beamed"], floors: WOOD_LIGHT_BEAM_FLOORS, darken: None }),
    ..BASE
};
// The seat builds a lamp between a tree and a rock, then others against it as far as its own body.
pub const WOOD_LIGHT_LAMP: FrameRun = FrameRun {
    set: "wood-light-lamp",
    seats: &[LAMP_BUILDER],
    check: Some(Check { needs: &["plants"], floors: &[], darken: None }),
    ..BASE
};
// Natural ground along the walls of a house, where the sim's light changes from one voxel to the next.
pub const YARD_LIGHT: FrameRun =
    FrameRun { set: "yard-light", check: Some(Check { needs: &["lit"], floors: &[], darken: None }), ..BASE };
pub const YARD_LIGHT_NIGHT: FrameRun = FrameRun { set: "yard-light-night", ..YARD_LIGHT };
/// About half of what the view that shows fewer has of strips lit by the glowstick (3,949) and of pairs of ground
/// beside each other (94,094).
const YARD_LIGHT_LAMP_FLOORS: &[(&str, u64)] = &[("strips-carried", 2_000), ("ground-pairs", 45_000)];
// A player with a glowstick stands before a wall, where the ground shuts the voxels before a strip of its foot.
pub const YARD_LIGHT_LAMP: FrameRun = FrameRun {
    set: "yard-light-lamp",
    seats: &[IDLE],
    check: Some(Check { needs: &["carried", "actors"], floors: YARD_LIGHT_LAMP_FLOORS, darken: None }),
    ..BASE
};

/// One still view under the never-darker check, `still-light [content set]`: the sets of `content/sets/stills.ts`, each
/// a place at an hour, on which the light's look is compared (task/air-and-sun). Each ends in a measured viewpoint, so
/// that `frame-unsynced` times the very view this run checks. It asks only that pixels were judged, as the dark places
/// among them have none lit.
pub const STILL_LIGHT: FrameRun = FrameRun {
    set: "still-farm-noon",
    length: Length::Window,
    arguments: Arguments::TicksOrSet,
    check: Some(Check { needs: &["judged"], floors: &[], darken: None }),
    ..BASE
};

/// The marks of damage in the `marks` view of `content/sets/stills.ts`, which must stand out in any light: cracks of all
/// three stages on the wood of the hut's two walls and on its stone foot, the pine and the boulder beside it struck on
/// the side of the eye, and the pine aimed at.
const STILL_MARKS_AT: &[&str] = &[
    "--cracks",
    "4186,80,7870,1;4184,80,7870,2;4182,80,7870,3;4187,80,7872,1;4187,80,7874,2;4187,80,7876,3;4185,76,7870,3",
    "--struck",
    "262,491,2,3,0;261,492,1,3,5",
    "--aimed-plant",
    "262,491,2",
];
/// `STILL_LIGHT` with marks of damage in the view: `still-marks [content set]`, by day or, with `still-marks-lit`, by
/// night.
pub const STILL_MARKS: FrameRun = FrameRun { set: "still-marks-noon", client_args: STILL_MARKS_AT, ..STILL_LIGHT };

/// What the view of `TUNNEL_LAMP` judges at least, about half of its pixels of ground that leans out in the glowstick's
/// light, and of its pairs of ground beside each other (442,040).
const TUNNEL_LAMP_FLOORS: &[(&str, u64)] = &[("leans-carried", 6_000), ("ground-pairs", 200_000)];
// A player with a glowstick stands before a wall of a road's tunnel, natural ground that leans out in part.
pub const TUNNEL_LAMP: FrameRun = FrameRun {
    set: "tunnel-lamp",
    seats: &[IDLE],
    check: Some(Check { needs: &["carried", "actors"], floors: TUNNEL_LAMP_FLOORS, darken: None }),
    ..BASE
};

// Each is a run above with one part's light darkened, and is to judge what that run judges: a picture without a tree in
// it proves nothing of trees.
pub const DARKENED_TERRAIN: FrameRun = darkened(SKY_DAY, "terrain");
pub const DARKENED_ACTORS: FrameRun = darkened(GLOW, "actors");
pub const DARKENED_PLANTS: FrameRun = darkened(WOOD_LIGHT, "plants");
pub const DARKENED_PLANTS_BEAM: FrameRun = darkened(WOOD_LIGHT_BEAM, "plants-beam");
pub const DARKENED_PLANTS_LAMP: FrameRun = darkened(WOOD_LIGHT_LAMP, "plants-lamp");

/// The checked run `good` with the light of `part` darkened.
const fn darkened(good: FrameRun, part: &'static str) -> FrameRun {
    let Some(check) = good.check else { panic!("only a checked run is darkened") };
    FrameRun { check: Some(Check { darken: Some(part), ..check }), ..good }
}

/// The count of a viewpoint's check line that says how many darker pixels are of what `darken` darkens.
fn darker_of(darken: &str) -> &'static str {
    match darken {
        "terrain" => "darker-terrain",
        "actors" => "darker-actors",
        "plants" | "plants-lamp" => "darker-plants",
        "plants-beam" => "darker-plants-beamed",
        other => panic!("no count of darker {other}"),
    }
}

/// The counts of a check line that are each a fault of their own, which darkening makes none of.
const OTHER_FAULTS: [&str; 6] = ["outside", "bad-records", "brighter", "no-slant", "buried", "edges"];

// Seats an idle player so the unchecked visit holds its session across the flight, and runs 1200 ticks to cover five holds plus travels.
pub const COARSE_LOOK_48: FrameRun =
    FrameRun { set: "coarse-look-48", length: Length::Ticks(1200), seats: &[IDLE], ..BASE };
pub const COARSE_LOOK_32: FrameRun =
    FrameRun { set: "coarse-look-32", length: Length::Ticks(1200), seats: &[IDLE], ..BASE };

// The look of the cracks (content/sets/cracks-look.ts), for the owner to judge: the client gives its own
// table the cracks, blocks by voxel and stage, three rows of the building's brick, glass and concrete, one
// each of dirt and of rising ground, and a ladder with the wall behind it. The seat holds the glowstick,
// which the night run's content makes the lamp they are seen by.
const CRACKS_SHOWN_AT: &[&str] = &[
    "--cracks",
    "-71,12,-83,1;-71,12,-81,2;-71,12,-79,3;-71,14,-83,1;-71,14,-79,2;-71,14,-75,3;\
     -71,18,-83,1;-71,18,-81,2;-71,18,-79,3;\
     -78,-8,-66,1;-78,-8,-64,2;-78,-8,-62,3;-69,-5,-74,1;-67,-3,-74,2;-65,-2,-74,3;\
     -73,12,-74,1;-72,14,-74,2;-73,16,-74,3;-72,12,-73,1;-73,14,-73,2;-72,16,-73,3",
];
/// By night the building's cracks are a storey (8 voxels) higher, within the roof's lamp.
const CRACKS_SHOWN_AT_NIGHT: &[&str] = &[
    "--cracks",
    "-71,20,-83,1;-71,20,-81,2;-71,20,-79,3;-71,22,-83,1;-71,22,-79,2;-71,22,-75,3;\
     -71,26,-83,1;-71,26,-81,2;-71,26,-79,3;\
     -78,-8,-66,1;-78,-8,-64,2;-78,-8,-62,3;-69,-5,-74,1;-67,-3,-74,2;-65,-2,-74,3;\
     -73,20,-74,1;-72,22,-74,2;-73,24,-74,3;-72,20,-73,1;-73,22,-73,2;-72,24,-73,3",
];
const GLOWSTICK: &[&str] = &["--hand", "0"];
pub const CRACKS_LOOK: FrameRun = FrameRun {
    set: "cracks-look",
    length: Length::Ticks(1200),
    seats: &[GLOWSTICK],
    client_args: CRACKS_SHOWN_AT,
    ..BASE
};
pub const CRACKS_LOOK_NIGHT: FrameRun =
    FrameRun { set: "cracks-look-night", client_args: CRACKS_SHOWN_AT_NIGHT, ..CRACKS_LOOK };

/// 64 cracks on the wall that fills cracks-wall.content.ts's view, every other block of it, each at the last stage,
/// whose pattern is the dearest to draw.
const CRACKS_WALL_AT: &[&str] = &[
    "--cracks",
    "-71,14,-88,3;-71,14,-86,3;-71,14,-84,3;-71,14,-82,3;-71,14,-80,3;-71,14,-78,3;-71,14,-76,3;\
     -71,14,-74,3;-71,15,-87,3;-71,15,-85,3;-71,15,-83,3;-71,15,-81,3;-71,15,-79,3;-71,15,-77,3;\
     -71,15,-75,3;-71,15,-73,3;-71,16,-88,3;-71,16,-86,3;-71,16,-84,3;-71,16,-82,3;-71,16,-80,3;\
     -71,16,-78,3;-71,16,-76,3;-71,16,-74,3;-71,17,-87,3;-71,17,-85,3;-71,17,-83,3;-71,17,-81,3;\
     -71,17,-79,3;-71,17,-77,3;-71,17,-75,3;-71,17,-73,3;-71,18,-88,3;-71,18,-86,3;-71,18,-84,3;\
     -71,18,-82,3;-71,18,-80,3;-71,18,-78,3;-71,18,-76,3;-71,18,-74,3;-71,19,-87,3;-71,19,-85,3;\
     -71,19,-83,3;-71,19,-81,3;-71,19,-79,3;-71,19,-77,3;-71,19,-75,3;-71,19,-73,3;-71,20,-88,3;\
     -71,20,-86,3;-71,20,-84,3;-71,20,-82,3;-71,20,-80,3;-71,20,-78,3;-71,20,-76,3;-71,20,-74,3;\
     -71,21,-87,3;-71,21,-85,3;-71,21,-83,3;-71,21,-81,3;-71,21,-79,3;-71,21,-77,3;-71,21,-75,3;\
     -71,21,-73,3",
];

/// The pine and the boulder of trial-struck-near.content.ts's view, each at its last stage on the side of the eye, and
/// the pine aimed at. Plants stand by the terrain seed, so these are new-ground's own.
const STRUCK_NEAR_AT: &[&str] = &["--struck", "37,168,3,3,1;37,169,1,3,1", "--aimed-plant", "37,168,3"];

/// The 64 trees nearest the eye of trial-new-ground-wood.content.ts's view, 10 to 50 m off, each at its last stage on
/// the side of the eye, and the nearest aimed at: as many as a client draws struck.
const STRUCK_WOOD_AT: &[&str] = &[
    "--struck",
    "-78,198,0,3,7;-78,198,1,3,7;-79,198,0,3,2;-79,198,3,3,0;-79,199,1,3,5;-79,199,0,3,5;\
     -78,199,1,3,2;-79,199,2,3,6;-78,199,2,3,4;-80,199,1,3,6;-78,199,3,3,1;-77,199,2,3,2;\
     -80,200,1,3,4;-78,200,0,3,7;-77,200,0,3,5;-79,200,0,3,1;-80,200,0,3,3;-77,200,2,3,1;\
     -79,200,2,3,7;-76,200,0,3,7;-77,200,3,3,0;-80,200,3,3,2;-79,201,0,3,1;-78,201,1,3,3;\
     -76,200,2,3,7;-80,201,1,3,6;-77,201,1,3,5;-80,201,0,3,5;-78,201,0,3,0;-77,201,0,3,2;\
     -77,201,2,3,5;-79,201,2,3,3;-79,201,3,3,1;-81,201,0,3,3;-78,201,3,3,3;-81,201,1,3,2;\
     -80,201,2,3,6;-80,201,3,3,4;-76,201,2,3,6;-76,201,1,3,2;-77,202,1,3,3;-80,202,1,3,3;\
     -78,202,0,3,4;-77,202,0,3,0;-80,202,0,3,1;-79,202,2,3,0;-81,201,2,3,3;-82,201,3,3,2;\
     -76,201,3,3,7;-77,202,2,3,5;-81,202,1,3,1;-76,202,0,3,2;-75,202,0,3,3;-76,202,3,3,4;\
     -76,202,1,3,2;-78,203,0,3,5;-81,202,3,3,3;-80,203,0,3,1;-77,203,0,3,2;-82,202,0,3,2;\
     -76,202,2,3,5;-81,202,2,3,6;-75,202,2,3,2;-79,203,0,3,4",
    "--aimed-plant",
    "-78,198,0",
];

/// 64 cracks, each in a chunk of its own at its top voxel (local height 15) with air over it, so that the chunk above
/// has a grid too: ground of the base world (terrain seed 1618033988749) under cracks-scattered.content.ts's view.
const CRACKS_SCATTERED_AT: &[&str] = &[
    "--cracks",
    "-122,15,-123,3;-123,15,-104,3;-136,15,-104,3;-137,15,-119,3;-102,15,-118,3;-110,15,-104,3;\
     -118,15,-94,3;-119,15,-133,3;-137,31,-91,3;-138,15,-135,3;-152,31,-104,3;-154,15,-120,3;\
     -106,31,-94,3;-109,15,-137,3;-151,31,-89,3;-156,-1,-138,3;-114,31,-69,3;-119,-1,-152,3;\
     -140,-1,-147,3;-167,-1,-121,3;-170,15,-106,3;-83,15,-102,3;-86,-33,-122,3;-102,15,-68,3;\
     -104,-1,-153,3;-152,31,-156,3;-153,-17,-72,3;-162,-1,-136,3;-175,15,-86,3;-84,15,-89,3;\
     -85,-17,-136,3;-120,31,-58,3;-129,-1,-171,3;-136,15,-53,3;-167,-1,-72,3;-169,15,-150,3;\
     -184,15,-119,3;-189,15,-105,3;-76,-1,-103,3;-78,-33,-123,3;-82,-17,-153,3;-101,-1,-56,3;\
     -103,-1,-167,3;-152,-17,-59,3;-153,31,-162,3;-183,15,-85,3;-184,15,-136,3;-72,-17,-136,3;\
     -72,-17,-89,3;-164,-1,-56,3;-174,-1,-171,3;-183,15,-148,3;-184,31,-74,3;-70,-1,-78,3;\
     -80,-17,-152,3;-81,-17,-166,3;-87,-17,-51,3;-119,-17,-186,3;-138,-17,-189,3;-201,15,-104,3;\
     -201,15,-120,3;-56,-33,-120,3;-58,-33,-104,3;-104,-1,-43,3",
];

/// The visit of the standing frame: enough frames at any refresh rate for the 99th percentile to
/// rest on more than a handful.
pub const STANDING_TICKS: u64 = 600;
const STANDING: Length = Length::Ticks(STANDING_TICKS);

// The seven headless players of the eight-player frame, taking the seats of content/sets/players.ts's
// roof, each moving its own way. A walk is 0.3 of the way, the doll's walk gait's pace; one that goes
// somewhere turns as it goes, so that it goes round within 1.4 m of its seat, short of the next one 2 m
// off. The builders build at the roof ahead of them at differing beats, placing more often than they
// break, so that what they stack stays within their reach: at 30 ticks a second the quickest builds
// about 2.4 times a second and the slowest about 1.9. Quicker beats can keep the near view from being
// meshed whole, so that the client's connect-to-near-meshed mark, which the judge wants, may never come;
// at these beats it usually does, not always: of the eight flashlights' runs (`beams`) two of four never
// marked it, and the gate fails such a run.
const PLAYERS_SEATS: &[&[&str]] = &[
    &["--hold", "forward,turn-left", "--pace", "0.3"],
    &["--hold", "right,turn-left", "--pace", "0.3"],
    &["--hold", "back,turn-right", "--pace", "0.3"],
    &["--hold", "jump"],
    &["--place-every", "21", "--break-every", "30"],
    &["--place-every", "24", "--break-every", "33"],
    &["--place-every", "27", "--break-every", "39"],
];

/// `PLAYERS_SEATS`, each wielding the flashlight too, the most beams a set carries.
const BEAMS_SEATS: &[&[&str]] = &[
    &["--hold", "forward,turn-left", "--pace", "0.3", "--hand", "1"],
    &["--hold", "right,turn-left", "--pace", "0.3", "--hand", "1"],
    &["--hold", "back,turn-right", "--pace", "0.3", "--hand", "1"],
    &["--hold", "jump", "--hand", "1"],
    &["--place-every", "21", "--break-every", "30", "--hand", "1"],
    &["--place-every", "24", "--break-every", "33", "--hand", "1"],
    &["--place-every", "27", "--break-every", "39", "--hand", "1"],
];

/// `PLAYERS_SEATS` under the owner's `rtt-100` impairment, 50 ms and 2% loss each way, symmetric with
/// the server's and the windowed client's, each of its own seed (3 to 9), settling before it builds.
const BUILD_SEATS: &[&[&str]] = &[
    &[
        "--hold",
        "forward,turn-left",
        "--pace",
        "0.3",
        "--latency-ms",
        "50",
        "--loss-permille",
        "20",
        "--seed",
        "3",
        "--settle",
    ],
    &[
        "--hold",
        "right,turn-left",
        "--pace",
        "0.3",
        "--latency-ms",
        "50",
        "--loss-permille",
        "20",
        "--seed",
        "4",
        "--settle",
    ],
    &[
        "--hold",
        "back,turn-right",
        "--pace",
        "0.3",
        "--latency-ms",
        "50",
        "--loss-permille",
        "20",
        "--seed",
        "5",
        "--settle",
    ],
    &["--hold", "jump", "--latency-ms", "50", "--loss-permille", "20", "--seed", "6", "--settle"],
    &[
        "--place-every",
        "21",
        "--break-every",
        "30",
        "--latency-ms",
        "50",
        "--loss-permille",
        "20",
        "--seed",
        "7",
        "--settle",
    ],
    &[
        "--place-every",
        "24",
        "--break-every",
        "33",
        "--latency-ms",
        "50",
        "--loss-permille",
        "20",
        "--seed",
        "8",
        "--settle",
    ],
    &[
        "--place-every",
        "27",
        "--break-every",
        "39",
        "--latency-ms",
        "50",
        "--loss-permille",
        "20",
        "--seed",
        "9",
        "--settle",
    ],
];

// The windowed player builds at the roof ahead of it at a builder's own pitch (-0.1 turns), its
// striking arm in view. A steeper look would show the feet too, but once a break has dug through the
// roof the aim goes down the hole past the player's reach and finds nothing more to build at: at -0.2
// it built once in every visit, at -0.18 in one visit of three, at -0.1 all visit in every run.
const BUILDER: &[&str] = &["--place-every", "21", "--break-every", "30"];
// The windowed player walks the circle the first seat walks instead of building: it keeps the roof
// under it and its eyes where the builder's look down at.
const WALKER: &[&str] = &["--hold", "forward,turn-left", "--pace", "0.3"];
// The walk gate wants the walk sent a word a tick, so that a visit has the replays it is judged by: at
// least a tenth of them compared over the walk, a tenth being what a join's first second and the
// circle's turns leave of a whole visit's ticks with room, and a path of at least a run's own metres.
const WALK_LEAST_SHARE: u64 = 10;
const DIGGER: &[&str] = &["--break-every", "6", "--place-every", "10"];
const BUILDER_IMPAIRED: &[&str] = &[
    "--latency-ms",
    "50",
    "--loss-permille",
    "20",
    "--seed",
    "2",
    "--settle",
    "--place-every",
    "21",
    "--break-every",
    "30",
];
const BUILDER_WIELDING_FLASHLIGHT: &[&str] = &["--hand", "1", "--place-every", "21", "--break-every", "30"];
const BUILDER_WIELDING_GLOWSTICK: &[&str] = &["--hand", "0", "--place-every", "21", "--break-every", "30"];
const LINK_IMPAIRED: &[&str] = &["--link-latency-ms", "50", "--link-loss-permille", "20", "--link-seed", "1"];

/// The standing frame, `frame [ticks [content set]]`: one long visit in the windowed client, drawing
/// what the client draws today, on the display's refresh. Another set, such as figures-shown and
/// figures-off, is the same run on other content.
pub const FRAME: FrameRun =
    FrameRun { set: "base", length: STANDING, gates: RunGates::Uncracked, arguments: Arguments::TicksSet, ..BASE };

/// The standing frame while the player builds, `dig [ticks]`: its client plays its player's part and
/// breaks and places blocks as fast as a player clicks (some eight builds a second), so that the
/// frame budgets show whether they hold while the world is edited. It fails without the client's
/// `builds:` line.
pub const DIG: FrameRun = FrameRun {
    set: "base",
    length: STANDING,
    client_args: DIGGER,
    gates: RunGates::BuildsAsked,
    arguments: Arguments::Ticks,
    ..BASE
};

/// The standing frame without the wait on the screen's refresh, `frame-unsynced [ticks | content
/// set]`: a frame that waits shows only whether its work fits a refresh, and this one shows by how
/// much it does or does not, which is what a change to the view's cost is judged by. Given a count,
/// or nothing, it runs the base set for that many ticks; given a content set, a measured one such as
/// a view trial's rung (`content/sets/trial-view-<m>.content.ts`), it reads that set's measured
/// window. The town's street by day and the wood by day and by night are held to the GPU's budget, and no other set to any.
pub const FRAME_UNSYNCED: FrameRun = FrameRun {
    set: "base",
    length: STANDING,
    sync: Sync::Unsynced,
    arguments: Arguments::TicksOrSet,
    budget: Some(Budgeted {
        sets: &["trial-town-street", "trial-new-ground-wood", "trial-new-ground-wood-night-lit"],
        most: PICTURE,
    }),
    ..BASE
};

/// What a picture may take of the GPU at the measured view (D-CBCY4M2MH23FPM7A): in a town's street, by day, by night
/// and walked, it is the owner's gate on dressed houses (D-PYB3BRO67XFTAJRG), which the bare street leaves room under.
/// The window's part is play's: every run held to it reads a measured window or a settled view, so none counts frames of
/// joining, and none is a screen of UI alone, which have no limit of that pass.
const PICTURE: frame_gates::GpuBudget = frame_gates::GpuBudget {
    frame_us: 14_000,
    terrain_us: 7_000,
    window_us: 2_500,
    window: frame_gates::Window::Small,
};

/// The actors trial's rung run, `crowd [actors]`: the crowd of the trial-actors set
/// (`content/sets/trial.ts`), one kind, framed by its measured viewpoint, read over its window; given
/// a count, a crowd of that many, else the set's. It finds where the composer and the actors' draws
/// stop fitting their shares (D-CBCY4M2MH23FPM7A); a small count draws it for a shot. A crowd that
/// outgrows the refresh would be held to it, which would hide how far past it the crowd is, so the
/// run does not wait for the refresh.
pub const CROWD: FrameRun = FrameRun {
    set: "trial-actors",
    length: Length::Window,
    sync: Sync::Unsynced,
    arguments: Arguments::Actors,
    ..BASE
};

/// `CROWD` over the horde milestone's D128 and D256 workloads (`content/sets/trial.ts`'s `workload`): the crowd's
/// mobs by kind, a crowd doll of the player's kind and the bench's own doll, 128 and 256 drawn in all, by day. A run a
/// workload, not one run with an argument, as deploy keeps one log folder a unit and run.
pub const CROWD_D128: FrameRun = FrameRun { set: "trial-crowd-d128", arguments: Arguments::None, ..CROWD };
pub const CROWD_D256: FrameRun = FrameRun { set: "trial-crowd-d256", arguments: Arguments::None, ..CROWD };

/// The workloads by night, carrying lights in view: a headless player joins first with the spawn kit's glowstick in
/// hand and takes the crowd doll's place, and the bench's own player holds the flashlight.
pub const CROWD_D128_NIGHT: FrameRun =
    FrameRun { set: "trial-crowd-d128-night", seats: &[IDLE], client_args: HAND_1, ..CROWD_D128 };
pub const CROWD_D256_NIGHT: FrameRun =
    FrameRun { set: "trial-crowd-d256-night", seats: &[IDLE], client_args: HAND_1, ..CROWD_D256 };

/// The D256 workloads with the crowd framed around the player (`content/sets/trial.ts`'s `near`), as a horde closing
/// in would stand. The run fails unless the client drew the framing's levels and posed its shares in every frame of
/// the window.
pub const CROWD_D256_NEAR: FrameRun = FrameRun { set: "trial-crowd-d256-near", gates: RunGates::Framed, ..CROWD_D256 };
pub const CROWD_D256_NIGHT_NEAR: FrameRun =
    FrameRun { set: "trial-crowd-d256-night-near", gates: RunGates::Framed, ..CROWD_D256_NIGHT };
/// `CROWD_D256_NIGHT_NEAR` where the bench's player stands on stepped ground among the horde, so that its beam falls on
/// the horde over steps.
pub const CROWD_D256_NIGHT_NEAR_LIT: FrameRun =
    FrameRun { set: "trial-crowd-d256-night-near-lit", gates: RunGates::Lit, ..CROWD_D256_NIGHT };

/// The horde by night at arm's length, on laid ground (`content/sets/trial-horde-d256-night-lit.content.ts`): 248
/// zombies the server tells, closing in on the bench's own player, who holds the flashlight, seen from half a metre
/// ahead of the player's eyes. The run fails unless all 249 are drawn and at least 16 zombies lit in every frame of the
/// window, with none of those lit left out: the horde packed about the player stands in its own shadow, and the beam
/// was seen to light 25 at the least. It fails too unless nine in ten had come within 3 m of the player in a tenth of
/// the window's frames: a horde that never saw its player, or saw them late, leaves a cheaper picture.
pub const HORDE_D256_NIGHT_LIT: FrameRun = FrameRun {
    set: "trial-horde-d256-night-lit",
    client_args: HAND_1,
    gates: RunGates::DrawnLit { expected: 249, least_beamed: 16 },
    ..CROWD_D256
};

/// `CROWD_D128` told by the server (`content/sets/trial.ts`'s `told`): its 126 zombies hunt the two players, a headless
/// seat and the bench's own, standing where they join, and the client draws what it is told. The run fails unless the
/// last upload draws all 128, the counts in the log being the draw's.
pub const CROWD_D128_TOLD: FrameRun =
    FrameRun { set: "trial-told-d128", seats: &[IDLE], gates: RunGates::Drawn(128), ..CROWD_D128 };

/// A night horde told by the server on the faceted ground (`content/sets/trial-new-ground-d256-night-lit.content.ts`):
/// 248 zombies and the bench's own player holding the flashlight, facing the horde on a slope, gated on all 249 drawn
/// and at least 32 zombies beamed in every frame of the window with none beamed left out.
pub const NEW_GROUND_D256_NIGHT_LIT: FrameRun = FrameRun {
    set: "trial-new-ground-d256-night-lit",
    client_args: HAND_1,
    gates: RunGates::DrawnLit { expected: 249, least_beamed: 32 },
    budget: Some(Budgeted { sets: &["trial-new-ground-d256-night-lit"], most: PICTURE }),
    ..CROWD_D256
};

/// `CROWD_D256_NEAR` told by the server (`content/sets/trial.ts`'s `toldNear`): 254 zombies walk about in the framing's
/// bands and hunt nobody, a headless seat and the bench's own player stand 3 m before the eye, and the client draws
/// what it is told. The run fails unless in every frame of the window the whole horde stood framed and at least four
/// fifths of it walked.
pub const CROWD_D256_TOLD_NEAR: FrameRun = FrameRun {
    set: "trial-told-d256-near",
    seats: &[IDLE],
    gates: RunGates::ToldFramed { horde: 254, lit: false },
    ..CROWD_D256
};
/// `CROWD_D256_TOLD_NEAR` by night, the seat's glowstick on the picture and the bench's flashlight on the horde.
pub const CROWD_D256_TOLD_NIGHT_NEAR_LIT: FrameRun = FrameRun {
    set: "trial-told-d256-night-near-lit",
    client_args: HAND_1,
    gates: RunGates::ToldFramed { horde: 254, lit: true },
    ..CROWD_D256_TOLD_NEAR
};

/// A town's street by night, standing, lit by the flashlight in the player's hand
/// (`content/sets/trial-town-street-night-lit.content.ts`). The run fails unless a beam was listed in every frame of
/// the window. By day the street is `frame-unsynced trial-town-street`.
pub const TOWN_STREET_NIGHT_LIT: FrameRun = FrameRun {
    set: "trial-town-street-night-lit",
    length: Length::Window,
    sync: Sync::Unsynced,
    beam_exposure: true,
    gates: RunGates::Beamed,
    budget: Some(Budgeted { sets: &["trial-town-street-night-lit"], most: PICTURE }),
    ..BASE
};

/// The town's street walked by day at a player's full pace, seen from its eyes
/// (`content/sets/trial-town-street-walk.content.ts`), so that the frames hold the chunks that a walk brings into
/// view. The walk starts once the view has settled, with the ticks and the timings, and the run fails unless it went
/// over 50 m within them. The street is clear for the 90 m that its ticks make at that pace.
pub const TOWN_STREET_WALK: FrameRun = FrameRun {
    set: "trial-town-street-walk",
    length: Length::Ticks(540),
    sync: Sync::Unsynced,
    shots: Shots::Eyes,
    client_args: &["--settle", "--hold", "forward"],
    settle: true,
    on_work: OnWork::Only(&["mesh-job", "worker-job"]),
    gates: RunGates::Walk { least_path_m: 50 },
    budget: Some(Budgeted { sets: &["trial-town-street-walk"], most: PICTURE }),
    ..BASE
};

/// A walk from the fields down into a village (`content/sets/trial-village-walk.content.ts`), which draws nearer from
/// afar to its first houses. It has no budget: its figures are set against another build's.
pub const VILLAGE_WALK: FrameRun = FrameRun { set: "trial-village-walk", budget: None, ..TOWN_STREET_WALK };

/// `TOWN_STREET_WALK` in a 1920x1080 window over a world still drawn at 1280x720
/// (`content/sets/trial-town-street-walk-1080.content.ts`), the size that the owner's limit of the window's pass is for.
/// The run says the size its window came up in, and fails in one much smaller.
pub const TOWN_STREET_WALK_1080: FrameRun = FrameRun {
    set: "trial-town-street-walk-1080",
    budget: Some(Budgeted {
        sets: &["trial-town-street-walk-1080"],
        most: frame_gates::GpuBudget { window: frame_gates::Window::FullHd, ..PICTURE },
    }),
    ..TOWN_STREET_WALK
};

/// How far the border walk goes before it turns back (`content/sets/trial-border-walk.content.ts` says why), its
/// ticks, 1,920 m at a player's full 5 m/s with 6 s to spare, and the frame interval above which its client counts
/// a frame over in the line of its stretch: the picture's whole frame on the GPU, here no verdict.
const BORDER_WALK_M: &str = "960";
const BORDER_WALK_TICKS: u64 = 11_700;
const BORDER_STRETCH_OVER_US: &str = "14000";

/// Over the border of two map squares and back at a player's full pace, seen from its eyes, so that squares are made
/// and let go under the frames. It has no budget: its figures are set against another build's, stretch by stretch.
pub const BORDER_WALK: FrameRun = FrameRun {
    set: "trial-border-walk",
    length: Length::Ticks(BORDER_WALK_TICKS),
    sync: Sync::Unsynced,
    shots: Shots::Eyes,
    client_args: &[
        "--settle",
        "--hold",
        "forward",
        "--shuttle",
        BORDER_WALK_M,
        "--stretch-over-us",
        BORDER_STRETCH_OVER_US,
    ],
    settle: true,
    on_work: OnWork::Only(&["mesh-job", "worker-job"]),
    gates: RunGates::BorderWalk { least_path_m: 1_900 },
    ..BASE
};

/// A horde that hunts a player who runs to and fro before it, for a minute (`trial-chase.content.ts`), seen from the
/// player's eyes: its face is to the horde on each way back. Given ticks and a set, on that set for so long.
pub const CHASE: FrameRun = FrameRun {
    set: "trial-chase",
    length: Length::Ticks(1_800),
    sync: Sync::Unsynced,
    shots: Shots::Eyes,
    client_args: &["--settle", "--hold", "forward", "--shuttle", "24"],
    settle: true,
    on_work: OnWork::Only(&["mesh-job", "worker-job"]),
    gates: RunGates::Walk { least_path_m: 200 },
    arguments: Arguments::TicksSet,
    ..BASE
};

/// Twenty leaves and joins again from where the border walk's player stands, on four squares, each once the view
/// has settled. It says what each took, from the session's end to its block given back and to being playable
/// again, and what the frames between waited. It has no budget.
pub const JOIN_QUIT: FrameRun = FrameRun {
    set: "trial-border-walk",
    length: Length::Ticks(60),
    sync: Sync::Unsynced,
    shots: Shots::Eyes,
    client_args: &["--settle", "--rejoins", "20"],
    settle: true,
    on_work: OnWork::Only(&["mesh-job", "worker-job"]),
    gates: RunGates::Rejoined(20),
    ..BASE
};

/// The eight players' frame seen from the one viewpoint that frames all eight dolls. It does not
/// judge the join, as frame-unsynced does: the windowed client joins as the seven seats load the same
/// world on the same machine, so its join measures their load as much as its own.
pub const FRAME_PLAYERS: FrameRun =
    FrameRun { set: "frame-players", length: STANDING, sync: Sync::Unsynced, seats: PLAYERS_SEATS, ..BASE };

/// The eight players' world seen from the eyes of the one looking down at the roof it builds at, its
/// own striking arm in view, so that the frame holds the own body's fill.
pub const FRAME_EYES: FrameRun = FrameRun {
    set: "frame-eyes",
    length: STANDING,
    sync: Sync::Unsynced,
    shots: Shots::Eyes,
    seats: PLAYERS_SEATS,
    client_args: BUILDER,
    ..BASE
};

/// `FRAME_EYES` with the windowed player walking where the seats do instead of building, so that what
/// the frame is made of is the walk predicted: its stamp and replay in `actors-script` and the rebase
/// in `pump`. It is a measurement of the prediction's cost with no budget of its own, which no
/// scenario holds: the walk gate rejects a run whose player did not walk.
pub const FRAME_WALK: FrameRun = FrameRun {
    set: "frame-eyes",
    length: STANDING,
    sync: Sync::Unsynced,
    shots: Shots::Eyes,
    seats: PLAYERS_SEATS,
    client_args: WALKER,
    gates: RunGates::Walk { least_path_m: 1 },
    ..BASE
};

/// `FRAME_EYES` under the owner's `rtt-100` impairment (50 ms and 2% loss each way, the server's
/// seed 1, the windowed builder's 2, the seats' 3 to 9), with `--settle` on the windowed client and
/// every seat so that builders build only once their view has settled and the visit's ticks, timings
/// and `builds predicted:` counts cover the settled window alone. `ui-script` runs at load before the
/// settle, so the judge does not want it; the mesh and worker jobs still have work in the window.
pub const FRAME_BUILD: FrameRun = FrameRun {
    set: "frame-eyes",
    length: STANDING,
    sync: Sync::Unsynced,
    shots: Shots::Eyes,
    seats: BUILD_SEATS,
    server_args: LINK_IMPAIRED,
    client_args: BUILDER_IMPAIRED,
    settle: true,
    on_work: OnWork::Only(&["mesh-job", "worker-job"]),
    gates: RunGates::Build,
    ..BASE
};

/// Glow's midnight viewpoints watch one player with the spawn kit's glowstick, while the windowed
/// client takes the flashlight but waits on the refresh as play does.
pub const FRAME_BEAM_NIGHT: FrameRun =
    FrameRun { set: "glow", length: STANDING, seats: &[IDLE], client_args: HAND_1, beam_exposure: true, ..BASE };

// The beam runs are `FRAME_EYES` on the frame-eyes set, in which the windowed client wields the kit's
// flashlight, its beam over the roof it builds at beside the seven's glowsticks, or the glowstick as
// they do, which rounds interleave to judge what a beam costs the terrain. The `-near` ones have
// coarse terrain from 32 m out, the base set's from where content/local/view_distance.ts puts it; the `beams` have the seven wield their
// flashlights too, the most beams a set carries, and `beams-coarse` that over terrain coarse from 8 m
// out, so that the seven's beams, watched, reach coarse faces.
pub const FRAME_BEAM: FrameRun = FrameRun {
    set: "frame-eyes",
    length: STANDING,
    sync: Sync::Unsynced,
    shots: Shots::Eyes,
    seats: PLAYERS_SEATS,
    client_args: BUILDER_WIELDING_FLASHLIGHT,
    beam_exposure: true,
    ..BASE
};
pub const FRAME_BEAM_GLOW: FrameRun = FrameRun { client_args: BUILDER_WIELDING_GLOWSTICK, ..FRAME_BEAM };
pub const FRAME_BEAM_NEAR: FrameRun = FrameRun { set: "frame-eyes-near", ..FRAME_BEAM };
pub const FRAME_BEAM_GLOW_NEAR: FrameRun = FrameRun { set: "frame-eyes-near", ..FRAME_BEAM_GLOW };
pub const FRAME_BEAMS: FrameRun = FrameRun { seats: BEAMS_SEATS, ..FRAME_BEAM };
/// Cracks on one wall filling the picture at the measured view (`content/sets/cracks-wall.content.ts`), the client
/// filling its own table. It fails unless every frame drew cracked runs with all 64 cracks in the grids.
pub const FRAME_CRACKS_WALL: FrameRun = FrameRun {
    set: "cracks-wall",
    length: Length::Window,
    sync: Sync::Unsynced,
    client_args: CRACKS_WALL_AT,
    gates: RunGates::Cracked { chunks: 1 },
    budget: Some(Budgeted { sets: &["cracks-wall"], most: PICTURE }),
    ..BASE
};
/// `FRAME_CRACKS_WALL`'s wall with no crack: what the cracks' cost is measured against.
pub const FRAME_WALL: FrameRun = FrameRun { client_args: &[], gates: RunGates::Uncracked, ..FRAME_CRACKS_WALL };
/// `FRAME_CRACKS_WALL` with each crack in a chunk of its own (`content/sets/cracks-scattered.content.ts`): every frame
/// must draw cracked runs of at least 64 chunks.
pub const FRAME_CRACKS_SCATTERED: FrameRun = FrameRun {
    set: "cracks-scattered",
    client_args: CRACKS_SCATTERED_AT,
    gates: RunGates::Cracked { chunks: 64 },
    budget: None,
    ..FRAME_CRACKS_WALL
};
/// A struck pine and a struck boulder at arm's length, the pine aimed at (`content/sets/trial-struck-near.content.ts`).
/// The same view unhurt is `frame-unsynced trial-struck-near`.
pub const FRAME_STRUCK_NEAR: FrameRun = FrameRun {
    set: "trial-struck-near",
    length: Length::Window,
    sync: Sync::Unsynced,
    client_args: STRUCK_NEAR_AT,
    gates: RunGates::Struck { plants: 2 },
    ..BASE
};
/// `FRAME_STRUCK_NEAR` at midnight, lit by the player's flashlight.
pub const FRAME_STRUCK_NEAR_NIGHT: FrameRun = FrameRun { set: "trial-struck-near-night-lit", ..FRAME_STRUCK_NEAR };
/// `frame-unsynced trial-new-ground-wood` with as many trees struck as a client draws so.
pub const FRAME_STRUCK_WOOD: FrameRun = FrameRun {
    set: "trial-new-ground-wood",
    client_args: STRUCK_WOOD_AT,
    gates: RunGates::Struck { plants: 64 },
    budget: Some(Budgeted { sets: &["trial-new-ground-wood"], most: PICTURE }),
    ..FRAME_STRUCK_NEAR
};
/// `FRAME_STRUCK_WOOD` at midnight, lit by the player's flashlight.
pub const FRAME_STRUCK_WOOD_NIGHT: FrameRun = FrameRun {
    set: "trial-new-ground-wood-night-lit",
    budget: Some(Budgeted { sets: &["trial-new-ground-wood-night-lit"], most: PICTURE }),
    ..FRAME_STRUCK_WOOD
};
pub const FRAME_BEAMS_COARSE: FrameRun = FrameRun { set: "frame-eyes-coarse", ..FRAME_BEAMS };

/// Content-derived hang guards for a frame run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameGuards {
    pub client: Duration,
    pub seat_join: Duration,
    pub server: Duration,
}

/// The rejoins `def`'s client makes after its first join.
const fn rejoins(def: &FrameRun) -> u64 {
    if let RunGates::Rejoined(rejoins) = def.gates { rejoins } else { 0 }
}

/// The guards of a visit of `length`: the client's covers the waits of its visit (`visit_waits`) on
/// top of its stay, and the server's covers every seat's join, then that visit, then the seats' grace.
pub fn compute_guards(
    def: &FrameRun,
    length: Length,
    client: ClientTiming,
    server: ServerTiming,
    view: ViewTiming,
) -> FrameGuards {
    // A window visit asks for no ticks, so it listens for its content's own.
    let mut stay = view.visit_stay(length.ticks().unwrap_or(client.visit_ticks), server.tick_hz);
    if def.check.is_some() {
        stay = stay.saturating_add(view.check_settle_span(SLOWEST_DRAWN_FRAME));
    }
    // Each rejoin is a visit of its own after the first, with the same waits.
    let visits = u32::try_from(1 + rejoins(def)).expect("the visits of a run fit u32");
    let waits = visit_waits(def.settle) * visits;
    let client_g = client_guard(waits, client.visit_timeout, stay);
    let seat_join = client_guard(1, client.visit_timeout, Duration::ZERO);
    let mut spanned = vec![visit_span(1, client.visit_timeout, Duration::ZERO); def.seats.len()];
    spanned.push(visit_span(waits, client.visit_timeout, stay));
    if !def.seats.is_empty() {
        spanned.push(process::DEFAULT_GRACE);
    }
    let server_g = server_guard(&spanned, server.idle_timeout);
    FrameGuards { client: client_g, seat_join, server: server_g }
}

fn client_args(def: &FrameRun, visit: &Visit, paths: &RunPaths<'_>, address: &str, measures: bool) -> Vec<String> {
    let path = |path: &Path| path.to_string_lossy().into_owned();
    let mut args = vec!["--ui-clicks".to_owned(), "trust".to_owned(), "--shot".to_owned(), path(paths.shot_png)];
    match def.shots {
        Shots::Viewpoints => args.extend(["--viewpoint-shots".to_owned(), path(paths.viewpoints_dir)]),
        Shots::Eyes => args.extend(["--eyes".to_owned(), path(paths.eyes_png)]),
    }
    if measures {
        args.push("--shade-async".to_owned());
    }
    if let Some(check) = def.check {
        args.push("--check-light".to_owned());
        if let Some(darken) = check.darken {
            args.push("--check-darken".to_owned());
            args.push(darken.to_owned());
        }
    }
    args.extend(def.client_args.iter().map(|&arg| arg.to_owned()));
    args.extend(visit.extra_client_args.iter().cloned());
    if let Some(ticks) = visit.length.ticks() {
        args.extend(["--ticks".to_owned(), ticks.to_string()]);
    }
    args.push(address.to_owned());
    args
}

#[allow(clippy::too_many_arguments)]
fn map_darkened(
    darken: &str,
    judged: Done,
    cause: Cause,
    options: &JudgeOptions<'_>,
    client_text: &str,
    display: &str,
    refresh_hz: &dyn Fn(&str) -> Option<String>,
    out: &mut dyn Write,
) -> Done {
    let exit = match judged {
        Ok(()) => {
            return Err(Exit::fail(format!("the light check passed a run whose {darken} was darkened on purpose")));
        }
        Err(exit) => exit,
    };
    if exit.status == 2 || exit.status == verdict::VOID || exit.status >= 128 {
        return Err(exit);
    }
    let fail = |why: &str| {
        Err(Exit::fail(format!(
            "the darkened run failed (status {}), but not for a darker pixel alone: {why}",
            exit.status
        )))
    };
    if exit.status != 1 {
        return fail("the client did not exit with status 1");
    }
    if cause != Cause::Client {
        return fail("the failure did not come from the client's own exit alone");
    }
    if let Err(why) = frames::gates(options, client_text, display, refresh_hz, out) {
        return fail(&why);
    }
    if !client_text.lines().any(|line| line == "visit-result OK") {
        return fail("the client log has no 'visit-result OK' line");
    }
    let report = match ClientReport::read(client_text) {
        Ok(report) => report,
        Err(why) => return fail(&why),
    };
    let kind = darker_of(darken);
    let mut meant = 0;
    for check in &report.checks {
        let CheckViewpoint::Judged { name, counts } = check else { continue };
        let count = |of: &str| counts.get(of).copied().unwrap_or(0);
        if let Some(fault) = OTHER_FAULTS.into_iter().find(|fault| count(fault) > 0) {
            return fail(&format!("viewpoint {name} reported {} {fault} pixels", count(fault)));
        }
        if count("darker") != count(kind) {
            return fail(&format!("viewpoint {name} reported {} darker, {} {kind}", count("darker"), count(kind)));
        }
        meant += count(kind);
    }
    if meant == 0 {
        return fail(&format!("no viewpoint reported a {kind} pixel"));
    }
    let other_failure = client_text.lines().any(|line| {
        line.starts_with("check: viewpoint ")
            && line.contains(": fails, ")
            && !line.ends_with(": fails, a pixel drawn darker than the sim")
    });
    if other_failure {
        return fail("a viewpoint failed for a reason other than a darker pixel");
    }
    writeln!(out, "darkened: the light check failed the run whose {darken} was darkened")?;
    Ok(())
}

/// Runs `entry` on the visit its `words` ask for, refusing words its definition does not take before
/// anything is made.
pub fn run(entry: runs::Run, def: &FrameRun, words: &[&str], out: &mut dyn Write) -> Done {
    let visit = visit(entry.name, def, words)?;
    Supervisor::run(|| run_supervised(entry, def, &visit, out))
}

/// A window visit ends when its measured window closes, which a set whose last viewpoint does not
/// measure never opens.
fn require_measured_viewpoint(set: &str, length: Length, view: &ViewTiming) -> Result<(), Exit> {
    if length == Length::Window && view.measure_span.is_none() {
        return Err(Exit::fail(format!("{set} has no measured viewpoint, so a window run of it never ends")));
    }
    Ok(())
}

struct Preflight {
    content: std::path::PathBuf,
    guards: FrameGuards,
}

fn preflight(entry: runs::Run, def: &FrameRun, visit: &Visit, layout: &Layout) -> Result<Preflight, Exit> {
    let name = entry.name;
    let (display, software) = runs::env_display();
    refuse_without_display(name, entry.drawn, &display, software)?;
    let content = layout.content_dir(&visit.set).map_err(Exit::fail)?;
    let client_timing = ClientTiming::read(&content).map_err(Exit::fail)?;
    let server_timing = ServerTiming::read(&content).map_err(Exit::fail)?;
    let view_timing = ViewTiming::read(&content).map_err(Exit::fail)?;
    require_measured_viewpoint(&visit.set, visit.length, &view_timing)?;
    let guards = compute_guards(def, visit.length, client_timing, server_timing, view_timing);
    require_unpacked_assets(name, layout)?;
    Ok(Preflight { content, guards })
}

struct RunPaths<'a> {
    name: &'a str,
    server_log: &'a Path,
    client_log: &'a Path,
    shot_png: &'a Path,
    viewpoints_dir: &'a Path,
    eyes_png: &'a Path,
}

#[allow(clippy::too_many_arguments)]
fn run_window_client(
    layout: &Layout,
    def: &FrameRun,
    visit: &Visit,
    paths: &RunPaths<'_>,
    ready: &Preflight,
    address: &str,
    measures: bool,
    shot: &mut Shot,
    failure: &Failure,
) {
    // The viewpoints are emptied first. A run from its player's eyes leaves the folder gone, for the
    // judge to find no viewpoint there.
    let _ = fs::remove_dir_all(paths.viewpoints_dir);
    if def.shots == Shots::Viewpoints
        && let Err(err) = fs::create_dir_all(paths.viewpoints_dir)
    {
        report_err(err.into(), &mut shot.status, failure);
        return;
    }
    let cargs = client_args(def, visit, paths, address, measures);
    let carg_refs: Vec<&str> = cargs.iter().map(String::as_str).collect();
    match WindowClient::start(
        layout,
        &WindowOptions {
            log: paths.client_log,
            content: &ready.content,
            assets: Assets::Default,
            display: DisplayTarget::from_env(),
            player: PlayerFolder::Fresh,
            args: &carg_refs,
            sync: def.sync,
        },
    ) {
        Ok(client) => {
            let hint = if visit.length == Length::Window {
                "; does content's measure outlast MAX_MEASURE_MS, or its visit.timeout_ms?"
            } else {
                ""
            };
            finish_client(client, ready.guards.client, hint, shot, failure);
        }
        Err(err) => report_err(err, &mut shot.status, failure),
    }
}

fn run_body(
    layout: &Layout,
    def: &FrameRun,
    visit: &Visit,
    paths: &RunPaths<'_>,
    ready: &Preflight,
    measures: bool,
    failure: &Failure,
) -> Shot {
    let mut shot = Shot { status: 0, render_path: String::new() };
    if sys::caught_signal().is_some() {
        return shot;
    }

    // A rejoin is a session of its own, which the server counts.
    let sessions = u32::try_from(def.seats.len() as u64 + 1 + rejoins(def)).expect("the sessions of a run fit u32");
    let server = match Server::start(
        layout,
        &ServerOptions {
            variant: Variant::Linux,
            log: paths.server_log,
            content: &ready.content,
            sessions,
            listen: "127.0.0.1:0",
            data: DataDir::Temporary,
            guard: ready.guards.server,
            extra_args: def.server_args,
        },
    ) {
        Ok(server) => server,
        Err(err) => {
            report_err(err, &mut shot.status, failure);
            return shot;
        }
    };

    let mut seats = Vec::with_capacity(def.seats.len());
    for (idx, seat_args) in def.seats.iter().enumerate() {
        if sys::caught_signal().is_some() {
            break;
        }
        let seat_log = layout.run_dir.join(format!("{}-seat-{}.log", paths.name, idx + 1));
        let player_dir = Layout::player_folder(&seat_log);
        let mut args: Vec<&str> = seat_args.to_vec();
        args.extend_from_slice(&["--ticks", SEATED_TICKS]);
        match Player::join(
            layout,
            Variant::Linux,
            &seat_log,
            &player_dir,
            &ready.content,
            server.address(),
            &args,
            ready.guards.seat_join,
        ) {
            Ok(player) => seats.push(player),
            Err(err) => {
                report_err(err, &mut shot.status, failure);
                break;
            }
        }
    }

    if shot.status == 0 && sys::caught_signal().is_none() {
        run_window_client(layout, def, visit, paths, ready, server.address(), measures, &mut shot, failure);
    }

    if sys::caught_signal().is_none() && seats.iter_mut().any(|seat| !seat.playing()) {
        failure.say("a seated player left before the shots were taken, so the frames after it left lack it".into());
        if shot.status == 0 {
            shot.status = 1;
        }
        failure.set(Cause::Other);
    }

    drop(seats);
    if shot.status == 0 && sys::caught_signal().is_none() {
        if let Err(err) = server.end(None) {
            report_err(err, &mut shot.status, failure);
        }
    } else {
        server.stop();
    }

    shot
}

/// The timings the judge wants of a visit of `mode` only when it had work for them.
fn on_work_timings(def: &FrameRun, mode: Mode) -> &'static [&'static str] {
    match (def.on_work, mode) {
        (OnWork::Only(timings), _) => timings,
        (OnWork::ByMode, Mode::Ticks) => frames::REPORTED_ON_WORK_TIMINGS,
        (OnWork::ByMode, Mode::Window) => &[],
    }
}

/// The client.json of the run's compiled content, parsed.
fn read_client(content: &Path) -> Result<serde_json::Value, String> {
    let path = content.join("client.json");
    let text = fs::read_to_string(&path).map_err(|err| format!("{}: {err}", path.display()))?;
    serde_json::from_str(&text).map_err(|err| format!("{}: {err}", path.display()))
}

/// The run's own gates and its budget, on its client's log once the judge passed it. The budget is the reference
/// machine's, `on_reference`: what another took is said and judges nothing.
fn run_gates(
    def: &FrameRun,
    visit: &Visit,
    layout: &Layout,
    client_log: &Path,
    on_reference: bool,
    out: &mut dyn Write,
) -> Done {
    let text = fs::read_to_string(client_log)?;
    let gated = ClientReport::read(&text).and_then(|report| {
        if let Some(budget) = def.budget.filter(|budget| budget.sets.contains(&visit.set.as_str())) {
            frame_gates::within_budget(&report, budget.most, on_reference, out)?;
        }
        own_gates(def, visit, layout, &report, out)
    });
    gated.map_err(|why| frames::frames_fail(&why, &text))
}

/// What the run must show (`RunGates`).
fn own_gates(
    def: &FrameRun,
    visit: &Visit,
    layout: &Layout,
    report: &ClientReport,
    out: &mut dyn Write,
) -> Result<(), String> {
    match def.gates {
        RunGates::None => Ok(()),
        RunGates::Walk { least_path_m } | RunGates::BorderWalk { least_path_m } => {
            let ticks =
                visit.length.ticks().ok_or("the walk gate judges a visit of ticks, and this one is a window")?;
            frame_gates::walk(report, ticks / WALK_LEAST_SHARE, f64::from(least_path_m))?;
            match def.gates {
                RunGates::BorderWalk { .. } => frame_gates::border_walked(report),
                _ => Ok(()),
            }
        }
        RunGates::Rejoined(rejoins) => frame_gates::rejoined(report, rejoins),
        RunGates::Beamed => frame_gates::beamed(report),
        RunGates::Build => frame_gates::build(report),
        RunGates::BuildsAsked => frame_gates::builds_asked(report, out),
        RunGates::Uncracked => frame_gates::uncracked(report),
        RunGates::Cracked { chunks } => frame_gates::cracked(report, chunks),
        RunGates::Struck { plants } => frame_gates::struck(report, plants),
        RunGates::Drawn(expected) => frame_gates::drawn(report, expected),
        RunGates::DrawnLit { expected, least_beamed } => frame_gates::drawn_lit(report, expected, least_beamed),
        RunGates::Framed | RunGates::Lit | RunGates::ToldFramed { .. } => {
            let client = read_client(&layout.content_dir(&visit.set)?)?;
            // Each of the run's players is drawn as a doll: its seats' and the bench's own.
            let dolls = def.seats.len() as u64 + 1;
            let (framing, lit) = if let RunGates::ToldFramed { horde, lit } = def.gates {
                let framing = frame_gates::Framing::told(&client, horde, dolls)?;
                frame_gates::told_framed(report, &framing)?;
                (framing, lit)
            } else {
                let framing = frame_gates::Framing::read(&client, dolls)?;
                frame_gates::framed(report, &framing)?;
                (framing, def.gates == RunGates::Lit)
            };
            if lit { frame_gates::lit(report, &framing) } else { Ok(()) }
        }
    }
}

fn run_supervised(entry: runs::Run, def: &FrameRun, visit: &Visit, out: &mut dyn Write) -> Done {
    let root = crate::root()?;
    let layout = Layout::from_env().map_err(Exit::fail)?;
    let name = entry.name;
    let stamp = layout.run_dir.join(format!("{name}.stamp"));
    let client_log = layout.run_dir.join(format!("{name}-client.log"));
    let server_log = layout.run_dir.join(format!("{name}-server.log"));
    let shot_png = layout.run_dir.join(format!("{name}.png"));
    let viewpoints_dir = layout.run_dir.join(format!("{name}-viewpoints"));
    let eyes_png = layout.run_dir.join(format!("{name}-eyes.png"));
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
        client_log: &client_log,
    };
    let paths = RunPaths {
        name,
        server_log: &server_log,
        client_log: &client_log,
        shot_png: &shot_png,
        viewpoints_dir: &viewpoints_dir,
        eyes_png: &eyes_png,
    };
    let failure = Failure::new();
    let on_reference = std::env::var_os(DEPLOY_TARGET).is_some_and(|target| !target.is_empty());

    let judge = |shot: &Shot, out: &mut dyn Write| -> Done {
        let mode = visit.length.mode();
        let options = JudgeOptions {
            name,
            stamp: &stamp,
            client_status: shot.status,
            client_log: &client_log,
            server_log: &server_log,
            mode,
            sync: def.sync,
            render_path: &shot.render_path,
            eyes: def.shots == Shots::Eyes,
            check: def.check.is_some(),
            check_needs: def.check.map_or(&[], |c| c.needs),
            check_floors: def.check.map_or(&[], |c| c.floors),
            on_work_timings: on_work_timings(def, mode),
            beam_exposure: def.beam_exposure,
        };
        let judged = frames::judge(&options, out);
        if judged.as_ref().is_err_and(|exit| exit.status == verdict::VOID) {
            return judged;
        }
        failure.tell();
        if let Some(darken) = def.check.and_then(|c| c.darken) {
            let client_text = fs::read_to_string(&client_log).unwrap_or_default();
            let (display, _) = runs::env_display();
            map_darkened(
                darken,
                judged,
                failure.get(),
                &options,
                &client_text,
                &display,
                &window::display_refresh_hz,
                out,
            )
        } else {
            judged.and_then(|()| run_gates(def, visit, &layout, &client_log, on_reference, out))
        }
    };

    gate::run_stamped(
        &stamped,
        || preflight(entry, def, visit, &layout),
        |ready| run_body(&layout, def, visit, &paths, &ready, entry.measures, &failure),
        judge,
        out,
    )
    // A stamp that cannot be ended returns before the judge: what the body kept is still told, unless
    // the run is void.
    .inspect_err(|exit| failure.tell_unless_void(exit))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame_gates::Window;
    use crate::run;
    use crate::run::guards::{GUARD_MARGIN, ticks_span};
    use crate::runs::How;
    use crate::scratch::Scratch;
    use std::fmt::Write as _;
    use std::path::PathBuf;

    struct ExpectedRun {
        name: &'static str,
        def: FrameRun,
    }

    /// A check or evidence run's definition, spelled out: synced, shooting viewpoints, passing the server
    /// nothing, not settling, taking the judge's on-work timings of its mode, wanting no beam exposure and
    /// no gates, and no words.
    fn row(
        name: &'static str,
        set: &'static str,
        ticks: u64,
        seats: &'static [&'static [&'static str]],
        client_args: &'static [&'static str],
        check: Option<Check>,
    ) -> ExpectedRun {
        ExpectedRun {
            name,
            def: FrameRun {
                set,
                length: Length::Ticks(ticks),
                sync: Sync::Synced,
                shots: Shots::Viewpoints,
                seats,
                server_args: &[],
                client_args,
                settle: false,
                on_work: OnWork::ByMode,
                beam_exposure: false,
                gates: RunGates::None,
                budget: None,
                arguments: Arguments::None,
                check,
            },
        }
    }

    /// The runs that are evidence to be looked at: no light check, so no `Check`, and each its own set.
    fn evidence_runs() -> [ExpectedRun; 5] {
        [
            row("cracks-look", "cracks-look", 1200, &[GLOWSTICK], CRACKS_SHOWN_AT, None),
            row("cracks-look-night", "cracks-look-night", 1200, &[GLOWSTICK], CRACKS_SHOWN_AT_NIGHT, None),
            row("pitch", "pitch", 300, &[&["--pitch", "0.2"], &["--pitch", "0"], &["--pitch", "-0.2"]], &[], None),
            row(
                "walkers",
                "walkers",
                300,
                &[
                    &[],
                    &["--hold", "right,turn-left", "--pace", "0.3"],
                    &["--hold", "forward,turn-left", "--pace", "0.3"],
                    &["--hold", "back,turn-right", "--pace", "0.3"],
                    &["--hold", "jump"],
                    &["--hold", "forward,turn-left"],
                ],
                &[],
                None,
            ),
            row(
                "action",
                "action",
                300,
                &[
                    &["--break-every", "7", "--place-every", "11"],
                    &["--pitch", "0"],
                    &["--place-every", "7", "--break-every", "10"],
                ],
                &[],
                None,
            ),
        ]
    }

    /// The table's frame runs that measure nothing, by their names.
    fn unmeasured_frame_runs() -> Vec<&'static runs::Run> {
        runs::TABLE.iter().filter(|r| matches!(r.how, How::Frames(_)) && !r.measures).collect()
    }

    /// `item` is in the table as a drawn, unmeasured frame run of its spelled definition, on a set that exists.
    fn assert_spelled(item: &ExpectedRun) {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).expect("repo root");
        let entry = runs::find(item.name).unwrap_or_else(|| panic!("missing table entry {}", item.name));
        assert!(entry.drawn, "{} must be drawn", item.name);
        assert!(!entry.measures, "{} must not measure", item.name);
        let How::Frames(def) = entry.how else {
            panic!("{} must be How::Frames", item.name);
        };
        assert_eq!(*def, item.def, "definition mismatch for {}", item.name);
        let content_file = repo_root.join("content/sets").join(format!("{}.content.ts", def.set));
        assert!(content_file.is_file(), "missing content set file {}", content_file.display());
    }

    #[test]
    fn the_evidence_run_definitions_match_their_specification() {
        for item in &evidence_runs() {
            assert_spelled(item);
        }
    }

    #[test]
    #[allow(clippy::too_many_lines)] // a row for every run
    fn all_check_run_definitions_match_their_specification() {
        let chk =
            |needs: &'static [&'static str], darken: Option<&'static str>| Some(Check { needs, floors: &[], darken });
        let expected = [
            row("doll-grounded", "doll-grounded", 300, &[&[]], &[], None),
            row("glow", "glow", 300, &[&[]], &[], chk(&["carried", "actors"], None)),
            row("glow-unlit", "glow-unlit", 300, &[&[]], &[], chk(&["actors"], None)),
            row("glow-cave", "glow-cave", 300, &[CAVE_WALK], &[], chk(&["carried", "actors"], None)),
            row("glow-cave-unlit", "glow-cave-unlit", 300, &[CAVE_WALK], &[], chk(&["actors"], None)),
            row("glow-cave-day", "glow-cave-day", 600, &[CAVE_WALK], &[], chk(&["carried", "actors"], None)),
            row("glow-hand", "glow-hand", 300, &[HAND_1], &[], chk(&["carried", "actors"], None)),
            row(
                "glow-roof",
                "glow-roof",
                300,
                &[&[]],
                &[],
                Some(Check { needs: &["carried", "actors"], floors: GLOW_ROOF_FLOORS, darken: None }),
            ),
            row(
                "glow-slates",
                "glow-slates",
                300,
                &[&[]],
                &[],
                Some(Check { needs: &["carried", "actors"], floors: GLOW_SLATES_FLOORS, darken: None }),
            ),
            row("glow-beam", "glow-beam", 300, &[HAND_1, &[]], &[], chk(&["beamed", "actors"], None)),
            row(
                "glow-beam-coarse",
                "glow-beam-coarse",
                300,
                &[HAND_1, &[]],
                &[],
                chk(&["beamed", "coarse-beamed", "actors"], None),
            ),
            row("glow-beam-own", "glow-beam-own", 300, &[], HAND_1, chk(&["beamed", "actors"], None)),
            row(
                "glow-beam-own-coarse",
                "glow-beam-coarse",
                300,
                &[],
                HAND_1,
                chk(&["beamed", "coarse-beamed", "actors"], None),
            ),
            row("sky-day", "day", 300, &[], &[], chk(&["lit"], None)),
            row("sky-night", "night", 300, &[], &[], chk(&["lit"], None)),
            row("sky-day-enclosed", "day-enclosed", 300, &[], &[], chk(&[], None)),
            row("sky-night-enclosed", "night-enclosed", 300, &[], &[], chk(&[], None)),
            row("darkened-terrain", "day", 300, &[], &[], chk(&["lit"], Some("terrain"))),
            row("darkened-actors", "glow", 300, &[&[]], &[], chk(&["carried", "actors"], Some("actors"))),
            row("wood-light", "wood-light", 300, &[], &[], chk(&["lit", "plants", "plants-unheld"], None)),
            row(
                "wood-light-beam",
                "wood-light-beam",
                300,
                &[],
                &[],
                Some(Check { needs: &["plants", "plants-beamed"], floors: WOOD_LIGHT_BEAM_FLOORS, darken: None }),
            ),
            row(
                "wood-light-lamp",
                "wood-light-lamp",
                300,
                &[&["--place-every", "30", "--pitch", "-0.15"]],
                &[],
                chk(&["plants"], None),
            ),
            row("yard-light", "yard-light", 300, &[], &[], chk(&["lit"], None)),
            row("yard-light-night", "yard-light-night", 300, &[], &[], chk(&["lit"], None)),
            row(
                "yard-light-lamp",
                "yard-light-lamp",
                300,
                &[&[]],
                &[],
                Some(Check { needs: &["carried", "actors"], floors: YARD_LIGHT_LAMP_FLOORS, darken: None }),
            ),
            row(
                "tunnel-lamp",
                "tunnel-lamp",
                300,
                &[&[]],
                &[],
                Some(Check { needs: &["carried", "actors"], floors: TUNNEL_LAMP_FLOORS, darken: None }),
            ),
            ExpectedRun {
                name: "still-light",
                def: FrameRun {
                    length: Length::Window,
                    arguments: Arguments::TicksOrSet,
                    ..row("still-light", "still-farm-noon", 300, &[], &[], chk(&["judged"], None)).def
                },
            },
            ExpectedRun {
                name: "still-marks",
                def: FrameRun {
                    length: Length::Window,
                    arguments: Arguments::TicksOrSet,
                    ..row("still-marks", "still-marks-noon", 300, &[], STILL_MARKS_AT, chk(&["judged"], None)).def
                },
            },
            row(
                "darkened-plants",
                "wood-light",
                300,
                &[],
                &[],
                chk(&["lit", "plants", "plants-unheld"], Some("plants")),
            ),
            row(
                "darkened-plants-beam",
                "wood-light-beam",
                300,
                &[],
                &[],
                Some(Check {
                    needs: &["plants", "plants-beamed"],
                    floors: WOOD_LIGHT_BEAM_FLOORS,
                    darken: Some("plants-beam"),
                }),
            ),
            row(
                "darkened-plants-lamp",
                "wood-light-lamp",
                300,
                &[&["--place-every", "30", "--pitch", "-0.15"]],
                &[],
                chk(&["plants"], Some("plants-lamp")),
            ),
            row("coarse-look-48", "coarse-look-48", 1200, &[&[]], &[], None),
            row("coarse-look-32", "coarse-look-32", 1200, &[&[]], &[], None),
        ];

        // These and the evidence runs are every unmeasured frame run there is.
        assert_eq!(unmeasured_frame_runs().len(), expected.len() + evidence_runs().len());
        for item in &expected {
            assert_spelled(item);
        }
    }

    /// The arguments of the windowed client of run `name` on its definition's own visit, with the
    /// files it writes under `/run`.
    fn client_args_of(name: &str, def: &FrameRun) -> Vec<String> {
        let (shot_png, viewpoints_dir, eyes_png) = (
            PathBuf::from(format!("/run/{name}.png")),
            PathBuf::from(format!("/run/{name}-viewpoints")),
            PathBuf::from(format!("/run/{name}-eyes.png")),
        );
        let paths = RunPaths {
            name,
            server_log: Path::new("/run/server.log"),
            client_log: Path::new("/run/client.log"),
            shot_png: &shot_png,
            viewpoints_dir: &viewpoints_dir,
            eyes_png: &eyes_png,
        };
        let measures = runs::find(name).expect("named run in table").measures;
        client_args(def, &visit(name, def, &[]).unwrap(), &paths, "127.0.0.1:7777", measures)
    }

    #[test]
    fn client_args_match_expected_flags() {
        assert_eq!(
            client_args_of("glow-beam-own-coarse", &GLOW_BEAM_OWN_COARSE),
            vec![
                "--ui-clicks",
                "trust",
                "--shot",
                "/run/glow-beam-own-coarse.png",
                "--viewpoint-shots",
                "/run/glow-beam-own-coarse-viewpoints",
                "--check-light",
                "--hand",
                "1",
                "--ticks",
                "300",
                "127.0.0.1:7777",
            ]
        );
        assert_eq!(
            client_args_of("darkened-actors", &DARKENED_ACTORS),
            vec![
                "--ui-clicks",
                "trust",
                "--shot",
                "/run/darkened-actors.png",
                "--viewpoint-shots",
                "/run/darkened-actors-viewpoints",
                "--check-light",
                "--check-darken",
                "actors",
                "--ticks",
                "300",
                "127.0.0.1:7777",
            ]
        );
    }

    /// The reader of a check line stops at its first word that is no count, so one printed after that is read as 0.
    #[test]
    fn every_count_a_check_asks_for_is_printed_where_the_reader_finds_it() {
        let source = include_str!("../../../../client/src/window_main.c");
        let start = source.find("check: viewpoint %s, %").expect("the client prints a check line");
        let line = &source[start..];
        let line = &line[..line.find(", worst %").expect("its counts end at the worst pixel")];
        let printed = line.replace(['"', '\n'], " ").replace("PRIu32", " ").replace('%', " ");
        let printed: Vec<&str> = printed.split(',').map(str::trim).collect();
        let mut asked = OTHER_FAULTS.to_vec();
        for run in runs::TABLE {
            let How::Frames(FrameRun { check: Some(check), .. }) = run.how else { continue };
            asked.extend(check.needs);
            asked.extend(check.floors.iter().map(|&(kind, _)| kind));
            asked.extend(check.darken.map(darker_of));
        }
        for kind in asked {
            assert!(printed.contains(&kind), "no count of {kind} before the worst pixel in the client's check line");
        }
    }

    #[test]
    fn dispatch_refuses_script_runs_and_extra_arguments() {
        let mut out = Vec::new();
        assert_eq!(run::dispatch(&["world"], &mut out).unwrap_err().status, 2);
        assert_eq!(run::dispatch(&["doll-grounded", "extra"], &mut out).unwrap_err().status, 2);
    }

    #[test]
    fn guard_derivation_counts_check_settle_frames_and_keeps_server_above_client() {
        let client = ClientTiming { visit_ticks: 20, visit_timeout: Duration::from_secs(30) };
        let server = ServerTiming { tick_hz: 30, idle_timeout: Duration::from_secs(10) };
        let view = ViewTiming {
            camera_path: Duration::from_millis(13_500),
            measure_span: None,
            viewpoints: 4,
            check_settle_frames: 120,
        };

        let guards = |def: &FrameRun| compute_guards(def, def.length, client, server, view);
        let unchecked = guards(&DOLL_GROUNDED);
        let checked = guards(&GLOW);
        assert_eq!(checked.client.checked_sub(unchecked.client), Some(SLOWEST_DRAWN_FRAME * 480));

        // 0, 1 and 2 seats: server guard is always at least client guard even when idle_timeout < visit_timeout.
        for def in [&SKY_DAY, &GLOW, &GLOW_BEAM] {
            let g = guards(def);
            assert!(g.server >= g.client, "server guard {:?} < client guard {:?} for {}", g.server, g.client, def.set);
        }

        // Exact formula for 2 seats (glow-beam): each seat's join, then the whole visit, which waits
        // twice, on top of its stay of ticks, camera path and light check.
        let stay = view.visit_stay(GLOW_BEAM.length.ticks().unwrap(), server.tick_hz) + SLOWEST_DRAWN_FRAME * 480;
        let g2 = guards(&GLOW_BEAM);
        assert_eq!(g2.client, client.visit_timeout * 2 + stay + GUARD_MARGIN);
        let expected_server = client.visit_timeout * 2
            + (client.visit_timeout * 2 + stay)
            + process::DEFAULT_GRACE
            + server.idle_timeout
            + GUARD_MARGIN;
        assert_eq!(g2.server, expected_server);
    }

    /// Every run with a budget fails on the reference machine when it is over it in the frame, the terrain or the
    /// window, and on any machine when the GPU never timed a pass the run names, and no other set's visit by the same
    /// run is held to it. The land and the actors are said and fail no run.
    #[test]
    fn the_budgeted_runs_fail_over_their_budget_and_no_other_set_has_one() {
        const AT: [(&str, u64); 6] = [
            ("gpu", 14_000),
            ("gpu-terrain", 7_000),
            ("gpu-window", 2_500),
            ("gpu-land", 99_000),
            ("gpu-actors", 98_000),
            ("gpu-upload", 1_000),
        ];
        let folder = Scratch::new("gpu-budget");
        let path = folder.path().to_owned();
        let layout = Layout { out: path.clone(), cargo: path.clone(), run_dir: path.clone(), measured_view: None };
        // The run's first words of failure, and what it said, for a log with `AT` but for one timing's p99 and count, or
        // with no line of that timing where its count is none.
        let judged = |run: &str, words: &[&str], but: Option<(&str, u64, Option<u64>)>, on_reference: bool| {
            let How::Frames(def) = runs::find(run).expect("a run").how else { panic!("a frame run") };
            let visit = visit(run, def, words).unwrap_or_else(|_| panic!("the run's words"));
            let mut text = String::from("display: x11, compositor on, window manager any, window 1920x1080\n");
            for (name, p99) in AT {
                let (p99, counted) = match but {
                    Some((other, p99, counted)) if other == name => (p99, counted),
                    _ => (p99, Some(900)),
                };
                let Some(counted) = counted else { continue };
                let _ = writeln!(
                    text,
                    "timing {name} [gpu timer]: p50 1..2 p95 2..3 p99 {}..{p99} max 99999 mean 2 us, {counted} counted",
                    p99 - 1
                );
            }
            let log = path.join("client.log");
            fs::write(&log, text).expect("a log");
            let mut out = Vec::new();
            let done = run_gates(def, &visit, &layout, &log, on_reference, &mut out);
            let why = done
                .err()
                .map(|exit| exit.said.expect("a failure says why").lines().next().unwrap_or_default().to_owned());
            (why, String::from_utf8(out).expect("text"))
        };
        let budgeted: [(&str, &[&str]); 11] = [
            ("frame-unsynced", &["trial-town-street"]),
            ("frame-unsynced", &["trial-new-ground-wood"]),
            ("frame-unsynced", &["trial-new-ground-wood-night-lit"]),
            ("town-street-night-lit", &[]),
            ("town-street-walk", &[]),
            ("town-street-walk-1080", &[]),
            ("frame-cracks-wall", &[]),
            ("frame-wall", &[]),
            ("frame-struck-wood", &[]),
            ("frame-struck-wood-night", &[]),
            ("new-ground-d256-night-lit", &[]),
        ];
        for (run, words) in budgeted {
            // A run's own gates come after its budget and fail on this log, which has only timings.
            let failed =
                |but, on_reference| judged(run, words, but, on_reference).0.filter(|why| why.starts_with("the GPU"));
            assert_eq!(failed(None, true), None, "{run} {words:?}: at its budget");
            for (name, of, most) in
                [("gpu", "a frame", 14_000), ("gpu-terrain", "the terrain", 7_000), ("gpu-window", "the window", 2_500)]
            {
                let over = most + 1;
                assert_eq!(
                    failed(Some((name, over, Some(900))), true),
                    Some(format!("the GPU took {over} us of {of} at p99, over its budget of {most} us")),
                    "{run} {words:?}"
                );
                assert_eq!(failed(Some((name, over, Some(900))), false), None, "{run}: another machine judges nothing");
            }
            for (name, part) in [
                ("gpu", "frame"),
                ("gpu-terrain", "terrain"),
                ("gpu-window", "window"),
                ("gpu-land", "land"),
                ("gpu-actors", "actors"),
                ("gpu-upload", "upload"),
            ] {
                for (on_reference, counted) in [(true, Some(0)), (false, Some(0)), (true, None), (false, None)] {
                    assert_eq!(
                        failed(Some((name, 900, counted)), on_reference),
                        Some(format!("the GPU timed no {part}, so its budget is not judged")),
                        "{run} {words:?}, {counted:?} counted"
                    );
                }
            }
            let said = judged(run, words, None, true).1;
            for line in [
                "budget: the GPU took 99000 us of trees and terrain at p99, beside 7000 us, unjudged",
                "budget: the GPU took 99000 us of actors and uploads at p99, beside 4000 us, unjudged",
            ] {
                assert!(said.lines().any(|had| had == line), "{run}: no '{line}' in\n{said}");
            }
        }
        for words in [&["trial-view-64"][..], &["300"], &[]] {
            let (why, said) = judged("frame-unsynced", words, Some(("gpu", 99_000, Some(0))), true);
            assert_eq!((why, said), (None, String::new()), "{words:?}");
        }
    }

    /// The run whose window's pass the owner's limit is for fails on the reference machine in a window much smaller than
    /// 1920x1080, and on any machine when the client did not say its size. A desktop's bars may keep some lines of it, and
    /// the size is said. A run in a small window says its pass beside what it once took, and is held to the same limit.
    #[test]
    fn the_window_s_limit_is_judged_in_a_window_of_its_size() {
        let judged = |def: &FrameRun, size: Option<&str>, on_reference: bool| {
            let mut text: String = size
                .map(|size| format!("display: x11, compositor on, window manager any, window {size}\n"))
                .unwrap_or_default();
            for name in ["gpu", "gpu-terrain", "gpu-window", "gpu-land", "gpu-actors", "gpu-upload"] {
                let _ = writeln!(
                    text,
                    "timing {name} [gpu timer]: p50 1..2 p95 2..3 p99 3..2400 max 2401 mean 2 us, 9 counted"
                );
            }
            let report = ClientReport::read(&text).expect("a client's log");
            let mut out = Vec::new();
            let done = frame_gates::within_budget(&report, def.budget.expect("a budget").most, on_reference, &mut out);
            (done, String::from_utf8(out).expect("text"))
        };
        for (size, fits) in [
            ("1920x1080", true),
            ("1920x1029", true),
            ("1920x1016", true),
            ("1920x1015", false),
            ("1919x1080", false),
            ("1280x720", false),
        ] {
            let (done, said) = judged(&TOWN_STREET_WALK_1080, Some(size), true);
            let small = format!("the window came up {size}, too small for the 1920x1080 its budget is for");
            assert_eq!(done, if fits { Ok(()) } else { Err(small) });
            let line = format!("budget: the window is {size}, of 1920x1080 asked for");
            assert_eq!(said.lines().any(|had| had == line), fits, "{size}:\n{said}");
            let (elsewhere, said) = judged(&TOWN_STREET_WALK_1080, Some(size), false);
            assert_eq!(elsewhere, Ok(()), "{size}: another machine judges nothing");
            assert!(said.lines().any(|had| had == line), "{size}:\n{said}");
        }
        for on_reference in [true, false] {
            let unsaid = "the client did not say its window's size, so its pass is not judged";
            assert_eq!(judged(&TOWN_STREET_WALK_1080, None, on_reference).0, Err(unsaid.to_owned()));
        }
        let (done, said) = judged(&TOWN_STREET_WALK, Some("1280x720"), true);
        assert_eq!(done, Ok(()));
        let line = "budget: the GPU took 2400 us of a small window at p99, beside 1500 us, unjudged";
        assert!(said.lines().any(|had| had == line), "no '{line}' in\n{said}");
    }

    #[test]
    fn a_visit_guard_counts_its_waits_and_a_settled_one_two_more() {
        let t = Duration::from_secs(30);
        let client = ClientTiming { visit_ticks: 20, visit_timeout: t };
        let server = ServerTiming { tick_hz: 30, idle_timeout: Duration::from_secs(10) };
        let view = ViewTiming {
            camera_path: Duration::from_millis(13_500),
            measure_span: None,
            viewpoints: 4,
            check_settle_frames: 120,
        };
        let guards = |def: &FrameRun| compute_guards(def, def.length, client, server, view);

        let eyes = guards(&FRAME_EYES);
        let stay = ticks_span(600, server.tick_hz) + view.camera_path;
        assert_eq!(eyes.client, t * 2 + stay + GUARD_MARGIN);

        let build = guards(&FRAME_BUILD);
        assert_eq!(build.client.checked_sub(eyes.client), Some(t * 2), "a settled visit waits twice more");
        assert_eq!(build.seat_join, eyes.seat_join, "a seat's settle happens while the run holds it");

        // A longer visit asked for moves the guard by the ticks it adds.
        let longer = compute_guards(&FRAME_EYES, Length::Ticks(900), client, server, view);
        assert_eq!(longer.client.checked_sub(eyes.client), Some(ticks_span(300, server.tick_hz)));

        for def in [&FRAME, &DIG, &FRAME_PLAYERS, &FRAME_EYES, &FRAME_BUILD, &FRAME_BEAM_NIGHT] {
            let g = guards(def);
            assert!(g.server >= g.client, "server guard {:?} < client guard {:?} for {}", g.server, g.client, def.set);
        }
    }

    #[test]
    fn window_mode_guard_and_refusal() {
        let t = Duration::from_secs(30);
        let client = ClientTiming { visit_ticks: 20, visit_timeout: t };
        let server = ServerTiming { tick_hz: 30, idle_timeout: Duration::from_secs(10) };
        let measured = ViewTiming {
            camera_path: Duration::from_millis(13_500),
            measure_span: Some(Duration::from_secs(25)),
            viewpoints: 4,
            check_settle_frames: 0,
        };
        let guards = compute_guards(&CROWD, Length::Window, client, server, measured);
        let stay = ticks_span(client.visit_ticks, server.tick_hz) + measured.camera_path + Duration::from_secs(25);
        assert_eq!(guards.client, t * 2 + stay + GUARD_MARGIN, "no constant of a window's own");
        assert!(guards.server >= guards.client);

        assert!(require_measured_viewpoint("trial-actors", Length::Window, &measured).is_ok());
        let unmeasured = ViewTiming { measure_span: None, ..measured };
        let refused = require_measured_viewpoint("base", Length::Window, &unmeasured).unwrap_err();
        assert_eq!(refused.status, 1);
        assert_eq!(refused.said.as_deref(), Some("base has no measured viewpoint, so a window run of it never ends"));
        assert!(
            require_measured_viewpoint("base", Length::Ticks(600), &unmeasured).is_ok(),
            "a ticks run ends on its ticks"
        );
    }

    /// The measured definitions, as the shell's words for them.
    #[derive(Debug, PartialEq)]
    struct Spelled {
        set: &'static str,
        length: Length,
        sync: Sync,
        shots: Shots,
        seats: Vec<String>,
        server_args: String,
        client_args: String,
        settle: bool,
        on_work: OnWork,
        beam_exposure: bool,
        gates: RunGates,
        /// Of whose visits a budget is held, its most of the frame, the terrain and the window, in microseconds, and the
        /// window it is for.
        budget: Option<(&'static [&'static str], [u64; 3], Window)>,
        arguments: Arguments,
        check: Option<Check>,
    }

    impl Spelled {
        fn of(def: &FrameRun) -> Self {
            Self {
                set: def.set,
                length: def.length,
                sync: def.sync,
                shots: def.shots,
                seats: def.seats.iter().map(|seat| seat.join(" ")).collect(),
                server_args: def.server_args.join(" "),
                client_args: def.client_args.join(" "),
                settle: def.settle,
                on_work: def.on_work,
                beam_exposure: def.beam_exposure,
                gates: def.gates,
                budget: def.budget.map(|Budgeted { sets, most }| {
                    (sets, [most.frame_us, most.terrain_us, most.window_us], most.window)
                }),
                arguments: def.arguments,
                check: def.check,
            }
        }

        /// A standing visit on `set` with the defaults, which the rows below depart from.
        fn standing(set: &'static str) -> Self {
            Self {
                set,
                length: Length::Ticks(600),
                sync: Sync::Synced,
                shots: Shots::Viewpoints,
                seats: Vec::new(),
                server_args: String::new(),
                client_args: String::new(),
                settle: false,
                on_work: OnWork::ByMode,
                beam_exposure: false,
                gates: RunGates::None,
                budget: None,
                arguments: Arguments::None,
                check: None,
            }
        }
    }

    /// The most of a frame, its terrain and its window that a run with a budget is held to, in microseconds.
    const PICTURE_US: [u64; 3] = [14_000, 7_000, 2_500];

    /// The seven seats' words, as the shell once spelled them.
    const SHELL_SEATS: [&str; 7] = [
        "--hold forward,turn-left --pace 0.3",
        "--hold right,turn-left --pace 0.3",
        "--hold back,turn-right --pace 0.3",
        "--hold jump",
        "--place-every 21 --break-every 30",
        "--place-every 24 --break-every 33",
        "--place-every 27 --break-every 39",
    ];

    fn shell_seats(each: impl Fn(usize, &str) -> String) -> Vec<String> {
        SHELL_SEATS.iter().enumerate().map(|(index, seat)| each(index, seat)).collect()
    }

    /// A crowd workload's run: a window on `set` that does not wait for the refresh, a seat for each of `seats` (a
    /// night's glowstick carrier, who takes no argument) and the flashlight in the bench's own hand when it has any.
    fn workload(set: &'static str, seats: &[&str]) -> Spelled {
        let night = !seats.is_empty();
        Spelled {
            length: Length::Window,
            sync: Sync::Unsynced,
            seats: seats.iter().map(|&seat| seat.to_owned()).collect(),
            client_args: if night { "--hand 1".into() } else { String::new() },
            ..Spelled::standing(set)
        }
    }

    /// A crowd workload's run with its crowd framed around the player, gated on the framing.
    fn framed(set: &'static str, seats: &[&str]) -> Spelled {
        Spelled { gates: RunGates::Framed, ..workload(set, seats) }
    }

    /// A `framed` crowd workload's run, gated on its beam lighting the nearest band too.
    fn lit(set: &'static str, seats: &[&str]) -> Spelled {
        Spelled { gates: RunGates::Lit, ..workload(set, seats) }
    }

    #[test]
    #[allow(clippy::too_many_lines)] // one table, a row a run
    fn all_measured_frame_run_definitions_match_their_specification() {
        let players = |set| Spelled {
            sync: Sync::Unsynced,
            seats: shell_seats(|_, seat| seat.to_owned()),
            ..Spelled::standing(set)
        };
        let eyes = |set| Spelled { shots: Shots::Eyes, ..players(set) };
        let cracks = |set, args: &[&str], chunks| Spelled {
            length: Length::Window,
            sync: Sync::Unsynced,
            client_args: args.join(" "),
            gates: RunGates::Cracked { chunks },
            ..Spelled::standing(set)
        };
        let struck =
            |set, args: &[&str], plants| Spelled { gates: RunGates::Struck { plants }, ..cracks(set, args, 1) };
        let builder = "--place-every 21 --break-every 30";
        let beam = |set, hand: &str| Spelled {
            client_args: format!("--hand {hand} {builder}"),
            beam_exposure: true,
            ..eyes(set)
        };
        let beams = |set| Spelled { seats: shell_seats(|_, seat| format!("{seat} --hand 1")), ..beam(set, "1") };
        let expected = [
            (
                "frame",
                Spelled { arguments: Arguments::TicksSet, gates: RunGates::Uncracked, ..Spelled::standing("base") },
            ),
            (
                "frame-wall",
                Spelled {
                    gates: RunGates::Uncracked,
                    budget: Some((&["cracks-wall"], PICTURE_US, Window::Small)),
                    ..cracks("cracks-wall", &[], 1)
                },
            ),
            (
                "frame-cracks-wall",
                Spelled {
                    budget: Some((&["cracks-wall"], PICTURE_US, Window::Small)),
                    ..cracks("cracks-wall", CRACKS_WALL_AT, 1)
                },
            ),
            ("frame-cracks-scattered", cracks("cracks-scattered", CRACKS_SCATTERED_AT, 64)),
            ("frame-struck-near", struck("trial-struck-near", STRUCK_NEAR_AT, 2)),
            ("frame-struck-near-night", struck("trial-struck-near-night-lit", STRUCK_NEAR_AT, 2)),
            (
                "frame-struck-wood",
                Spelled {
                    budget: Some((&["trial-new-ground-wood"], PICTURE_US, Window::Small)),
                    ..struck("trial-new-ground-wood", STRUCK_WOOD_AT, 64)
                },
            ),
            (
                "frame-struck-wood-night",
                Spelled {
                    budget: Some((&["trial-new-ground-wood-night-lit"], PICTURE_US, Window::Small)),
                    ..struck("trial-new-ground-wood-night-lit", STRUCK_WOOD_AT, 64)
                },
            ),
            ("crowd-d128", workload("trial-crowd-d128", &[])),
            ("crowd-d256", workload("trial-crowd-d256", &[])),
            ("crowd-d128-night", workload("trial-crowd-d128-night", &[""])),
            ("crowd-d256-night", workload("trial-crowd-d256-night", &[""])),
            ("crowd-d256-near", framed("trial-crowd-d256-near", &[])),
            ("crowd-d256-night-near", framed("trial-crowd-d256-night-near", &[""])),
            ("crowd-d256-night-near-lit", lit("trial-crowd-d256-night-near-lit", &[""])),
            (
                "horde-d256-night-lit",
                Spelled {
                    client_args: "--hand 1".into(),
                    gates: RunGates::DrawnLit { expected: 249, least_beamed: 16 },
                    ..workload("trial-horde-d256-night-lit", &[])
                },
            ),
            (
                "crowd-d128-told",
                Spelled { seats: vec![String::new()], gates: RunGates::Drawn(128), ..workload("trial-told-d128", &[]) },
            ),
            (
                "new-ground-d256-night-lit",
                Spelled {
                    client_args: "--hand 1".into(),
                    gates: RunGates::DrawnLit { expected: 249, least_beamed: 32 },
                    budget: Some((&["trial-new-ground-d256-night-lit"], PICTURE_US, Window::Small)),
                    ..workload("trial-new-ground-d256-night-lit", &[])
                },
            ),
            (
                "crowd-d256-told-near",
                Spelled {
                    seats: vec![String::new()],
                    gates: RunGates::ToldFramed { horde: 254, lit: false },
                    ..workload("trial-told-d256-near", &[])
                },
            ),
            (
                "crowd-d256-told-night-near-lit",
                Spelled {
                    gates: RunGates::ToldFramed { horde: 254, lit: true },
                    ..workload("trial-told-d256-night-near-lit", &[""])
                },
            ),
            (
                "dig",
                Spelled {
                    client_args: "--break-every 6 --place-every 10".into(),
                    gates: RunGates::BuildsAsked,
                    arguments: Arguments::Ticks,
                    ..Spelled::standing("base")
                },
            ),
            (
                "frame-unsynced",
                Spelled {
                    sync: Sync::Unsynced,
                    arguments: Arguments::TicksOrSet,
                    budget: Some((
                        &["trial-town-street", "trial-new-ground-wood", "trial-new-ground-wood-night-lit"],
                        PICTURE_US,
                        Window::Small,
                    )),
                    ..Spelled::standing("base")
                },
            ),
            (
                "crowd",
                Spelled {
                    length: Length::Window,
                    sync: Sync::Unsynced,
                    arguments: Arguments::Actors,
                    ..Spelled::standing("trial-actors")
                },
            ),
            ("frame-players", players("frame-players")),
            ("frame-eyes", Spelled { client_args: builder.into(), ..eyes("frame-eyes") }),
            (
                "frame-walk",
                Spelled {
                    client_args: "--hold forward,turn-left --pace 0.3".into(),
                    gates: RunGates::Walk { least_path_m: 1 },
                    ..eyes("frame-eyes")
                },
            ),
            (
                "town-street-night-lit",
                Spelled {
                    length: Length::Window,
                    sync: Sync::Unsynced,
                    beam_exposure: true,
                    gates: RunGates::Beamed,
                    budget: Some((&["trial-town-street-night-lit"], PICTURE_US, Window::Small)),
                    ..Spelled::standing("trial-town-street-night-lit")
                },
            ),
            (
                "town-street-walk",
                Spelled {
                    length: Length::Ticks(540),
                    sync: Sync::Unsynced,
                    shots: Shots::Eyes,
                    client_args: "--settle --hold forward".into(),
                    settle: true,
                    on_work: OnWork::Only(&["mesh-job", "worker-job"]),
                    gates: RunGates::Walk { least_path_m: 50 },
                    budget: Some((&["trial-town-street-walk"], PICTURE_US, Window::Small)),
                    ..Spelled::standing("trial-town-street-walk")
                },
            ),
            (
                "village-walk",
                Spelled {
                    length: Length::Ticks(540),
                    sync: Sync::Unsynced,
                    shots: Shots::Eyes,
                    client_args: "--settle --hold forward".into(),
                    settle: true,
                    on_work: OnWork::Only(&["mesh-job", "worker-job"]),
                    gates: RunGates::Walk { least_path_m: 50 },
                    ..Spelled::standing("trial-village-walk")
                },
            ),
            (
                "town-street-walk-1080",
                Spelled {
                    length: Length::Ticks(540),
                    sync: Sync::Unsynced,
                    shots: Shots::Eyes,
                    client_args: "--settle --hold forward".into(),
                    settle: true,
                    on_work: OnWork::Only(&["mesh-job", "worker-job"]),
                    gates: RunGates::Walk { least_path_m: 50 },
                    budget: Some((&["trial-town-street-walk-1080"], PICTURE_US, Window::FullHd)),
                    ..Spelled::standing("trial-town-street-walk-1080")
                },
            ),
            (
                "join-quit",
                Spelled {
                    length: Length::Ticks(60),
                    sync: Sync::Unsynced,
                    shots: Shots::Eyes,
                    client_args: "--settle --rejoins 20".into(),
                    settle: true,
                    on_work: OnWork::Only(&["mesh-job", "worker-job"]),
                    gates: RunGates::Rejoined(20),
                    ..Spelled::standing("trial-border-walk")
                },
            ),
            (
                "border-walk",
                Spelled {
                    length: Length::Ticks(11_700),
                    sync: Sync::Unsynced,
                    shots: Shots::Eyes,
                    client_args: "--settle --hold forward --shuttle 960 --stretch-over-us 14000".into(),
                    settle: true,
                    on_work: OnWork::Only(&["mesh-job", "worker-job"]),
                    gates: RunGates::BorderWalk { least_path_m: 1_900 },
                    ..Spelled::standing("trial-border-walk")
                },
            ),
            (
                "chase",
                Spelled {
                    length: Length::Ticks(1_800),
                    sync: Sync::Unsynced,
                    shots: Shots::Eyes,
                    client_args: "--settle --hold forward --shuttle 24".into(),
                    settle: true,
                    on_work: OnWork::Only(&["mesh-job", "worker-job"]),
                    gates: RunGates::Walk { least_path_m: 200 },
                    arguments: Arguments::TicksSet,
                    ..Spelled::standing("trial-chase")
                },
            ),
            (
                "frame-build",
                Spelled {
                    seats: shell_seats(|index, seat| {
                        format!("{seat} --latency-ms 50 --loss-permille 20 --seed {} --settle", index + 3)
                    }),
                    server_args: "--link-latency-ms 50 --link-loss-permille 20 --link-seed 1".into(),
                    client_args:
                        "--latency-ms 50 --loss-permille 20 --seed 2 --settle --place-every 21 --break-every 30".into(),
                    settle: true,
                    on_work: OnWork::Only(&["mesh-job", "worker-job"]),
                    gates: RunGates::Build,
                    ..eyes("frame-eyes")
                },
            ),
            (
                "frame-beam-night",
                Spelled {
                    seats: vec![String::new()],
                    client_args: "--hand 1".into(),
                    beam_exposure: true,
                    ..Spelled::standing("glow")
                },
            ),
            ("frame-beam", beam("frame-eyes", "1")),
            ("frame-beam-glow", beam("frame-eyes", "0")),
            ("frame-beam-near", beam("frame-eyes-near", "1")),
            ("frame-beam-glow-near", beam("frame-eyes-near", "0")),
            ("frame-beams", beams("frame-eyes")),
            ("frame-beams-coarse", beams("frame-eyes-coarse")),
        ];

        let measured_frames: Vec<_> =
            runs::TABLE.iter().filter(|run| matches!(run.how, How::Frames(_)) && run.measures).collect();
        assert_eq!(measured_frames.len(), expected.len());
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).expect("repo root");
        for (name, spelled) in expected {
            let entry = runs::find(name).unwrap_or_else(|| panic!("missing table entry {name}"));
            assert!(entry.measures && entry.drawn && !entry.recorded, "{name} is a drawn, unrecorded measurement");
            let How::Frames(def) = entry.how else { panic!("{name} must be How::Frames") };
            assert!(def.check.is_none(), "measured run {name} must not combine --shade-async with --check-light");
            assert_eq!(Spelled::of(def), spelled, "definition mismatch for {name}");
            let content_file = repo_root.join("content/sets").join(format!("{}.content.ts", def.set));
            assert!(content_file.is_file(), "missing content set file {}", content_file.display());
        }
    }

    #[test]
    fn measured_client_arguments_follow_the_shells_words_in_the_harness_order() {
        assert_eq!(
            client_args_of("frame-build", &FRAME_BUILD).join(" "),
            "--ui-clicks trust --shot /run/frame-build.png --eyes /run/frame-build-eyes.png --shade-async \
             --latency-ms 50 --loss-permille 20 --seed 2 --settle --place-every 21 --break-every 30 \
             --ticks 600 127.0.0.1:7777"
        );
        assert_eq!(
            client_args_of("dig", &DIG).join(" "),
            "--ui-clicks trust --shot /run/dig.png --viewpoint-shots /run/dig-viewpoints --shade-async \
             --break-every 6 --place-every 10 --ticks 600 127.0.0.1:7777"
        );
        for run in runs::TABLE {
            if let How::Frames(def) = run.how {
                let args = client_args_of(run.name, def);
                assert_eq!(
                    args.iter().any(|arg| arg == "--shade-async"),
                    run.measures,
                    "{} passes --shade-async iff it measures",
                    run.name
                );
            }
        }
    }

    #[test]
    fn run_arguments_resolve_or_refuse() {
        let resolved = |name: &str, words: &[&str]| {
            let entry = runs::find(name).unwrap();
            let How::Frames(def) = entry.how else { panic!("{name} must be How::Frames") };
            visit(name, def, words)
        };
        let visit_of = |set: &str, ticks: u64| Visit {
            set: set.to_owned(),
            length: Length::Ticks(ticks),
            extra_client_args: vec![],
        };
        let window_of = |set: &str, extra: &[&str]| Visit {
            set: set.to_owned(),
            length: Length::Window,
            extra_client_args: extra.iter().map(|&arg| arg.to_owned()).collect(),
        };
        assert_eq!(resolved("frame-unsynced", &[]).unwrap(), visit_of("base", 600));
        assert_eq!(resolved("frame-unsynced", &["300"]).unwrap(), visit_of("base", 300));
        assert_eq!(resolved("frame-unsynced", &["trial-view-64"]).unwrap(), window_of("trial-view-64", &[]));
        assert_eq!(resolved("crowd", &[]).unwrap(), window_of("trial-actors", &[]));
        assert_eq!(resolved("crowd", &["30"]).unwrap(), window_of("trial-actors", &["--actors", "30"]));
        assert_eq!(resolved("crowd", &["0"]).unwrap(), window_of("trial-actors", &["--actors", "0"]));
        assert_eq!(resolved("frame", &[]).unwrap(), visit_of("base", 600));
        assert_eq!(resolved("frame", &["300"]).unwrap(), visit_of("base", 300));
        assert_eq!(resolved("frame", &["300", "glow"]).unwrap(), visit_of("glow", 300));
        assert_eq!(resolved("dig", &["900"]).unwrap(), visit_of("base", 900));
        assert_eq!(resolved("frame-players", &[]).unwrap(), visit_of("frame-players", 600));
        assert_eq!(resolved("frame-beams", &[]).unwrap(), visit_of("frame-eyes", 600));

        for (name, words) in [
            ("frame", &["x"][..]),
            ("frame", &[""]),
            ("frame", &["0"]),
            ("frame", &["-1"]),
            ("frame", &["+5"]),
            ("frame", &["300", ""]),
            ("frame", &["1", "a", "b"]),
            ("dig", &["900", "x"]),
            ("dig", &[""]),
            ("frame-players", &["extra"]),
            ("frame-build", &["300"]),
            ("frame-unsynced", &[""]),
            ("frame-unsynced", &["0"]),
            ("frame-unsynced", &["300", "base"]),
            ("crowd", &["x"]),
            ("crowd", &[""]),
            ("crowd", &["+5"]),
            ("crowd", &["4294967296"]),
            ("crowd", &["1", "2"]),
        ] {
            let said = resolved(name, words).unwrap_err();
            assert_eq!(said.status, 2, "{name} {words:?} must be refused with usage");
            assert!(said.said.unwrap().starts_with(&format!("usage: harness run {name}")), "{name} {words:?}");
        }
    }

    fn valid_darkened_log(extra: &str) -> String {
        let mut text = String::new();
        let _ = writeln!(text, "gpu vendor Mesa | renderer llvmpipe | version 4.5");
        let _ = writeln!(text, "display: x11, compositor off, window manager none, window 1280x720");
        for &mark in frames::REPORTED_MARKS {
            let _ = writeln!(text, "mark {mark}: 1.000 ms");
        }
        for &block in frames::REPORTED_FROZEN_MEMORY {
            let _ =
                writeln!(text, "memory {block} frozen: block 1024 bytes, footprints 4096 bytes, resident 8192 bytes");
        }
        for &name in frames::REPORTED_TIMINGS {
            let counted = if name == "gpu" { 98 } else { 100 };
            let _ = writeln!(
                text,
                "timing {name} [wall]: p50 100..200 p95 200..300 p99 300..400 max 500 mean 150 us, {counted} counted"
            );
        }
        for &name in frames::REPORTED_ON_WORK_TIMINGS {
            let _ = writeln!(
                text,
                "timing {name} [wall]: p50 100..200 p95 200..300 p99 300..400 max 500 mean 150 us, 10 counted"
            );
        }
        let _ = writeln!(text, "untimed gpu frames: 2 of 100");
        let _ = writeln!(text, "memory at exit: resident 123 bytes; gpu memory unknown");
        let _ = writeln!(text, "visit-result OK");
        text.push_str(extra);
        text
    }

    fn darkened_options<'a>() -> JudgeOptions<'a> {
        JudgeOptions {
            name: "darkened-actors",
            stamp: Path::new("darkened.stamp"),
            client_status: 1,
            client_log: Path::new("darkened-client.log"),
            server_log: Path::new("darkened-server.log"),
            mode: Mode::Ticks,
            sync: Sync::Synced,
            render_path: "",
            eyes: false,
            check: true,
            check_needs: &[],
            check_floors: &[],
            on_work_timings: frames::REPORTED_ON_WORK_TIMINGS,
            beam_exposure: false,
        }
    }

    #[test]
    fn darkened_mapping_refuses_a_wrong_shade_record_beside_darker_pixels() {
        let options = darkened_options();
        let refresh = |_: &str| Some("60".to_owned());

        // The count alone is enough: a verdict that names only the darker pixels does not hide it.
        for verdict in [
            "fails, a pixel drawn darker than the sim and a shade record wrong",
            "fails, a pixel drawn darker than the sim",
        ] {
            let log = valid_darkened_log(&format!(
                "shot: viewpoint a, 10 runs of 64 quads drawn, session held\n\
                 check: viewpoint a, 100 samples, 100 judged, 0 skipped, 3 darker, 3 darker-actors, 1 bad-records, worst -0.2: {verdict}\n",
            ));
            let mut out = Vec::new();
            let err =
                map_darkened("actors", Err(Exit::status(1)), Cause::Client, &options, &log, "", &refresh, &mut out)
                    .unwrap_err();
            assert_eq!(err.status, 1);
            let said = err.said.unwrap();
            assert!(said.contains("reported 1 bad-records pixels"), "{verdict}: {said}");
        }
    }

    /// A run darkened on purpose proves the check only where the pixels it darkened are what the check found: not by
    /// darker pixels of something else, alone or beside them, nor with another fault in the picture, nor by a picture
    /// that shows none of what was darkened, whatever its verdict names.
    #[test]
    fn a_darkened_run_proves_the_check_only_by_what_it_darkened() {
        let refresh = |_: &str| Some("60".to_owned());
        let mapped = |darken: &str, needs: &[&str], counts: &str| {
            let log = valid_darkened_log(&format!(
                "shot: viewpoint a, 10 runs of 64 quads drawn, session held\n\
                 check: viewpoint a, 100 samples, 100 judged, {counts}, worst 2.0: \
                 fails, a pixel drawn darker than the sim\n",
            ));
            let options = JudgeOptions { check_needs: needs, ..darkened_options() };
            let mut out = Vec::new();
            map_darkened(darken, Err(Exit::status(1)), Cause::Client, &options, &log, "", &refresh, &mut out)
                .map_err(|exit| exit.said.expect("a failure says why"))
        };
        for (run, kind) in [
            (&DARKENED_TERRAIN, "darker-terrain"),
            (&DARKENED_ACTORS, "darker-actors"),
            (&DARKENED_PLANTS, "darker-plants"),
            (&DARKENED_PLANTS_BEAM, "darker-plants-beamed"),
            (&DARKENED_PLANTS_LAMP, "darker-plants"),
        ] {
            let Some(Check { needs, darken: Some(darken), .. }) = run.check else { panic!("a darkened run") };
            assert!(!needs.is_empty(), "{darken}: it judges what the good run judges");
            let all_but = |none: &str| {
                let counts = needs.iter().map(|&need| format!("{} {need}", if need == none { 0 } else { 9 }));
                counts.collect::<Vec<_>>().join(", ")
            };
            let shown = all_but("");
            let refused = |counts: &str, why: &str| {
                let said = mapped(darken, needs, counts).expect_err("no proof");
                assert!(said.contains(why), "{darken}, {counts}: {said}");
            };
            mapped(darken, needs, &format!("{shown}, 3 darker, 3 {kind}")).unwrap_or_else(|said| panic!("{said}"));

            refused(&format!("{shown}, 3 darker, 0 {kind}"), &format!("reported 3 darker, 0 {kind}"));
            refused(&format!("{shown}, 3 darker"), &format!("reported 3 darker, 0 {kind}"));
            refused(&format!("{shown}, 5 darker, 3 {kind}"), &format!("reported 5 darker, 3 {kind}"));
            for fault in OTHER_FAULTS {
                refused(&format!("{shown}, 3 darker, 3 {kind}, 2 {fault}"), &format!("reported 2 {fault} pixels"));
            }
            for need in needs {
                let without = all_but(need);
                refused(&format!("{without}, 3 darker, 3 {kind}"), &format!("judged no {need} pixel"));
            }
        }
    }

    #[test]
    fn darkened_mapping_accepts_only_clean_darker_pixel_failures() {
        let options = darkened_options();
        let refresh = |_: &str| Some("60".to_owned());

        // Ok from judge fails.
        let mut out = Vec::new();
        let err = map_darkened("actors", Ok(()), Cause::None, &options, "", "", &refresh, &mut out).unwrap_err();
        assert_eq!(err.status, 1);
        assert!(err.said.unwrap().contains("passed a run whose actors was darkened on purpose"));

        // Status 1 with 0 darker fails.
        let zero_darker = valid_darkened_log(
            "shot: viewpoint a, 10 runs of 64 quads drawn, session held\n\
             check: viewpoint a, 100 samples, 100 judged, 0 skipped, 0 darker, 0 bad-records, worst 0.0\n",
        );
        let mut out = Vec::new();
        let err =
            map_darkened("actors", Err(Exit::status(1)), Cause::Client, &options, &zero_darker, "", &refresh, &mut out)
                .unwrap_err();
        assert_eq!(err.status, 1);
        assert!(err.said.unwrap().contains("not for a darker pixel alone"));

        // Status 1 with 3 darker, 3 darker-actors, 0 bad-records, gates passing, visit-result OK, cause Client -> Ok.
        let good = valid_darkened_log(
            "shot: viewpoint a, 10 runs of 64 quads drawn, session held\n\
             check: viewpoint a, 100 samples, 100 judged, 0 skipped, 3 darker, 3 darker-actors, 0 bad-records, worst -0.2: fails, a pixel drawn darker than the sim\n",
        );
        let mut out = Vec::new();
        map_darkened("actors", Err(Exit::status(1)), Cause::Client, &options, &good, "", &refresh, &mut out).unwrap();
        assert!(
            String::from_utf8(out)
                .unwrap()
                .contains("darkened: the light check failed the run whose actors was darkened")
        );

        // Second viewpoint failing for another reason -> fails.
        let other_reason = valid_darkened_log(
            "shot: viewpoint a, 10 runs of 64 quads drawn, session held\n\
             shot: viewpoint b, 10 runs of 64 quads drawn, session held\n\
             check: viewpoint a, 100 samples, 100 judged, 0 skipped, 3 darker, 3 darker-actors, 0 bad-records, worst -0.2: fails, a pixel drawn darker than the sim\n\
             check: viewpoint b, 100 samples, 0 judged, 100 skipped, 0 darker, 0 bad-records, worst 0.0: fails, no pixel judged\n",
        );
        let mut out = Vec::new();
        let err = map_darkened(
            "actors",
            Err(Exit::status(1)),
            Cause::Client,
            &options,
            &other_reason,
            "",
            &refresh,
            &mut out,
        )
        .unwrap_err();
        assert_eq!(err.status, 1);
        assert!(err.said.unwrap().contains("not for a darker pixel alone"));

        // Second viewpoint Unjudged (fails check_light in gates) -> fails.
        let unjudged = valid_darkened_log(
            "shot: viewpoint a, 10 runs of 64 quads drawn, session held\n\
             shot: viewpoint b, 10 runs of 64 quads drawn, session held\n\
             check: viewpoint a, 100 samples, 100 judged, 0 skipped, 3 darker, 3 darker-actors, worst -0.2: fails, a pixel drawn darker than the sim\n\
             check: viewpoint b never settled in 120 frames\n",
        );
        let mut out = Vec::new();
        let err =
            map_darkened("actors", Err(Exit::status(1)), Cause::Client, &options, &unjudged, "", &refresh, &mut out)
                .unwrap_err();
        assert_eq!(err.status, 1);
        assert!(err.said.unwrap().contains("not for a darker pixel alone"));

        // Missing visit-result OK -> fails.
        let no_visit_ok = good.replace("visit-result OK\n", "");
        let mut out = Vec::new();
        let err =
            map_darkened("actors", Err(Exit::status(1)), Cause::Client, &options, &no_visit_ok, "", &refresh, &mut out)
                .unwrap_err();
        assert_eq!(err.status, 1);
        assert!(err.said.unwrap().contains("no 'visit-result OK' line"));

        // Cause Other (e.g. a seat left) -> fails.
        let mut out = Vec::new();
        let err = map_darkened("actors", Err(Exit::status(1)), Cause::Other, &options, &good, "", &refresh, &mut out)
            .unwrap_err();
        assert_eq!(err.status, 1);
        assert!(err.said.unwrap().contains("not for a darker pixel alone"));

        // Statuses 3, 2 and 143 pass through unchanged.
        for status in [verdict::VOID, 2, 143] {
            let mut out = Vec::new();
            let err = map_darkened(
                "actors",
                Err(Exit::status(status)),
                Cause::Client,
                &options,
                &good,
                "",
                &refresh,
                &mut out,
            )
            .unwrap_err();
            assert_eq!(err.status, status);
        }
    }
}
