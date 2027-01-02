//! The ground a walker's carry is asked of between two words on it, of cubes or of facets: how a part of its way is
//! walked there, and what stands in a body's way.

use mork_core::actors::position::MorkPosition;
use mork_core::content::MorkHabitus;
use mork_core::movement::{ActorState, Collider, Ladders, MorkMovementMode, MoveInput, Solids, facets};
use mork_core::world::ChunkPos;

use super::{OnFacets, RemoteTerrain, STRIDES, buried, walk_tangent};

/// The whole rate the parts of a carry are stepped at on facets, whose step knows no other, and how much of such a
/// step's time a part has: all of it where a part is a tick, as at the rate the game ships.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rate {
    hz: u32,
    share: f32,
}

impl Rate {
    /// Of the parts of `floor_ticks` ticks at `tick_hz`. A step is no shorter than a part, so that no way ends short of
    /// where its word takes it, which would pass for one cut short by the ground.
    pub(super) fn of(tick_hz: u32, floor_ticks: u64) -> Self {
        #[allow(clippy::cast_possible_truncation)] // a handful of parts
        let parts = u64::from(tick_hz) * STRIDES as u64;
        let hz = u32::try_from(parts / floor_ticks).unwrap_or(u32::MAX).max(1);
        #[allow(clippy::cast_precision_loss)] // a few thousand
        let share = (floor_ticks * u64::from(hz)) as f32 / parts as f32;
        Self { hz, share }
    }

    pub(super) const fn hz(self) -> u32 {
        self.hz
    }
}

/// Where a walk has come to, in metres in the chunk its actor was told in, its velocity, of which cubes keep the rise
/// alone, and whether it stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Foot {
    pub(super) at: [f32; 3],
    pub(super) velocity: [f32; 3],
    pub(super) grounded: bool,
}

/// The ground held about an actor of a kind.
pub(super) enum Footing<'a, S> {
    Cubes(&'a S, &'a MorkHabitus),
    Facets(Facets<'a, S>),
}

pub(super) struct Facets<'a, S> {
    terrain: &'a S,
    habitus: &'a MorkHabitus,
    cells: &'a mut facets::Cells,
    reach: &'a facets::Reach,
    rate: Rate,
}

impl<'a, S: RemoteTerrain> Footing<'a, S> {
    /// The ground of a session, which is faceted where it is `on` it, for an actor of `kind` and its habitus.
    pub(super) fn of(
        (terrain, habitus): (&'a S, &'a MorkHabitus),
        on: Option<&'a mut OnFacets>,
        kind: u8,
        rate: Rate,
    ) -> Self {
        match on {
            Some(on) => {
                let (cells, reach) = (&mut on.cells, &on.reaches[usize::from(kind)].walk);
                Self::Facets(Facets { terrain, habitus, cells, reach, rate })
            }
            None => Self::Cubes(terrain, habitus),
        }
    }

    /// Whether the ground has no say in the way of one told as `state`, as it was told in it. On facets a good word may
    /// reach into a slope by what the wire rounds, so only one whose middle is in the ground is.
    pub(super) fn told_in_it(&mut self, state: &ActorState) -> bool {
        match self {
            Self::Cubes(terrain, habitus) => {
                Collider::of(habitus, state.position.chunk, *terrain).overlaps(state.position.offset)
            }
            Self::Facets(ground) => buried(Some(&mut *ground.cells), ground.habitus, ground.terrain, state.position),
        }
    }

    /// How much of a second's way a walk's velocity is (`Rate`).
    pub(super) fn share(&self) -> f32 {
        match self {
            Self::Cubes(..) => 1.0,
            Self::Facets(ground) => ground.rate.share,
        }
    }

    /// How steep a climb, as its tangent, is a part of the way rather than a step taken at once.
    pub(super) fn climb(&self) -> f32 {
        match self {
            Self::Cubes(..) => 0.0,
            Self::Facets(ground) => ground.tangent(),
        }
    }
}

