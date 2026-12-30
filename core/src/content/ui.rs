use std::path::Path;

use serde::Deserialize;

use super::{Content, ContentError, LocalFile, between, within};
use crate::protocol::CRACK_STAGES;

/// The largest UI script the client takes: the client holds its text, and compiles it once.
pub const MORK_UI_SCRIPT_BYTES: usize = 64 * 1024;

/// The longest name of a UI script, with its NUL: the client names the script in what it reports.
pub const MORK_UI_SCRIPT_NAME_BYTES: usize = 128;

/// The most memory a UI script or the UI's drawing may be lent: past this a screen is not a
/// screen.
pub const MAX_UI_HEAP_KIB: u32 = 64 * 1024;

/// The least a script may be lent: a Luau VM with the script loaded takes some hundred KiB, though
/// it opens none of Luau's libraries.
pub const MIN_UI_SCRIPT_HEAP_KIB: u32 = 512;

/// The least the UI may be drawn in: the drawing library's context and its font atlas at
/// `MAX_UI_TEXT_PX`, RGBA, with the client's every glyph baked before the first frame, and the base
/// screens drawn. ui-test draws them in a draw heap of exactly this.
pub const MIN_UI_DRAW_HEAP_KIB: u32 = 2048;

/// The smallest text: Intel One Mono's own floor for text on a screen.
pub const MIN_UI_TEXT_PX: u32 = 9;

/// The largest text, which the draw heap's floor is sized for.
pub const MAX_UI_TEXT_PX: u32 = 48;

/// The most script frames whose CPU a frame's allowance looks back over; the host keeps each.
pub const MAX_UI_WINDOW_FRAMES: u32 = 64;

/// The longest any UI time limit may be: a UI that needs more than a second is a hang.
pub const MAX_UI_BUDGET_MS: u32 = 1000;

/// The longest a notice may stay up: past a minute it is part of the screen.
pub const MAX_UI_NOTICE_MS: u32 = 60_000;

/// `ui.json`: the UI mod the client runs, and the limits it runs under (D-XWZZ4ZLC54CTEBWR).
/// Local: a UI is the player's own, and never crosses the wire.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct UiContent {
    /// The mod's script: a path inside the content folder.
    pub script: String,
    /// The script's memory, which it may fill within a frame, and what it may keep across frames.
    pub script_heap_kib: u32,
    pub script_keeps_kib: u32,
    /// The memory the UI is drawn in.
    pub draw_heap_kib: u32,
    /// The script's CPU allowance: a frame's budget, which unused frames of the window lend it.
    pub frame_budget_us: u32,
    pub window_frames: u32,
    /// The CPU the script's top level may take to load.
    pub load_budget_ms: u32,
    /// How long a script stuck in one call is waited for after its interrupt, before its thread is
    /// given up.
    pub grace_ms: u32,
    /// How long after a join the player is told that their view distance is short.
    pub view_notice_ms: u32,
    pub look: UiLookContent,
}

/// The longest any length of the UI's look may be: past it a margin or a gap is off the screen.
pub const MAX_UI_LOOK_PX: u32 = 4096;

/// An opacity of the look when nothing behind shows through.
pub const OPAQUE_UI_PERCENT: u32 = 100;

