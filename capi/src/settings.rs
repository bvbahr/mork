//! The client's content, handed to C as plain data: the C client never parses content itself, it
//! asks the core, which validates it once (PILLARS.md, "Typed moddability").

use std::ffi::c_char;
use std::fmt;
use std::path::Path;

use mork_core::actors::position::MorkPosition;
use mork_core::content::{
    BlockMarkContent, ClientLocal, ClientUi, ContentError, CrackStageContent, CracksContent, CrosshairContent,
    DevtoolsContent, MS_PER_SECOND, MorkDebugText, MorkMemoryBudget, MorkProfiling, MorkPumpLimits, MorkRemoteEasing,
    MorkSessionTuning, MorkViewOffers, MouseContent, OPAQUE_UI_PERCENT, PlantMarkContent, StartFailure, TextContent,
    UiColourContent, UiLookContent, ViewContent, WindowColoursContent,
};
use mork_core::movement::MorkMovementMode;
use mork_core::protocol::{CRACK_STAGES, Decline};
use mork_core::world::light::MAX_LIGHT;

use crate::state::MorkDecline;

// The sizes of the arrays in the core's records, named again here because the header takes
// constants from this crate alone, and as literals. The assertions below hold each to the core's.
pub const MORK_BUILD_ID_BYTES: usize = 20;
pub const MORK_TEXT_BYTES: usize = 256;
pub const MORK_TRANSLATION_BYTES: usize = 16384;
pub const MORK_DECLINE_DETAIL_BYTES: usize = 192;

/// How many entries the decline texts hold: one per decline code up to the highest, which start at
/// 1, and the entry 0 of `MorkDecline::None`, so that a code indexes its own text. A retired code
/// keeps its entry, empty.
pub const MORK_DECLINE_TEXTS: usize = 11;
/// How many entries the start failure texts hold, as the decline texts do: one per failure code and
/// the entry 0 of `MorkStartFailure::None`.
pub const MORK_START_FAILURE_TEXTS: usize = 10;
pub const MORK_BLOCK_KINDS: usize = 64;
/// The farthest a wall finish may slide a corner along any axis, in millimetres (`world::block::MAX_SLIDE_MM`).
pub const MORK_MAX_SLIDE_MM: u8 = 70;
/// `MorkBlock::shape` of a cube.
pub const MORK_SHAPE_CUBE: u8 = 0;
/// `MorkBlock::shape` of a ladder facing 0; the others follow, to `MORK_SHAPE_LADDER_LAST`.
pub const MORK_SHAPE_LADDER_FIRST: u8 = 1;
/// `MorkBlock::shape` of a ladder facing 3.
pub const MORK_SHAPE_LADDER_LAST: u8 = 4;
/// `MorkBlock::shape` of a 45° wedge, which lies the way its voxel's word says.
pub const MORK_SHAPE_SLANT: u8 = 5;
/// `MorkBlock::shape` of an upright bar in the middle of its voxel.
pub const MORK_SHAPE_POST: u8 = 6;
/// `MorkBlock::shape` of a board against the side of its voxel that its voxel's word says.
pub const MORK_SHAPE_PANEL: u8 = 7;
pub const MORK_MAX_WALLS: usize = 4;
/// The most actors a session's table may be declared for, the crowd and the server's actors together.
pub const MORK_MAX_DRAWN_ACTORS: u32 = 4096;
pub const MORK_MAX_VIEWPOINTS: usize = 8;
pub const MORK_VIEWPOINT_NAME_BYTES: usize = 32;
pub const MORK_COARSE_LEVELS: usize = 2;
/// The most view distances, coarse options and fog starts content offers (`MorkViewOffers`).
pub const MORK_MAX_VIEW_OFFERS: usize = 8;
pub const MORK_MAX_COARSE_OPTIONS: usize = 4;
pub const MORK_MAX_FOG_OPTIONS: usize = 4;
pub const MORK_MESH_LEVELS: usize = 3;
pub const MORK_UI_SCRIPT_BYTES: usize = 65536;
pub const MORK_UI_SCRIPT_NAME_BYTES: usize = 128;
pub const MORK_CROSSHAIR_GLYPH_BYTES: usize = 16;
pub const MORK_MAX_KIT_SLOTS: usize = 9;
pub const MORK_DEBUG_LEVELS: usize = 6;
pub const MORK_MAX_DEVTOOLS: usize = 16;
pub const MORK_DEVTOOL_ID_BYTES: usize = 32;
pub const MORK_KEY_NAME_BYTES: usize = 16;
/// How many keys the client holds for its own controls (`MorkHeldKey`): the walk's table of them and
/// the key that frees the pointer are as many.
pub const MORK_HELD_KEYS: usize = 12;
/// The `why` a content call that reads or writes the content cache must hold, when not null: the reason
/// of a failure and, whole, what the cache could not tidy (`mork_core_content_seed`).
pub const MORK_CACHE_WHY_BYTES: usize = 16384;
/// The most frames a UI script's CPU allowance looks back over: the client keeps each.
pub const MORK_UI_MAX_WINDOW_FRAMES: u32 = 64;
/// The least memory the UI may be drawn in: ui-test draws in exactly this at `MORK_UI_MAX_TEXT_PX`.
pub const MORK_UI_MIN_DRAW_HEAP_KIB: u32 = 2048;
/// The largest text the UI may be drawn at, which the draw heap's floor is sized for.
pub const MORK_UI_MAX_TEXT_PX: u32 = 48;

