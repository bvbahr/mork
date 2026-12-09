//! The client's content, handed to C as plain data: the C client never parses content itself, it
//! asks the core, which validates it once (PILLARS.md, "Typed moddability").

use std::ffi::c_char;
use std::path::Path;

use mork_core::actors::position::MorkPosition;
use mork_core::announcement::MorkAnnouncement;
use mork_core::content::{
    ActorsContent, BlocksContent, ClientContent, Content, ContentError, DeclineContent, MS_PER_SECOND, MorkHabitus,
    MorkPumpLimits, MorkRemoteEasing, OPAQUE_UI_BACKING_PERCENT, StartFailure, StartFailureContent, UiContent,
    UiLookContent, ViewContent, WorldContent,
};
use mork_core::identity::MorkContentIdentity;
use mork_core::protocol::Decline;
use mork_core::replica::MorkViewDistance;
use mork_core::session::MorkSessionSpec;
use mork_core::world::block::{MorkBlockId, MorkBlockTable};
use mork_core::world::light::MAX_LIGHT;
use mork_core::world::worldgen::MorkWorldgen;

use crate::state::MorkDecline;

// The sizes of the arrays in the core's records, named again here because the header takes
// constants from this crate alone, and as literals. The assertions below hold each to the core's.
pub const MORK_BUILD_ID_BYTES: usize = 20;
pub const MORK_MAX_ASSET_PACKS: usize = 8;
pub const MORK_ASSET_PACK_NAME_BYTES: usize = 33;
pub const MORK_TEXT_BYTES: usize = 256;

/// How many entries the decline texts hold: one per decline code, which start at 1, and the
/// entry 0 of `MorkDecline::None`, so that a code indexes its own text.
pub const MORK_DECLINE_TEXTS: usize = 6;
/// How many entries the start failure texts hold, as the decline texts do: one per failure code and
/// the entry 0 of `MorkStartFailure::None`.
pub const MORK_START_FAILURE_TEXTS: usize = 5;
pub const MORK_BLOCK_KINDS: usize = 64;
pub const MORK_MAX_WALLS: usize = 4;
pub const MORK_MAX_VIEWPOINTS: usize = 8;
pub const MORK_VIEWPOINT_NAME_BYTES: usize = 32;
pub const MORK_COARSE_LEVELS: usize = 2;
pub const MORK_UI_SCRIPT_BYTES: usize = 65536;
pub const MORK_UI_SCRIPT_NAME_BYTES: usize = 128;
/// The most frames a UI script's CPU allowance looks back over: the client keeps each.
pub const MORK_UI_MAX_WINDOW_FRAMES: u32 = 64;
/// The least memory the UI may be drawn in: ui-test draws in exactly this at `MORK_UI_MAX_TEXT_PX`.
pub const MORK_UI_MIN_DRAW_HEAP_KIB: u32 = 2048;
/// The largest text the UI may be drawn at, which the draw heap's floor is sized for.
pub const MORK_UI_MAX_TEXT_PX: u32 = 48;
/// `MorkSettings::actor_kind` for a mix of the kinds: a number no kind has, as none reaches
/// `MORK_MAX_ACTOR_KINDS`; no assertion holds it there, as clippy refuses one that cannot fail.
pub const MORK_ACTOR_KIND_MIXED: u32 = u32::MAX;