/// The look of the HUD and the UI's windows, the whole of it (D-3UEHKHOBQGEXZVHF): the client's
/// drawing holds no colour, mark or opacity of its own. Lengths are in pixels, colours sRGB.
///
/// The height of every text the client draws, the UI's and the window's alike, in its one font; the
/// backing of the UI's windows and of each line of the window's own text, one colour at an opacity
/// for each, as a window hides what is behind it and a line as little of the world as it can; where
/// a window the script did not place opens, and how far each next one steps from it; the script's
/// error, its margin from the screen's bottom left corner, the width it wraps at, and its colour;
/// the height of a space node that names none; the colour of the window's own lines, and of the
/// line that says how the visit ended; the crosshair; and the colours of a window's other parts, and
/// the opacity a window or a button that cannot be pressed is drawn at.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct UiLookContent {
    pub text_px: u32,
    pub backing_colour: [u8; 3],
    pub window_backing_opacity_percent: u32,
    pub line_backing_opacity_percent: u32,
    pub first_window_px: u32,
    pub window_cascade_px: u32,
    pub error_margin_px: u32,
    pub error_wrap_px: u32,
    pub error_colour: [u8; 3],
    pub space_px: u32,
    pub line_colour: [u8; 3],
    pub visit_complete_colour: [u8; 3],
    pub visit_failed_colour: [u8; 3],
    pub crosshair: CrosshairContent,
    pub cracks: CracksContent,
    pub window_colours: WindowColoursContent,
    pub disabled_opacity_percent: u32,
}

/// The widest line of a crack, a fifth of a block: wider, a cracked block is a dark one.
pub const MAX_CRACK_WIDTH_MM: u32 = 100;

/// How cracks in damaged blocks are drawn: the colour their lines darken a block to, and how each stage
/// draws them, the first first. A later stage keeps an earlier one's lines, so none of its figures is
/// below the one before.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CracksContent {
    pub colour: [u8; 3],
    pub stages: [CrackStageContent; CRACK_STAGES as usize],
}

/// A stage's lines: how much of the crack's colour they lay over the block's, how wide they are, and the
/// share of the pattern's lines the stage draws.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CrackStageContent {
    pub opacity_percent: u32,
    pub width_mm: u32,
    pub density_percent: u32,
}

impl CrackStageContent {
    fn figures(&self) -> [(&'static str, u32, u32); 3] {
        [
            ("opacity_percent", self.opacity_percent, OPAQUE_UI_PERCENT),
            ("width_mm", self.width_mm, MAX_CRACK_WIDTH_MM),
            ("density_percent", self.density_percent, 100),
        ]
    }
}

impl CracksContent {
    fn validate(&self) -> Result<(), String> {
        let mut before = [1; 3];
        for (stage, content) in self.stages.iter().enumerate() {
            for ((name, value, most), least) in content.figures().into_iter().zip(&mut before) {
                between(&format!("stages[{stage}].{name}"), value, *least, most)?;
                *least = value;
            }
        }
        Ok(())
    }
}

/// The longest crosshair glyph, with its NUL: a mark of a few characters, never a line of text.
pub const MORK_CROSSHAIR_GLYPH_BYTES: usize = 16;

/// The mark at the middle of the screen, where the player's eyes aim, while the player plays:
/// whether it is drawn, the text it is drawn as in the client's font, with no backing, its
/// colour while a block is in reach and while none is, and the marks on that block and on a tree or rock,
/// which are drawn only with the crosshair.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CrosshairContent {
    pub shown: bool,
    pub glyph: String,
    pub aimed: [u8; 3],
    pub unaimed: [u8; 3],
    pub block_mark: BlockMarkContent,
    pub plant_mark: PlantMarkContent,
}

/// The widest outline of the mark on a block: wider, a block at arm's length is all outline.
pub const MAX_BLOCK_OUTLINE_PX: u32 = 16;

/// The mark in the world on the block the player's eyes aim at, which a break would take: whether it is
/// drawn; the outline of each side of the block, and how many pixels of the world's picture it reaches in
/// from the side's edges; and the tint over the side aimed at, which a block would be placed against.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct BlockMarkContent {
    pub shown: bool,
    pub outline: UiColourContent,
    pub outline_px: u32,
    pub side: UiColourContent,
}

impl BlockMarkContent {
    fn validate(&self) -> Result<(), String> {
        between("outline.opacity_percent", self.outline.opacity_percent, 0, OPAQUE_UI_PERCENT)?;
        within("outline_px", self.outline_px, MAX_BLOCK_OUTLINE_PX)?;
        between("side.opacity_percent", self.side.opacity_percent, 0, OPAQUE_UI_PERCENT)?;
        // As with the crosshair's glyph: a mark that is not drawn says so by `shown`.
        if self.outline.opacity_percent == 0 && self.side.opacity_percent == 0 {
            return Err("outline and side both have opacity_percent 0, which draws nothing".to_owned());
        }
        Ok(())
    }
}

