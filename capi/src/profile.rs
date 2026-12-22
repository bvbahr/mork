//! A play profile: the newest frames' rows and the timings' summaries, with what made them, written
//! to the player's folder for the player to send back, so that a stutter felt in play reaches the
//! lead as the frames it was. A text file of lines in the shapes the harness already reads, which a
//! person can open too. It names its build, content and machine, but it is no stamp and no
//! measurement: a play session cannot answer for the machine's load, governor or power, so its
//! figures are data points, never judged against a budget.

use std::fmt::{self, Write as _};
use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::time::Duration;

use mork_core::content::MorkExtent;
use mork_core::identity::{MorkContentIdentity, build_id_text};
use mork_core::machine;
use mork_core::replica::MorkViewDistanceMetres;
use mork_core::workers::Pool;

use crate::plan::MorkViewBound;
use crate::timings::Timings;

/// The folder of the player's folder the profiles go to.
pub const PROFILES: &str = "profiles";
/// A profile's file name, around when it was taken.
const PREFIX: &str = "profile-";
const SUFFIX: &str = ".txt";

/// Why a profile is written, as its file says. Codes are appended, never renumbered: the client
/// compiles them in, and they cross the API as a `u32`.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MorkProfileCause {
    /// The player pressed the key that writes one.
    Key = 0,
    /// A run for play quit, or one that had rejoined: the figures of the view distance it ended at.
    Quit = 1,
    /// The client is about to leave and join again, for another view distance, which starts its figures afresh.
    Rejoin = 2,
}

impl MorkProfileCause {
    /// The cause a code from C names; `None` for a code that names none.
    pub const fn from_code(code: u32) -> Option<Self> {
        match code {
            0 => Some(Self::Key),
            1 => Some(Self::Quit),
            2 => Some(Self::Rejoin),
            _ => None,
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Key => "key",
            Self::Quit => "quit",
            Self::Rejoin => "rejoin",
        }
    }
}

/// How far the run saw when the profile was taken: the view distance in use and where the fog begins, ending at it on
/// the ground; and what the session was sized for, with what kept that short of the player's. They tell a reader of a
/// profile what its frames drew.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ViewDistanceAndFog {
    pub view_distance_m: MorkViewDistanceMetres,
    pub fog_start_m: f32,
    pub session_view_m: MorkExtent,
    pub bound: MorkViewBound,
}

/// What made a profile, beside the build this core is, which it names itself.
pub struct Maker<'a> {
    pub cause: MorkProfileCause,
    /// The GPU that drew, as the client's graphics backend names it.
    pub gpu: &'a str,
    /// The frames the GPU's figures trail by: a row holds the GPU's times of the frame this many
    /// rows before it, as they arrive.
    pub gpu_trail: u32,
    /// The content held, `None` while none is.
    pub content: Option<MorkContentIdentity>,
    pub view_distance_and_fog: ViewDistanceAndFog,
    /// When it was taken, since the Unix epoch.
    pub taken: Duration,
}

/// The profile's text: what made it, a part and its value a line as a stamp's parts are; the
/// timings' summaries for the run so far; then the frames' rows.
pub fn text(maker: &Maker, timings: &Timings, pool: &Pool) -> String {
    let mut text = String::new();
    write_text(&mut text, maker, timings, pool).expect("a String takes any text");
    text
}

fn write_text(text: &mut String, maker: &Maker, timings: &Timings, pool: &Pool) -> fmt::Result {
    let unknown = || "unknown".to_owned();
    writeln!(text, "profile play, no measurement")?;
    writeln!(text, "build {}", build_id_text())?;
    match maker.content {
        Some(content) => writeln!(text, "content {:016x} {:016x}", content.structural, content.full)?,
        None => writeln!(text, "content none")?,
    }
    let ViewDistanceAndFog {
        view_distance_m: MorkViewDistanceMetres { horizontal, vertical, coarse_beyond },
        fog_start_m,
        session_view_m: MorkExtent { horizontal_m: session_h, vertical_m: session_v },
        bound,
    } = maker.view_distance_and_fog;
    writeln!(text, "view-distance-m {horizontal} {vertical} coarse {} {}", coarse_beyond[0], coarse_beyond[1])?;
    writeln!(text, "session-view-distance-m {session_h} {session_v} bound {}", bound.name())?;
    #[expect(clippy::cast_precision_loss, reason = "a view distance's metres are exact in an f32")]
    let fog_end_m = horizontal as f32;
    writeln!(text, "fog-m {fog_start_m} {fog_end_m}")?;
    writeln!(text, "host {}", machine::host().unwrap_or_else(unknown))?;
    writeln!(text, "cpu-model {}", machine::cpu_model().unwrap_or_else(unknown))?;
    writeln!(text, "threads {}", machine::threads().map_or_else(unknown, |threads| threads.to_string()))?;
    // A part is a line: a line break in the driver's name would make one of its own.
    let gpu: String = maker.gpu.chars().map(|char| if char.is_control() { ' ' } else { char }).collect();
    writeln!(text, "gpu {gpu}")?;
    writeln!(text, "gpu-trail {}", maker.gpu_trail)?;
    writeln!(text, "taken {}.{:09}", maker.taken.as_secs(), maker.taken.subsec_nanos())?;
    writeln!(text, "cause {}", maker.cause.name())?;
    timings.write_summaries(pool, text)?;
    timings.write_rows(text)
}

