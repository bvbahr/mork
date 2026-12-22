use serde::Deserialize;

use super::{Content, LocalFile, MAX_WINDOW_EDGE, WindowContent, at_least, between, within};
use crate::actors::position::{MAX_MOVE_METRES, MorkPosition};
use crate::world::coords::CHUNK_EDGE_METRES;

/// The most viewpoints a scripted camera flies.
pub const MORK_MAX_VIEWPOINTS: usize = 8;
/// The field a viewpoint's name sits in, its NUL included; the name also names the viewpoint's
/// shot file.
pub const MORK_VIEWPOINT_NAME_BYTES: usize = 32;
/// The narrowest vertical field of view content may ask for, in degrees: below it a picture is a
/// slit.
const MIN_FOV_Y_DEGREES: f32 = 20.0;
/// The widest vertical field of view content may ask for, in degrees: past it a picture is a
/// fisheye.
const MAX_FOV_Y_DEGREES: f32 = 120.0;
/// The nearest the camera's near plane may be, in metres: below a centimetre the depth buffer loses
/// what lies near the fog's end.
const MIN_NEAR_METRES: f32 = 0.01;
/// The farthest the camera's near plane may be, in metres: past a quarter of a voxel an eye that
/// stands against a wall sees through it.
const MAX_NEAR_METRES: f32 = 0.125;
/// The shortest view distance on the ground a window draws, in metres: at none the fog, which ends where the view
/// does, would end at the camera. A chunk's edge lies past every near plane content may set.
pub const MIN_RENDERED_VIEW_METRES: u32 = CHUNK_EDGE_METRES;
/// How near the eye the player's own body comes in first person, in metres, at the least: over the pitch range, the
/// gaits, and the strikes, aimed no higher than the base doll's `action.aim.up_limit_degrees`, no face of the base
/// doll that its first-person collapse leaves drawn comes nearer (`core/tests/first_person.rs`). A view whose near
/// plane reaches past it, at a corner of the picture, would cut the body open, so content may not ask for one.
pub const FIRST_PERSON_CLEARANCE_METRES: f32 = 0.1;
/// The longest a measured viewpoint may hold the camera, in milliseconds: `longest_ms` for the view
/// to be whole, the warm-up, and `longest_ms` for the window. The harness ends a measured visit past
/// the measure its content declares (`compute_guards`, `tools/harness/src/run/frame_run.rs`).
pub const MAX_MEASURE_MS: u32 = 240_000;
/// The most frames a check run's shot may wait for a settled view: a minute at 60 frames a second, far
/// past what a standing viewpoint takes, and short of the harness's guard on a visit.
const MAX_CHECK_SETTLE_FRAMES: u32 = 3600;
/// The fewest frames a measured window may count: below a hundred, a p99 is the window's slowest frame.
const LEAST_MEASURED_FRAMES: u32 = 100;
/// The steepest a viewpoint may look up or down, in degrees, at a viewpoint or on the way between
/// two: a camera looking straight up or down has no way that is right.
const MAX_PITCH_DEGREES: f32 = 85.0;

/// `view.json`: how the client shows the world: the resolution it draws it at, the air and light
/// it is seen through, and the viewpoints a scripted camera flies. Local: how one
/// client shows the world is no other peer's concern.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ViewContent {
    /// The world is drawn at this size and scaled to the window; the UI draws at the window's.
    pub render: WindowContent,
    /// sRGB: what the window shows around the world's picture where their shapes differ.
    pub letterbox: [u8; 3],
    pub fov_y_degrees: f32,
    pub fog: FogContent,
    pub light: LightCurveContent,
    pub actor_light: ActorLightContent,
    pub camera: CameraContent,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FogContent {
    /// Where the fog begins, as a share in [0, 1) of the view distance in use on the ground, at which it hides
    /// everything, so that it shortens and lengthens with what is seen.
    pub start: f32,
    /// The last share of the fog's depth, in (0, 1], over which its haze turns from the place's sky
    /// light to the sky's own colour where sky light reaches, so that the view's end melts into the sky
    /// wherever the sky only partly reaches, while places no sky light reaches stay dark to the end and
    /// nearer in fog keeps fading a place by its sky light (D-UHPLHWSKSBGO7K5L).
    pub to_sky: f32,
}