const _: () = {
    assert!(MORK_UI_MAX_WINDOW_FRAMES == mork_core::content::MAX_UI_WINDOW_FRAMES);
    assert!(MORK_UI_MIN_DRAW_HEAP_KIB == mork_core::content::MIN_UI_DRAW_HEAP_KIB);
    assert!(MORK_UI_MAX_TEXT_PX == mork_core::content::MAX_UI_TEXT_PX);
    assert!(MORK_UI_SCRIPT_BYTES == mork_core::content::MORK_UI_SCRIPT_BYTES);
    assert!(MORK_UI_SCRIPT_NAME_BYTES == mork_core::content::MORK_UI_SCRIPT_NAME_BYTES);
    assert!(MORK_BLOCK_KINDS == mork_core::world::block::MORK_BLOCK_KINDS);
    assert!(MORK_MAX_WALLS == mork_core::world::worldgen::MORK_MAX_WALLS);
    assert!(MORK_MAX_VIEWPOINTS == mork_core::content::MORK_MAX_VIEWPOINTS);
    assert!(MORK_VIEWPOINT_NAME_BYTES == mork_core::content::MORK_VIEWPOINT_NAME_BYTES);
    assert!(MORK_COARSE_LEVELS == mork_core::replica::MORK_COARSE_LEVELS);
    assert!(MORK_BUILD_ID_BYTES == mork_core::identity::MORK_BUILD_ID_BYTES);
    assert!(MORK_MAX_ASSET_PACKS == mork_core::announcement::MORK_MAX_ASSET_PACKS);
    assert!(MORK_ASSET_PACK_NAME_BYTES == mork_core::announcement::MORK_ASSET_PACK_NAME_BYTES);
    assert!(MORK_TEXT_BYTES == mork_core::content::MORK_TEXT_BYTES);
    assert!(MORK_DECLINE_TEXTS == Decline::all().len() + 1);
    assert!(MORK_START_FAILURE_TEXTS == StartFailure::all().len() + 1);
};

/// Why the client could not start the core (`content::StartFailure`), which it names to show its
/// player the content's words for it.
#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MorkStartFailure {
    None = 0,
    KeyUnusable = 1,
    NoMemory = 2,
    ConfigError = 3,
    CoreNotStarted = 4,
}