const _: () = {
    assert!(MORK_UI_MAX_WINDOW_FRAMES == mork_core::content::MAX_UI_WINDOW_FRAMES);
    assert!(MORK_UI_MIN_DRAW_HEAP_KIB == mork_core::content::MIN_UI_DRAW_HEAP_KIB);
    assert!(MORK_UI_MAX_TEXT_PX == mork_core::content::MAX_UI_TEXT_PX);
    assert!(MORK_UI_SCRIPT_BYTES == mork_core::content::MORK_UI_SCRIPT_BYTES);
    // A reason keeps a room of its own beside the notes, which are written whole.
    assert!(MORK_CACHE_WHY_BYTES >= mork_core::content::MAX_CACHE_NOTES_TEXT_BYTES + 2 * MORK_TEXT_BYTES);
    assert!(MORK_UI_SCRIPT_NAME_BYTES == mork_core::content::MORK_UI_SCRIPT_NAME_BYTES);
    assert!(MORK_CROSSHAIR_GLYPH_BYTES == mork_core::content::MORK_CROSSHAIR_GLYPH_BYTES);
    assert!(MORK_MAX_KIT_SLOTS == mork_core::content::MAX_KIT_SLOTS);
    assert!(MORK_DEBUG_LEVELS == mork_core::content::MORK_DEBUG_LEVELS);
    assert!(MORK_MAX_DEVTOOLS == mork_core::content::MAX_DEVTOOLS);
    assert!(MORK_DEVTOOL_ID_BYTES == mork_core::content::MORK_DEVTOOL_ID_BYTES);
    assert!(MORK_KEY_NAME_BYTES == mork_core::content::MORK_KEY_NAME_BYTES);
    assert!(MORK_HELD_KEYS == mork_core::content::HELD_KEYS.len());
    assert!(MORK_BLOCK_KINDS == mork_core::world::block::MORK_BLOCK_KINDS);
    assert!(MORK_MAX_SLIDE_MM == mork_core::world::block::MAX_SLIDE_MM);
    assert!(MORK_SHAPE_CUBE == mork_core::world::block::MORK_SHAPE_CUBE);
    assert!(MORK_SHAPE_LADDER_FIRST == mork_core::world::block::MORK_SHAPE_LADDER_FIRST);
    assert!(MORK_SHAPE_LADDER_LAST == mork_core::world::block::MORK_SHAPE_LADDER_LAST);
    assert!(MORK_SHAPE_SLANT == mork_core::world::block::MORK_SHAPE_SLANT);
    assert!(MORK_SHAPE_POST == mork_core::world::block::MORK_SHAPE_POST);
    assert!(MORK_SHAPE_PANEL == mork_core::world::block::MORK_SHAPE_PANEL);
    assert!(MORK_MAX_WALLS == mork_core::world::worldgen::MORK_MAX_WALLS);
    assert!(MORK_MAX_DRAWN_ACTORS == mork_core::content::MAX_DRAWN_ACTORS);
    assert!(MORK_MAX_VIEWPOINTS == mork_core::content::MORK_MAX_VIEWPOINTS);
    assert!(MORK_VIEWPOINT_NAME_BYTES == mork_core::content::MORK_VIEWPOINT_NAME_BYTES);
    assert!(MORK_COARSE_LEVELS == mork_core::replica::MORK_COARSE_LEVELS);
    assert!(MORK_MAX_VIEW_OFFERS == mork_core::content::MORK_MAX_VIEW_OFFERS);
    assert!(MORK_MAX_COARSE_OPTIONS == mork_core::content::MORK_MAX_COARSE_OPTIONS);
    assert!(MORK_MAX_FOG_OPTIONS == mork_core::content::MORK_MAX_FOG_OPTIONS);
    assert!(MORK_MESH_LEVELS == mork_core::replica::MORK_MESH_LEVELS);
    assert!(MORK_BUILD_ID_BYTES == mork_core::identity::MORK_BUILD_ID_BYTES);
    assert!(MORK_TEXT_BYTES == mork_core::content::MORK_TEXT_BYTES);
    assert!(MORK_TRANSLATION_BYTES == mork_core::content::MORK_TRANSLATION_BYTES);
    assert!(MORK_DECLINE_DETAIL_BYTES == mork_core::protocol::MORK_DECLINE_DETAIL_BYTES);
    assert!(MORK_DECLINE_TEXTS == Decline::highest_code() as usize + 1);
    assert!(MORK_START_FAILURE_TEXTS == StartFailure::all().len() + 1);
};

/// Why the client could not start (`content::StartFailure`), which it names to show its
/// player the content's words for it.
#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MorkStartFailure {
    None = 0,
    KeyUnreadable = 1,
    NoMemory = 2,
    ConfigError = 3,
    CoreNotStarted = 4,
    CacheUnusable = 5,
    KeyMalformed = 6,
    KeyExposed = 7,
    PlayerFolderNotPrivate = 8,
    GpuUnfit = 9,
}

impl MorkStartFailure {
    /// A const fn, not `From`, so that the assertion below can hold the codes equal at compile time.
    const fn from_start(failure: StartFailure) -> Self {
        match failure {
            StartFailure::KeyUnreadable => Self::KeyUnreadable,
            StartFailure::NoMemory => Self::NoMemory,
            StartFailure::ConfigError => Self::ConfigError,
            StartFailure::CoreNotStarted => Self::CoreNotStarted,
            StartFailure::CacheUnusable => Self::CacheUnusable,
            StartFailure::KeyMalformed => Self::KeyMalformed,
            StartFailure::KeyExposed => Self::KeyExposed,
            StartFailure::PlayerFolderNotPrivate => Self::PlayerFolderNotPrivate,
            StartFailure::GpuUnfit => Self::GpuUnfit,
        }
    }
}

// The codes are the content's own, so that a text indexed by one is the text of the other.
const _: () = {
    let mut at = 0;
    while at < StartFailure::all().len() {
        let failure = StartFailure::all()[at];
        assert!(MorkStartFailure::from_start(failure) as u32 == failure as u32);
        at += 1;
    }
};

/// A text the core hands the client, NUL-terminated: words the client shows the player, or a
/// label its reports print.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkText {
    pub chars: [c_char; MORK_TEXT_BYTES],
}

