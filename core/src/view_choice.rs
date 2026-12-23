//! The player's choice of view: how far they see, where coarse terrain begins and where the fog does,
//! each one of content's offers, kept in their folder between starts. A preference, not a key: a file
//! that cannot be read gives content's default and never keeps the game from starting.

use std::fmt::{self, Write as _};
use std::fs::File;
use std::io::{self, Read as _};
use std::path::Path;

use crate::content::{CoarseShares, ExtentContent, MorkViewOffers, ViewDistanceContent};
use crate::fixed_text::FixedText;
use crate::publication::{MOST_WHOLE_PATH_BYTES, WholeFile, say_error};
use crate::replica::MorkViewDistanceMetres;

/// The file of the player's folder that keeps their choice.
pub const VIEW_SETTINGS: &str = "view_settings";

/// The most bytes a view settings file holds; a longer one is not one.
const MOST_BYTES: usize = 1024;

/// The most bytes of what is said of the file: its path, and after it room for the reason.
const SAID_BYTES: usize = MOST_WHOLE_PATH_BYTES + 1024;

/// What is said of the file when it cannot be read or written, naming it.
pub type ViewSaid = FixedText<SAID_BYTES>;

/// The names the file's lines begin with, one line a setting.
const DISTANCE: &str = "view-distance-m";
const COARSE: &str = "coarse";
const FOG: &str = "fog-start";

/// Which of the player's settings an offer is of. Codes are appended, never renumbered: the client
/// compiles them in, and they cross the C API as a `u32`.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MorkViewSetting {
    Distance = 0,
    Coarse = 1,
    Fog = 2,
}

impl MorkViewSetting {
    /// The setting a code from C names; `None` for a code that names none.
    pub const fn from_code(code: u32) -> Option<Self> {
        match code {
            0 => Some(Self::Distance),
            1 => Some(Self::Coarse),
            2 => Some(Self::Fog),
            _ => None,
        }
    }
}

/// A view distance, coarse steps and fog start, in metres and shares, never places in a list, so that
/// a kept choice outlives a change to content's lists.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewChoice {
    pub distance: ExtentContent,
    pub coarse: CoarseShares,
    pub fog_start: f32,
}

impl ViewChoice {
    /// The choice of a player who has made none: content's defaults.
    #[must_use]
    pub fn default_of(offers: &MorkViewOffers) -> Self {
        Self {
            distance: offers.distances().nth(offers.default_distance as usize).expect("the default is offered"),
            coarse: offers.coarse()[offers.default_coarse as usize],
            fog_start: offers.fog_starts()[offers.default_fog as usize],
        }
    }

    /// `kept` as `offers` has it: each value the nearest offer at or below it, or the smallest offer when
    /// it is below every one.
    #[must_use]
    pub fn snapped(kept: Self, offers: &MorkViewOffers) -> Self {
        let within = |offer: ExtentContent| offer.within(kept.distance) == offer;
        let distance = offers.distances().rev().find(|&offer| within(offer)).or_else(|| offers.distances().next());
        let coarse = offers
            .coarse()
            .iter()
            .rev()
            .find(|shares| shares.iter().zip(kept.coarse).all(|(&share, kept)| share <= kept))
            .unwrap_or(&offers.coarse()[0]);
        let starts = offers.fog_starts();
        let fog_start = starts.iter().rev().find(|&&start| start <= kept.fog_start).unwrap_or(&starts[0]);
        Self { distance: distance.expect("a view distance is offered"), coarse: *coarse, fog_start: *fog_start }
    }

    /// The offer of `setting` at `index` in place of this choice's; `None` past its list.
    #[must_use]
    pub fn choosing(mut self, offers: &MorkViewOffers, setting: MorkViewSetting, index: usize) -> Option<Self> {
        match setting {
            MorkViewSetting::Distance => self.distance = offers.distances().nth(index)?,
            MorkViewSetting::Coarse => self.coarse = *offers.coarse().get(index)?,
            MorkViewSetting::Fog => self.fog_start = *offers.fog_starts().get(index)?,
        }
        Some(self)
    }