/// The mark in the world on the tree or rock the player's eyes aim at: whether it is drawn, and the line about
/// its outline, lit as the world is, and how many pixels of the world's picture it is wide.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PlantMarkContent {
    pub shown: bool,
    pub line_colour: [u8; 3],
    pub line_px: u32,
}

impl PlantMarkContent {
    fn validate(self) -> Result<(), String> {
        within("line_px", self.line_px, MAX_BLOCK_OUTLINE_PX)
    }
}

impl CrosshairContent {
    fn validate(&self) -> Result<(), String> {
        // A crosshair that is not drawn says so by `shown`, never by a glyph that draws nothing.
        let drawn = self.glyph.chars().any(|c| !c.is_whitespace());
        if !drawn || self.glyph.len() >= MORK_CROSSHAIR_GLYPH_BYTES || self.glyph.chars().any(char::is_control) {
            return Err(format!(
                "glyph {:?} is not 1..{MORK_CROSSHAIR_GLYPH_BYTES} bytes of text without control characters that \
                 draws something",
                self.glyph
            ));
        }
        self.block_mark.validate().map_err(|why| format!("block_mark.{why}"))?;
        self.plant_mark.validate().map_err(|why| format!("plant_mark.{why}"))
    }
}

/// A colour and how much of it covers what is behind it.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct UiColourContent {
    pub colour: [u8; 3],
    pub opacity_percent: u32,
}

/// The colours of the parts of a UI window besides its backing: its text; its border and the line a
/// separator node draws; its title bar, and that of the window the player last used; a button at
/// rest, under the pointer and held down; the grip that resizes a window the script sized, likewise;
/// the edge of such a window, which resizes it too, under the pointer and held down (at rest it is
/// the border); the scrollbar of a sized window whose contents overflow it, its track and its grip at rest,
/// under the pointer and held down; a toggle's box at rest, under the pointer and held down, and the
/// mark in it while it is on; and the cursor the keyboard moves from one control to the next.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct WindowColoursContent {
    pub text: UiColourContent,
    pub border: UiColourContent,
    pub separator: UiColourContent,
    pub title_bar: UiColourContent,
    pub title_bar_focused: UiColourContent,
    pub button: UiColourContent,
    pub button_hovered: UiColourContent,
    pub button_pressed: UiColourContent,
    pub resize_grip: UiColourContent,
    pub resize_grip_hovered: UiColourContent,
    pub resize_grip_pressed: UiColourContent,
    pub resize_edge_hovered: UiColourContent,
    pub resize_edge_pressed: UiColourContent,
    pub scrollbar: UiColourContent,
    pub scrollbar_grab: UiColourContent,
    pub scrollbar_grab_hovered: UiColourContent,
    pub scrollbar_grab_pressed: UiColourContent,
    pub toggle: UiColourContent,
    pub toggle_hovered: UiColourContent,
    pub toggle_pressed: UiColourContent,
    pub toggle_mark: UiColourContent,
    pub keyboard_cursor: UiColourContent,
}