impl MorkText {
    pub(crate) const EMPTY: Self = Self { chars: [0; MORK_TEXT_BYTES] };

    /// `text`, written out, and its NUL, with no allocation; the test of each text written so bounds
    /// it to fit.
    pub(crate) fn written(text: impl fmt::Display) -> Self {
        /// Writes into the text's bytes, leaving the last its NUL.
        struct Writer {
            text: MorkText,
            len: usize,
        }
        impl fmt::Write for Writer {
            fn write_str(&mut self, text: &str) -> fmt::Result {
                for byte in text.bytes().take(MORK_TEXT_BYTES - 1 - self.len) {
                    self.text.chars[self.len] = c_char::from_ne_bytes([byte]);
                    self.len += 1;
                }
                Ok(())
            }
        }
        let mut writer = Writer { text: Self::EMPTY, len: 0 };
        fmt::write(&mut writer, format_args!("{text}")).expect("the writer takes any text");
        writer.text
    }

    /// `text` and its NUL; the content check, or the test of the core's own labels, has bounded it
    /// to fit.
    pub(crate) fn of(text: &str) -> Self {
        let mut chars = [0; MORK_TEXT_BYTES];
        for (char, byte) in chars.iter_mut().zip(text.bytes()) {
            *char = c_char::from_ne_bytes([byte]);
        }
        Self { chars }
    }
}

/// What the client needs from its own content before it can start a core: its local files. The
/// content it runs, which a server's may be, is held in the content block (`MorkContent`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorkSettings {
    /// Goes into `MorkConfig::net_threads`.
    pub net_threads: u32,
    /// Goes into `MorkConfig::worker_threads`.
    pub worker_threads: u32,
    /// What the client asks of a session apart from its view distance, which `mork_core_session_plan` decides
    /// for the server joined: the spare slots, its own crowd and the most of the server's actors it draws.
    pub tuning: MorkSessionTuning,
    /// How the players' actors follow the server: goes into `MorkConfig::remote_easing`.
    pub remote_easing: MorkRemoteEasing,
    /// Ticks added to every input's lead: goes into `MorkConfig::input_lead_margin_ticks`.
    pub input_lead_margin_ticks: u32,
    /// How fast a held turn key turns the player, in turns a second.
    pub turn_rate: f32,
    /// How long the grab key is held to hold rather than press, in milliseconds.
    pub hold_ms: u32,
    /// The key code, as `sokol_app` numbers keys, that takes each slot of the kit into the hand, 0 for a
    /// slot no key chooses; the slots past `MorkContent::kit_slots` are no kit's.
    pub kit_slot_keys: [u32; MORK_MAX_KIT_SLOTS],
    /// The key codes that step the debug text through its levels and write a profile; no kit slot
    /// has either, and the client holds neither for the walk or the pointer.
    pub debug_text_key: u32,
    pub profile_key: u32,
    /// The key code that opens and closes the devtools panel, held to the same rules.
    pub devtools_key: u32,
    /// The key that opens and closes the view settings pane.
    pub view_settings_key: u32,
    pub devtools: MorkDevtools,
    /// The selected language for the UI script: pairs of NUL-terminated strings (id, words),
    /// then an empty id. The content check bounds the whole table, including that final NUL.
    pub translations: [c_char; MORK_TRANSLATION_BYTES],
    /// How the mouse turns the player while the window holds the pointer.
    pub mouse: MorkMouseSettings,
    pub window_width: u32,
    pub window_height: u32,
    /// Server ticks a visit listens to, and how long it may wait beyond the time they take.
    pub visit_ticks: u32,
    pub visit_timeout_ms: u32,
    /// The chunk a visit looks from first, in chunk coordinates, around which the content check has made sure
    /// every view distance offered lies inside the world.
    pub visit_centre: [i32; 3],
    /// What the player may choose of their view: goes into `MorkConfig::view_offers`.
    pub view_offers: MorkViewOffers,
    /// What the player is told when a join is declined, indexed by the view's `decline` code.
    pub decline_texts: [MorkText; MORK_DECLINE_TEXTS],
    /// What the player is told when the game did not start, and what they can do about it, indexed
    /// by the `MorkStartFailure` the client names.
    pub start_failure_texts: [MorkText; MORK_START_FAILURE_TEXTS],
    pub view: MorkViewSettings,
    /// How much of each kind of work a pump does: goes into `MorkConfig::pump`.
    pub pump: MorkPumpLimits,
    /// What the client keeps of its recent frames, shows of them and writes: goes into
    /// `MorkConfig::profiling`, and its `window_ms` into `mork_core_recent_frames`.
    pub profiling: MorkProfiling,
    /// How the debug text starts and how often its figures are made anew.
    pub debug_text: MorkDebugText,
    /// The most entries the content cache keeps: goes into `MorkConfig::content_cache_entries`.
    pub content_cache_entries: u32,
    /// What the blocks the client lends the core may add up to, which the client holds them to.
    pub memory_budget: MorkMemoryBudget,
}

/// A tool of the devtools panel (`content::DevtoolContent`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkDevtool {
    /// NUL-terminated, as the UI script names it.
    pub id: [c_char; MORK_DEVTOOL_ID_BYTES],
    pub words: MorkText,
    /// The key's name, NUL-terminated, as content states it (for the UI script to show).
    pub key_name: [c_char; MORK_KEY_NAME_BYTES],
    /// The key code, as `sokol_app` numbers keys, that toggles the tool while the panel is open.
    pub key_code: u32,
    /// The movement mode the tool asks for while on: its mechanism's.
    pub mode: MorkMovementMode,
}

/// The devtools panel (`content::DevtoolsContent`): whether its key opens it, and its first
/// `tool_count` tools, in content's order.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkDevtools {
    pub enabled: u8,
    pub tool_count: u32,
    pub tools: [MorkDevtool; MORK_MAX_DEVTOOLS],
}