/// What light looks like on a face: a level drawn at its share of the brightest level raised to
/// `exponent`, of full brightness, so that the dimmest lit level fades to black with no step larger
/// than the others (at the display's gamma each level is one equal step on screen); a corner shut
/// in by blocks `occluded` times as bright as an open one; and each face, in `-x, +x, -y, +y, -z,
/// +z` order, scaled by its share of `faces`, so that the sides of a block tell apart under the
/// same light.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LightCurveContent {
    pub exponent: f32,
    pub occluded: f32,
    pub faces: [f32; 6],
}

/// How an actor's surface is shaded by its facing: `sun` on a face square to the sun, and the
/// sky's from `sky_below` on a face looking down to `sky_above` on one looking up, as shares of the
/// light it is drawn by. That light is the sim's where it stands, from its actor light and the
/// carried lights at each fragment (D-KVS3DS6QHWFJRKUP), so the shares shade it as the
/// terrain's faces shade a face, without changing its level.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ActorLightContent {
    pub sun: f32,
    pub sky_below: f32,
    pub sky_above: f32,
    /// The direction the sun shines from; the terrain is lit by its light levels alone.
    pub sun_from: [f32; 3],
}

impl ActorLightContent {
    /// `sun_from` as a unit vector; `None` when it has no length to divide by, which validation refuses.
    #[must_use]
    pub fn sun_direction(&self) -> Option<[f32; 3]> {
        let length = self.sun_from.iter().map(|d| d * d).sum::<f32>().sqrt();
        length.is_normal().then(|| self.sun_from.map(|d| d / length))
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CameraContent {
    /// Metres from the eye to the nearest that is drawn; the farthest is the view distance in use, where the fog ends.
    pub near_m: f32,
    /// How long the camera takes from one viewpoint to the next.
    pub travel_ms: u32,
    /// In a check run, the frames a viewpoint's shot may wait at it for a frame drawn from a settled
    /// view, which the never-darker check judges; a shot none of them settles fails as such.
    pub check_settle_frames: u32,
    pub viewpoints: Vec<ViewpointContent>,
}

/// A viewpoint the camera holds: where the eye is and what it looks at, in metres from the world's
/// origin, and for how long. The last may be measured: the camera stays on it once it has held it.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ViewpointContent {
    pub name: String,
    pub eye_m: [f64; 3],
    pub target_m: [f64; 3],
    pub hold_ms: u32,
    pub measure: Option<MeasureContent>,
}

/// The window a measured viewpoint's figures are read over: it opens once the camera is at the
/// viewpoint, every chunk within the view distance is held and meshed, and `warmup_ms` have passed
/// since, and closes after `window_ms` and `least_frames` frames, whichever is later; a window that
/// reaches `longest_ms` short of its frames closes there, short. A view not whole within `longest_ms`
/// of the camera's arrival closes it unopened. Its close ends the visit.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MeasureContent {
    pub warmup_ms: u32,
    pub window_ms: u32,
    pub least_frames: u32,
    pub longest_ms: u32,
}

impl ViewContent {
    /// How far the near plane reaches from the eye at the picture's corners, in metres:
    /// `near·√(1 + tan²(fovy/2)(1 + aspect²))`, the aspect being the render's.
    #[must_use]
    pub fn near_corner_metres(&self) -> f32 {
        let half = (self.fov_y_degrees.to_radians() / 2.0).tan();
        #[expect(clippy::cast_precision_loss, reason = "window edges are exact in an f32")]
        let aspect = self.render.width as f32 / self.render.height as f32;
        self.camera.near_m * (1.0 + half * half * (1.0 + aspect * aspect)).sqrt()
    }
}

impl Content for ViewContent {
    const FILE: &'static str = "view.json";
    type Kind = LocalFile;