/// Where the player's profiles go, and how many of them are kept there. The default is nowhere, which
/// a core shut down holds.
#[derive(Default)]
pub struct Profiles {
    folder: PathBuf,
    kept: u32,
}

impl Profiles {
    pub fn new(player_dir: &Path, kept: u32) -> Self {
        Self { folder: player_dir.join(PROFILES), kept }
    }

    /// The file a profile taken at `taken`, since the Unix epoch, is written to.
    pub fn path(&self, taken: Duration) -> PathBuf {
        self.folder.join(format!("{PREFIX}{}-{:03}{SUFFIX}", taken.as_secs(), taken.subsec_millis()))
    }

    /// Writes `text` as the profile at `path`, which `path` made, never over another, then removes
    /// the oldest profiles past those kept, never this one. Fails, naming the file and the system's
    /// error, when the profile could not be written, and then removes what it wrote of it, or when
    /// one is there already; what could not be removed, a line each, is what it returns otherwise.
    ///
    /// A plain write, not synced: it is written in a frame, and a sync's wait on a slow disk would
    /// be the capture's stall. A profile is a data point, not a player's keys, so one cut short by
    /// a crash in the next instant is lost, and one cut short as it is written reads as cut short:
    /// its rows end mid-line, and the folder's bound counts it.
    pub fn write(&self, path: &Path, text: &str) -> Result<String, String> {
        let unwritten = |error: io::Error| format!("{}: {error}", path.display());
        fs::create_dir_all(&self.folder).map_err(unwritten)?;
        let mut file = File::create_new(path).map_err(unwritten)?;
        if let Err(error) = file.write_all(text.as_bytes()) {
            drop(file);
            // A failure on a failure: the error that stopped the write is the one to say.
            let _ = fs::remove_file(path);
            return Err(unwritten(error));
        }
        Ok(self.prune(path))
    }

    /// Removes the oldest profiles past those kept, `written` aside, which a clock set back can make
    /// look the oldest. Only names `path` makes are profiles, ordered by when they say they were
    /// taken; any other file in the folder is the player's, and stays.
    fn prune(&self, written: &Path) -> String {
        let mut untidy = String::new();
        let entries = match fs::read_dir(&self.folder) {
            Ok(entries) => entries,
            Err(error) => return format!("{}: {error}", self.folder.display()),
        };
        let written = written.file_name();
        let mut older: Vec<(Duration, PathBuf)> = entries
            .filter_map(|entry| {
                let name = entry.ok()?.file_name();
                let taken = taken_of(name.to_str()?)?;
                (Some(name.as_os_str()) != written).then(|| (taken, self.folder.join(name)))
            })
            .collect();
        older.sort();
        // The profile just written is one of those kept.
        let past = (older.len() + 1).saturating_sub(self.kept as usize);
        for (_, path) in &older[..past.min(older.len())] {
            if let Err(error) = fs::remove_file(path) {
                writeln!(untidy, "{}: {error}", path.display()).expect("a String takes any text");
            }
        }
        untidy
    }
}