impl WindowColoursContent {
    /// Each part's name, as its key in the file, and its colour.
    pub fn named(&self) -> [(&'static str, UiColourContent); 22] {
        [
            ("text", self.text),
            ("border", self.border),
            ("separator", self.separator),
            ("title_bar", self.title_bar),
            ("title_bar_focused", self.title_bar_focused),
            ("button", self.button),
            ("button_hovered", self.button_hovered),
            ("button_pressed", self.button_pressed),
            ("resize_grip", self.resize_grip),
            ("resize_grip_hovered", self.resize_grip_hovered),
            ("resize_grip_pressed", self.resize_grip_pressed),
            ("resize_edge_hovered", self.resize_edge_hovered),
            ("resize_edge_pressed", self.resize_edge_pressed),
            ("scrollbar", self.scrollbar),
            ("scrollbar_grab", self.scrollbar_grab),
            ("scrollbar_grab_hovered", self.scrollbar_grab_hovered),
            ("scrollbar_grab_pressed", self.scrollbar_grab_pressed),
            ("toggle", self.toggle),
            ("toggle_hovered", self.toggle_hovered),
            ("toggle_pressed", self.toggle_pressed),
            ("toggle_mark", self.toggle_mark),
            ("keyboard_cursor", self.keyboard_cursor),
        ]
    }
}

impl UiLookContent {
    fn validate(&self) -> Result<(), String> {
        between("text_px", self.text_px, MIN_UI_TEXT_PX, MAX_UI_TEXT_PX)?;
        between("window_backing_opacity_percent", self.window_backing_opacity_percent, 0, OPAQUE_UI_PERCENT)?;
        between("line_backing_opacity_percent", self.line_backing_opacity_percent, 0, OPAQUE_UI_PERCENT)?;
        between("first_window_px", self.first_window_px, 0, MAX_UI_LOOK_PX)?;
        between("window_cascade_px", self.window_cascade_px, 0, MAX_UI_LOOK_PX)?;
        between("error_margin_px", self.error_margin_px, 0, MAX_UI_LOOK_PX)?;
        within("error_wrap_px", self.error_wrap_px, MAX_UI_LOOK_PX)?;
        between("space_px", self.space_px, 0, MAX_UI_LOOK_PX)?;
        self.crosshair.validate().map_err(|why| format!("crosshair.{why}"))?;
        self.cracks.validate().map_err(|why| format!("cracks.{why}"))?;
        for (name, part) in self.window_colours.named() {
            between(&format!("window_colours.{name}.opacity_percent"), part.opacity_percent, 0, OPAQUE_UI_PERCENT)?;
        }
        between("disabled_opacity_percent", self.disabled_opacity_percent, 0, OPAQUE_UI_PERCENT)
    }
}

impl UiContent {
    /// The script's text. Its bytes are the mod's, read through the core like any content, so the
    /// client never looks in the content folder itself.
    pub fn script_source(&self, folder: &Path) -> Result<Vec<u8>, ContentError> {
        let path = folder.join(&self.script);
        let source =
            std::fs::read(&path).map_err(|error| ContentError::Unreadable(format!("{}: {error}", path.display())))?;
        validate_script_source(&source).map_err(|why| ContentError::Invalid(format!("{}: {why}", path.display())))?;
        Ok(source)
    }
}

/// Fails with the reason when `source` is not a UI script the client can hand to Luau.
fn validate_script_source(source: &[u8]) -> Result<(), String> {
    if source.is_empty() || source.len() > MORK_UI_SCRIPT_BYTES {
        return Err(format!("a UI script is 1..={MORK_UI_SCRIPT_BYTES} bytes, not {}", source.len()));
    }
    // The client hands the text to Luau as a C string's bytes and a length; UTF-8 is what Luau reads.
    if std::str::from_utf8(source).is_err() || source.contains(&0) {
        return Err("a UI script is UTF-8 text without NUL bytes".to_owned());
    }
    Ok(())
}

/// Fails with the reason when `script` is not a path the client can name a UI script by: a `.luau`
/// file inside the content folder, for a mod names its own files, never another's or the
/// machine's, in a name of under `MORK_UI_SCRIPT_NAME_BYTES` bytes without control characters.
fn validate_script_path(script: &str) -> Result<(), String> {
    let path = Path::new(script);
    let inside = path.components().all(|part| matches!(part, std::path::Component::Normal(_)));
    if !inside || path.extension().is_none_or(|extension| extension != "luau") {
        return Err(format!("script {script:?} is not a .luau file inside the content folder"));
    }
    if script.len() >= MORK_UI_SCRIPT_NAME_BYTES || script.chars().any(char::is_control) {
        return Err(format!("script {script:?} is not a name of under {MORK_UI_SCRIPT_NAME_BYTES} bytes"));
    }
    Ok(())
}

impl Content for UiContent {
    const FILE: &'static str = "ui.json";
    type Kind = LocalFile;

