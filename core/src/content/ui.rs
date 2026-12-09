use std::path::Path;

use serde::Deserialize;

use super::{Content, ContentError, LocalFile, between, within};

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
    pub look: UiLookContent,
}

/// The longest any length of the UI's look may be: past it a margin or a gap is off the screen.
pub const MAX_UI_LOOK_PX: u32 = 4096;

/// A backing's opacity when nothing behind it shows through.
pub const OPAQUE_UI_BACKING_PERCENT: u32 = 100;

/// How the client draws text, and what it draws around whatever the script draws, in pixels: the
/// height of every text the client draws, the UI's and the window's alike, in its one font; the
/// backing of the UI's windows and of each line of the window's own text, one colour (sRGB) at an
/// opacity for each, as a window hides what is behind it and a line as little of the world as it
/// can; where a window the script did not place opens, and how far
/// each next one steps from it; the script's error, its margin from the screen's bottom left
/// corner, the width it wraps at, and its colour (sRGB); and the height of a space node that names
/// none.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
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
}

impl UiLookContent {
    fn validate(&self) -> Result<(), String> {
        between("text_px", self.text_px, MIN_UI_TEXT_PX, MAX_UI_TEXT_PX)?;
        between("window_backing_opacity_percent", self.window_backing_opacity_percent, 0, OPAQUE_UI_BACKING_PERCENT)?;
        between("line_backing_opacity_percent", self.line_backing_opacity_percent, 0, OPAQUE_UI_BACKING_PERCENT)?;
        between("first_window_px", self.first_window_px, 0, MAX_UI_LOOK_PX)?;
        between("window_cascade_px", self.window_cascade_px, 0, MAX_UI_LOOK_PX)?;
        between("error_margin_px", self.error_margin_px, 0, MAX_UI_LOOK_PX)?;
        within("error_wrap_px", self.error_wrap_px, MAX_UI_LOOK_PX)?;
        between("space_px", self.space_px, 0, MAX_UI_LOOK_PX)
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

    #[test]
    fn a_backing_s_opacity_is_a_percentage() {
        let base = std::fs::read_to_string(base().join(UiContent::FILE)).expect("the base UI content");
        for key in ["window_backing_opacity_percent", "line_backing_opacity_percent"] {
            let backed = |percent: u32| {
                let mut values: serde_json::Value = serde_json::from_str(&base).expect("the file is JSON");
                values["look"][key] = percent.into();
                UiContent::parse(&values.to_string())
            };
            assert!(backed(0).is_ok());
            assert!(backed(OPAQUE_UI_BACKING_PERCENT).is_ok());
            let past = OPAQUE_UI_BACKING_PERCENT + 1;
            assert_eq!(backed(past), Err(format!("look.{key} {past} is outside 0..={OPAQUE_UI_BACKING_PERCENT}")));
        }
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