    fn validate(&self) -> Result<(), String> {
        within("render.width", self.render.width, MAX_WINDOW_EDGE)?;
        within("render.height", self.render.height, MAX_WINDOW_EDGE)?;
        between("fov_y_degrees", self.fov_y_degrees, MIN_FOV_Y_DEGREES, MAX_FOV_Y_DEGREES)?;
        let fog = self.fog;
        if !(0.0..1.0).contains(&fog.start) {
            return Err(format!(
                "fog.start {} is a share outside [0, 1): the fog divides by the span between its start and its end, \
                 the view distance in use",
                fog.start
            ));
        }
        let share = |value: f32| value > 0.0 && value <= 1.0;
        if !share(fog.to_sky) {
            return Err(format!("fog.to_sky {} is a share outside (0, 1]", fog.to_sky));
        }
        between("camera.near_m", self.camera.near_m, MIN_NEAR_METRES, MAX_NEAR_METRES)?;
        let corner = self.near_corner_metres();
        if corner > FIRST_PERSON_CLEARANCE_METRES {
            return Err(format!(
                "camera.near_m {} at fov_y_degrees {} and render {}x{} reaches {corner} m from the eye at the \
                 picture's corners, past the {FIRST_PERSON_CLEARANCE_METRES} m the player's own body keeps clear \
                 in first person",
                self.camera.near_m, self.fov_y_degrees, self.render.width, self.render.height
            ));
        }
        if self.actor_light.sun_direction().is_none() {
            return Err(format!("actor_light.sun_from {:?} is not a direction", self.actor_light.sun_from));
        }
        let light = self.light;
        if !(light.exponent > 0.0 && light.exponent.is_finite()) {
            return Err(format!("light.exponent {} is not a positive number", light.exponent));
        }
        if !share(light.occluded) || !light.faces.into_iter().all(share) {
            return Err(format!(
                "light.occluded {} or light.faces {:?} has a share outside (0, 1]",
                light.occluded, light.faces
            ));
        }
        let actor = self.actor_light;
        between("actor_light.sun", actor.sun, 0.0, 1.0)?;
        between("actor_light.sky_below", actor.sky_below, 0.0, 1.0)?;
        between("actor_light.sky_above", actor.sky_above, 0.0, 1.0)?;
        within("camera.check_settle_frames", self.camera.check_settle_frames, MAX_CHECK_SETTLE_FRAMES)?;
        let viewpoints = &self.camera.viewpoints;
        within("camera.viewpoints", viewpoints.len(), MORK_MAX_VIEWPOINTS)?;
        let mut aims = Vec::with_capacity(viewpoints.len());
        for (at, viewpoint) in viewpoints.iter().enumerate() {
            if let Some(measure) = viewpoint.measure {
                if at + 1 != viewpoints.len() {
                    return Err(format!(
                        "viewpoint {} is measured and not the last, which the camera stays on",
                        viewpoint.name
                    ));
                }
                at_least("measure.least_frames", measure.least_frames, LEAST_MEASURED_FRAMES)?;
                within("measure.window_ms", measure.window_ms, measure.longest_ms)?;
                let held = measure.warmup_ms.saturating_add(measure.longest_ms.saturating_mul(2));
                within("measure.warmup_ms plus twice measure.longest_ms", held, MAX_MEASURE_MS)?;
                // The hold and the warm-up both start on arrival, the warm-up no earlier, so the
                // viewpoint's shot, drawn when its hold ends, is never drawn inside the window.
                within("hold_ms of a measured viewpoint", viewpoint.hold_ms, measure.warmup_ms)?;
            }
            validate_viewpoint_name(&viewpoint.name)?;
            let (Some(eye), Some(target)) =
                (MorkPosition::at_metres(viewpoint.eye_m), MorkPosition::at_metres(viewpoint.target_m))
            else {
                return Err(format!("viewpoint {} lies outside the world", viewpoint.name));
            };
            let aim = eye.to(&target);
            if aim.iter().any(|d| d.abs() > MAX_MOVE_METRES) || aim.iter().all(|d| *d == 0.0) {
                return Err(format!("viewpoint {} looks at itself, or at a point too far to aim at", viewpoint.name));
            }
            if steepest_pitch_degrees(aim, aim) > MAX_PITCH_DEGREES {
                return Err(format!(
                    "viewpoint {} looks steeper than {MAX_PITCH_DEGREES} degrees up or down",
                    viewpoint.name
                ));
            }
            aims.push(aim);
        }
        // The camera travels from each viewpoint to the next, its aim moving straight between
        // theirs.
        for (at, pair) in aims.windows(2).enumerate() {
            if steepest_pitch_degrees(pair[0], pair[1]) > MAX_PITCH_DEGREES {
                return Err(format!(
                    "the camera may look steeper than {MAX_PITCH_DEGREES} degrees up or down on its way from viewpoint {} to {}",
                    viewpoints[at].name,
                    viewpoints[at + 1].name
                ));
            }
        }
        Ok(())
    }
}

