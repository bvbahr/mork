use serde::Deserialize;

use super::between;
use crate::identity::IdentityHasher;
use crate::movement::{SKIN, step_seconds};
use crate::world::coords::{CHUNK_EDGE_METRES, VOXEL_METRES};

/// How many chunks each way from its own an actor's step reads: its box and the step it takes are
/// less than a chunk, which `MorkHabitus::validate_against_tick` holds the content to.
pub const STEP_REACH_CHUNKS: i32 = 1;

/// The fastest any actor may move, in metres a second: past it a tick's step could leave the
/// chunks held around the actor.
pub const MAX_SPEED_METRES: f32 = 64.0;

/// The tallest and widest an actor's box may be, in metres: it must stay inside the chunks held
/// around it however it stands.
pub const MAX_BODY_METRES: f32 = 4.0;

/// The farthest above its feet an actor may reach, its eyes' height and its reach together, in
/// metres. Its line of sight reads only voxels it enters within its reach, so each holds a point
/// within this of its feet and lies in the chunks around its own, however it stands in its own,
/// which a tick at which it builds waits for and the sim reads what is there.
#[allow(clippy::cast_precision_loss)] // 1 and 8
pub const MAX_REACH_METRES: f32 = STEP_REACH_CHUNKS as f32 * CHUNK_EDGE_METRES as f32;

/// How near a box's width or height may not come to a whole number of voxels and two skins, in metres. A box that
/// long can have both ends on the edges of voxel layers at once, with no room to set it clear of either before a
/// change of chunk rounds them (`movement::Collider::carried`): a box off that length by `d` has `d / 2` of room
/// at each end. A step leaves an offset within a chunk of the chunk it starts in and a box is at most
/// `MAX_BODY_METRES` long, so every sum that places an end is under 32 m, where an `f32` rounds by at most 2^-20 m.
/// Five such roundings lie between the layers a box is in before the change and the layer an end is found in
/// after it: the two places it may be set to, their midpoint, the change of chunk, the end, and the skin taken off
/// it, the two places counting as one for being halved. Room of five roundings at each end is a length of ten.
const ON_A_SEAM_METRES: f64 = 10.0 / (1 << 20) as f64;
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // 4
const _: () = assert!(2 * CHUNK_EDGE_METRES + (MAX_BODY_METRES as u32) < 32, "the sums stay under 32 m");

/// Fails with the reason when a box `length` metres long, which `name` set to `value` gives it, is too near a whole
/// number of voxels and two skins to be kept out of a wall (`ON_A_SEAM_METRES`); `per_voxel` is the value that
/// lengthens it by one voxel.
fn off_the_seams(name: &str, value: f32, length: f32, per_voxel: f32) -> Result<(), String> {
    let (length, voxel, skins) = (f64::from(length), f64::from(VOXEL_METRES), 2.0 * f64::from(SKIN));
    let voxels = ((length - skins) / voxel).round();
    if (length - (voxels * voxel + skins)).abs() > ON_A_SEAM_METRES {
        return Ok(());
    }
    let instead = voxels * f64::from(per_voxel);
    Err(format!(
        "{name} {value} makes the box whole voxels ({voxels}) and two skins long, which a change of chunk rounds \
         into a wall: {name} {instead} would do"
    ))
}