impl MorkStartFailure {
    /// A const fn, not `From`, so that the assertion below can hold the codes equal at compile time.
    const fn from_start(failure: StartFailure) -> Self {
        match failure {
            StartFailure::KeyUnusable => Self::KeyUnusable,
            StartFailure::NoMemory => Self::NoMemory,
            StartFailure::ConfigError => Self::ConfigError,
            StartFailure::CoreNotStarted => Self::CoreNotStarted,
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
    const EMPTY: Self = Self { chars: [0; MORK_TEXT_BYTES] };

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

/// What the client needs from its content before it can open a window or a connection.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorkSettings {
    /// Goes into `MorkConfig::net_threads`.
    pub net_threads: u32,
    /// Goes into `MorkConfig::worker_threads`.
    pub worker_threads: u32,
    /// What the client asks of a session: the held volume of chunks, the spare slots and the
    /// actors it draws.
    pub session: MorkSessionSpec,
    /// The room for other players' actors the session's table needs besides its own actors, for a
    /// client that draws them: the client adds it to `session.actors`.
    pub remote_actors: u32,
    /// How the other players' actors follow the server: goes into `MorkConfig::remote_easing`.
    pub remote_easing: MorkRemoteEasing,
    /// How fast a held turn key turns the player, in turns a second.
    pub turn_rate: f32,
    /// The player's habitus: how it walks, and where its eyes are, which the camera looks out from.
    /// Goes into `MorkConfig`, for the core to aim from the player's eyes as the server judges. Its
    /// fields keep the names of the habitus in `actors.json`, which the content is read from and a
    /// modder edits, so their units are in their docs rather than in a suffix: `eye_height` and
    /// `reach` are metres.
    pub habitus: MorkHabitus,
    /// The block the player places.
    pub place_block: MorkBlockId,
    /// The number of the kind every one of the client's actors (`session.actors`) is, or
    /// `MORK_ACTOR_KIND_MIXED`.
    pub actor_kind: u32,
    pub window_width: u32,
    pub window_height: u32,
    /// Server ticks a visit listens to, and how long it may wait beyond the time they take.
    pub visit_ticks: u32,
    pub visit_timeout_ms: u32,
    /// The chunks a visit sees: the chunk it looks from first, in chunk coordinates, and how far
    /// from the one it looks from. `session` is sized from that view distance, and the content
    /// check has made sure it lies, around the first, inside the world.
    pub visit_centre: [i32; 3],
    pub visit_view_distance: MorkViewDistance,
    /// What this client is: goes into `MorkConfig::local`.
    pub local: MorkContentIdentity,
    /// What the player is told when a join is declined, indexed by the view's `decline` code.
    pub decline_texts: [MorkText; MORK_DECLINE_TEXTS],
    /// What the player is told when the game did not start, and what they can do about it, indexed
    /// by the `MorkStartFailure` the client names.
    pub start_failure_texts: [MorkText; MORK_START_FAILURE_TEXTS],
    /// What each block id is (whether it stops light and actors, the light it makes) and how many
    /// ids the palette has: goes into `MorkConfig::blocks`.
    pub blocks: MorkBlockTable,
    /// What the world's generator places: goes into `MorkConfig::worldgen`.
    pub worldgen: MorkWorldgen,
    pub view: MorkViewSettings,
    /// How much of each kind of work a pump does: goes into `MorkConfig::pump`.
    pub pump: MorkPumpLimits,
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
    /// The sky's colour, which the fog fades to, and its brightness, of `max_light`.
    pub sky_colour: [f32; 3],
    pub sky_level: u32,
    /// A unit vector toward the sun, which lights the actors.
    pub sun_direction: [f32; 3],
    pub max_light: u32,
    pub fog_start_m: f32,
    pub fog_end_m: f32,
    pub light_falloff: f32,
    pub light_floor: f32,
    pub light_occluded: f32,
    /// By face, in `-x, +x, -y, +y, -z, +z` order.
    pub light_faces: [f32; 6],
    /// An actor's face's share of full brightness from the sun square to it, and from the sky
    /// looking down and up.
    pub actor_sun_share: f32,
    pub actor_sky_below_share: f32,
    pub actor_sky_above_share: f32,
    /// By block id; air's and those past the world's blocks are unused.
    pub block_colours: [[f32; 4]; MORK_BLOCK_KINDS],
    pub travel_ms: u32,
    pub viewpoint_count: u32,
    pub viewpoints: [MorkViewpoint; MORK_MAX_VIEWPOINTS],
    /// 1 when the last viewpoint is measured, over `measure`; 0, and `measure` all zero, when none is.
    pub measured: u8,
    pub measure: MorkMeasure,
    /// The mark where the eyes aim, while a block is in reach and while none is.
    pub crosshair_aimed: [f32; 3],
    pub crosshair_unaimed: [f32; 3],
}

fn srgb(colour: [u8; 3]) -> [f32; 3] {
    colour.map(|channel| f32::from(channel) / f32::from(u8::MAX))
}

impl MorkViewSettings {
    fn from_content(content: &ViewContent, blocks: &BlocksContent) -> Self {
        let mut block_colours = [[0.0; 4]; MORK_BLOCK_KINDS];
        // Air is id 0, so the blocks in id order fill from 1.
        for (colour, (_, block)) in block_colours.iter_mut().skip(1).zip(blocks.in_id_order()) {
            let [r, g, b] = srgb(block.colour);
            *colour = [r, g, b, 1.0];
        }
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
            sky_colour: srgb(content.sky.colour),
            sky_level: u32::from(content.sky.level),
            sun_direction: content.sky.sun_direction().expect("the content check gave the sun a direction"),
            max_light: u32::from(MAX_LIGHT),
            fog_start_m: content.fog.start_m,
            fog_end_m: content.fog.end_m,
            light_falloff: content.light.falloff,
            light_floor: content.light.floor,
            light_occluded: content.light.occluded,
            light_faces: content.light.faces,
            actor_sun_share: content.actor_light.sun,
            actor_sky_below_share: content.actor_light.sky_below,
            actor_sky_above_share: content.actor_light.sky_above,
            block_colours,
            travel_ms: content.camera.travel_ms,
            viewpoint_count: u32::try_from(content.camera.viewpoints.len())
                .expect("the content check bounded the viewpoints"),
            viewpoints,
            measured: u8::from(measure.is_some()),
            measure: measure.unwrap_or_default(),
            crosshair_aimed: srgb(content.crosshair.aimed),
            crosshair_unaimed: srgb(content.crosshair.unaimed),
        }
    }
}

impl MorkSettings {
    pub fn load(folder: &Path) -> Result<Self, ContentError> {
        let client = ClientContent::load(folder)?;
        let declines = DeclineContent::load(folder)?;
        let start_failures = StartFailureContent::load(folder)?;
        let local = MorkAnnouncement::of_this_build(folder)?.content;
        let actors = ActorsContent::load(folder)?;
        let world = WorldContent::load(folder)?;
        let view = ViewContent::load(folder)?;
        Self::from_content(&client, &declines, &start_failures, local, &actors, &world, &view)
            .map_err(|error| ContentError::Invalid(format!("{}: {error}", folder.join(ClientContent::FILE).display())))
    }