impl<S: RemoteTerrain> Facets<'_, S> {
    /// The tangent of the steepest ground walked up.
    pub(super) fn tangent(&self) -> f32 {
        #[allow(clippy::cast_possible_truncation, reason = "a tangent below 2^8, rounded as any f32")]
        let tangent = walk_tangent(self.cells.limit()) as f32;
        tangent
    }

    /// The steps that walk an actor told as `told` on, a part of its way each: the core's own, as the server takes them.
    /// The wire does not tell the actor's input. It is taken to ask for the speed it was told with, so that what the
    /// ground takes off that comes back as quickly as the server gives it back, which is not at once.
    pub(super) fn steps(&mut self, told: &ActorState) -> impl FnMut(Foot) -> Foot {
        let Self { terrain, habitus, cells, reach, rate } = self;
        #[allow(clippy::cast_precision_loss)] // a rate of ticks
        let dt = 1.0 / rate.hz as f32;
        let wanted = told.velocity.map(|speed| speed * rate.share);
        let input = MoveInput { yaw: told.yaw, pitch: told.pitch, ..MoveInput::neutral() };
        // Lying or standing it has one box, and its speed is told.
        let told = ActorState { mode: MorkMovementMode::Walk, changing: 0, ..*told };
        let corner = MorkPosition { offset: [0.0; 3], ..told.position };
        move |foot| {
            let Some(position) = corner.moved(foot.at) else { return foot };
            let by = dt * if foot.grounded { habitus.ground_acceleration } else { habitus.air_acceleration };
            let [x, y, z] = foot.velocity;
            let velocity = [wanted[0].clamp(x - by, x + by), y, wanted[2].clamp(z - by, z + by)];
            let state = ActorState { position, velocity, grounded: foot.grounded, ..told };
            let next = facets::step_actor(cells, reach, &state, input, *terrain).state;
            Foot { at: corner.to(&next.position), velocity: next.velocity, grounded: next.grounded }
        }
    }

    /// What stands about `places`, metres in `chunk`. `None` where they lie too far apart to be read at once.
    pub(super) fn room(
        &mut self,
        chunk: [i32; 3],
        places: impl IntoIterator<Item = [f32; 3]>,
    ) -> Option<FacetRoom<'_>> {
        let body = facets::BodyBox::new(self.habitus.radius, self.habitus.height);
        let mut bounds: Option<facets::Aabb> = None;
        for place in places {
            let at = body.at(units(place));
            bounds = Some(bounds.map_or(at, |so_far| facets::Aabb {
                low: std::array::from_fn(|axis| so_far.low[axis].min(at.low[axis])),
                high: std::array::from_fn(|axis| so_far.high[axis].max(at.high[axis])),
            }));
        }
        let mut bounds = bounds?;
        bounds.high[1] += LIFT;
        let origin = ChunkPos::new(chunk[0], chunk[1], chunk[2]);
        self.cells.gather(self.terrain, origin, &bounds).ok()?;
        Some(FacetRoom { cells: self.cells, body })
    }
}

/// What may stand in the way of a body, asked at places in metres in its actor's told chunk.
pub(super) trait Room {
    /// Whether the body is in the ground at `at`.
    fn overlaps(&self, at: [f32; 3]) -> bool;

    /// Whether the body cannot go on through `at`, which is as far off the ground there as the body is off its line.
    fn bars(&self, at: [f32; 3]) -> bool;

    /// Whether the ground lets the body move straight from `from` to `to`: rising goes before moving across so a body
    /// mid-ease up a step clears it, and falling goes after so one leaving a ledge clears the edge.
    fn clear_slide(&self, from: [f32; 3], to: [f32; 3]) -> bool;

    /// Moves the body at `at` down by `drop`, a negative rise, as far as what bears it lets it. Returns whether it does.
    fn fall(&self, at: &mut [f32; 3], drop: f32) -> bool;
}