    fn validate(&self) -> Result<(), String> {
        validate_script_path(&self.script)?;
        between("script_heap_kib", self.script_heap_kib, MIN_UI_SCRIPT_HEAP_KIB, MAX_UI_HEAP_KIB)?;
        within("script_keeps_kib", self.script_keeps_kib, self.script_heap_kib - 1)?;
        between("draw_heap_kib", self.draw_heap_kib, MIN_UI_DRAW_HEAP_KIB, MAX_UI_HEAP_KIB)?;
        within("frame_budget_us", self.frame_budget_us, MAX_UI_BUDGET_MS * 1000)?;
        // The window holds the current frame and at least one before it, which lends it time.
        between("window_frames", self.window_frames, 2, MAX_UI_WINDOW_FRAMES)?;
        within("load_budget_ms", self.load_budget_ms, MAX_UI_BUDGET_MS)?;
        within("grace_ms", self.grace_ms, MAX_UI_BUDGET_MS)?;
        within("view_notice_ms", self.view_notice_ms, MAX_UI_NOTICE_MS)?;
        self.look.validate().map_err(|why| format!("look.{why}"))
    }
}

#[cfg(test)]
mod tests {
    use super::super::Local;
    use super::super::tests_support::base;
    use super::*;

    #[test]
    fn a_ui_script_stays_inside_the_content_folder() {
        let base = std::fs::read_to_string(base().join(UiContent::FILE)).expect("the base UI content");
        let naming = |script: &str| {
            let mut values: serde_json::Value = serde_json::from_str(&base).expect("the file is JSON");
            values["script"] = script.into();
            UiContent::parse(&values.to_string())
        };
        assert!(naming("ui/base.luau").is_ok());
        let outside = "script \"../ui/base.luau\" is not a .luau file inside the content folder";
        assert_eq!(naming("../ui/base.luau"), Err(outside.to_owned()));
        assert!(naming("/etc/base.luau").is_err());
        assert!(naming("ui/./base.luau").is_ok(), "a `.` is dropped, not a step outside");
        assert!(naming("ui/base.lua").is_err());
        let long = format!("ui/{}.luau", "a".repeat(MORK_UI_SCRIPT_NAME_BYTES));
        assert!(validate_script_path(&long).is_err_and(|why| why.contains("is not a name of under")));
    }

    #[test]
    fn the_text_is_drawn_between_the_font_s_floor_and_the_draw_heap_s() {
        let base = std::fs::read_to_string(base().join(UiContent::FILE)).expect("the base UI content");
        let sized = |text_px: u32| {
            let mut values: serde_json::Value = serde_json::from_str(&base).expect("the file is JSON");
            values["look"]["text_px"] = text_px.into();
            UiContent::parse(&values.to_string())
        };
        assert!(sized(MIN_UI_TEXT_PX).is_ok());
        assert!(sized(MAX_UI_TEXT_PX).is_ok());
        assert!(sized(MIN_UI_TEXT_PX - 1).is_err());
        let past = MAX_UI_TEXT_PX + 1;
        assert_eq!(sized(past), Err(format!("look.text_px {past} is outside {MIN_UI_TEXT_PX}..={MAX_UI_TEXT_PX}")));
    }

    /// The base UI content with `change` made to its JSON, parsed.
    fn changed(change: impl FnOnce(&mut serde_json::Value)) -> Result<UiContent, String> {
        let base = std::fs::read_to_string(base().join(UiContent::FILE)).expect("the base UI content");
        let mut values: serde_json::Value = serde_json::from_str(&base).expect("the file is JSON");
        change(&mut values);
        UiContent::parse(&values.to_string())
    }