    /// Fails when the client's content and the rest disagree: when the block the player places is
    /// none the world has a player place, or the crowd's kind is none of the actor kinds.
    fn from_content(
        content: &ClientContent,
        declines: &DeclineContent,
        start_failures: &StartFailureContent,
        local: MorkContentIdentity,
        actors: &ActorsContent,
        world: &WorldContent,
        view: &ViewContent,
    ) -> Result<Self, String> {
        let place_block = content.place_block(&world.blocks)?;
        let actor_kind = content.actor_kind(actors)?.map_or(MORK_ACTOR_KIND_MIXED, u32::from);
        let mut decline_texts = [MorkText::EMPTY; MORK_DECLINE_TEXTS];
        for decline in Decline::all() {
            decline_texts[MorkDecline::from(decline) as usize] = MorkText::of(declines.text(decline));
        }
        let mut start_failure_texts = [MorkText::EMPTY; MORK_START_FAILURE_TEXTS];
        for failure in StartFailure::all() {
            start_failure_texts[MorkStartFailure::from_start(failure) as usize] =
                MorkText::of(start_failures.text(failure));
        }
        Ok(Self {
            net_threads: content.net_threads,
            worker_threads: content.worker_threads,
            session: content.world.session(),
            remote_actors: content.world.remote_actors,
            remote_easing: content.world.remote_easing,
            // A time of at least 100 ms, which an f32 holds exactly.
            #[allow(clippy::cast_precision_loss)]
            turn_rate: MS_PER_SECOND as f32 / content.controls.full_turn_ms as f32,
            habitus: actors.player_habitus(),
            place_block,
            actor_kind,
            window_width: content.window.width,
            window_height: content.window.height,
            visit_ticks: content.visit.ticks,
            visit_timeout_ms: content.visit.timeout_ms,
            visit_centre: content.visit.centre,
            visit_view_distance: content.world.view_distance.in_chunks(),
            local,
            decline_texts,
            start_failure_texts,
            blocks: world.table(),
            worldgen: world.worldgen,
            view: MorkViewSettings::from_content(view, &world.blocks),
            pump: content.pump,
        })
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
    /// The script's name in the content folder, NUL-terminated, and the length of its text.
    pub script_name: [c_char; MORK_UI_SCRIPT_NAME_BYTES],
    pub script_bytes: u32,
    pub look: MorkUiLook,
}

/// How the client draws text, and what it draws around the script's drawing
/// (`content::UiLookContent`): its lengths in pixels, its colours sRGB from 0 to 1, and a backing's
/// opacity, from 0 to 1, after its colour.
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
}

impl MorkUiLook {
    #[expect(
        clippy::cast_precision_loss,
        reason = "the content bounds each length and percentage to an f32's exact range"
    )]
    fn from_content(content: &UiLookContent) -> Self {
        let px = |px: u32| px as f32;
        let [r, g, b] = srgb(content.backing_colour);
        let backing = |percent: u32| [r, g, b, percent as f32 / OPAQUE_UI_BACKING_PERCENT as f32];
        Self {
            text: px(content.text_px),
            window_backing: backing(content.window_backing_opacity_percent),
            line_backing: backing(content.line_backing_opacity_percent),
            first_window: px(content.first_window_px),
            window_cascade: px(content.window_cascade_px),
            error_margin: px(content.error_margin_px),
            error_wrap: px(content.error_wrap_px),
            error_colour: srgb(content.error_colour),
            space: px(content.space_px),
        }
    }
}