/// An actor kind's habitus: its size, its eyes, its reach and how it moves, in metres and seconds.
/// The client hands the core its player's (`MorkSettings::habitus` into `MorkConfig::habitus`), which
/// steps the player as the server does and aims with the reach the server judges by, so the habitus
/// is part of the content both peers share: a client whose values differed would predict a world
/// the server does not make. Every value is tuning, which the full content digest covers.
#[repr(C)]
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MorkHabitus {
    /// Top speed on foot, in metres a second.
    pub walk_speed: f32,
    /// How fast the speed on the ground approaches the wanted one, in metres a second each second.
    pub ground_acceleration: f32,
    /// The same in the air, which is what a player steers a jump with.
    pub air_acceleration: f32,
    /// Metres a second each second, downward.
    pub gravity: f32,
    /// The upward speed a jump starts at, in metres a second.
    pub jump_speed: f32,
    /// The fastest an actor falls, in metres a second.
    pub terminal_speed: f32,
    /// The highest ledge an actor on the ground walks up without jumping, in metres.
    pub step_height: f32,
    /// Half the width of an actor's box, in metres.
    pub radius: f32,
    /// The height of an actor's box, in metres.
    pub height: f32,
    /// How high above its feet an actor's eyes are, in metres: the player's camera looks out from
    /// there, and the reach is measured from there, on the server as on the client.
    pub eye_height: f32,
    /// How far from its eyes an actor breaks and places blocks, in metres. Shared, because the
    /// client aims with the reach the server judges by.
    pub reach: f32,
    /// How an actor of the kind flies, if it may (`MorkMovementMode::Fly`): a part content adds to a
    /// kind it lets fly, and leaves out, or writes `null`, for one it does not, so that a kind flies
    /// only by content's saying so. Whether a player of the kind does is the server's grant.
    pub flight: MorkFlight,
    /// How an actor of the kind flies through blocks, if it may (`MorkMovementMode::FlyThrough`),
    /// under the same rule as `flight`: a part of its own, so that a kind that flies does not pass
    /// through blocks unless content says so.
    pub fly_through: MorkFlight,
    /// How an actor of the kind climbs ladders, if it may (`MorkMovementMode::Climb`): a part of its own, so that a
    /// kind climbs only by content's saying so, whatever its input asks.
    pub climbing: MorkClimbing,
    /// The body an actor of the kind has lying on the ground (`MorkMovementMode::Prone`): a part apart from `prone`,
    /// as one that never lies down by choice can still be laid there.
    pub lying: MorkLying,
    /// How an actor of the kind lies down by choice, crawls and gets up, if it may; needs `lying`.
    pub prone: MorkProne,
}

/// A kind's body lying, in metres: plain data, as the habitus crosses the C API, so a kind without it has `able` 0
/// and every value 0.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(from = "Option<LyingContent>")]
pub struct MorkLying {
    /// 1 when the kind can lie, else 0: no `bool` crosses the C API.
    pub able: u8,
    /// How high above its feet the eyes of one lying are.
    pub eye_height: f32,
}

/// A habitus's `lying` part as content writes it.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct LyingContent {
    eye_height: f32,
}

impl From<Option<LyingContent>> for MorkLying {
    fn from(lying: Option<LyingContent>) -> Self {
        lying.map_or_else(Self::default, |LyingContent { eye_height }| Self { able: 1, eye_height })
    }
}

/// The eyes of one lying are above this, so that they are never in the ground's voxel.
const LEAST_LYING_EYE_METRES: f32 = VOXEL_METRES / 2.0;

impl MorkLying {
    /// Fails with the reason when a value is outside what the code can run, `standing` being the standing eye height.
    fn validate(self, standing: f32) -> Result<(), String> {
        match self.able {
            0 if self == Self::default() => Ok(()),
            0 => Err("lying of a kind that may not lie has values".to_string()),
            1 => {
                if self.eye_height <= LEAST_LYING_EYE_METRES {
                    return Err(format!("lying.eye_height {} is not over {LEAST_LYING_EYE_METRES} m", self.eye_height));
                }
                between("lying.eye_height", self.eye_height, LEAST_LYING_EYE_METRES, standing)
            }
            able => Err(format!("lying.able {able} is neither 0 nor 1")),
        }
    }

    /// Feeds every value, each a tunable, into an identity; destructured without `..`.
    fn feed_tunable(self, into: &mut IdentityHasher) {
        let Self { able, eye_height } = self;
        into.u32(u32::from(able));
        into.f32(eye_height);
    }
}

/// The most ticks left of a change of stance that are ever told: the wire has seven bits for them.
pub const MAX_CHANGE_TICKS_LEFT: u32 = 127;

/// The most ticks a change of stance may take: one more than is told, as the step counts a tick off a change in the
/// tick that begins it, and turning one back takes no longer than the whole change.
pub const MAX_CHANGE_TICKS: u32 = MAX_CHANGE_TICKS_LEFT + 1;

/// How a kind lies down, crawls and gets up, in metres and seconds: plain data, as the habitus crosses the C API, so a
/// kind that may not has `able` 0 and every value 0.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(from = "Option<ProneContent>")]
pub struct MorkProne {
    /// 1 when the kind may lie down by choice, else 0: no `bool` crosses the C API.
    pub able: u8,
    /// Top speed crawling, lying down or getting up.
    pub speed: f32,
    /// How fast the speed approaches the wanted one, in metres a second each second.
    pub acceleration: f32,
    /// How long lying down takes.
    pub down_s: f32,
    /// How long getting up takes.
    pub up_s: f32,
}

/// A habitus's `prone` part as content writes it.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct ProneContent {
    speed: f32,
    acceleration: f32,
    down_s: f32,
    up_s: f32,
}