    #[test]
    fn every_opacity_of_the_look_is_a_percentage() {
        let parts =
            changed(|_| {}).expect("the base UI content parses").look.window_colours.named().map(|(name, _)| name);
        let keys = ["window_backing_opacity_percent", "line_backing_opacity_percent", "disabled_opacity_percent"]
            .map(|key| vec![key.to_owned()])
            .into_iter()
            .chain(parts.map(|part| vec!["window_colours".to_owned(), part.to_owned(), "opacity_percent".to_owned()]));
        for key in keys {
            let opaque = |percent: u32| {
                changed(|values| {
                    let field = key.iter().fold(&mut values["look"], |at, step| &mut at[step.as_str()]);
                    *field = percent.into();
                })
            };
            assert!(opaque(0).is_ok());
            assert!(opaque(OPAQUE_UI_PERCENT).is_ok());
            let past = OPAQUE_UI_PERCENT + 1;
            let name = key.join(".");
            assert_eq!(opaque(past), Err(format!("look.{name} {past} is outside 0..={OPAQUE_UI_PERCENT}")));
        }
    }

    #[test]
    fn a_crosshair_glyph_is_a_short_mark_that_draws_something() {
        let glyph = |glyph: &str| changed(|values| values["look"]["crosshair"]["glyph"] = glyph.into());
        assert!(glyph("+").is_ok());
        assert!(glyph("[ ]").is_ok());
        assert!(glyph("·").is_ok());
        assert!(glyph(&"+".repeat(MORK_CROSSHAIR_GLYPH_BYTES - 1)).is_ok());
        assert!(
            glyph(&"+".repeat(MORK_CROSSHAIR_GLYPH_BYTES)).is_err_and(|why| why.starts_with("look.crosshair.glyph"))
        );
        assert!(glyph("").is_err());
        assert!(glyph("  ").is_err(), "a crosshair that is not drawn says so by `shown`");
        assert!(glyph("+\n").is_err());
        let hidden = changed(|values| values["look"]["crosshair"]["shown"] = false.into());
        assert!(hidden.is_ok_and(|ui| !ui.look.crosshair.shown));
    }

    #[test]
    fn the_mark_on_a_block_is_one_that_draws_something() {
        let mark = |path: &[&str], value: serde_json::Value| {
            changed(|values| {
                let mark = &mut values["look"]["crosshair"]["block_mark"];
                *path.iter().fold(mark, |at, step| &mut at[*step]) = value;
            })
        };
        let refused = |path: &[&str], value: u32, range: &str| {
            let why = format!("look.crosshair.block_mark.{} {value} is outside {range}", path.join("."));
            assert_eq!(mark(path, value.into()), Err(why));
        };
        for part in ["outline", "side"] {
            assert!(mark(&[part, "opacity_percent"], OPAQUE_UI_PERCENT.into()).is_ok());
            refused(&[part, "opacity_percent"], OPAQUE_UI_PERCENT + 1, "0..=100");
        }
        assert!(mark(&["outline_px"], MAX_BLOCK_OUTLINE_PX.into()).is_ok());
        refused(&["outline_px"], 0, "1..=16");
        refused(&["outline_px"], MAX_BLOCK_OUTLINE_PX + 1, "1..=16");
        let clear = |outline: u32, side: u32| {
            changed(|values| {
                let mark = &mut values["look"]["crosshair"]["block_mark"];
                mark["outline"]["opacity_percent"] = outline.into();
                mark["side"]["opacity_percent"] = side.into();
            })
        };
        assert!(clear(0, 1).is_ok() && clear(1, 0).is_ok(), "either part may be left out");
        assert!(clear(0, 0).is_err_and(|why| why.starts_with("look.crosshair.block_mark.outline and side")));
        let hidden = mark(&["shown"], false.into());
        assert!(hidden.is_ok_and(|ui| !ui.look.crosshair.block_mark.shown));
        assert!(mark(&["width"], 1.into()).is_err(), "a field nobody reads is a mistake");
        let without = changed(|values| {
            values["look"]["crosshair"].as_object_mut().expect("the crosshair").remove("block_mark");
        });
        assert!(without.is_err(), "a mark left out is not a default");
    }