impl MorkUiSettings {
    /// The settings and the script's text.
    pub fn load(folder: &Path) -> Result<(Self, Vec<u8>), ContentError> {
        let content = UiContent::load(folder)?;
        let source = content.script_source(folder)?;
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
        let mut content = UiContent::load(&folder).expect("the base UI content loads").look;
        content.backing_colour = [255, 0, 51];
        content.window_backing_opacity_percent = OPAQUE_UI_BACKING_PERCENT;
        content.line_backing_opacity_percent = 0;
        let look = MorkUiLook::from_content(&content);
        assert_eq!(bits(look.window_backing), bits([1.0, 0.0, 0.2, 1.0]));
        assert_eq!(bits(look.line_backing), bits([1.0, 0.0, 0.2, 0.0]));
        content.line_backing_opacity_percent = 75;
        assert_eq!(bits(MorkUiLook::from_content(&content).line_backing), bits([1.0, 0.0, 0.2, 0.75]));
    }

    #[test]
    fn the_base_content_becomes_settings() {
        let settings = base();
        assert!(settings.net_threads >= 1 && settings.window_width > 0 && settings.window_height > 0);
        assert_ne!(settings.local, MorkContentIdentity::default());
    }

    #[test]
    fn the_base_actors_mix_their_kinds_and_the_doll_close_up_names_the_players() {
        assert_eq!(base().actor_kind, MORK_ACTOR_KIND_MIXED);
        let folder = mork_test_support::content::compiled("doll-close");
        let settings = MorkSettings::load(&folder).expect("the doll close-up's client content loads");
        let actors = ActorsContent::load(&folder).expect("the doll close-up's actors load");
        assert_eq!(settings.actor_kind, u32::from(actors.player_kind()));
    }

    #[test]
    fn a_text_in_another_language_reaches_the_client_as_its_utf8_bytes() {
        let text = MorkText::of("älter: 古い");
        let bytes: Vec<u8> = text.chars.iter().map(|char| char.to_ne_bytes()[0]).take_while(|b| *b != 0).collect();
        assert_eq!(bytes, "älter: 古い".as_bytes());
    }

    #[test]
    fn every_decline_code_indexes_its_own_nul_terminated_text() {
        let settings = base();
        assert_eq!(settings.decline_texts[0], MorkText::EMPTY);
        for decline in Decline::all() {
            let text = &settings.decline_texts[MorkDecline::from(decline) as usize];
            let bytes: Vec<u8> = text.chars.iter().map(|char| char.to_ne_bytes()[0]).take_while(|b| *b != 0).collect();
            assert!(!bytes.is_empty() && bytes.len() < MORK_TEXT_BYTES, "{decline:?}");
        }
    }

    #[test]
    fn every_start_failure_code_indexes_its_own_nul_terminated_text() {
        let settings = base();
        assert_eq!(settings.start_failure_texts[0], MorkText::EMPTY);
        for failure in StartFailure::all() {
            let text = &settings.start_failure_texts[MorkStartFailure::from_start(failure) as usize];
            let bytes: Vec<u8> = text.chars.iter().map(|char| char.to_ne_bytes()[0]).take_while(|b| *b != 0).collect();
            assert!(!bytes.is_empty() && bytes.len() < MORK_TEXT_BYTES, "{failure:?}");
        }
    }
}