impl MorkDevtools {
    fn from_content(content: &DevtoolsContent, text: &TextContent) -> Self {
        let unset = MorkDevtool {
            id: [0; MORK_DEVTOOL_ID_BYTES],
            words: MorkText::EMPTY,
            key_name: [0; MORK_KEY_NAME_BYTES],
            key_code: 0,
            mode: MorkMovementMode::Walk,
        };
        let mut tools = [unset; MORK_MAX_DEVTOOLS];
        for (tool, entry) in tools.iter_mut().zip(&content.tools) {
            for (char, byte) in tool.id.iter_mut().zip(entry.id.bytes()) {
                *char = c_char::from_ne_bytes([byte]);
            }
            for (char, byte) in tool.key_name.iter_mut().zip(entry.key.bytes()) {
                *char = c_char::from_ne_bytes([byte]);
            }
            (tool.words, tool.key_code, tool.mode) =
                (MorkText::of(text.resolve(&entry.words)), entry.key_code(), entry.mechanism.mode());
        }
        Self {
            enabled: u8::from(content.enabled),
            tool_count: u32::try_from(content.tools.len()).expect("the content check bounded the tools"),
            tools,
        }
    }
}

/// How the mouse turns the player (`content::MouseContent`), sideways and up and down alike.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorkMouseSettings {
    /// How far a count of the mouse's movement turns the player, in turns.
    pub turns_per_count: f32,
    /// 1 when moving the mouse away pitches the view down, 0 when up.
    pub invert_pitch: u8,
}

impl MorkMouseSettings {
    fn from_content(content: MouseContent) -> Self {
        Self {
            // At most a million counts, which an f32 holds exactly.
            #[allow(clippy::cast_precision_loss)]
            turns_per_count: 1.0 / content.full_turn_counts as f32,
            invert_pitch: u8::from(content.invert_pitch),
        }
    }
}

/// A viewpoint the scripted camera holds.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorkViewpoint {
    /// NUL-terminated; it names the viewpoint's shot too.
    pub name: [c_char; MORK_VIEWPOINT_NAME_BYTES],
    pub eye: MorkPosition,
    pub target: MorkPosition,
    pub hold_ms: u32,
}

/// The window a measured viewpoint's figures are read over (`content::MeasureContent`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkMeasure {
    pub warmup_ms: u32,
    pub window_ms: u32,
    pub least_frames: u32,
    pub longest_ms: u32,
}

/// How the client shows the world (`content::ViewContent`), its colours sRGB from 0 to 1.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorkViewSettings {
    pub render_width: u32,
    pub render_height: u32,
    /// What the window shows around the world's picture.
    pub letterbox_colour: [f32; 3],
    pub fov_y_radians: f32,
    pub near_m: f32,
    /// A unit vector toward the sun, which lights the actors. The sky, its level and colours, is the
    /// time of day's (`MorkView::sky`).
    pub sun_direction: [f32; 3],
    pub max_light: u32,
    /// The last share of the fog's depth, over which its haze turns to the sky's own colour.
    pub fog_to_sky: f32,
    pub light_exponent: f32,
    pub light_occluded: f32,
    /// By face, in `-x, +x, -y, +y, -z, +z` order.
    pub light_faces: [f32; 6],
    /// An actor's face's share of full brightness from the sun square to it, and from the sky
    /// looking down and up.
    pub actor_sun_share: f32,
    pub actor_sky_below_share: f32,
    pub actor_sky_above_share: f32,
    pub travel_ms: u32,
    /// The frames a check run's shot may wait at its viewpoint for a settled view.
    pub check_settle_frames: u32,
    pub viewpoint_count: u32,
    pub viewpoints: [MorkViewpoint; MORK_MAX_VIEWPOINTS],
    /// 1 when the last viewpoint is measured, over `measure`; 0, and `measure` all zero, when none is.
    pub measured: u8,
    pub measure: MorkMeasure,
}

pub(crate) fn srgb(colour: [u8; 3]) -> [f32; 3] {
    colour.map(|channel| f32::from(channel) / f32::from(u8::MAX))
}

impl MorkViewSettings {
    fn from_content(content: &ViewContent) -> Self {
        let unset = MorkViewpoint {
            name: [0; MORK_VIEWPOINT_NAME_BYTES],
            eye: MorkPosition::default(),
            target: MorkPosition::default(),
            hold_ms: 0,
        };
        let mut viewpoints = [unset; MORK_MAX_VIEWPOINTS];
        let measure = content.camera.viewpoints.last().and_then(|last| last.measure).map(|measure| MorkMeasure {
            warmup_ms: measure.warmup_ms,
            window_ms: measure.window_ms,
            least_frames: measure.least_frames,
            longest_ms: measure.longest_ms,
        });
        for (viewpoint, point) in viewpoints.iter_mut().zip(&content.camera.viewpoints) {
            for (char, byte) in viewpoint.name.iter_mut().zip(point.name.bytes()) {
                *char = c_char::from_ne_bytes([byte]);
            }
            let at = |metres| MorkPosition::at_metres(metres).expect("the content check placed it in the world");
            (viewpoint.eye, viewpoint.target, viewpoint.hold_ms) = (at(point.eye_m), at(point.target_m), point.hold_ms);
        }
        Self {
            render_width: content.render.width,
            render_height: content.render.height,
            letterbox_colour: srgb(content.letterbox),
            fov_y_radians: content.fov_y_degrees.to_radians(),
            near_m: content.camera.near_m,
            sun_direction: content.actor_light.sun_direction().expect("the content check gave the sun a direction"),
            max_light: u32::from(MAX_LIGHT),
            fog_to_sky: content.fog.to_sky,
            light_exponent: content.light.exponent,
            light_occluded: content.light.occluded,
            light_faces: content.light.faces,
            actor_sun_share: content.actor_light.sun,
            actor_sky_below_share: content.actor_light.sky_below,
            actor_sky_above_share: content.actor_light.sky_above,
            travel_ms: content.camera.travel_ms,
            check_settle_frames: content.camera.check_settle_frames,
            viewpoint_count: u32::try_from(content.camera.viewpoints.len())
                .expect("the content check bounded the viewpoints"),
            viewpoints,
            measured: u8::from(measure.is_some()),
            measure: measure.unwrap_or_default(),
        }
    }
}