impl From<Option<ProneContent>> for MorkProne {
    fn from(prone: Option<ProneContent>) -> Self {
        prone.map_or_else(Self::default, |ProneContent { speed, acceleration, down_s, up_s }| Self {
            able: 1,
            speed,
            acceleration,
            down_s,
            up_s,
        })
    }
}

impl MorkProne {
    /// Fails with the reason when a value is outside what the code can run, `walk_speed` being the kind's.
    fn validate(&self, walk_speed: f32) -> Result<(), String> {
        match self.able {
            0 if *self == Self::default() => Ok(()),
            0 => Err("prone of a kind that may not lie down has values".to_string()),
            1 => {
                between("prone.speed", self.speed, LEAST_RATE, walk_speed)?;
                between("prone.acceleration", self.acceleration, LEAST_RATE, MAX_ACCELERATION_METRES)?;
                between("prone.down_s", self.down_s, LEAST_RATE, f32::MAX)?;
                between("prone.up_s", self.up_s, LEAST_RATE, f32::MAX)
            }
            able => Err(format!("prone.able {able} is neither 0 nor 1")),
        }
    }

    /// Fails with the reason when a change takes under one tick at `tick_hz`, or over `MAX_CHANGE_TICKS`.
    fn validate_against_tick(&self, tick_hz: u32) -> Result<(), String> {
        if self.able == 0 {
            return Ok(());
        }
        #[allow(clippy::cast_precision_loss)] // a rate of at most MAX_TICK_HZ
        let rate = tick_hz as f32;
        for (name, seconds) in [("prone.down_s", self.down_s), ("prone.up_s", self.up_s)] {
            let ticks = seconds * rate;
            #[allow(clippy::cast_precision_loss)] // 128
            let most = MAX_CHANGE_TICKS as f32;
            if !(ticks >= 1.0 && ticks.round() <= most) {
                return Err(format!("{name} {seconds} is not from 1 to {MAX_CHANGE_TICKS} ticks at {tick_hz} Hz"));
            }
        }
        Ok(())
    }

    /// Feeds every value, each a tunable, into an identity; destructured without `..`.
    fn feed_tunable(&self, into: &mut IdentityHasher) {
        let Self { able, speed, acceleration, down_s, up_s } = self;
        into.u32(u32::from(*able));
        for value in [speed, acceleration, down_s, up_s] {
            into.f32(*value);
        }
    }
}

/// A kind's flight, in metres and seconds: plain data, as the habitus crosses the C API, so a kind
/// that may not fly has `able` 0 and every speed 0. Flying through blocks has the same shape.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(from = "Option<FlightContent>")]
pub struct MorkFlight {
    /// 1 when the kind may fly, else 0: no `bool` crosses the C API.
    pub able: u8,
    /// Top speed across, in metres a second.
    pub speed: f32,
    /// Top speed up and down, in metres a second.
    pub climb_speed: f32,
    /// How fast a flier's speed approaches the wanted one on every axis, in metres a second each
    /// second: with no gravity and no ground, it is also how fast it stops.
    pub acceleration: f32,
}

/// A habitus's `flight` or `fly_through` part as content writes it.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct FlightContent {
    speed: f32,
    climb_speed: f32,
    acceleration: f32,
}

impl From<Option<FlightContent>> for MorkFlight {
    fn from(flight: Option<FlightContent>) -> Self {
        flight.map_or_else(Self::default, |FlightContent { speed, climb_speed, acceleration }| Self {
            able: 1,
            speed,
            climb_speed,
            acceleration,
        })
    }
}

impl MorkFlight {
    /// Fails with the reason when a value is outside what the code can run. Content makes only a
    /// flight with no speeds or an able one (`From<Option<FlightContent>>`), so the arms for speeds
    /// on a kind that may not fly and for an `able` past 1 guard only values built in Rust.
    fn validate(&self, part: &str) -> Result<(), String> {
        match self.able {
            0 if *self == Self::default() => Ok(()),
            0 => Err(format!("{part} of a kind that may not use it has speeds")),
            1 => {
                between(&format!("{part}.speed"), self.speed, LEAST_RATE, MAX_SPEED_METRES)?;
                between(&format!("{part}.climb_speed"), self.climb_speed, LEAST_RATE, MAX_SPEED_METRES)?;
                between(&format!("{part}.acceleration"), self.acceleration, LEAST_RATE, MAX_ACCELERATION_METRES)
            }
            able => Err(format!("{part}.able {able} is neither 0 nor 1")),
        }
    }

