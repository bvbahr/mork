//! How far a body's step on facets reads, and what a kind has to be to walk on them. A body may only be stepped where
//! all it can read is held, so what it can read is bounded before it moves: the step holds a body's speed to what is
//! bounded here, gathers its cells within the bound, and reads nothing past it.

use super::{Aabb, BodyBox, CELL, Limit, METRE, MOST_CELLS, R_PLANT_MAX, VOXEL};
use crate::actors::position::MorkPosition;
use crate::content::{MorkHabitus, STEP_REACH_CHUNKS};
use crate::movement::{
    MAX_JUMP_NEIGHBOURHOOD_M, fastest_across, fastest_down, fastest_up, jump_apex_y, rows_read, step_seconds,
};
use crate::world::ChunkPos;
use crate::world::coords::{CHUNK_EDGE_METRES, EDGE, VOXEL_METRES};

/// The most a body rises, or follows the ground down, in one part of a leg.
pub(super) const PART: i32 = METRE / 16;
/// How far a body is let down to see whether steep ground under it lets it go.
pub(super) const PROBE: i32 = METRE / 64;
/// Room past every bound for what is not counted by speed: the probe under the body, and the unit or two that a
/// lift and a slide are rounded by.
const MARGIN: i32 = METRE / 8;
/// The parts of a tick, two legs walked twice where a wall turns them, can each end in one that is shorter than what
/// it drops. One part's drop of the four is counted with the slope's.
const SHORT_PARTS: i32 = 3;

/// The least speed, in metres a second, that moves a body at every heading at `tick_hz`: the larger axis of a
/// diagonal gets 0.71 of it, and a tick moves whole units.
#[must_use]
#[allow(clippy::cast_precision_loss, reason = "a tick rate and 2^20 are exact in f32")]
pub fn least_speed(tick_hz: u32) -> f32 {
    // A hair over the root of two, for what the heading's sine and the products lose in f32.
    std::f32::consts::SQRT_2 * (1.0 + 4.0 * f32::EPSILON) * tick_hz as f32 / METRE as f32
}

/// A speed's way in one tick, cut off to whole units.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss, reason = "a tick's way of a bounded speed")]
pub(super) fn units(speed: f32, dt: f32) -> i32 {
    (speed * dt * METRE as f32) as i32
}

/// The most speed a body keeps along x and along z off the ground: the fastest it takes itself in any mode, as a
/// change of mode carries the velocity over, or half its fall, which is the most a slide turns a fall from rest into.
/// A slide that goes on for longer would turn nearly all of it, and is held here.
pub(super) fn level_speed(habitus: &MorkHabitus) -> f32 {
    fastest_across(habitus).max(habitus.terminal_speed / 2.0)
}

/// Eye height of `habitus` in grid units, rounded once to the nearest unit.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss, reason = "a body is a few metres tall")]
pub(super) fn eye_units(habitus: &MorkHabitus) -> i32 {
    (habitus.eye_height * METRE as f32).round() as i32
}

/// A reach distance in metres, rounded up to whole grid units.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss, reason = "a reach of metres")]
pub(super) fn reach_units(metres: f32) -> i32 {
    (metres * METRE as f32).ceil() as i32
}

/// What a tick is about to do, as far as its reads go by it.
#[derive(Clone, Copy)]
pub(super) struct Tick {
    /// The way along x and along z.
    pub way: [i32; 2],
    pub rise: i32,
    pub grounded: bool,
    /// How high a jump that is asked about is felt for, else 0.
    pub apex: i32,
}

/// The room a step reads past a body's box, in units.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Room {
    /// Past each side along x, and along z.
    pub side: [i32; 2],
    /// Under the feet.
    pub below: i32,
    /// Over the head.
    pub above: i32,
}

/// How far the look for a ladder goes past a climber's feet and head. It is a line, and has no place among the cells
/// gathered for the box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ray {
    pub sideways: i32,
    pub below: i32,
    pub above: i32,
}