    #[test]
    fn the_mark_on_a_plant_has_a_line_of_a_width_that_draws() {
        let mark = |field: &str, value: serde_json::Value| {
            changed(|values| values["look"]["crosshair"]["plant_mark"][field] = value)
        };
        assert!(mark("line_px", MAX_BLOCK_OUTLINE_PX.into()).is_ok());
        for wrong in [0, MAX_BLOCK_OUTLINE_PX + 1] {
            let why = format!("look.crosshair.plant_mark.line_px {wrong} is outside 1..=16");
            assert_eq!(mark("line_px", wrong.into()), Err(why));
        }
        assert!(mark("shown", false.into()).is_ok_and(|ui| !ui.look.crosshair.plant_mark.shown));
        assert!(mark("width", 1.into()).is_err(), "a field nobody reads is a mistake");
        let without = changed(|values| {
            values["look"]["crosshair"].as_object_mut().expect("the crosshair").remove("plant_mark");
        });
        assert!(without.is_err(), "a mark left out is not a default");
    }

    #[test]
    fn every_figure_of_the_cracks_look_is_given_and_in_bounds_and_no_stage_falls_below_the_one_before() {
        let set = |stage: usize, figure: &str, value: u32| {
            changed(|values| values["look"]["cracks"]["stages"][stage][figure] = value.into())
        };
        let refused = |stage: usize, figure: &str, value: u32, range: &str| {
            let why = format!("look.cracks.stages[{stage}].{figure} {value} is outside {range}");
            assert_eq!(set(stage, figure, value), Err(why));
        };
        let stages = changed(|_| {}).expect("the base UI content parses").look.cracks.stages;
        for (figure, most) in
            [("opacity_percent", OPAQUE_UI_PERCENT), ("width_mm", MAX_CRACK_WIDTH_MM), ("density_percent", 100)]
        {
            let held = stages.map(|stage| {
                let found = stage.figures().into_iter().find(|&(name, ..)| name == figure);
                found.expect("a figure of a stage").1
            });
            assert!(set(2, figure, most).is_ok());
            refused(2, figure, most + 1, &format!("{}..={most}", held[1]));
            refused(0, figure, 0, &format!("1..={most}"));
            refused(1, figure, held[0] - 1, &format!("{}..={most}", held[0]));
            for stage in 0..3 {
                let without = changed(|values| {
                    values["look"]["cracks"]["stages"][stage].as_object_mut().expect("a stage").remove(figure);
                });
                assert!(without.is_err(), "stage {stage} without {figure}");
            }
        }
        for key in ["colour", "stages"] {
            let without = changed(|values| {
                values["look"]["cracks"].as_object_mut().expect("the cracks").remove(key);
            });
            assert!(without.is_err(), "the cracks without {key}");
        }
        let without = changed(|values| {
            values["look"].as_object_mut().expect("the look").remove("cracks");
        });
        assert!(without.is_err(), "no look of cracks");
        let two = changed(|values| {
            values["look"]["cracks"]["stages"].as_array_mut().expect("the stages").pop();
        });
        assert!(two.is_err(), "a stage left out");
    }

    #[test]
    fn a_ui_script_is_bounded_text() {
        assert!(validate_script_source(b"return {}").is_ok());
        assert!(validate_script_source(b"").is_err());
        assert!(validate_script_source(b"return {}\0").is_err());
        assert!(validate_script_source(&[0xff, 0xfe]).is_err());
        assert!(validate_script_source(&vec![b' '; MORK_UI_SCRIPT_BYTES]).is_ok());
        assert!(validate_script_source(&vec![b' '; MORK_UI_SCRIPT_BYTES + 1]).is_err());
    }
}