    /// Feeds every value, each a tunable, into an identity; destructured without `..`, as
    /// `MorkHabitus::feed_tunable` is.
    fn feed_tunable(&self, into: &mut IdentityHasher) {
        let Self { able, speed, climb_speed, acceleration } = self;
        into.u32(u32::from(*able));
        for value in [speed, climb_speed, acceleration] {
            into.f32(*value);
        }
    }

    /// The faster of the part's speeds across and up and down.
    fn fastest(&self) -> f32 {
        self.speed.max(self.climb_speed)
    }
}

/// A kind's climbing, in metres and seconds: plain data, as the habitus crosses the C API, so a kind that may not
/// climb has `able` 0 and every value 0.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(from = "Option<ClimbingContent>")]
pub struct MorkClimbing {
    /// 1 when the kind may climb, else 0: no `bool` crosses the C API.
    pub able: u8,
    /// How fast a climber is pulled onto the ladder, in metres a second.
    pub speed: f32,
    /// Top speed up and down the ladder, in metres a second.
    pub climb_speed: f32,
    /// How fast a climber's speed approaches the wanted one on every axis, in metres a second each second.
    pub acceleration: f32,
    /// How far from its box a ladder can be taken, in metres.
    pub reach: f32,
}

/// A habitus's `climbing` part as content writes it.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct ClimbingContent {
    speed: f32,
    climb_speed: f32,
    acceleration: f32,
    reach: f32,
}

impl From<Option<ClimbingContent>> for MorkClimbing {
    fn from(climbing: Option<ClimbingContent>) -> Self {
        climbing.map_or_else(Self::default, |ClimbingContent { speed, climb_speed, acceleration, reach }| Self {
            able: 1,
            speed,
            climb_speed,
            acceleration,
            reach,
        })
    }
}

/// The farthest from its box a climber may take a ladder, in metres: the ladder voxels it reads in a tick stay a
/// few.
const MAX_CLIMB_REACH_METRES: f32 = 1.0;

impl MorkClimbing {
    /// Fails with the reason when a value is outside what the code can run, as `MorkFlight::validate` does.
    fn validate(&self) -> Result<(), String> {
        match self.able {
            0 if *self == Self::default() => Ok(()),
            0 => Err("climbing of a kind that may not climb has values".to_string()),
            1 => {
                between("climbing.speed", self.speed, LEAST_RATE, MAX_SPEED_METRES)?;
                between("climbing.climb_speed", self.climb_speed, LEAST_RATE, MAX_SPEED_METRES)?;
                between("climbing.acceleration", self.acceleration, LEAST_RATE, MAX_ACCELERATION_METRES)?;
                between("climbing.reach", self.reach, 0.0, MAX_CLIMB_REACH_METRES)
            }
            able => Err(format!("climbing.able {able} is neither 0 nor 1")),
        }
    }

    /// Feeds every value, each a tunable, into an identity; destructured without `..`.
    fn feed_tunable(&self, into: &mut IdentityHasher) {
        let Self { able, speed, climb_speed, acceleration, reach } = self;
        into.u32(u32::from(*able));
        for value in [speed, climb_speed, acceleration, reach] {
            into.f32(*value);
        }
    }

    /// The faster of the part's speeds, the pull and the climb.
    fn fastest(&self) -> f32 {
        self.speed.max(self.climb_speed)
    }
}

/// The least a speed, an acceleration or a gravity may be: a habitus that cannot move is no content.
const LEAST_RATE: f32 = f32::MIN_POSITIVE;
/// The most an acceleration or a gravity may be, in metres a second each second: past it a habitus
/// reaches the most speed any may have in under a tenth of a second, which no player tells from
/// at once.
const MAX_ACCELERATION_METRES: f32 = 1000.0;
/// The least an actor's box may be across, and so what its radius is held to, in metres.
const LEAST_RADIUS_METRES: f32 = 0.05;
/// The least height an actor's box may have, in metres.
const LEAST_HEIGHT_METRES: f32 = 0.1;