impl<S: Solids + Ladders> Room for Collider<'_, S> {
    fn overlaps(&self, at: [f32; 3]) -> bool {
        self.overlaps(at)
    }

    fn bars(&self, at: [f32; 3]) -> bool {
        self.overlaps(at)
    }

    fn clear_slide(&self, from: [f32; 3], to: [f32; 3]) -> bool {
        let [dx, dy, dz] = [0, 1, 2].map(|axis| to[axis] - from[axis]);
        let mut at = from;
        if dy > 0.0 && self.fall(&mut at, dy) {
            return false;
        }
        if !self.clear_across(at, dx, dz) {
            return false;
        }
        at[0] += dx;
        at[2] += dz;
        !(dy < 0.0 && self.fall(&mut at, dy))
    }

    fn fall(&self, at: &mut [f32; 3], drop: f32) -> bool {
        self.fall(at, drop)
    }
}

/// How far a body is lifted for the slope between it and its line, in the movement's units: what the steepest ground
/// walked up rises over a tenth of a metre. A block is four times as high and stays in the way.
const LIFT: i32 = facets::VOXEL / 4;

/// The ground about a body on facets, as read for it.
pub(super) struct FacetRoom<'a> {
    cells: &'a facets::Cells,
    body: facets::BodyBox,
}

/// `place`, metres in a chunk, in the movement's units.
fn units(place: [f32; 3]) -> [i32; 3] {
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss, reason = "a few chunks at most")]
    place.map(|metres| (metres * facets::METRE as f32).round() as i32)
}

impl FacetRoom<'_> {
    /// Moves the body at `at` by `by` along `axis`, as far as it gets. Returns how far that is.
    fn slide(&self, at: &mut [i32; 3], axis: facets::Axis, by: i32) -> i32 {
        let moved = self.cells.sweep_actor(&self.body.at(*at), self.body.radius, axis, by).moved;
        at[axis as usize] += moved;
        moved
    }
}

impl Room for FacetRoom<'_> {
    fn overlaps(&self, at: [f32; 3]) -> bool {
        self.cells.overlaps_actor(&self.body.at(units(at)), self.body.radius)
    }

    fn bars(&self, at: [f32; 3]) -> bool {
        let mut body = self.body.at(units(at));
        body.low[1] += LIFT;
        self.cells.overlaps_actor(&body, self.body.radius)
    }

    /// The body goes across in strides, and is lifted over what rises from one to the next.
    fn clear_slide(&self, from: [f32; 3], to: [f32; 3]) -> bool {
        let (from, to) = (units(from), units(to));
        let mut at = from;
        let rise = (to[1] - at[1]).max(0);
        if self.slide(&mut at, facets::Axis::Y, rise) < rise {
            return false;
        }
        let way = [0, 2].map(|axis| to[axis] - from[axis]);
        let strides = (way[0].abs().max(way[1].abs()) + LIFT - 1) / LIFT;
        for stride in 1..=strides {
            let lifted = self.slide(&mut at, facets::Axis::Y, LIFT);
            for (axis, way, from) in [(facets::Axis::X, way[0], from[0]), (facets::Axis::Z, way[1], from[2])] {
                // A few metres of units by a few dozen strides pass an i32.
                let end = i64::from(from) + i64::from(way) * i64::from(stride) / i64::from(strides);
                let by = i32::try_from(end - i64::from(at[axis as usize])).unwrap_or(0);
                if self.slide(&mut at, axis, by) != by {
                    return false;
                }
            }
            self.slide(&mut at, facets::Axis::Y, -lifted);
        }
        let drop = (to[1] - at[1]).min(0);
        self.slide(&mut at, facets::Axis::Y, drop);
        at[1] <= to[1] + LIFT
    }

    fn fall(&self, at: &mut [f32; 3], drop: f32) -> bool {
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss, reason = "a few metres at most")]
        let by = (drop * facets::METRE as f32).round() as i32;
        let moved = self.slide(&mut units(*at), facets::Axis::Y, by);
        #[allow(clippy::cast_precision_loss, reason = "a few metres, exact in f32")]
        let metres = moved as f32 / facets::METRE as f32;
        at[1] += if moved == by { drop } else { metres };
        moved != by
    }
}