/// A kind's step: its habitus at a tick rate, and how far that lets it read.
#[derive(Clone, Copy, Debug)]
pub struct Reach {
    pub(super) habitus: MorkHabitus,
    pub(super) dt: f32,
    pub(super) limit: Limit,
    /// How high its jump is felt for.
    pub(super) apex: i32,
    /// The most any tick of the kind reads.
    pub most: Room,
    /// The cells along x, y and z that a walking tick can take, a falling one and a rising one.
    pub cells: [[i32; 3]; 3],
    pub ray: Option<Ray>,
    /// How far ladder rung queries read past a climber's box, or `None` for a kind that does not climb.
    pub rungs: Option<Room>,
}

impl Reach {
    /// Of a kind of `habitus` at `tick_hz`, where ground steeper than `limit` does not bear it. It says how far such a
    /// kind reads, not whether it may walk on facets (`walks_on_facets`).
    #[must_use]
    pub fn of(habitus: &MorkHabitus, tick_hz: u32, limit: Limit) -> Self {
        let dt = step_seconds(tick_hz);
        let speed = |metres_a_second: f32| units(metres_a_second, dt);
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss, reason = "capped within a few chunks")]
        let apex = (jump_apex_y(0.0, MAX_JUMP_NEIGHBOURHOOD_M, habitus, dt).0 * METRE as f32) as i32;
        let unbounded = Room { side: [i32::MAX; 2], below: i32::MAX, above: i32::MAX };
        let mut out =
            Self { habitus: *habitus, dt, limit, apex, most: unbounded, cells: [[0; 3]; 3], ray: None, rungs: None };
        let walk = [speed(habitus.walk_speed); 2];
        let level = [speed(level_speed(habitus)); 2];
        // The fastest down and up of any mode: a fall or a mode's descent, a jump or a mode's climb.
        let down = speed(habitus.terminal_speed.max(fastest_up(habitus)));
        let fall_from_ground = speed((habitus.gravity * dt).min(habitus.terminal_speed));
        let ticks = [
            Tick { way: walk, rise: -fall_from_ground, grounded: true, apex },
            Tick { way: level, rise: -down, grounded: false, apex: 0 },
            Tick { way: level, rise: speed(fastest_up(habitus)), grounded: false, apex: 0 },
        ];
        let body = BodyBox::new(habitus.radius, habitus.height);
        let mut most = Room::default();
        let rooms = ticks.map(|tick| out.room(tick));
        for (room, cells) in rooms.into_iter().zip(&mut out.cells) {
            most.side = std::array::from_fn(|i| most.side[i].max(room.side[i]));
            (most.below, most.above) = (most.below.max(room.below), most.above.max(room.above));
            let size = [
                2 * (body.radius + room.side[0]),
                body.height + room.below + room.above,
                2 * (body.radius + room.side[1]),
            ];
            // As many as a span of that length can take a part of, wherever it begins.
            *cells = size.map(|span| (span - 1) / CELL + 2);
        }
        out.most = most;
        out.ray = habitus.climbing().map(|_| {
            let eye = eye_units(habitus);
            let reach_u = reach_units(habitus.reach);
            Ray { sideways: reach_u, below: (reach_u - eye).max(0), above: (eye + reach_u - body.height).max(0) }
        });
        out.rungs = habitus.climbing().map(|part| {
            let reach_u = reach_units(part.reach);
            let rows = rows_read(part, dt);
            Room {
                side: [reach_u; 2],
                below: reach_u.max((rows + 1) * VOXEL + super::step::ROUNDING),
                above: reach_u.max((rows + 1) * VOXEL - body.height),
            }
        });
        out
    }

    /// The habitus this reach was built from.
    #[must_use]
    pub const fn habitus(&self) -> &MorkHabitus {
        &self.habitus
    }

    /// The slope limit this reach was built from.
    #[must_use]
    pub const fn limit(&self) -> Limit {
        self.limit
    }

    /// The first and the last of the chunks, along each axis, that a tick of the kind from `position` may read, a
    /// chunk outside the world among them: those of its box widened by `most`, and of the look for a ladder and at
    /// its rungs. The server waits for these before it steps a player, and the client before it guesses the step.
    /// `None` for a position that is not one, and where a chunk's number runs out.
    #[must_use]
    pub fn step_chunks(&self, position: &MorkPosition) -> Option<(ChunkPos, ChunkPos)> {
        if !position.is_valid() {
            return None;
        }
        let body = BodyBox::new(self.habitus.radius, self.habitus.height).at(super::feet_of(position));
        let [x, z] = self.most.side;
        let by = [(x, x), (self.most.below, self.most.above), (z, z)];
        let mut low: [i32; 3] = std::array::from_fn(|axis| body.low[axis].saturating_sub(by[axis].0));
        let mut high: [i32; 3] = std::array::from_fn(|axis| body.high[axis].saturating_add(by[axis].1));
        for extra in [self.ray_bounds(&body), self.rung_bounds(&body)].into_iter().flatten() {
            low = std::array::from_fn(|axis| low[axis].min(extra.low[axis]));
            high = std::array::from_fn(|axis| high[axis].max(extra.high[axis]));
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "a chunk's edge in units")]
        let edge = EDGE as i32 * VOXEL;
        let of = |axis: usize, unit: i32| position.chunk[axis].checked_add(unit.div_euclid(edge));
        // The box is open, so its high face is in no chunk past it.
        Some((
            ChunkPos::new(of(0, low[0])?, of(1, low[1])?, of(2, low[2])?),
            ChunkPos::new(of(0, high[0] - 1)?, of(1, high[1] - 1)?, of(2, high[2] - 1)?),
        ))
    }

    /// The most cells a tick of the kind gathers.
    #[must_use]
    pub fn most_cells(&self) -> usize {
        let count = |[x, y, z]: [i32; 3]| i64::from(x) * i64::from(y) * i64::from(z);
        usize::try_from(self.cells.map(count).into_iter().max().unwrap_or(0)).unwrap_or(usize::MAX)
    }

    /// Whether content's own `step_height` entitles this kind to the block-counting rule: decided before rounding to
    /// grid units, so a value just under one voxel keeps the height rule alone.
    pub(super) fn counts_blocks(&self) -> bool {
        self.habitus.step_height >= VOXEL_METRES
    }

    /// The kind's step height in grid units, rounded once to the nearest unit.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss, reason = "a few metres at most")]
    pub(super) fn step_height(&self) -> i32 {
        (self.habitus.step_height * METRE as f32).round() as i32
    }

    /// What a tick reads past the box.
    fn room(&self, tick: Tick) -> Room {
        let Tick { way, rise, grounded, apex } = tick;
        let (up, fall) = (rise.max(0), rise.min(0).saturating_neg());
        let run = way[0].saturating_abs().saturating_add(way[1].saturating_abs());
        // What the step up feels for and reads: under two voxels for a kind that steps by the count, and the voxels
        // about the floors it steps from and to. A kind with no step height reads none of it.
        let step = self.step_height();
        let (stepped, level) = if step <= 0 {
            (0, 0)
        } else if self.counts_blocks() {
            (2 * VOXEL, VOXEL)
        } else {
            (step, VOXEL)
        };
        // A floor's level asks up to two voxels over the feet (middle at 1.5 voxels); a very short body reaches above
        // its head to read that.
        let body_height = BodyBox::new(self.habitus.radius, self.habitus.height).height;
        let level_above = if level > 0 { (VOXEL + VOXEL / 2 - body_height).max(level) } else { 0 };
        // What goes sideways of a fall: a face at an angle turns sin * cos of the fall sideways, half of it at most.
        let slid = fall / 2;
        if grounded && rise <= 0 {
            // A walk climbs and follows the ground down no faster than the limit.
            let climb = i32::try_from((i64::from(run) * self.limit.tangent()) >> 16).unwrap_or(i32::MAX / 4);
            let climb = climb.saturating_add(PART);
            Room {
                // What one leg has left can be turned onto the other, so each axis can take both.
                side: [run.saturating_add(slid + level + MARGIN); 2],
                // The fall, the way down at the limit, and the voxel under the floor with the floor's own.
                below: fall.saturating_add(climb).saturating_add(SHORT_PARTS * PART + 2 * level + MARGIN),
                // The way up at the limit, then the step from there; or the jump's apex, felt for before the walk.
                above: climb.saturating_add(stepped + level_above).max(apex).max(fall).saturating_add(MARGIN),
            }
        } else {
            Room {
                // A wall turns the way of one axis onto the other, and the body goes no further than the longer.
                side: [way[0].saturating_abs().max(way[1].saturating_abs()).saturating_add(slid + MARGIN); 2],
                below: fall.saturating_add(MARGIN),
                // A turned fall goes over what one of its axes would enter, by no more than it has left to fall.
                above: up.max(fall).saturating_add(MARGIN),
            }
        }
    }

    /// The cells' bounds for a tick of a body with box `body`: what it reads, which for a velocity that `hold` has
    /// held is never more than the kind's most.
    pub(super) fn bounds(&self, body: &Aabb, tick: Tick) -> Aabb {
        let Room { side, below, above } = self.room(tick);
        debug_assert!(
            (0..2).all(|i| side[i] <= self.most.side[i]) && below <= self.most.below && above <= self.most.above,
            "a tick reads past its kind's reach"
        );
        Aabb {
            low: [body.low[0] - side[0], body.low[1] - below, body.low[2] - side[1]],
            high: [body.high[0] + side[0], body.high[1] + above, body.high[2] + side[1]],
        }
    }

    /// The cells' bounds for asking whether a body with box `body` is borne where it is: the short look and what it
    /// is turned by lie within the margin, which every tick of every kind has past each face.
    pub(super) fn looked(body: &Aabb) -> Aabb {
        Aabb { low: body.low.map(|c| c - MARGIN), high: body.high.map(|c| c + MARGIN) }
    }

    /// The box of voxels the ladder ray from a body with box `body` may read, or `None` for a kind that does not
    /// climb.
    #[must_use]
    pub fn ray_bounds(&self, body: &Aabb) -> Option<Aabb> {
        let ray = self.ray?;
        let feet_x = i32::midpoint(body.low[0], body.high[0]);
        let feet_z = i32::midpoint(body.low[2], body.high[2]);
        Some(Aabb {
            low: [feet_x - ray.sideways, body.low[1] - ray.below, feet_z - ray.sideways],
            high: [feet_x + ray.sideways, body.high[1] + ray.above, feet_z + ray.sideways],
        })
    }

    /// The box of voxels ladder rung queries for a body with box `body` may read, or `None` for a kind that does not
    /// climb.
    #[must_use]
    pub fn rung_bounds(&self, body: &Aabb) -> Option<Aabb> {
        let rungs = self.rungs?;
        Some(Aabb {
            low: [body.low[0] - rungs.side[0], body.low[1] - rungs.below, body.low[2] - rungs.side[1]],
            high: [body.high[0] + rungs.side[0], body.high[1] + rungs.above, body.high[2] + rungs.side[1]],
        })
    }

    /// Holds an airborne, climbing or flying velocity to what the reach is worked out from: at most `level_speed`
    /// along x and z, and within `[-fastest_down, fastest_up]` along y.
    pub(super) fn hold_air(&self, velocity: &mut [f32; 3]) {
        let habitus = &self.habitus;
        let across = level_speed(habitus);
        for axis in [0, 2] {
            velocity[axis] = velocity[axis].clamp(-across, across);
        }
        velocity[1] = velocity[1].clamp(-fastest_down(habitus), fastest_up(habitus));
    }

    /// Holds a velocity to what the reach is worked out from: a walker on the ground goes at most as fast as it
    /// walks, falls by one tick's gravity and rises only by the jump it `jumps`, and off it keeps at most
    /// `level_speed` along each axis. A rise a state on the ground brings along would take the room of a fall's
    /// turn in the place of the walk's, which has the apex in it that the jump's question reads.
    pub(super) fn hold(&self, velocity: &mut [f32; 3], grounded: bool, jumps: bool) {
        let habitus = &self.habitus;
        let across = if grounded { habitus.walk_speed } else { level_speed(habitus) };
        for axis in [0, 2] {
            velocity[axis] = velocity[axis].clamp(-across, across);
        }
        velocity[1] = velocity[1].min(if grounded && !jumps { 0.0 } else { fastest_up(habitus) });
        if grounded {
            velocity[1] = velocity[1].max(-(habitus.gravity * self.dt).min(habitus.terminal_speed));
        }
    }
}