impl MorkHabitus {
    /// Fails with the reason when the actors cannot be held to the chunks around them at `tick_hz`:
    /// what an actor moves in a tick, and its box, must fit the chunk it is in and the one beside it,
    /// gravity must change a jump's speed in a tick, or the jump never falls back, and a fall's first tick
    /// must move an actor anywhere in its chunk, or an actor in the air may never come down.
    pub fn validate_against_tick(&self, tick_hz: u32) -> Result<(), String> {
        let fastest = self
            .walk_speed
            .max(self.terminal_speed)
            .max(self.jump_speed)
            .max(self.fastest_flight())
            .max(self.fastest_climb());
        #[allow(clippy::cast_precision_loss)] // a rate of at most MAX_TICK_HZ
        let step = fastest / tick_hz as f32;
        let reach = step + self.radius.max(self.height) + self.step_height;
        #[allow(clippy::cast_precision_loss)] // 8
        let held = CHUNK_EDGE_METRES as f32;
        if reach > held {
            return Err(format!("an actor reaches {reach} m in a tick, past the {held} m of chunk held around it"));
        }
        // `movement::jump_clears_step` finds a jump's apex by the speed falling a tick at a time.
        if self.jump_speed > 0.0 && self.jump_speed - self.gravity * step_seconds(tick_hz) >= self.jump_speed {
            return Err(format!(
                "gravity {} is lost against jump_speed {} in a tick at {tick_hz} Hz: a jump that never falls back",
                self.gravity, self.jump_speed
            ));
        }
        // A fall moves least in its first tick. Offsets are told apart most coarsely toward a chunk's far side,
        // where an f32 is this far from the next, and where one that leaves its chunk downward is rounded as it
        // is carried into the chunk below. A move of half that is a tie, which rounds to even and so leaves half
        // of those offsets where they were.
        let dt = step_seconds(tick_hz);
        let apart = held - held.next_down();
        if (self.gravity * dt).min(self.terminal_speed) * dt <= apart / 2.0 {
            return Err(format!(
                "a fall under gravity {} and terminal_speed {} is too slow to move at {tick_hz} Hz",
                self.gravity, self.terminal_speed
            ));
        }
        self.prone.validate_against_tick(tick_hz)
    }

    /// Fails with the reason when a value is outside what the code can run.
    pub fn validate(&self) -> Result<(), String> {
        between("walk_speed", self.walk_speed, LEAST_RATE, MAX_SPEED_METRES)?;
        between("ground_acceleration", self.ground_acceleration, LEAST_RATE, MAX_ACCELERATION_METRES)?;
        between("air_acceleration", self.air_acceleration, 0.0, MAX_ACCELERATION_METRES)?;
        between("gravity", self.gravity, LEAST_RATE, MAX_ACCELERATION_METRES)?;
        between("jump_speed", self.jump_speed, 0.0, MAX_SPEED_METRES)?;
        between("terminal_speed", self.terminal_speed, LEAST_RATE, MAX_SPEED_METRES)?;
        between("radius", self.radius, LEAST_RADIUS_METRES, MAX_BODY_METRES / 2.0)?;
        between("height", self.height, LEAST_HEIGHT_METRES, MAX_BODY_METRES)?;
        off_the_seams("radius", self.radius, 2.0 * self.radius, VOXEL_METRES / 2.0)?;
        off_the_seams("height", self.height, self.height, VOXEL_METRES)?;
        between("eye_height", self.eye_height, 0.0, self.height)?;
        between("reach", self.reach, VOXEL_METRES, MAX_REACH_METRES - self.eye_height)?;
        between("step_height", self.step_height, 0.0, self.height / 2.0)?;
        self.flight.validate("flight")?;
        self.fly_through.validate("fly_through")?;
        self.climbing.validate()?;
        self.lying.validate(self.eye_height)?;
        self.prone.validate(self.walk_speed)?;
        if self.prone.able != 0 && self.lying.able == 0 {
            return Err("prone of a kind with no lying body".to_string());
        }
        Ok(())
    }

    /// The fastest the kind moves in any of its movement modes, in metres a second: walking, or flying
    /// across or up and down, through blocks or not. A fall or a jump is the world's doing and no mode's,
    /// so it is not counted.
    pub fn highest_speed(&self) -> f32 {
        self.walk_speed.max(self.fastest_flight()).max(self.fastest_climb())
    }

    /// The fastest the kind flies, through blocks or not; 0 for a kind that does neither.
    fn fastest_flight(&self) -> f32 {
        [self.flight(), self.fly_through()].into_iter().flatten().map(MorkFlight::fastest).fold(0.0, f32::max)
    }

    /// The fastest the kind climbs; 0 for a kind that does not.
    fn fastest_climb(&self) -> f32 {
        self.climbing().map_or(0.0, MorkClimbing::fastest)
    }

    /// How the kind climbs; `None` for a kind that may not.
    pub fn climbing(&self) -> Option<&MorkClimbing> {
        (self.climbing.able != 0).then_some(&self.climbing)
    }

