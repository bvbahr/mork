use serde::Deserialize;

use super::{Content, PeerShared};
use crate::identity::{Identified, IdentityHasher};
use crate::world::coords::{CHUNK_EDGE_METRES, VOXEL_METRES};

/// How many chunks each way from its own an actor's step reads: its box and the step it takes are
/// less than a chunk, which `MovementContent::check_for_tick` holds the content to.
pub const STEP_REACH_CHUNKS: i32 = 1;

/// The fastest any actor may move, in metres a second: past it a tick's step could leave the
/// chunks held around the actor.
pub const MAX_SPEED_METRES: f32 = 64.0;

/// The tallest and widest an actor's box may be, in metres: it must stay inside the chunks held
/// around it however it stands.
pub const MAX_BODY_METRES: f32 = 4.0;

/// The farthest above its feet an actor may reach, its eyes' height and its reach together, in
/// metres. Its line of sight reads only voxels it enters within its reach, so each holds a point
/// within this of its feet and lies in the chunks a step holds around its own, however it stands in
/// its own, which is where the sim reads what is there.
#[allow(clippy::cast_precision_loss)] // 1 and 8
pub const MAX_REACH_METRES: f32 = STEP_REACH_CHUNKS as f32 * CHUNK_EDGE_METRES as f32;

/// `movement.json`: how an actor walks. `PeerShared`, because the client steps its own player with
/// the same function the server does, to predict it, and a client whose values differed would
/// predict a world the server does not make. Every value is tunable and none is structural.
/// Plain data, so that the client hands the core the values its settings were loaded with.
#[repr(C)]
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MovementContent {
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
    /// How high above its feet the player's eyes are, in metres: a view looks out from there.
    /// Shared with the server like the rest of the body, though only the client draws from it: the
    /// eyes are body geometry, the dig reach of 6c measures from them on the server, and the
    /// prediction of slice 8 needs one body on both sides.
    pub eye_height: f32,
    /// How far from its eyes an actor breaks and places blocks, in metres. Shared, because the
    /// client aims with the reach the server judges by.
    pub reach: f32,
}

/// The least a speed, an acceleration or a gravity may be: a body that cannot move is no content.
const LEAST_RATE: f32 = f32::MIN_POSITIVE;
/// The most an acceleration or a gravity may be, in metres a second each second: past it a body
/// is at its speed within a tick.
const MAX_ACCELERATION_METRES: f32 = 1000.0;
/// The least an actor's box may be across, and so what its radius is held to, in metres.
const LEAST_RADIUS_METRES: f32 = 0.05;
/// The least height an actor's box may have, in metres.
const LEAST_HEIGHT_METRES: f32 = 0.1;

fn ranged(name: &str, value: f32, least: f32, most: f32) -> Result<(), String> {
    if (least..=most).contains(&value) { Ok(()) } else { Err(format!("{name} {value} is outside {least}..={most}")) }
}

impl MovementContent {
    /// Whether the actors can be held to the chunks around them at `tick_hz`: what an actor moves
    /// in a tick, and its box, must fit the chunk it is in and the one beside it.
    pub fn check_for_tick(&self, tick_hz: u32) -> Result<(), String> {
        let fastest = self.walk_speed.max(self.terminal_speed).max(self.jump_speed);
        #[allow(clippy::cast_precision_loss)] // a rate of at most MAX_TICK_HZ
        let step = fastest / tick_hz as f32;
        let reach = step + self.radius.max(self.height) + self.step_height;
        #[allow(clippy::cast_precision_loss)] // 8
        let held = CHUNK_EDGE_METRES as f32;
        if reach > held {
            return Err(format!("an actor reaches {reach} m in a tick, past the {held} m of chunk held around it"));
        }
        Ok(())
    }
}

impl Content for MovementContent {
    const FILE: &'static str = "movement.json";
    type Scope = PeerShared;

    fn validate(&self) -> Result<(), String> {
        ranged("walk_speed", self.walk_speed, LEAST_RATE, MAX_SPEED_METRES)?;
        ranged("ground_acceleration", self.ground_acceleration, LEAST_RATE, MAX_ACCELERATION_METRES)?;
        ranged("air_acceleration", self.air_acceleration, 0.0, MAX_ACCELERATION_METRES)?;
        ranged("gravity", self.gravity, LEAST_RATE, MAX_ACCELERATION_METRES)?;
        ranged("jump_speed", self.jump_speed, 0.0, MAX_SPEED_METRES)?;
        ranged("terminal_speed", self.terminal_speed, LEAST_RATE, MAX_SPEED_METRES)?;
        ranged("radius", self.radius, LEAST_RADIUS_METRES, MAX_BODY_METRES / 2.0)?;
        ranged("height", self.height, LEAST_HEIGHT_METRES, MAX_BODY_METRES)?;
        ranged("eye_height", self.eye_height, 0.0, self.height)?;
        ranged("reach", self.reach, VOXEL_METRES, MAX_REACH_METRES - self.eye_height)?;
        ranged("step_height", self.step_height, 0.0, self.height / 2.0)
    }
}

impl Identified for MovementContent {
    fn feed_structural(&self, _into: &mut IdentityHasher) {
        let Self {
            walk_speed: _,
            ground_acceleration: _,
            air_acceleration: _,
            gravity: _,
            jump_speed: _,
            terminal_speed: _,
            step_height: _,
            radius: _,
            height: _,
            eye_height: _,
            reach: _,
        } = self;
    }

    fn feed_tunable(&self, into: &mut IdentityHasher) {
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
    }
}