    /// The view distance in use in a session that sees `session`: the choice's, no farther on either axis
    /// than the session's, with its coarse steps as shares of it.
    #[must_use]
    pub fn view_in(&self, session: ExtentContent) -> MorkViewDistanceMetres {
        ViewDistanceContent::at(self.distance.within(session), self.coarse)
    }

    /// Whether this choice's coarse steps are the option `shares`.
    #[must_use]
    #[expect(clippy::float_cmp, reason = "a choice holds one of its list's own values")]
    pub fn is_coarse(&self, shares: CoarseShares) -> bool {
        self.coarse == shares
    }

    /// Whether this choice's fog begins at the option `start`.
    #[must_use]
    #[expect(clippy::float_cmp, reason = "a choice holds one of its list's own values")]
    pub fn is_fog(&self, start: f32) -> bool {
        self.fog_start == start
    }

    /// Where the fog begins, in metres, seeing `horizontal_m` on the ground.
    #[must_use]
    pub fn fog_start_m(&self, horizontal_m: u32) -> f32 {
        #[expect(clippy::cast_precision_loss, reason = "a view distance's metres are exact in an f32")]
        let end_m = horizontal_m as f32;
        self.fog_start * end_m
    }

    /// The file's text: a line a setting.
    fn text(&self) -> FixedText<MOST_BYTES> {
        let Self { distance: ExtentContent { horizontal_m, vertical_m }, coarse: [first, second], fog_start } = *self;
        let mut text = FixedText::new();
        writeln!(text, "{DISTANCE} {horizontal_m} {vertical_m}\n{COARSE} {first} {second}\n{FOG} {fog_start}")
            .expect("a fixed text takes any text");
        text
    }

    /// A choice from the file's text, each setting once and no other line; the reason otherwise.
    fn parse(text: &str) -> Result<Self, String> {
        let (mut distance, mut coarse, mut fog_start) = (None, None, None);
        for (at, line) in text.lines().enumerate() {
            let mut words = line.split(' ');
            let name = words.next().unwrap_or_default();
            let values: Vec<&str> = words.collect();
            let unread = || format!("line {} is not a setting: {line:?}", at + 1);
            let twice = match (name, values.as_slice()) {
                (DISTANCE, [horizontal, vertical]) => {
                    let metres = |value: &str| value.parse::<u32>().map_err(|_| unread());
                    let read = ExtentContent { horizontal_m: metres(horizontal)?, vertical_m: metres(vertical)? };
                    distance.replace(read).is_some()
                }
                (COARSE, [first, second]) => {
                    let share = |value: &str| {
                        value.parse::<f64>().ok().filter(|share| share.is_finite() && *share >= 0.0).ok_or_else(unread)
                    };
                    coarse.replace([share(first)?, share(second)?]).is_some()
                }
                (FOG, [start]) => {
                    let start = start.parse::<f32>().ok().filter(|start| (0.0..1.0).contains(start));
                    fog_start.replace(start.ok_or_else(unread)?).is_some()
                }
                _ => return Err(unread()),
            };
            if twice {
                return Err(format!("line {} says {name} again", at + 1));
            }
        }
        match (distance, coarse, fog_start) {
            (Some(distance), Some(coarse), Some(fog_start)) => Ok(Self { distance, coarse, fog_start }),
            _ => Err(format!("it does not say each of {DISTANCE}, {COARSE} and {FOG}")),
        }
    }
}

/// The text of the file at `path`; `None` when there is none.
fn read(path: &Path) -> Result<Option<String>, String> {
    let mut text = String::new();
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    file.take(MOST_BYTES as u64 + 1).read_to_string(&mut text).map_err(|error| error.to_string())?;
    if text.len() > MOST_BYTES {
        return Err(format!("it is longer than {MOST_BYTES} bytes"));
    }
    Ok(Some(text))
}