/// Fails with the reason when `name` cannot name a viewpoint, and so its shot file: a-z, 0-9 and
/// '-', in a field of `MORK_VIEWPOINT_NAME_BYTES` with its NUL.
fn validate_viewpoint_name(name: &str) -> Result<(), String> {
    let named = (1..MORK_VIEWPOINT_NAME_BYTES).contains(&name.len())
        && name.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    if !named {
        return Err(format!(
            "viewpoint {name:?} is not a name of a-z, 0-9 and '-' shorter than {MORK_VIEWPOINT_NAME_BYTES}"
        ));
    }
    Ok(())
}

/// At least as steep as the steepest an aim moving straight from `from` to `to` looks up or down,
/// in degrees: its rise at its steepest over its level reach at its shortest. An aim with no level
/// reach along the way looks straight up or down, or, with no length, nowhere a camera can be
/// placed to look, and counts as straight up or down.
fn steepest_pitch_degrees(from: [f32; 3], to: [f32; 3]) -> f32 {
    const STRAIGHT_UP_OR_DOWN_DEGREES: f32 = 90.0;
    let level = |aim: [f32; 3]| [aim[0], aim[2]];
    let ([ax, az], [bx, bz]) = (level(from), level(to));
    // The level reach nearest the eye along the way, where the aim is nearest straight up or down.
    let (dx, dz) = (bx - ax, bz - az);
    let along = dx * dx + dz * dz;
    let t = if along > 0.0 { (-(ax * dx + az * dz) / along).clamp(0.0, 1.0) } else { 0.0 };
    let reach = (ax + t * dx).hypot(az + t * dz);
    if reach == 0.0 {
        return STRAIGHT_UP_OR_DOWN_DEGREES;
    }
    let rise = from[1].abs().max(to[1].abs());
    rise.atan2(reach).to_degrees()
}

#[cfg(test)]
mod tests {
    use super::super::Local;
    use super::super::tests_support::base;
    use super::*;