impl MorkSettings {
    /// The settings of the client's local files in `folder`.
    pub fn load(folder: &Path) -> Result<Self, ContentError> {
        Ok(Self::from_content(&ClientLocal::load(folder)?))
    }

    fn from_content(local: &ClientLocal) -> Self {
        let ClientLocal { client: content, view, declines, start_failures, text } = local;
        let mut translations = [0; MORK_TRANSLATION_BYTES];
        let mut at = 0;
        for (id, words) in text.selected() {
            for value in [id, words] {
                for byte in value.bytes() {
                    translations[at] = c_char::from_ne_bytes([byte]);
                    at += 1;
                }
                at += 1;
            }
        }
        let mut decline_texts = [MorkText::EMPTY; MORK_DECLINE_TEXTS];
        for decline in Decline::all() {
            decline_texts[MorkDecline::from(decline) as usize] = MorkText::of(text.resolve(declines.text_id(decline)));
        }
        let mut start_failure_texts = [MorkText::EMPTY; MORK_START_FAILURE_TEXTS];
        for failure in StartFailure::all() {
            start_failure_texts[MorkStartFailure::from_start(failure) as usize] =
                MorkText::of(text.resolve(start_failures.text_id(failure)));
        }
        Self {
            net_threads: content.net_threads,
            worker_threads: content.worker_threads,
            tuning: content.world.tuning(),
            remote_easing: content.world.remote_easing,
            input_lead_margin_ticks: content.input_lead_margin_ticks,
            // A time of at least 100 ms, which an f32 holds exactly.
            #[allow(clippy::cast_precision_loss)]
            turn_rate: MS_PER_SECOND as f32 / content.controls.full_turn_ms as f32,
            hold_ms: content.controls.hold_ms,
            kit_slot_keys: content.controls.kit_slot_key_codes(),
            debug_text_key: content.controls.debug_text_key_code(),
            profile_key: content.controls.profile_key_code(),
            devtools_key: content.controls.devtools_key_code(),
            view_settings_key: content.controls.view_settings_key_code(),
            devtools: MorkDevtools::from_content(&content.devtools, text),
            translations,
            mouse: MorkMouseSettings::from_content(content.controls.mouse),
            window_width: content.window.width,
            window_height: content.window.height,
            visit_ticks: content.visit.ticks,
            visit_timeout_ms: content.visit.timeout_ms,
            visit_centre: content.visit.centre,
            view_offers: MorkViewOffers::of(&content.world.view_distance),
            decline_texts,
            start_failure_texts,
            view: MorkViewSettings::from_content(view),
            pump: content.pump,
            profiling: content.profiling,
            debug_text: content.debug_text.settings(),
            content_cache_entries: content.content_cache_entries,
            memory_budget: content.memory_budget,
        }
    }
}

/// The UI mod the client runs and the limits it runs under (`content::UiContent`); the script's
/// text is handed over beside it, into the client's own memory.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorkUiSettings {
    /// The script's memory, and what it may keep across frames.
    pub script_heap_bytes: u64,
    pub script_keeps_bytes: u64,
    /// The memory the UI is drawn in.
    pub draw_heap_bytes: u64,
    /// The script's CPU: a frame's budget, the frames whose unused time lends it more, its load's
    /// budget, and the wait for a call stuck past its interrupt.
    pub frame_budget_ns: u64,
    pub window_frames: u32,
    pub load_budget_ns: u64,
    pub grace_ns: u64,
    /// How long after a join the player is told that their view distance is short.
    pub view_notice_ms: u32,
    /// The script's name in the content folder, NUL-terminated, and the length of its text.
    pub script_name: [c_char; MORK_UI_SCRIPT_NAME_BYTES],
    pub script_bytes: u32,
    pub look: MorkUiLook,
}

/// The look of the HUD and the UI's windows (`content::UiLookContent`): its lengths in pixels, its
/// colours sRGB from 0 to 1, and an opacity, from 0 to 1, after the colour it is of.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorkUiLook {
    /// The height of every text the client draws.
    pub text: f32,
    /// The backing of the UI's windows, and of each line of the window's own text: one colour, at
    /// the opacity of each.
    pub window_backing: [f32; 4],
    pub line_backing: [f32; 4],
    pub first_window: f32,
    pub window_cascade: f32,
    pub error_margin: f32,
    pub error_wrap: f32,
    pub error_colour: [f32; 3],
    pub space: f32,
    /// The colour of the window's own lines, and of the line that says the visit completed or failed.
    pub line_colour: [f32; 3],
    pub visit_complete_colour: [f32; 3],
    pub visit_failed_colour: [f32; 3],
    pub crosshair: MorkCrosshair,
    pub cracks: MorkCrackLook,
    pub window_colours: MorkWindowColours,
    /// The opacity a window or a button that cannot be pressed is drawn at, of what it would be.
    pub disabled_opacity: f32,
}

/// The mark where the player's eyes aim (`content::CrosshairContent`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorkCrosshair {
    /// 1 when it is drawn, 0 when it is not.
    pub shown: u8,
    /// The text it is drawn as, NUL-terminated.
    pub glyph: [c_char; MORK_CROSSHAIR_GLYPH_BYTES],
    /// Its colour while a block is in reach, and while none is.
    pub aimed: [f32; 3],
    pub unaimed: [f32; 3],
    pub block_mark: MorkBlockMark,
    pub plant_mark: MorkPlantMark,
}