/// The player's choice as the core holds it, and the file that keeps it. It holds no heap: what it keeps
/// lies where it does, in the client's process block.
#[derive(Debug)]
pub struct KeptView {
    offers: MorkViewOffers,
    choice: ViewChoice,
    /// The choice the file holds, or stands for when there is none; `None` for a file that could not be
    /// read, or whose last write failed, which the next keep replaces.
    kept: Option<ViewChoice>,
    file: WholeFile,
    /// The file's path, to name it by.
    named: FixedText<MOST_WHOLE_PATH_BYTES>,
    /// Why the file could not be read at the start, naming it; empty when it could.
    fault: ViewSaid,
}

impl KeptView {
    /// The choice kept in the player's `folder`, as `offers` has it: content's default without a file,
    /// and with one that cannot be read, which `fault` then says. Refused when the file's path is longer
    /// than is held. It uses transient heap, so it belongs to startup.
    pub fn load(folder: &Path, offers: MorkViewOffers) -> io::Result<Self> {
        let path = folder.join(VIEW_SETTINGS);
        let file = WholeFile::new(&path).map_err(|error| {
            let why = format!("the view settings file cannot be named, as {error}: {}", path.display());
            io::Error::new(error.kind(), why)
        })?;
        let mut named = FixedText::new();
        write!(named, "{}", path.display()).expect("a fixed text takes any text");
        let default = ViewChoice::default_of(&offers);
        let loaded = read(&path).and_then(|text| text.map(|text| ViewChoice::parse(&text)).transpose());
        let mut fault = ViewSaid::new();
        let (choice, kept) = match loaded {
            Ok(kept) => {
                let choice = kept.map_or(default, |kept| ViewChoice::snapped(kept, &offers));
                (choice, Some(choice))
            }
            Err(why) => {
                write!(fault, "{}: {why}", path.display()).expect("a fixed text takes any text");
                (default, None)
            }
        };
        Ok(Self { offers, choice, kept, file, named, fault })
    }

    #[must_use]
    pub fn offers(&self) -> &MorkViewOffers {
        &self.offers
    }

    #[must_use]
    pub fn choice(&self) -> ViewChoice {
        self.choice
    }

    /// Why the file could not be read at the start; empty when it could.
    #[must_use]
    pub fn fault(&self) -> &str {
        self.fault.as_str()
    }

    /// Takes `choice` as the player's, which the next keep writes.
    pub fn choose(&mut self, choice: ViewChoice) {
        self.choice = choice;
    }

    /// Writes the choice to the file when it is not what the file holds: true once written, false when
    /// there was nothing to write. A crash leaves the old file or the new one, never part of either.
    /// Neither a write nor its failure uses the heap.
    pub fn keep(&mut self) -> io::Result<bool> {
        if self.kept == Some(self.choice) {
            return Ok(false);
        }
        let text = self.choice.text();
        if text.is_cut() {
            // A file longer than is read back would not keep the choice.
            return Err(io::Error::from(io::ErrorKind::FileTooLarge));
        }
        // A write that fails may still have put the new file in place, so what the file holds is unknown.
        self.kept = None;
        self.file.replace(text.as_str().as_bytes())?;
        self.kept = Some(self.choice);
        Ok(true)
    }