/// The reach of `kind`, a kind of `habitus`, at `tick_hz`, where it may walk on facets: its step's cells can be
/// gathered and lie in the chunks held around it, it moves at every heading, and it comes down when it is in the air.
///
/// # Errors
///
/// Why not, naming the kind.
pub fn walks_on_facets(kind: &str, habitus: &MorkHabitus, tick_hz: u32, limit: Limit) -> Result<Reach, String> {
    let least = least_speed(tick_hz);
    let speeds = [
        ("walk_speed", Some(habitus.walk_speed)),
        ("flight.speed", habitus.flight().map(|part| part.speed)),
        ("flight.climb_speed", habitus.flight().map(|part| part.climb_speed)),
        ("fly_through.speed", habitus.fly_through().map(|part| part.speed)),
        ("fly_through.climb_speed", habitus.fly_through().map(|part| part.climb_speed)),
        ("climbing.speed", habitus.climbing().map(|part| part.speed)),
        ("climbing.climb_speed", habitus.climbing().map(|part| part.climb_speed)),
    ];
    for (name, speed) in speeds {
        if let Some(speed) = speed
            && speed < least
        {
            return Err(format!(
                "{kind}: {name} {speed} is under {least}, the least that moves a body on facets at {tick_hz} Hz"
            ));
        }
    }
    let dt = step_seconds(tick_hz);
    if units((habitus.gravity * dt).min(habitus.terminal_speed), dt) < 1 {
        return Err(format!(
            "{kind}: a first fall under gravity {} and terminal_speed {} at {tick_hz} Hz is under a unit of the grid, \
             so it would never come down",
            habitus.gravity, habitus.terminal_speed
        ));
    }
    let reach = Reach::of(habitus, tick_hz, limit);
    if reach.most_cells() > MOST_CELLS {
        let [walking, falling, rising] = reach.cells.map(|[x, y, z]| format!("{x} by {y} by {z}"));
        return Err(format!(
            "{kind}: its step reaches more than the {MOST_CELLS} cells it may gather: {walking} walking, {falling} \
             falling, {rising} rising, by its height {}, radius {}, walk_speed {}, jump_speed {} and terminal_speed {} \
             at {tick_hz} Hz",
            habitus.height, habitus.radius, habitus.walk_speed, habitus.jump_speed, habitus.terminal_speed
        ));
    }
    let body = BodyBox::new(habitus.radius, habitus.height);
    let Room { side, below, above } = reach.most;
    let past_feet = (side[0].max(side[1]) + body.radius).max(below).max(above + body.height);
    let plant_past = side[0].max(side[1]) + body.radius + R_PLANT_MAX;
    let far = past_feet.max(plant_past);
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "a chunk's edge in metres")]
    let held = STEP_REACH_CHUNKS * CHUNK_EDGE_METRES as i32 * METRE;
    if far > held {
        return Err(format!(
            "{kind}: its step reads {} m from its feet, past the {} m of chunk held around it",
            f64::from(far) / f64::from(METRE),
            held / METRE
        ));
    }
    if let Some(ray) = reach.ray {
        let ray_low = ray.sideways.max(ray.below);
        let ray_high = ray.sideways.max(ray.above + body.height);
        // Feet lie in 0..CHUNK, so a high-side extent of `held + 1` still ends inside chunk `+STEP_REACH_CHUNKS`.
        if ray_low > held || ray_high > held + 1 {
            let far = ray_low.max(ray_high);
            return Err(format!(
                "{kind}: its ladder ray reads {} m from its feet, past the {} m of chunk held around it",
                f64::from(far) / f64::from(METRE),
                held / METRE
            ));
        }
    }
    if let Some(rungs) = reach.rungs {
        let rung_past =
            (body.radius + rungs.side[0].max(rungs.side[1])).max(rungs.below).max(body.height + rungs.above);
        if rung_past > held {
            return Err(format!(
                "{kind}: its ladder reach reads {} m from its feet, past the {} m of chunk held around it",
                f64::from(rung_past) / f64::from(METRE),
                held / METRE
            ));
        }
    }
    Ok(reach)
}