/// The mark on the block the player's eyes aim at (`content::BlockMarkContent`), drawn only with the
/// crosshair.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorkBlockMark {
    /// 1 when it is drawn, 0 when it is not.
    pub shown: u8,
    /// The outline of each of the block's sides, its opacity last, and how many pixels it reaches in
    /// from the side's edges.
    pub outline: [f32; 4],
    pub outline_px: f32,
    /// The tint over the side aimed at, its opacity last.
    pub side: [f32; 4],
}

/// The mark on the tree or rock the player's eyes aim at (`content::PlantMarkContent`), drawn only with the
/// crosshair.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorkPlantMark {
    /// 1 when it is drawn, 0 when it is not.
    pub shown: u8,
    /// The colour of the line about it in full light, sRGB, and how many pixels wide it is.
    pub line_colour: [f32; 3],
    pub line_px: f32,
}

/// How cracks in damaged blocks are drawn (`content::CracksContent`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorkCrackLook {
    /// The colour the lines darken a block to, sRGB.
    pub colour: [f32; 3],
    /// The first stage's first.
    pub stages: [MorkCrackStage; MORK_CRACK_STAGES],
}

/// A stage's lines: their opacity and the share of the pattern's lines drawn, each from 0 to 1, and
/// their width in metres.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorkCrackStage {
    pub opacity: f32,
    pub width_m: f32,
    pub density: f32,
}

/// The stages a cracked block shows.
pub const MORK_CRACK_STAGES: usize = 3;
const _: () = assert!(MORK_CRACK_STAGES == CRACK_STAGES as usize);

impl MorkCrackLook {
    #[expect(clippy::cast_precision_loss, reason = "the content bounds each figure to an f32's exact range")]
    fn from_content(content: &CracksContent) -> Self {
        let stage = |stage: CrackStageContent| MorkCrackStage {
            opacity: opacity(stage.opacity_percent),
            width_m: stage.width_mm as f32 / 1000.0,
            density: stage.density_percent as f32 / 100.0,
        };
        Self { colour: srgb(content.colour), stages: content.stages.map(stage) }
    }
}

/// The colours of a UI window's parts besides its backing (`content::WindowColoursContent`), each
/// with its opacity last.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorkWindowColours {
    pub text: [f32; 4],
    pub border: [f32; 4],
    pub separator: [f32; 4],
    pub title_bar: [f32; 4],
    pub title_bar_focused: [f32; 4],
    pub button: [f32; 4],
    pub button_hovered: [f32; 4],
    pub button_pressed: [f32; 4],
    pub resize_grip: [f32; 4],
    pub resize_grip_hovered: [f32; 4],
    pub resize_grip_pressed: [f32; 4],
    pub resize_edge_hovered: [f32; 4],
    pub resize_edge_pressed: [f32; 4],
    pub scrollbar: [f32; 4],
    pub scrollbar_grab: [f32; 4],
    pub scrollbar_grab_hovered: [f32; 4],
    pub scrollbar_grab_pressed: [f32; 4],
    pub toggle: [f32; 4],
    pub toggle_hovered: [f32; 4],
    pub toggle_pressed: [f32; 4],
    pub toggle_mark: [f32; 4],
    pub keyboard_cursor: [f32; 4],
}

/// An opacity of the look as a fraction.
#[expect(clippy::cast_precision_loss, reason = "the content bounds each percentage to an f32's exact range")]
fn opacity(percent: u32) -> f32 {
    percent as f32 / OPAQUE_UI_PERCENT as f32
}

/// `colour` at `percent`, its opacity last.
fn tinted(colour: [u8; 3], percent: u32) -> [f32; 4] {
    let [r, g, b] = srgb(colour);
    [r, g, b, opacity(percent)]
}

impl MorkCrosshair {
    fn from_content(content: &CrosshairContent) -> Self {
        let mut glyph = [0; MORK_CROSSHAIR_GLYPH_BYTES];
        for (char, byte) in glyph.iter_mut().zip(content.glyph.bytes()) {
            *char = c_char::from_ne_bytes([byte]);
        }
        Self {
            shown: u8::from(content.shown),
            glyph,
            aimed: srgb(content.aimed),
            unaimed: srgb(content.unaimed),
            block_mark: MorkBlockMark::from_content(&content.block_mark),
            plant_mark: MorkPlantMark::from_content(content.plant_mark),
        }
    }
}

impl MorkBlockMark {
    #[expect(clippy::cast_precision_loss, reason = "the content bounds the width to an f32's exact range")]
    fn from_content(content: &BlockMarkContent) -> Self {
        Self {
            shown: u8::from(content.shown),
            outline: tinted(content.outline.colour, content.outline.opacity_percent),
            outline_px: content.outline_px as f32,
            side: tinted(content.side.colour, content.side.opacity_percent),
        }
    }
}

impl MorkPlantMark {
    #[expect(clippy::cast_precision_loss, reason = "the content bounds the width to an f32's exact range")]
    fn from_content(content: PlantMarkContent) -> Self {
        Self { shown: u8::from(content.shown), line_colour: srgb(content.line_colour), line_px: content.line_px as f32 }
    }
}

impl MorkWindowColours {
    fn from_content(content: &WindowColoursContent) -> Self {
        let tint = |part: UiColourContent| tinted(part.colour, part.opacity_percent);
        Self {
            text: tint(content.text),
            border: tint(content.border),
            separator: tint(content.separator),
            title_bar: tint(content.title_bar),
            title_bar_focused: tint(content.title_bar_focused),
            button: tint(content.button),
            button_hovered: tint(content.button_hovered),
            button_pressed: tint(content.button_pressed),
            resize_grip: tint(content.resize_grip),
            resize_grip_hovered: tint(content.resize_grip_hovered),
            resize_grip_pressed: tint(content.resize_grip_pressed),
            resize_edge_hovered: tint(content.resize_edge_hovered),
            resize_edge_pressed: tint(content.resize_edge_pressed),
            scrollbar: tint(content.scrollbar),
            scrollbar_grab: tint(content.scrollbar_grab),
            scrollbar_grab_hovered: tint(content.scrollbar_grab_hovered),
            scrollbar_grab_pressed: tint(content.scrollbar_grab_pressed),
            toggle: tint(content.toggle),
            toggle_hovered: tint(content.toggle_hovered),
            toggle_pressed: tint(content.toggle_pressed),
            toggle_mark: tint(content.toggle_mark),
            keyboard_cursor: tint(content.keyboard_cursor),
        }
    }
}