/// When the profile `name` says it was taken, for a name `Profiles::path` makes; `None` for any
/// other.
fn taken_of(name: &str) -> Option<Duration> {
    let (secs, millis) = name.strip_prefix(PREFIX)?.strip_suffix(SUFFIX)?.split_once('-')?;
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    if !digits(secs) || millis.len() != 3 || !digits(millis) {
        return None;
    }
    Some(Duration::new(secs.parse().ok()?, 0) + Duration::from_millis(millis.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use mork_test_support::Scratch;

    use super::*;

    #[test]
    fn every_cause_code_names_its_cause_and_no_other() {
        for cause in [MorkProfileCause::Key, MorkProfileCause::Quit, MorkProfileCause::Rejoin] {
            assert_eq!(MorkProfileCause::from_code(cause as u32), Some(cause));
        }
        assert_eq!(MorkProfileCause::from_code(3), None);
    }

    #[test]
    fn a_profile_names_what_made_it_and_holds_the_summaries_and_the_rows() {
        let timings = Timings::default();
        let pool = Pool::new();
        let maker = Maker {
            cause: MorkProfileCause::Key,
            gpu: "a\nGPU",
            gpu_trail: 4,
            content: Some(MorkContentIdentity { structural: 1, full: 0xab }),
            view_distance_and_fog: ViewDistanceAndFog {
                view_distance_m: MorkViewDistanceMetres { horizontal: 128, vertical: 48, coarse_beyond: [48, 96] },
                session_view_m: MorkExtent { horizontal_m: 160, vertical_m: 96 },
                fog_start_m: 80.0,
                bound: MorkViewBound::Memory,
            },
            taken: Duration::new(1_765_000_000, 5),
        };
        let text = text(&maker, &timings, &pool);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "profile play, no measurement");
        assert!(lines.contains(&"content 0000000000000001 00000000000000ab"));
        assert!(lines.contains(&"view-distance-m 128 48 coarse 48 96"));
        assert!(lines.contains(&"session-view-distance-m 160 96 bound memory"));
        assert!(lines.contains(&"fog-m 80 128"));
        assert!(lines.contains(&"gpu a GPU"), "a line break in the GPU's name is no line of its own");
        assert!(lines.contains(&"gpu-trail 4"));
        assert!(lines.contains(&"taken 1765000000.000000005"));
        assert!(lines.contains(&"cause key"));
        for part in ["build ", "host ", "cpu-model ", "threads ", "columns: start-us capture "] {
            assert!(lines.iter().any(|line| line.starts_with(part)), "no {part:?} in {text}");
        }
    }

    #[test]
    fn the_folder_keeps_the_newest_profiles() {
        let player = Scratch::new("profiles");
        let profiles = Profiles::new(player.path(), 2);
        let taken = [Duration::new(9_999, 999_000_000), Duration::from_secs(10_000), Duration::new(10_000, 5_000_000)];
        for at in taken {
            let path = profiles.path(at);
            assert_eq!(profiles.write(&path, "a profile"), Ok(String::new()));
        }
        let mut left: Vec<String> = fs::read_dir(player.path().join(PROFILES))
            .expect("the folder")
            .map(|entry| entry.expect("an entry").file_name().into_string().expect("text"))
            .collect();
        left.sort();
        assert_eq!(left, ["profile-10000-000.txt", "profile-10000-005.txt"], "the oldest, of fewer digits, is gone");
        let again = profiles.write(&profiles.path(taken[2]), "a profile").expect_err("a profile is never overwritten");
        assert!(again.contains("profile-10000-005.txt"), "{again}");
    }

    /// The names of the files in the profiles folder, in order.
    fn names_in(player: &Scratch) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(player.path().join(PROFILES))
            .expect("the folder")
            .map(|entry| entry.expect("an entry").file_name().into_string().expect("text"))
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_profile_taken_on_a_clock_set_back_is_kept_and_the_oldest_other_goes() {
        let player = Scratch::new("profiles-set-back");
        let profiles = Profiles::new(player.path(), 2);
        for secs in [10_000, 10_001, 5_000] {
            assert_eq!(profiles.write(&profiles.path(Duration::from_secs(secs)), "a profile"), Ok(String::new()));
        }
        assert_eq!(names_in(&player), ["profile-10001-000.txt", "profile-5000-000.txt"]);
    }

    #[test]
    fn only_the_names_a_profile_is_given_are_profiles_and_the_players_own_files_stay() {
        let player = Scratch::new("profiles-own-files");
        let folder = player.path().join(PROFILES);
        fs::create_dir_all(&folder).expect("the folder");
        let own = ["notes.txt", "profile-a.txt", "profile-the-cave-stutter.txt", "profile-1796923966-299 (copy).txt"];
        for name in own {
            fs::write(folder.join(name), "the player's").expect("written");
        }
        let profiles = Profiles::new(player.path(), 1);
        for secs in [10_000, 10_001] {
            assert_eq!(profiles.write(&profiles.path(Duration::from_secs(secs)), "a profile"), Ok(String::new()));
        }
        let mut expected: Vec<&str> = own.into_iter().chain(["profile-10001-000.txt"]).collect();
        expected.sort_unstable();
        assert_eq!(names_in(&player), expected);
    }

    #[test]
    fn a_profiles_name_says_when_it_was_taken() {
        assert_eq!(taken_of("profile-10000-005.txt"), Some(Duration::new(10_000, 5_000_000)));
        for other in ["profile-10000-05.txt", "profile--005.txt", "profile-1e3-005.txt", "profile-10000-005.log", "x"] {
            assert_eq!(taken_of(other), None, "{other}");
        }
    }
}