    /// Says to `out` why a keep failed with `error`, naming the file.
    pub fn say_unwritten(&self, error: &io::Error, out: &mut dyn fmt::Write) -> fmt::Result {
        write!(out, "{}: ", self.named.as_str())?;
        say_error(error, out)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use mork_test_support::{Scratch, thread_allocations, thread_live_bytes};

    use super::*;

    fn load(folder: &Path, offers: MorkViewOffers) -> KeptView {
        KeptView::load(folder, offers).expect("the path is held")
    }

    const fn view(horizontal_m: u32, vertical_m: u32) -> ExtentContent {
        ExtentContent { horizontal_m, vertical_m }
    }

    fn offers_of(distances: &[ExtentContent], coarse: &[CoarseShares], fog_starts: &[f32]) -> MorkViewOffers {
        MorkViewOffers::of(&ViewDistanceContent {
            offers: distances.to_vec(),
            default: distances[distances.len() / 2],
            coarse: coarse.to_vec(),
            default_coarse: coarse[coarse.len() / 2],
            fog_starts: fog_starts.to_vec(),
            default_fog_start: fog_starts[fog_starts.len() / 2],
        })
    }

    /// Three offers of each, the middle one the default.
    fn offers() -> MorkViewOffers {
        offers_of(
            &[view(64, 48), view(128, 96), view(184, 96)],
            &[[0.375, 0.625], [0.5625, 0.75], [0.75, 0.875]],
            &[0.5, 0.625, 0.75],
        )
    }

    fn choice(distance: ExtentContent, coarse: CoarseShares, fog_start: f32) -> ViewChoice {
        ViewChoice { distance, coarse, fog_start }
    }

    #[test]
    fn a_choice_kept_reads_back_as_it_was_chosen() {
        let scratch = Scratch::new("view-settings");
        fs::create_dir_all(scratch.path()).expect("the folder is made");
        let mut kept = load(scratch.path(), offers());
        let chosen = choice(view(184, 96), [0.375, 0.625], 0.75);
        kept.choose(chosen);
        assert!(kept.keep().expect("written"));
        let text = fs::read_to_string(scratch.path().join(VIEW_SETTINGS)).expect("the file is there");
        assert_eq!(text, "view-distance-m 184 96\ncoarse 0.375 0.625\nfog-start 0.75\n", "metres and shares");
        let again = load(scratch.path(), offers());
        assert_eq!((again.choice(), again.fault()), (chosen, ""));
        assert_eq!(fs::read_dir(scratch.path()).expect("the folder reads").count(), 1, "no draft stays");
    }

    #[test]
    fn a_keep_writes_only_a_choice_the_file_does_not_hold() {
        let scratch = Scratch::new("view-settings-unchanged");
        fs::create_dir_all(scratch.path()).expect("the folder is made");
        let file = scratch.path().join(VIEW_SETTINGS);
        let mut kept = load(scratch.path(), offers());
        let default = kept.choice();
        assert!(!kept.keep().expect("nothing to write"));
        kept.choose(choice(view(64, 48), default.coarse, default.fog_start));
        kept.choose(default);
        assert!(!kept.keep().expect("nothing to write"), "stepped away and back");
        assert!(!file.exists(), "a player who changed nothing has no file");
        kept.choose(choice(view(64, 48), default.coarse, default.fog_start));
        assert!(kept.keep().expect("written"));
        fs::remove_file(&file).expect("removed");
        assert!(!kept.keep().expect("nothing to write"), "written once");
        assert!(!file.exists());
    }

    /// A folder that may be written to and not read lets the new file be put in place and refuses the sync after.
    #[cfg(unix)]
    #[test]
    fn a_choice_gone_back_to_after_a_failed_keep_is_written() {
        use std::os::unix::fs::PermissionsExt as _;
        let scratch = Scratch::new("view-settings-unsynced");
        fs::create_dir_all(scratch.path()).expect("the folder is made");
        let allow = |mode| fs::set_permissions(scratch.path(), fs::Permissions::from_mode(mode)).expect("set");
        let mut kept = load(scratch.path(), offers());
        let first = kept.choice();
        let second = choice(view(64, 48), first.coarse, first.fog_start);
        kept.choose(second);
        allow(0o300);
        let failed = kept.keep();
        allow(0o700);
        assert_eq!(failed.expect_err("the folder cannot be synced").kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(load(scratch.path(), offers()).choice(), second, "the file was put in place");
        kept.choose(first);
        assert!(kept.keep().expect("written"));
        assert_eq!(load(scratch.path(), offers()).choice(), first);
    }

    #[test]
    fn a_kept_value_is_the_nearest_offer_at_or_below_it_or_the_smallest() {
        let kept = choice(view(160, 96), [0.6, 0.8], 0.7);
        // Content that has since dropped the offer each value was chosen from.
        let shrunk = offers_of(&[view(64, 48), view(128, 96)], &[[0.375, 0.625], [0.5625, 0.75]], &[0.5, 0.625]);
        assert_eq!(ViewChoice::snapped(kept, &shrunk), choice(view(128, 96), [0.5625, 0.75], 0.625));
        assert_eq!(
            ViewChoice::snapped(choice(view(184, 96), [0.75, 0.875], 0.75), &offers()),
            choice(view(184, 96), [0.75, 0.875], 0.75),
            "an offer is itself"
        );
        assert_eq!(
            ViewChoice::snapped(choice(view(16, 16), [0.0, 0.0], 0.0), &offers()),
            choice(view(64, 48), [0.375, 0.625], 0.5),
            "below every offer"
        );
        // Neither axis of a view distance goes past what was chosen, and nor does either coarse step.
        assert_eq!(ViewChoice::snapped(choice(view(184, 48), [0.8, 0.7], 0.5), &offers()).distance, view(64, 48));
        assert_eq!(ViewChoice::snapped(choice(view(184, 48), [0.8, 0.7], 0.5), &offers()).coarse, [0.375, 0.625]);
        let scratch = Scratch::new("view-settings-shrunk");
        fs::create_dir_all(scratch.path()).expect("the folder is made");
        let file = scratch.path().join(VIEW_SETTINGS);
        let text = "view-distance-m 160 96\ncoarse 0.6 0.8\nfog-start 0.7\n";
        fs::write(&file, text).expect("written");
        let mut loaded = load(scratch.path(), shrunk);
        assert_eq!(loaded.choice(), choice(view(128, 96), [0.5625, 0.75], 0.625));
        assert!(!loaded.keep().expect("nothing to write"));
        assert_eq!(fs::read_to_string(&file).expect("kept"), text, "what was chosen stays until a change");
    }

    #[test]
    fn without_a_file_the_choice_is_contents_default() {
        let scratch = Scratch::new("view-settings-missing");
        let kept = load(scratch.path(), offers());
        assert_eq!(kept.choice(), choice(view(128, 96), [0.5625, 0.75], 0.625));
        assert_eq!(kept.fault(), "");
    }

    #[test]
    fn a_damaged_file_gives_the_default_says_so_and_is_replaced_at_the_next_keep() {
        let whole = "view-distance-m 64 48\ncoarse 0.375 0.625\nfog-start 0.5\n";
        let damaged = [
            "",
            "view-distance-m 64 48\ncoarse 0.375 0.625\n",
            "view-distance-m 64\ncoarse 0.375 0.625\nfog-start 0.5\n",
            "view-distance-m 64 -48\ncoarse 0.375 0.625\nfog-start 0.5\n",
            "view-distance-m 64 48\ncoarse 0.375 NaN\nfog-start 0.5\n",
            "view-distance-m 64 48\ncoarse -0.375 0.625\nfog-start 0.5\n",
            "view-distance-m 64 48\ncoarse 0.375 0.625\nfog-start 1\n",
            "view-distance-m 64 48\ncoarse 0.375 0.625\nfog-start 0.5\nfog-start 0.5\n",
            "view-distance-m 64 48\ncoarse 0.375 0.625\nfog-start 0.5\nrain 1\n",
            // Every byte read of it is in order: only its length says it is not the file.
            &format!("{}{}\n", whole.trim_end(), "0".repeat(MOST_BYTES)),
        ];
        for text in damaged {
            let scratch = Scratch::new("view-settings-damaged");
            fs::create_dir_all(scratch.path()).expect("the folder is made");
            let file = scratch.path().join(VIEW_SETTINGS);
            fs::write(&file, text).expect("written");
            let mut kept = load(scratch.path(), offers());
            assert_eq!(kept.choice(), ViewChoice::default_of(&offers()), "{text:?}");
            assert!(kept.fault().starts_with(&format!("{}: ", file.display())), "{text:?}: {}", kept.fault());
            assert!(kept.keep().expect("written"), "{text:?}: replaced though nothing was chosen");
            let again = load(scratch.path(), offers());
            assert_eq!((again.choice(), again.fault()), (ViewChoice::default_of(&offers()), ""), "{text:?}");
        }
    }

    #[test]
    fn a_file_that_cannot_be_read_gives_the_default_and_a_keep_that_fails_says_so() {
        let scratch = Scratch::new("view-settings-unreadable");
        // A folder where the file belongs: it neither reads nor takes a rename.
        fs::create_dir_all(scratch.path().join(VIEW_SETTINGS).join("in-the-way")).expect("the folder is made");
        let mut kept = load(scratch.path(), offers());
        assert_eq!(kept.choice(), ViewChoice::default_of(&offers()));
        assert_ne!(kept.fault(), "");
        assert!(kept.keep().is_err());
        assert!(kept.keep().is_err(), "still unwritten, so tried again");
        assert_eq!(fs::read_dir(scratch.path()).expect("the folder reads").count(), 1, "no draft stays");
    }

    #[test]
    fn the_view_in_use_is_the_choice_no_farther_than_the_sessions_on_either_axis() {
        let chosen = choice(view(184, 96), [0.5, 0.75], 0.625);
        let in_use = |session| {
            let seen = chosen.view_in(session);
            (seen.horizontal, seen.vertical, seen.coarse_beyond)
        };
        assert_eq!(in_use(view(256, 128)), (184, 96, [92, 138]), "the choice, in a longer session");
        assert_eq!(in_use(view(128, 128)), (128, 96, [64, 96]), "coarse steps are shares of what is seen");
        assert_eq!(in_use(view(256, 48)), (184, 48, [92, 138]), "each axis on its own");
        assert_eq!(chosen.fog_start_m(128), 80.0);
    }

    #[test]
    fn a_loaded_choice_holds_no_heap_and_a_keep_allocates_none() {
        let scratch = Scratch::new("view-settings-heap");
        fs::create_dir_all(scratch.path()).expect("the folder is made");
        let file = scratch.path().join(VIEW_SETTINGS);
        fs::write(&file, "nonsense\n").expect("written");
        let held = thread_live_bytes();
        let mut kept = load(scratch.path(), offers());
        assert_eq!(thread_live_bytes(), held, "the path and the fault lie in the value");
        assert_ne!(kept.fault(), "");

        kept.choose(choice(view(184, 96), [0.375, 0.625], 0.75));
        let made = thread_allocations();
        assert!(kept.keep().expect("written"));
        assert!(!kept.keep().expect("nothing to write"));
        assert_eq!(thread_allocations(), made);

        fs::remove_file(&file).expect("removed");
        fs::create_dir_all(file.join("in-the-way")).expect("made");
        kept.choose(choice(view(64, 48), [0.375, 0.625], 0.75));
        let mut said = ViewSaid::new();
        let made = thread_allocations();
        let error = kept.keep().expect_err("a folder is in the way");
        kept.say_unwritten(&error, &mut said).expect("said");
        assert_eq!(thread_allocations(), made);
        assert_eq!(said.as_str(), format!("{}: {error}", file.display()));
    }

    #[test]
    fn a_folder_too_long_to_keep_a_file_in_is_refused_by_name() {
        let folder = "a".repeat(MOST_WHOLE_PATH_BYTES);
        let error = KeptView::load(Path::new(&folder), offers()).expect_err("too long");
        let said = error.to_string();
        assert!(said.contains(&format!("the most is {MOST_WHOLE_PATH_BYTES}")), "{said}");
        assert!(said.ends_with(&format!("{folder}/{VIEW_SETTINGS}").replace('/', std::path::MAIN_SEPARATOR_STR)));
    }
}