impl MorkUiLook {
    #[expect(clippy::cast_precision_loss, reason = "the content bounds each length to an f32's exact range")]
    fn from_content(content: &UiLookContent) -> Self {
        let px = |px: u32| px as f32;
        Self {
            text: px(content.text_px),
            window_backing: tinted(content.backing_colour, content.window_backing_opacity_percent),
            line_backing: tinted(content.backing_colour, content.line_backing_opacity_percent),
            first_window: px(content.first_window_px),
            window_cascade: px(content.window_cascade_px),
            error_margin: px(content.error_margin_px),
            error_wrap: px(content.error_wrap_px),
            error_colour: srgb(content.error_colour),
            space: px(content.space_px),
            line_colour: srgb(content.line_colour),
            visit_complete_colour: srgb(content.visit_complete_colour),
            visit_failed_colour: srgb(content.visit_failed_colour),
            crosshair: MorkCrosshair::from_content(&content.crosshair),
            cracks: MorkCrackLook::from_content(&content.cracks),
            window_colours: MorkWindowColours::from_content(&content.window_colours),
            disabled_opacity: opacity(content.disabled_opacity_percent),
        }
    }
}

impl MorkUiSettings {
    /// The settings and the script's text, through the client's UI load.
    pub fn load(folder: &Path) -> Result<(Self, Vec<u8>), ContentError> {
        let ClientUi { ui: content, script: source } = ClientUi::load(folder)?;
        let kib = |kib: u32| u64::from(kib) * 1024;
        let ms = |ms: u32| u64::from(ms) * 1_000_000;
        let mut script_name = [0; MORK_UI_SCRIPT_NAME_BYTES];
        for (char, byte) in script_name.iter_mut().zip(content.script.bytes()) {
            *char = c_char::from_ne_bytes([byte]);
        }
        let settings = Self {
            script_heap_bytes: kib(content.script_heap_kib),
            script_keeps_bytes: kib(content.script_keeps_kib),
            draw_heap_bytes: kib(content.draw_heap_kib),
            frame_budget_ns: u64::from(content.frame_budget_us) * 1000,
            window_frames: content.window_frames,
            load_budget_ns: ms(content.load_budget_ms),
            grace_ns: ms(content.grace_ms),
            view_notice_ms: content.view_notice_ms,
            script_name,
            script_bytes: u32::try_from(source.len()).expect("the content check bounded the script"),
            look: MorkUiLook::from_content(&content.look),
        };
        Ok((settings, source))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_base_ui_names_its_script_and_hands_over_its_text() {
        let folder = mork_test_support::content::compiled("base");
        let (settings, source) = MorkUiSettings::load(&folder).expect("the base UI content loads");
        assert_eq!(settings.script_bytes as usize, source.len());
        assert!(settings.script_keeps_bytes < settings.script_heap_bytes);
        let name: Vec<u8> =
            settings.script_name.iter().map(|char| char.to_ne_bytes()[0]).take_while(|b| *b != 0).collect();
        assert!(name.ends_with(b".luau"));
    }

    fn base() -> MorkSettings {
        let folder = mork_test_support::content::compiled("base");
        MorkSettings::load(&folder).expect("the base client content loads")
    }

    #[test]
    fn a_backing_is_its_colour_then_its_opacity_as_a_fraction() {
        // Each value is the f32 nearest the fraction, so the bits compare exactly.
        let bits = |backing: [f32; 4]| backing.map(f32::to_bits);
        let folder = mork_test_support::content::compiled("base");
        let mut content = ClientUi::load(&folder).expect("the base UI content loads").ui.look;
        content.backing_colour = [255, 0, 51];
        content.window_backing_opacity_percent = OPAQUE_UI_PERCENT;
        content.line_backing_opacity_percent = 0;
        let look = MorkUiLook::from_content(&content);
        assert_eq!(bits(look.window_backing), bits([1.0, 0.0, 0.2, 1.0]));
        assert_eq!(bits(look.line_backing), bits([1.0, 0.0, 0.2, 0.0]));
        content.line_backing_opacity_percent = 75;
        assert_eq!(bits(MorkUiLook::from_content(&content).line_backing), bits([1.0, 0.0, 0.2, 0.75]));
    }

    /// The look of the compiled set `set`, as the client is handed it.
    fn look(set: &str) -> MorkUiLook {
        MorkUiSettings::load(&mork_test_support::content::compiled(set)).expect("the set's UI content loads").0.look
    }

    fn glyph(crosshair: &MorkCrosshair) -> Vec<u8> {
        crosshair.glyph.iter().map(|char| char.to_ne_bytes()[0]).take_while(|byte| *byte != 0).collect()
    }

    #[test]
    fn a_text_written_past_its_room_is_cut_before_its_nul() {
        let text = MorkText::written(format_args!("{}{}", "a".repeat(MORK_TEXT_BYTES), "b"));
        assert!(text.chars[..MORK_TEXT_BYTES - 1].iter().all(|char| char.to_ne_bytes() == *b"a"));
        assert_eq!(text.chars[MORK_TEXT_BYTES - 1], 0);
    }

    #[test]
    fn a_mod_turns_the_crosshair_off_or_changes_its_shape_in_the_look() {
        let base = look("base");
        assert_eq!((base.crosshair.shown, glyph(&base.crosshair)), (1, b"+".to_vec()));
        let off = look("crosshair-off");
        assert_eq!(off.crosshair.shown, 0);
        assert_eq!(off.window_colours, base.window_colours, "the mod changes the crosshair alone");
        let shape = look("crosshair-shape");
        assert_eq!((shape.crosshair.shown, glyph(&shape.crosshair)), (1, b"[+]".to_vec()));
        assert_ne!(shape.crosshair.aimed, base.crosshair.aimed);
    }

    #[test]
    fn the_mark_on_a_block_is_handed_over_as_the_look_states_it() {
        let folder = mork_test_support::content::compiled("base");
        let mut content = ClientUi::load(&folder).expect("the base UI content loads").ui.look;
        content.crosshair.block_mark = BlockMarkContent {
            shown: true,
            outline: UiColourContent { colour: [255, 0, 51], opacity_percent: 75 },
            outline_px: 3,
            side: UiColourContent { colour: [0, 51, 255], opacity_percent: 25 },
        };
        let handed = |content: &UiLookContent| MorkUiLook::from_content(content).crosshair.block_mark;
        let wanted =
            MorkBlockMark { shown: 1, outline: [1.0, 0.0, 0.2, 0.75], outline_px: 3.0, side: [0.0, 0.2, 1.0, 0.25] };
        assert_eq!(handed(&content), wanted);
        content.crosshair.block_mark.shown = false;
        assert_eq!(handed(&content), MorkBlockMark { shown: 0, ..wanted });

        content.crosshair.plant_mark = PlantMarkContent { shown: true, line_colour: [255, 0, 51], line_px: 3 };
        assert_eq!(
            MorkUiLook::from_content(&content).crosshair.plant_mark,
            MorkPlantMark { shown: 1, line_colour: [1.0, 0.0, 0.2], line_px: 3.0 }
        );
    }

    #[test]
    fn the_base_content_becomes_settings() {
        let settings = base();
        assert!(settings.net_threads >= 1 && settings.window_width > 0 && settings.window_height > 0);
        assert_eq!(settings.devtools.tools[0].words, MorkText::of("Flight"));
    }

    #[test]
    fn a_mouse_turns_a_full_turn_over_its_counts_and_its_flag_crosses_as_a_byte() {
        let mouse = |full_turn_counts, invert_pitch| {
            MorkMouseSettings::from_content(MouseContent { full_turn_counts, invert_pitch })
        };
        assert_eq!(mouse(3600, false), MorkMouseSettings { turns_per_count: 1.0 / 3600.0, invert_pitch: 0 });
        assert_eq!(mouse(360, true).invert_pitch, 1);
    }

    #[test]
    fn a_text_in_another_language_reaches_the_client_as_its_utf8_bytes() {
        let text = MorkText::of("älter: 古い");
        let bytes: Vec<u8> = text.chars.iter().map(|char| char.to_ne_bytes()[0]).take_while(|b| *b != 0).collect();
        assert_eq!(bytes, "älter: 古い".as_bytes());
    }

    /// The text a settings text holds, which ends at its NUL.
    fn said(text: &MorkText) -> String {
        let bytes: Vec<u8> = text.chars.iter().map(|char| char.to_ne_bytes()[0]).take_while(|b| *b != 0).collect();
        String::from_utf8(bytes).expect("a text is UTF-8")
    }

    fn base_local() -> ClientLocal {
        ClientLocal::load(&mork_test_support::content::compiled("base")).expect("the base client content loads")
    }

    /// The decline-text test: every live decline code indexes its own text, the one content names for
    /// it and no other's, and every other code, none and the retired 3 and 4, indexes none, so that a
    /// client shows no words for a code no peer of this build sends.
    #[test]
    fn every_live_decline_code_indexes_its_own_nul_terminated_text_and_every_retired_one_none() {
        let (settings, local) = (base(), base_local());
        let mut retired = Vec::new();
        let mut told = Vec::new();
        for (code, text) in settings.decline_texts.iter().enumerate() {
            if let Some(decline) = Decline::from_byte(u8::try_from(code).expect("a decline code is a byte")) {
                assert_eq!(MorkDecline::from(decline) as usize, code, "{decline:?} is indexed by its code");
                let words = said(text);
                assert!(!words.is_empty() && words.len() < MORK_TEXT_BYTES, "{decline:?}");
                assert_eq!(
                    words,
                    local.text.resolve(local.declines.text_id(decline)),
                    "{decline:?} is told its own words"
                );
                told.push((decline, words));
            } else {
                assert_eq!(*text, MorkText::EMPTY, "code {code} is no live decline's, and has no text");
                retired.push(code);
            }
        }
        assert_eq!(retired, [0, 3, 4], "no decline, and the retired codes");
        // A shared sentence ending tells nothing apart: no two declines read alike, and none reads as
        // another's ending.
        for (decline, words) in &told {
            for (other, others) in told.iter().filter(|(other, _)| other != decline) {
                assert!(!others.ends_with(words.as_str()), "{other:?} is told as {decline:?} is, or ends as it does");
            }
        }
    }

    #[test]
    fn every_start_failure_code_indexes_its_own_nul_terminated_text() {
        let (settings, local) = (base(), base_local());
        assert_eq!(settings.start_failure_texts[0], MorkText::EMPTY);
        let mut told = Vec::new();
        for failure in StartFailure::all() {
            let words = said(&settings.start_failure_texts[MorkStartFailure::from_start(failure) as usize]);
            assert!(!words.is_empty() && words.len() < MORK_TEXT_BYTES, "{failure:?}");
            assert_eq!(
                words,
                local.text.resolve(local.start_failures.text_id(failure)),
                "{failure:?} is told its own words"
            );
            told.push((failure, words));
        }
        for (failure, words) in &told {
            for (other, others) in told.iter().filter(|(other, _)| other != failure) {
                assert!(!others.ends_with(words.as_str()), "{other:?} is told as {failure:?} is, or ends as it does");
            }
        }
    }
}