    /// The kind's body lying; `None` for a kind that cannot lie.
    pub fn lying(&self) -> Option<&MorkLying> {
        (self.lying.able != 0).then_some(&self.lying)
    }

    /// How the kind lies down by choice; `None` for a kind that may not.
    pub fn prone(&self) -> Option<&MorkProne> {
        (self.prone.able != 0).then_some(&self.prone)
    }

    /// How the kind flies; `None` for a kind that may not.
    pub fn flight(&self) -> Option<&MorkFlight> {
        (self.flight.able != 0).then_some(&self.flight)
    }

    /// How the kind flies through blocks; `None` for a kind that may not.
    pub fn fly_through(&self) -> Option<&MorkFlight> {
        (self.fly_through.able != 0).then_some(&self.fly_through)
    }

    /// Feeds every value, each a tunable, into the identities of the actors content that holds the
    /// habitus. Destructured without `..`, as `identity::Identified` asks, so that a field added does
    /// not compile until it is fed.
    pub fn feed_tunable(&self, into: &mut IdentityHasher) {
        let Self {
            walk_speed,
            ground_acceleration,
            air_acceleration,
            gravity,
            jump_speed,
            terminal_speed,
            step_height,
            radius,
            height,
            eye_height,
            reach,
            flight,
            fly_through,
            climbing,
            lying,
            prone,
        } = self;
        for value in [
            walk_speed,
            ground_acceleration,
            air_acceleration,
            gravity,
            jump_speed,
            terminal_speed,
            step_height,
            radius,
            height,
            eye_height,
            reach,
        ] {
            into.f32(*value);
        }
        flight.feed_tunable(into);
        fly_through.feed_tunable(into);
        climbing.feed_tunable(into);
        lying.feed_tunable(into);
        prone.feed_tunable(into);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::tests_support::test_habitus;

    fn walker(walk_speed: f32) -> MorkHabitus {
        MorkHabitus {
            walk_speed,
            terminal_speed: 50.0,
            jump_speed: 8.0,
            flight: MorkFlight::default(),
            fly_through: MorkFlight::default(),
            climbing: MorkClimbing::default(),
            ..test_habitus()
        }
    }

    #[test]
    fn a_box_of_whole_voxels_and_two_skins_is_refused() {
        let sized =
            |radius, height| MorkHabitus { radius, height, eye_height: 0.0, step_height: 0.0, ..test_habitus() };
        assert_eq!(
            sized(0.251, 1.8).validate(),
            Err("radius 0.251 makes the box whole voxels (1) and two skins long, which a change of chunk rounds \
                 into a wall: radius 0.25 would do"
                .to_owned())
        );
        assert!(sized(0.3, 2.002).validate().is_err_and(|why| why.starts_with("height 2.002 makes the box")));
        // Every whole number of voxels a box may be, as near as the band's edge on either side.
        for voxels in 1..=8_u8 {
            let seam = f32::from(voxels) * VOXEL_METRES + 2.0 * SKIN;
            #[allow(clippy::cast_possible_truncation)] // a few micrometres
            let band = ON_A_SEAM_METRES as f32;
            for (off, loads) in [(-1.2, true), (-0.8, false), (0.0, false), (0.8, false), (1.2, true)] {
                let length = seam + off * band;
                let tall = sized(0.3, length).validate();
                assert_eq!(tall.is_ok(), loads && length <= MAX_BODY_METRES, "height {length}: {tall:?}");
                let wide = sized(length / 2.0, 1.8).validate();
                assert_eq!(wide.is_ok(), loads && length <= MAX_BODY_METRES, "radius {}: {wide:?}", length / 2.0);
            }
        }
    }

    fn flier(speed: f32, climb_speed: f32) -> MorkFlight {
        MorkFlight { able: 1, speed, climb_speed, acceleration: 5.0 }
    }

    #[test]
    fn the_highest_speed_is_the_fastest_of_the_modes_the_kind_moves_in() {
        assert_eq!(walker(4.0).highest_speed().to_bits(), 4.0_f32.to_bits(), "a fall and a jump are no mode");
        let across = MorkHabitus { flight: flier(10.0, 3.0), ..walker(4.0) };
        assert_eq!(across.highest_speed().to_bits(), 10.0_f32.to_bits(), "a flier's across");
        let climbing = MorkHabitus { flight: flier(6.0, 9.0), ..walker(4.0) };
        assert_eq!(climbing.highest_speed().to_bits(), 9.0_f32.to_bits(), "or its climb");
        let slow = MorkHabitus { flight: flier(2.0, 1.0), ..walker(4.0) };
        assert_eq!(slow.highest_speed().to_bits(), 4.0_f32.to_bits(), "or its walk, where that is faster");
        let phasing = MorkHabitus { fly_through: flier(14.0, 3.0), ..across };
        assert_eq!(phasing.highest_speed().to_bits(), 14.0_f32.to_bits(), "or its flight through blocks");
        let climbing_through = MorkHabitus { fly_through: flier(2.0, 16.0), ..across };
        assert_eq!(climbing_through.highest_speed().to_bits(), 16.0_f32.to_bits(), "across or up and down");
        let only = MorkHabitus { fly_through: flier(9.0, 3.0), ..walker(4.0) };
        assert_eq!(only.highest_speed().to_bits(), 9.0_f32.to_bits(), "of a kind that does not fly");
    }

    #[test]
    fn a_fly_through_part_past_the_held_reach_is_refused() {
        let through = |speed| MorkHabitus { fly_through: flier(speed, 3.0), ..walker(4.0) };
        assert!(through(30.0).validate_against_tick(30).is_ok());
        assert!(through(30.0).validate_against_tick(2).is_err(), "a tick of half a second carries it past the chunks");
        let swift = through(MAX_SPEED_METRES);
        assert!(swift.validate().is_ok());
        assert!(swift.validate_against_tick(10).is_err_and(|why| why.contains("past the")), "and so does a fast part");
        let climbing = MorkHabitus { fly_through: flier(3.0, MAX_SPEED_METRES), ..walker(4.0) };
        assert!(climbing.validate_against_tick(10).is_err(), "across or up and down");
    }

    #[test]
    fn a_fly_through_part_is_held_to_the_values_the_code_can_run_and_named_in_its_refusals() {
        let through = |fly_through| MorkHabitus { fly_through, ..walker(4.0) };
        assert!(through(MorkFlight::default()).validate().is_ok(), "a kind may not fly through blocks");
        assert!(through(flier(8.0, 4.0)).validate().is_ok());
        assert!(through(flier(0.0, 4.0)).validate().is_err_and(|why| why.starts_with("fly_through.speed")));
        assert!(through(flier(8.0, 65.0)).validate().is_err_and(|why| why.starts_with("fly_through.climb_speed")));
        assert!(through(MorkFlight { able: 0, ..flier(8.0, 4.0) }).validate().is_err(), "no speeds without the part");
        assert!(through(MorkFlight { able: 2, ..flier(8.0, 4.0) }).validate().is_err(), "a flag is 0 or 1");
    }

    fn climber(speed: f32, climb_speed: f32) -> MorkClimbing {
        MorkClimbing { able: 1, speed, climb_speed, acceleration: 20.0, reach: 0.5 }
    }

    #[test]
    fn a_climbing_part_counts_toward_the_highest_speed_only_when_the_kind_has_it() {
        let climbing = MorkHabitus { climbing: climber(1.5, 9.0), ..walker(4.0) };
        assert_eq!(climbing.highest_speed().to_bits(), 9.0_f32.to_bits(), "a fast climb");
        let pulled = MorkHabitus { climbing: climber(12.0, 2.0), ..walker(4.0) };
        assert_eq!(pulled.highest_speed().to_bits(), 12.0_f32.to_bits(), "or the pull onto the hold line");
        let slow = MorkHabitus { climbing: climber(1.5, 2.0), ..walker(4.0) };
        assert_eq!(slow.highest_speed().to_bits(), 4.0_f32.to_bits(), "a walk is faster than a climb");
        assert!(climbing.validate_against_tick(2).is_err(), "and a part is held to the chunks as the others are");
    }

    #[test]
    fn a_climbing_part_is_held_to_the_values_the_code_can_run_and_named_in_its_refusals() {
        let with = |climbing| MorkHabitus { climbing, ..walker(4.0) };
        assert!(with(MorkClimbing::default()).validate().is_ok(), "a kind may not climb");
        assert!(with(climber(1.5, 2.0)).validate().is_ok());
        assert!(with(climber(0.0, 2.0)).validate().is_err_and(|why| why.starts_with("climbing.speed")));
        assert!(with(climber(1.5, 65.0)).validate().is_err_and(|why| why.starts_with("climbing.climb_speed")));
        let weak = MorkClimbing { acceleration: 0.0, ..climber(1.5, 2.0) };
        assert!(with(weak).validate().is_err_and(|why| why.starts_with("climbing.acceleration")));
        let far = MorkClimbing { reach: MAX_CLIMB_REACH_METRES + 0.1, ..climber(1.5, 2.0) };
        assert!(with(far).validate().is_err_and(|why| why.starts_with("climbing.reach")));
        assert!(with(MorkClimbing { able: 0, ..climber(1.5, 2.0) }).validate().is_err(), "no values without the part");
        assert!(with(MorkClimbing { able: 2, ..climber(1.5, 2.0) }).validate().is_err(), "a flag is 0 or 1");
    }

    fn lies(lying: MorkLying, prone: MorkProne) -> MorkHabitus {
        MorkHabitus { lying, prone, ..walker(4.0) }
    }

    fn body(eye_height: f32) -> MorkLying {
        MorkLying { able: 1, eye_height }
    }

    fn crawls() -> MorkProne {
        MorkProne { able: 1, speed: 0.8, acceleration: 10.0, down_s: 0.5, up_s: 1.0 }
    }

    #[test]
    fn a_lying_or_prone_part_is_held_to_the_designs_values_and_named_in_its_refusals() {
        assert!(lies(MorkLying::default(), MorkProne::default()).validate().is_ok(), "a kind may not lie");
        assert!(lies(body(0.29), MorkProne::default()).validate().is_ok(), "and may lie without choosing to");
        let player = lies(body(0.29), crawls());
        assert!(player.validate().is_ok());
        for rate in [30, 128] {
            assert!(player.validate_against_tick(rate).is_ok(), "{rate}");
        }
        let refused = player.validate_against_tick(129);
        assert!(refused.is_err_and(|why| why.starts_with("prone.up_s")), "1 s is 129 of its ticks");
        let eye = |height| lies(body(height), crawls()).validate().is_err_and(|why| why.starts_with("lying.eye_h"));
        assert!(eye(0.25), "0.25 m is in the ground's voxel");
        assert!(!eye(0.2501), "over it is not");
        assert!(eye(walker(4.0).eye_height + 0.01), "over the standing eye");
        assert!(eye(f32::NAN));
        let with = |prone| lies(body(0.29), prone).validate();
        assert!(with(MorkProne { speed: 0.0, ..crawls() }).is_err_and(|why| why.starts_with("prone.speed")));
        assert!(with(MorkProne { speed: 4.01, ..crawls() }).is_err_and(|why| why.starts_with("prone.speed")));
        let still = MorkProne { acceleration: 0.0, ..crawls() };
        assert!(with(still).is_err_and(|why| why.starts_with("prone.acceleration")));
        assert!(with(MorkProne { down_s: 0.0, ..crawls() }).is_err_and(|why| why.starts_with("prone.down_s")));
        assert!(with(MorkProne { up_s: f32::NAN, ..crawls() }).is_err_and(|why| why.starts_with("prone.up_s")));
        assert!(
            lies(MorkLying::default(), crawls()).validate().is_err_and(|why| why.contains("no lying body")),
            "prone needs lying"
        );
        assert!(lies(MorkLying { able: 0, ..body(0.29) }, MorkProne::default()).validate().is_err());
        assert!(with(MorkProne { able: 0, ..crawls() }).is_err());
        assert!(with(MorkProne { able: 2, ..crawls() }).is_err());
    }

    #[test]
    fn a_change_of_stance_takes_from_1_to_128_of_the_servers_ticks() {
        for rate in [30_u16, 128] {
            let tick = 1.0 / f32::from(rate);
            let refused = |down_s, up_s| {
                let kind = lies(body(0.29), MorkProne { down_s, up_s, ..crawls() });
                kind.validate().expect("the values themselves are sound");
                kind.validate_against_tick(u32::from(rate)).err()
            };
            for (name, seconds, fine) in [
                ("under one tick", 0.9 * tick, false),
                ("one tick", tick, true),
                ("128", 128.0 * tick, true),
                ("129", 129.0 * tick, false),
            ] {
                let down = refused(seconds, 0.5);
                let up = refused(0.5, seconds);
                assert_eq!(down.is_none(), fine, "down_s {name} at {rate}: {down:?}");
                assert_eq!(up.is_none(), fine, "up_s {name} at {rate}: {up:?}");
                assert!(down.is_none_or(|why| why.starts_with("prone.down_s")));
                assert!(up.is_none_or(|why| why.starts_with("prone.up_s")));
            }
        }
    }
}