    /// The camera's right is level and square to its aim, which an aim straight up or down, or no
    /// aim at all, does not give.
    #[test]
    fn every_viewpoint_and_the_way_between_them_has_an_aim_that_is_not_straight_up_or_down() {
        let base = std::fs::read_to_string(base().join(ViewContent::FILE)).expect("the base view");
        let viewpoints = |viewpoints: serde_json::Value| {
            let mut values: serde_json::Value = serde_json::from_str(&base).expect("the file is JSON");
            values["camera"]["viewpoints"] = viewpoints;
            ViewContent::parse(&values.to_string())
        };
        let viewpoint = |eye: [f64; 3], target: [f64; 3]| serde_json::json!({ "name": "v", "eye_m": eye, "target_m": target, "hold_ms": 1 });
        assert!(viewpoints(serde_json::json!([viewpoint([0.0, 10.0, 0.0], [1.0, 0.0, 1.0])])).is_ok());
        assert!(
            viewpoints(serde_json::json!([viewpoint([0.0, 10.0, 0.0], [0.0, 0.0, 0.0])])).is_err(),
            "straight down"
        );
        assert!(
            viewpoints(serde_json::json!([viewpoint([0.0, 0.0, 0.0], [0.0, 10.0, 0.5])])).is_err(),
            "nearly straight up"
        );
        assert!(viewpoints(serde_json::json!([viewpoint([1.0, 2.0, 3.0], [1.0, 2.0, 3.0])])).is_err(), "no aim");
        let none = format!("camera.viewpoints 0 is outside 1..={MORK_MAX_VIEWPOINTS}");
        assert_eq!(viewpoints(serde_json::json!([])).map(|_| ()), Err(none));
        let level = |x: f64| viewpoint([0.0, 10.0, 0.0], [x, 0.0, 10.0]);
        assert!(viewpoints(serde_json::json!([level(-10.0), level(10.0)])).is_ok());
        let turning = viewpoints(serde_json::json!([
            viewpoint([0.0, 10.0, 0.0], [10.0, 0.0, 0.0]),
            viewpoint([0.0, 10.0, 0.0], [-10.0, 0.0, 0.0])
        ]));
        assert!(turning.is_err(), "the way from one viewpoint to the other passes straight down");
        let level_from = |eye_x: f64, target_x: f64| viewpoint([eye_x, 0.0, 0.0], [target_x, 0.0, 0.0]);
        let reversing = viewpoints(serde_json::json!([level_from(0.0, 10.0), level_from(10.0, 0.0)]));
        assert!(reversing.is_err(), "the way from one viewpoint to the other passes an aim of no length");
        let base = ViewContent::parse(&base).expect("the base view");
        let near = |near_m| ViewContent { camera: CameraContent { near_m, ..base.camera.clone() }, ..base.clone() };
        assert_eq!(near(0.0).validate(), Err("camera.near_m 0 is outside 0.01..=0.125".to_owned()));
        assert!(near(1.0).validate().is_err());
        let fov = |fov_y_degrees| ViewContent { fov_y_degrees, ..base.clone() };
        assert_eq!(fov(10.0).validate(), Err("fov_y_degrees 10 is outside 20..=120".to_owned()));
        assert!(fov(f32::NAN).validate().is_err());
        assert!(fov(120.0).validate().is_err_and(|why| why.contains("first person")), "the base near plane, so wide");
        let wide = |near_m| ViewContent { fov_y_degrees: 120.0, ..near(near_m) };
        assert!(wide(0.025).validate().is_ok(), "{:?}", wide(0.025).validate());
        // The base view keeps the clearance at its corners, and the corner radius is the one DESIGN §4 names.
        assert!(base.near_corner_metres() <= FIRST_PERSON_CLEARANCE_METRES);
        let named = ViewContent {
            fov_y_degrees: 70.0,
            render: super::super::WindowContent { width: 1280, height: 720 },
            ..near(0.1)
        };
        assert!((named.near_corner_metres() - 0.174).abs() < 0.001, "{}", named.near_corner_metres());
        let sun_from =
            |sun_from| ViewContent { actor_light: ActorLightContent { sun_from, ..base.actor_light }, ..base.clone() };
        assert!(sun_from([0.0; 3]).validate().is_err() && sun_from([f32::NAN, 1.0, 0.0]).validate().is_err());
        let actor_sun =
            |sun| ViewContent { actor_light: ActorLightContent { sun, ..base.actor_light }, ..base.clone() };
        assert_eq!(actor_sun(1.1).validate(), Err("actor_light.sun 1.1 is outside 0..=1".to_owned()));
        assert!(actor_sun(-0.1).validate().is_err() && actor_sun(f32::NAN).validate().is_err());
        let sky_above = |sky_above| ViewContent {
            actor_light: ActorLightContent { sky_above, ..base.actor_light },
            ..base.clone()
        };
        assert!(sky_above(2.0).validate().is_err_and(|why| why.starts_with("actor_light.sky_above 2 ")));
        let start = |start| ViewContent { fog: FogContent { start, ..base.fog }, ..base.clone() };
        assert!(start(0.0).validate().is_ok());
        assert!(start(1.0 - f32::EPSILON).validate().is_ok());
        assert!(start(1.0).validate().is_err_and(|why| why.contains("divides by the span")));
        assert!(start(-0.1).validate().is_err() && start(f32::NAN).validate().is_err());
        let to_sky = |to_sky| ViewContent { fog: FogContent { to_sky, ..base.fog }, ..base.clone() };
        assert!(to_sky(1.0).validate().is_ok());
        assert_eq!(to_sky(0.0).validate(), Err("fog.to_sky 0 is a share outside (0, 1]".to_owned()));
        assert!(to_sky(1.5).validate().is_err() && to_sky(f32::NAN).validate().is_err());
        let exponent = |exponent| ViewContent { light: LightCurveContent { exponent, ..base.light }, ..base.clone() };
        assert!(exponent(1.5).validate().is_ok());
        assert_eq!(exponent(0.0).validate(), Err("light.exponent 0 is not a positive number".to_owned()));
        assert!(exponent(f32::NAN).validate().is_err() && exponent(f32::INFINITY).validate().is_err());
        assert!(validate_viewpoint_name("high-street-2").is_ok());
        let named = |name: &str| {
            let mut viewpoints = base.camera.viewpoints.clone();
            viewpoints[0].name = name.to_owned();
            ViewContent { camera: CameraContent { viewpoints, ..base.camera.clone() }, ..base.clone() }.validate()
        };
        assert!(named("High").is_err_and(|why| why.starts_with("viewpoint \"High\" is not a name")));
        assert!(named("").is_err() && named(&"a".repeat(MORK_VIEWPOINT_NAME_BYTES)).is_err());
    }

    /// Only the last viewpoint, which the camera stays on, is measured, over a window long enough for
    /// a p99 and short enough for the harness's guard.
    #[test]
    fn a_measured_window_is_the_last_viewpoints_and_bounded() {
        let base = std::fs::read_to_string(base().join(ViewContent::FILE)).expect("the base view");
        let viewpoints = |viewpoints: serde_json::Value| {
            let mut values: serde_json::Value = serde_json::from_str(&base).expect("the file is JSON");
            values["camera"]["viewpoints"] = viewpoints;
            ViewContent::parse(&values.to_string())
        };
        let viewpoint = |target: [f64; 3]| serde_json::json!({ "name": "v", "eye_m": [0.0, 10.0, 0.0], "target_m": target, "hold_ms": 1 });
        let measured = |measure: serde_json::Value| {
            let mut last = viewpoint([10.0, 0.0, 10.0]);
            last["measure"] = measure;
            viewpoints(serde_json::json!([viewpoint([10.0, 0.0, 0.0]), last]))
        };
        let measure = |warmup_ms: u32, window_ms: u32, least_frames: u32, longest_ms: u32| serde_json::json!({ "warmup_ms": warmup_ms, "window_ms": window_ms, "least_frames": least_frames, "longest_ms": longest_ms });
        assert!(measured(measure(3000, 20_000, 1200, 60_000)).is_ok());
        assert!(measured(measure(3000, 20_000, 99, 60_000)).is_err(), "too few frames for a p99");
        assert!(measured(measure(3000, 70_000, 1200, 60_000)).is_err(), "a window longer than its longest");
        assert!(measured(measure(3000, 20_000, 1200, MAX_MEASURE_MS)).is_err(), "past the harness's guard");
        assert!(measured(measure(0, 20_000, 1200, 118_500)).is_err(), "a hold past the warm-up");
        assert!(measured(measure(3000, 20_000, 1200, 118_500)).is_ok(), "the wait, warm-up and window at the guard");
        assert!(
            measured(measure(3000, 20_000, 1200, 120_000)).is_err(),
            "the wait for the view and the window, each up to longest_ms, past the guard with the warm-up"
        );
        assert!(measured(measure(0, 20_000, 1200, 60_000)).is_err(), "a hold, and its shot, past the warm-up");
        let mut first = viewpoint([10.0, 0.0, 0.0]);
        first["measure"] = measure(3000, 20_000, 1200, 60_000);
        let measured_first = viewpoints(serde_json::json!([first, viewpoint([10.0, 0.0, 10.0])]));
        assert!(measured_first.is_err(), "only the last viewpoint, which the camera stays on, is measured");
    }
}
