//! How a zombie is shown between the words of it: the client's easing and the table's pump, driven as a frame runs
//! them, with words of a body whose path is known at every tick.

#![allow(clippy::cast_precision_loss)] // ticks and frames of a few seconds

use super::*;
use mork_core::movement::{FULL_INPUT, MoveInput, step};

const HZ: u32 = SHIPPED_TICK_HZ;
/// The most a walker's velocity changes in a tick: its ground acceleration, 30 m/s², over a tick of 30 Hz.
const TICK_SPEED_CHANGE: f32 = 1.0;
/// Where a wall's or a step's face stands, in metres across the chunk, on a voxel's side.
const FACE_X: f32 = 12.0;
/// The tick from which frames are measured, the walk under way, and the earliest a route's event comes.
const SETTLED: u32 = 45;

/// The way a walker goes from the tick `event` on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Route {
    Steady,
    Stop,
    Turn,
    /// Straight into a wall it reaches at `event`.
    Wall,
    /// At 45 degrees into a wall it reaches at `event`, and along it.
    Slide,
    /// Up a step of one voxel it reaches at `event`.
    Step,
    /// Up a stair of single voxels, one a voxel along, from `event`.
    Stair,
    /// Up, and down, a slope of single voxels, one in three along.
    SlopeUp,
    SlopeDown,
    /// Over a ledge of so many metres, its middle past the edge at `event`.
    Ledge(u8),
}

impl Route {
    /// The ground of a route over terrain: its height short of `FACE_X`, and from there how many steps of what
    /// height and length it takes.
    fn steps(self) -> Option<(f32, f32, u8, f32)> {
        match self {
            Self::Stair => Some((0.0, VOXEL_METRES, 8, VOXEL_METRES)),
            Self::SlopeUp => Some((0.0, VOXEL_METRES, 4, 3.0 * VOXEL_METRES)),
            Self::SlopeDown => Some((4.0 * VOXEL_METRES, -VOXEL_METRES, 4, 3.0 * VOXEL_METRES)),
            Self::Ledge(drop) => Some((f32::from(drop), -f32::from(drop), 1, VOXEL_METRES)),
            _ => None,
        }
    }
}

/// The walker as it is at each tick.
struct Path {
    ticks: Vec<ActorState>,
}

impl Path {
    fn new(route: Route, speed: f32, event: u32, habitus: &MorkHabitus, length: u32) -> Self {
        let slanted = speed * std::f32::consts::FRAC_1_SQRT_2;
        let mut velocity = if route == Route::Slide { [slanted, slanted] } else { [speed, 0.0] };
        let contact = FACE_X - habitus.radius;
        let lead = velocity[0] * event as f32 / HZ as f32;
        let start = match route {
            Route::Wall | Route::Slide | Route::Step | Route::Stair | Route::SlopeUp => contact - lead,
            Route::SlopeDown | Route::Ledge(_) => FACE_X - lead,
            _ => 1.0,
        };
        let state = |[x, y, z]: [f32; 3], [vx, vz]: [f32; 2]| {
            let position = origin().moved([x, y + 0.001, z]).expect("near");
            ActorState { position, velocity: [vx, 0.0, vz], grounded: true, ..ActorState::default() }
        };
        // A walk over terrain is the sim's own.
        if let Some((base, ..)) = route.steps() {
            let (habitus, ground) = (MorkHabitus { walk_speed: speed, ..*habitus }, ground(route));
            let input = MoveInput { forward: FULL_INPUT, yaw: 16384, ..MoveInput::neutral() };
            let mut ticks = vec![state([start, base, 4.0], velocity)];
            for tick in 0..length as usize {
                let next = step(&habitus, 1.0 / HZ as f32, &ticks[tick], input, &ground);
                ticks.push(next);
            }
            return Self { ticks };
        }
        let mut at = [start, 4.0];
        let mut ticks = vec![state([start, 0.0, 4.0], velocity)];
        for tick in 1..=length {
            let wish = match route {
                Route::Stop if tick > event => Some([0.0, 0.0]),
                Route::Turn if tick > event => Some([0.0, speed]),
                _ => None,
            };
            if let Some(wish) = wish {
                velocity = [0, 1].map(|axis| {
                    velocity[axis] + (wish[axis] - velocity[axis]).clamp(-TICK_SPEED_CHANGE, TICK_SPEED_CHANGE)
                });
            }
            at = [0, 1].map(|axis| at[axis] + velocity[axis] / HZ as f32);
            if matches!(route, Route::Wall | Route::Slide) && at[0] >= contact - 1e-4 && tick > event {
                (at[0], velocity[0]) = (contact, 0.0);
            }
            // A walker is up a step as soon as its front is over it.
            let up = route == Route::Step && at[0] + habitus.radius > FACE_X;
            ticks.push(state([at[0], if up { VOXEL_METRES } else { 0.0 }, at[1]], velocity));
        }
        Self { ticks }
    }

    /// The word of `tick`.
    fn word(&self, kind: u8, tick: u32) -> ActorWire {
        ActorWire { id: 1, incarnation: 1, kind, state: self.ticks[tick as usize], ..ActorWire::default() }
    }

    /// The velocity it has `seconds` in.
    fn velocity(&self, seconds: f32) -> [f32; 2] {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let tick = (seconds * HZ as f32).floor() as usize;
        let [x, _, z] = self.ticks[(tick + 1).min(self.ticks.len() - 1)].velocity;
        [x, z]
    }
}

fn origin() -> MorkPosition {
    MorkPosition { offset: [0.0; 3], ..CAMERA }
}

/// A floor under the walker, and the wall, step or terrain of a route that has one.
fn ground(route: Route) -> Ground {
    if let Some((base, rise, steps, tread)) = route.steps() {
        let mut slabs = vec![[[f32::MIN, FACE_X], [f32::MIN, base]]];
        slabs.extend((0..steps).map(|at| {
            let from = FACE_X + f32::from(at) * tread;
            let to = if at + 1 == steps { f32::MAX } else { from + tread };
            [[from, to], [f32::MIN, base + f32::from(at + 1) * rise]]
        }));
        return Ground(slabs);
    }
    let mut slabs = vec![below(0.0)];
    let top = match route {
        Route::Wall | Route::Slide => Some(10.0),
        Route::Step => Some(VOXEL_METRES),
        _ => None,
    };
    slabs.extend(top.map(|top| [[FACE_X, f32::MAX], [0.0, top]]));
    Ground(slabs)
}

/// The highest ground under a box of `radius` whose middle is `x` across.
fn support(ground: &Ground, x: f32, radius: f32) -> f32 {
    let under = |[across, _]: &&[[f32; 2]; 2]| across[0] < x + radius - SKIN && across[1] > x - radius + SKIN;
    ground.0.iter().filter(under).map(|[_, up]| up[1]).fold(0.0, f32::max)
}

/// Above the ground by more than this a body is in the air.
const AIR_METRES: f32 = 0.1;

/// The ticks whose words reach the client, up to `length`.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Words {
    Every(u32),
    /// Turns that vary as a server's do.
    Turns(&'static [u32]),
    /// Every 15 ticks, the first after `event` lost.
    LostOne,
    /// Every tick up to `event`, then every 15.
    Demoted,
}

impl Words {
    fn ticks(self, event: u32, length: u32) -> Vec<u32> {
        let each = |from: u32, gap: u32| (from..=length).step_by(gap as usize);
        match self {
            Self::Every(gap) => each(0, gap).collect(),
            Self::Turns(gaps) => {
                let (mut ticks, mut at, mut turn) = (Vec::new(), 0, 0);
                while at <= length {
                    ticks.push(at);
                    at += gaps[turn % gaps.len()];
                    turn += 1;
                }
                ticks
            }
            Self::LostOne => {
                let mut ticks: Vec<_> = each(0, 15).collect();
                if let Some(lost) = ticks.iter().position(|&tick| tick > event) {
                    ticks.remove(lost);
                }
                ticks
            }
            Self::Demoted => (0..event).chain(each(event, 15)).collect(),
        }
    }
}

/// What the frames from `SETTLED` on showed.
struct Shown {
    /// The shown speed over the true one, over the frames in which it walks; negative where it is shown walking
    /// backwards.
    least: f32,
    greatest: f32,
    /// Frames of those outside 0.5 to 1.5.
    outside: u32,
    /// Metres past the place it ends at, from the route's event on, and into the wall.
    past: f32,
    inside: f32,
    /// The fastest it is shown moving across from the route's event on, in metres a second.
    fastest: f32,
    /// Metres it is shown under the ground beneath its box and above it, at most, and the seconds above it by more
    /// than `AIR_METRES`, drawn and as it truly was.
    deep: f32,
    high: f32,
    air: f32,
    true_air: f32,
    /// Metres the travel at the told speed since the last word and the drawn body's travel along the told way part,
    /// at most.
    drift: f32,
    /// Frames in which it walks and is drawn moving at under 0.3 m/s.
    drawn_idle: u32,
    /// How far across the chunk it is drawn in the last frame.
    last: f32,
    /// Metres across and in height from where `Before` has it, at most.
    from_before: f32,
}

/// The walker as it was shown while a word carried its goal a quarter second and no ground was asked: eased toward
/// that goal at the content's rate, then taken on by its velocity.
#[derive(Default)]
struct Before {
    told: [f32; 3],
    velocity: [f32; 2],
    since: f32,
    at: [f32; 3],
}

impl Before {
    fn hear(&mut self, state: &ActorState, first: bool) {
        let told = origin().to(&state.position);
        (self.told, self.velocity, self.since) = (told, [state.velocity[0], state.velocity[2]], 0.0);
        if first {
            self.at = self.told;
        }
    }

    fn advance(&mut self, dt: f32) {
        self.since = (self.since + dt).min(0.25);
        #[allow(clippy::cast_precision_loss)] // a small rate
        let ease = 1.0 - (-(SHIPPED_EASING.blend_per_s as f32) * dt).exp();
        let velocity = [self.velocity[0], 0.0, self.velocity[1]];
        self.at = [0, 1, 2].map(|axis| {
            let goal = self.told[axis] + velocity[axis] * self.since;
            self.at[axis] + (goal - self.at[axis]) * ease + velocity[axis] * dt
        });
    }
}

/// A walk heard and drawn.
#[derive(Clone, Copy)]
struct Walk {
    route: Route,
    speed: f32,
    words: Words,
    /// Frames a second.
    fps: u32,
    /// The tick the route's event is at.
    event: u32,
}

/// The zombie's table and rigs, its kind's number and its habitus.
fn with_zombie(run: impl FnOnce(&Rigs<'_>, &mut Table<'_>, u8, &MorkHabitus)) {
    let shared = SharedContent::load(&mork_test_support::content::compiled("base")).expect("the base content loads");
    let kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("the zombie");
    let habitus = *shared.actors().habitus_table().of(kind).expect("its habitus");
    with_tables(|rigs, table, _, _| run(rigs, table, kind, &habitus));
}

/// The walker drawn frame by frame for `walk`, one table for all walks, emptied after each.
fn shown(rigs: &Rigs<'_>, table: &mut Table<'_>, kind: u8, habitus: &MorkHabitus, walk: Walk) -> Shown {
    let Walk { route, speed, words, fps, event } = walk;
    let (length, radius) = (event + 60, habitus.radius);
    let path = Path::new(route, speed, event, habitus, length + 1);
    let ground = ground(route);
    let mut remotes = eased_with(SHIPPED_EASING, HZ);
    let mut words = words.ticks(event, length).into_iter().peekable();
    let dt = 1.0 / fps as f32;
    let place = |tick: usize| origin().to(&path.ticks[tick].position);
    let end = place(length as usize);
    let mut out = Shown {
        least: f32::MAX,
        greatest: f32::MIN,
        outside: 0,
        past: 0.0,
        inside: 0.0,
        fastest: 0.0,
        deep: 0.0,
        high: 0.0,
        air: 0.0,
        true_air: 0.0,
        drift: 0.0,
        drawn_idle: 0,
        last: 0.0,
        from_before: 0.0,
    };
    let mut before = Before::default();
    let (mut told, mut last, mut apart): (_, Option<[f32; 2]>, f32) = ([0.0_f32; 2], None, 0.0);
    for frame in 0..=length * fps / HZ {
        // Whole numbers, so that a word of this frame's own time is not left to the next by rounding.
        let tick = frame * HZ / fps;
        let now = frame as f32 / fps as f32;
        while let Some(of) = words.next_if(|&of| of <= tick) {
            let wire = path.word(kind, of);
            remotes.follow(rigs, table, &[ToldActor { wire, silent: 0 }], u64::from(of) + 1, OWN, Some(&ground));
            (told, apart) = ([wire.state.velocity[0], wire.state.velocity[2]], 0.0);
            before.hear(&wire.state, frame == 0);
        }
        remotes.advance(table, dt, false, Some(&ground));
        before.advance(dt);
        table.pump(rigs, dt, CAMERA, None).expect("pumps");
        let drawn = origin().to(&table.position_of(entry(&remotes, 1).handle).expect("drawn"));
        let [x, y, z] = drawn;
        let drawn = [x, z];
        out.last = drawn[0];
        let velocity = path.velocity(now - dt / 2.0);
        let true_speed = velocity[0].hypot(velocity[1]);
        if tick >= SETTLED
            && let Some(last) = last
        {
            let under = support(&ground, x, radius);
            out.deep = out.deep.max(under - y);
            out.high = out.high.max(y - under);
            out.air += if y - under > AIR_METRES { dt } else { 0.0 };
            let [true_x, true_y, _] = place(tick as usize);
            let off = (x - before.at[0]).hypot(z - before.at[2]).max((y - before.at[1]).abs());
            out.from_before = out.from_before.max(off);
            out.true_air += if true_y - support(&ground, true_x, radius) > AIR_METRES { dt } else { 0.0 };
            let moved = [drawn[0] - last[0], drawn[1] - last[1]];
            let distance = moved[0].hypot(moved[1]);
            let told_speed = told[0].hypot(told[1]);
            let along =
                if told_speed > 0.0 { (moved[0] * told[0] + moved[1] * told[1]) / told_speed } else { -distance };
            apart += told_speed * dt - along;
            out.drift = out.drift.max(apart.abs());
            if true_speed >= 0.3 {
                let back = moved[0] * velocity[0] + moved[1] * velocity[1] < 0.0;
                let ratio = distance / dt / true_speed * if back { -1.0 } else { 1.0 };
                out.least = out.least.min(ratio);
                out.greatest = out.greatest.max(ratio);
                out.outside += u32::from(!(0.5..=1.5).contains(&ratio));
                out.drawn_idle += u32::from(distance / dt < 0.3);
            }
            if matches!(route, Route::Stop | Route::Turn | Route::Wall | Route::Slide) && tick >= event {
                out.past = out.past.max(drawn[0] - end[0]);
                out.fastest = out.fastest.max(distance / dt);
            }
            if matches!(route, Route::Wall | Route::Slide) {
                out.inside = out.inside.max(drawn[0] + radius - FACE_X);
            }
        }
        last = Some(drawn);
    }
    remotes.follow(rigs, table, &[], u64::from(length) + 2, OWN, Some(&ground));
    out
}

/// The carry stops the goal, and the body stops there too: the table's pump takes it no farther.
#[test]
fn a_silent_walker_stops_where_its_carry_does() {
    with_zombie(|rigs, table, kind, habitus| {
        let walk = Walk { route: Route::Steady, speed: 3.0, words: Words::Turns(&[1, 600]), fps: 60, event: SETTLED };
        // Told last at tick 1, and carried until its next turn was due.
        let goal = 1.0 + walk.speed * (1.0 / HZ as f32 + 0.5);
        let past = shown(rigs, table, kind, habitus, walk).last - goal;
        assert!(past.abs() < 0.01, "carried {past} m past its goal");
    });
}

/// A walker told every tick or every 4 walks as evenly as it did, up a step too, and stops and turns as it did: away
/// from walls it is within a frame's walk of where easing toward a goal carried a quarter second had it.
#[test]
fn a_walker_told_often_is_shown_as_before() {
    with_zombie(|rigs, table, kind, habitus| {
        for (route, speed, gap, fps) in [
            (Route::Steady, 0.9, 1, 60),
            (Route::Steady, 3.0, 1, 144),
            (Route::Steady, 0.9, 4, 144),
            (Route::Steady, 3.0, 4, 60),
            (Route::Step, 3.0, 4, 144),
            (Route::Stop, 3.0, 4, 60),
            (Route::Turn, 3.0, 4, 60),
            (Route::Turn, 3.0, 1, 60),
        ] {
            let walk = Walk { route, speed, words: Words::Every(gap), fps, event: SETTLED + 7 };
            let run = shown(rigs, table, kind, habitus, walk);
            let even = run.outside == 0 || !matches!(route, Route::Steady | Route::Step);
            assert!(even, "{route:?} {speed} m/s every {gap}: shown {} to {}", run.least, run.greatest);
            let frame = speed / fps as f32 + 0.01;
            assert!(run.from_before < frame, "{route:?} {speed} m/s every {gap}: {} m from before", run.from_before);
        }
    });
}

/// Walkers told on one tick do not all ask for the next part of their way in the same frame.
#[test]
fn walkers_told_on_one_tick_ask_for_their_way_in_both_its_frames() {
    let shared = SharedContent::load(&mork_test_support::content::compiled("base")).expect("the base content loads");
    let kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("the zombie");
    with_tables_of(8, |rigs, table, _, _| {
        let told: Vec<_> = (0..8_u8)
            .map(|id| {
                let position = origin().moved([4.0, 0.001, f32::from(id)]).expect("near");
                let velocity = [3.0, 0.0, 0.0];
                let state = ActorState { position, velocity, grounded: true, ..ActorState::default() };
                let wire = ActorWire { id: id.into(), incarnation: 1, kind, state, ..ActorWire::default() };
                ToldActor { wire, silent: 0 }
            })
            .collect();
        let ground = ground(Route::Steady);
        let mut remotes = eased_with(SHIPPED_EASING, HZ);
        remotes.follow(rigs, table, &told, 1, OWN, Some(&ground));
        let mut walked = 0;
        let asked: [usize; 6] = std::array::from_fn(|_| {
            remotes.advance(table, 1.0 / 60.0, false, Some(&ground));
            let before = std::mem::replace(&mut walked, (0..8).map(|id| entry(&remotes, id).carry.walked).sum());
            walked - before
        });
        // The first frame has each one's first part to walk, and half of them their second.
        assert_eq!(asked, [12, 4, 4, 4, 4, 4]);
        remotes.follow(rigs, table, &[], 2, OWN, Some(&ground));
    });
}

/// The ground is asked for a part of the way as the carry comes to it: a block put before a walker after its word
/// stops it before the block.
#[test]
fn a_block_put_before_a_walker_after_its_word_stops_it() {
    with_zombie(|rigs, table, kind, habitus| {
        let position = origin().moved([11.0, 0.001, 4.0]).expect("near");
        let state = ActorState { position, velocity: [3.0, 0.0, 0.0], grounded: true, ..ActorState::default() };
        let wire = ActorWire { id: 1, incarnation: 1, kind, state, ..ActorWire::default() };
        let (open, built) = (ground(Route::Steady), ground(Route::Wall));
        let mut remotes = eased_with(SHIPPED_EASING, HZ);
        remotes.follow(rigs, table, &[ToldActor { wire, silent: 0 }], 1, OWN, Some(&open));
        let (mut farthest, mut last) = (0.0_f32, 0.0);
        for frame in 0..30 {
            remotes.advance(table, 1.0 / 60.0, false, Some(if frame < 3 { &open } else { &built }));
            table.pump(rigs, 1.0 / 60.0, CAMERA, None).expect("pumps");
            last = origin().to(&table.position_of(entry(&remotes, 1).handle).expect("drawn"))[0];
            farthest = farthest.max(last);
        }
        let contact = FACE_X - habitus.radius;
        assert!(farthest <= contact + SKIN, "{} m into the block", farthest - contact);
        assert!(contact - last < 0.01, "stands {} m short of it", contact - last);
        remotes.follow(rigs, table, &[], 2, OWN, Some(&open));
    });
}

#[test]
fn a_walker_told_twice_a_second_walks_evenly_between_two_words() {
    with_zombie(|rigs, table, kind, habitus| {
        for words in [Words::Every(15), Words::Turns(&[15, 14, 15, 15]), Words::Demoted] {
            for speed in [0.9, 3.0] {
                let walk = Walk { route: Route::Steady, speed, words, fps: 60, event: SETTLED };
                let run = shown(rigs, table, kind, habitus, walk);
                assert!(run.least >= 0.5 && run.greatest <= 1.5, "{words:?}: shown {} to {}", run.least, run.greatest);
                // Between two words the body is drawn travelling as far as the told speed would take it, within 0.1 m,
                // and it never all but stands.
                assert!(run.drift < 0.1 && run.drawn_idle == 0, "{words:?}: drawn {} m off the told travel", run.drift);
            }
        }
    });
}

/// Over terrain told twice a second: no deeper in the ground than a step of the sim's own, and off a ledge or down a
/// slope it is in the air no longer than it truly is.
#[test]
fn a_walker_told_twice_a_second_keeps_to_the_ground_over_a_stair_and_a_ledge() {
    with_zombie(|rigs, table, kind, habitus| {
        let walk = Walk { route: Route::Stair, speed: 3.0, words: Words::Every(15), fps: 60, event: SETTLED };
        for route in [Route::Stair, Route::SlopeUp, Route::SlopeDown, Route::Ledge(2), Route::Ledge(4)] {
            let run = shown(rigs, table, kind, habitus, Walk { route, ..walk });
            if matches!(route, Route::Stair | Route::SlopeUp) {
                // Its box is over the next step before it is up it, as the sim's own is.
                assert!(run.deep < 2.0 * VOXEL_METRES, "{route:?}: {} m under", run.deep);
                assert!(run.high < 0.05, "{route:?}: {} m up", run.high);
            } else {
                assert!(run.deep < 0.05, "{route:?}: {} m under", run.deep);
                assert!(run.air < run.true_air + 0.05, "{route:?}: {} s in the air, {} truly", run.air, run.true_air);
            }
        }
    });
}

/// Told twice a second a walker is shown no farther past the place it ends at than it walks in one floor interval,
/// never inside a wall, and it closes what it was carried wrong no faster than today: a quarter second of the change in
/// velocity, closed at the content's rate, on top of the velocity it then has.
#[test]
fn a_walker_that_stops_or_turns_is_shown_near_its_place_and_out_of_the_wall() {
    with_zombie(|rigs, table, kind, habitus| {
        for (route, speed, words, fps, event) in [
            (Route::Stop, 0.9, Words::Every(15), 60, SETTLED + 1),
            (Route::Stop, 3.0, Words::Every(15), 60, SETTLED + 1),
            (Route::Stop, 3.0, Words::Every(15), 30, SETTLED + 1),
            (Route::Turn, 3.0, Words::Every(15), 60, SETTLED + 1),
            (Route::Wall, 3.0, Words::Every(15), 60, SETTLED + 1),
            (Route::Slide, 3.0, Words::Every(15), 60, SETTLED + 1),
            // A body ahead of its word as the wall is reached.
            (Route::Wall, 3.0, Words::Every(4), 144, SETTLED),
        ] {
            let run = shown(rigs, table, kind, habitus, Walk { route, speed, words, fps, event });
            assert!(run.past <= speed * 0.5 + 0.001, "{route:?}: {} m past", run.past);
            assert!(run.inside < 0.005, "{route:?}: {} m into the wall", run.inside);
            // The change in the walker's velocity, and its speed after it.
            let (change, after) = match route {
                Route::Turn => (speed * std::f32::consts::SQRT_2, speed),
                Route::Slide => (speed * std::f32::consts::FRAC_1_SQRT_2, speed * std::f32::consts::FRAC_1_SQRT_2),
                _ => (speed, 0.0),
            };
            let fastest = 0.25 * change * SHIPPED_EASING.blend_per_s as f32 + after;
            assert!(run.fastest <= fastest, "{route:?}: {} m/s", run.fastest);
        }
    });
}

/// With a word lost a walker stands where its carry ends, and what the next one corrects is closed so that it stays on
/// the ground: up a stair its height rises with its way, and falling off a ledge it comes
/// across as fast as it falls.
#[test]
fn a_walker_that_loses_a_word_closes_on_the_next_along_the_ground() {
    with_zombie(|rigs, table, kind, habitus| {
        let walk = Walk { route: Route::Stair, speed: 3.0, words: Words::LostOne, fps: 60, event: SETTLED };
        let stair = shown(rigs, table, kind, habitus, walk);
        assert!(stair.high < 0.1, "{} m over the stair", stair.high);
        let ledge = Walk { route: Route::Ledge(4), ..walk };
        // Its word told in the fall finds the body still short of the edge.
        let falling = shown(rigs, table, kind, habitus, Walk { event: SETTLED + 14, ..ledge });
        assert!(falling.deep < 0.1, "{} m into the ledge", falling.deep);
    });
}

/// The word after a lost one is below and ahead of the body: closing on it takes the body into neither a slope nor a
/// ledge it is still over, whichever of the ticks between two words the ground drops at.
#[test]
fn a_walker_that_loses_a_word_comes_down_no_lower_than_the_ground() {
    with_zombie(|rigs, table, kind, habitus| {
        for (route, speed, fps) in
            [(Route::SlopeDown, 3.0, 144), (Route::Ledge(4), 3.0, 144), (Route::Ledge(2), 0.9, 144)]
        {
            for event in SETTLED..SETTLED + 15 {
                let walk = Walk { route, speed, words: Words::LostOne, fps, event };
                let deep = shown(rigs, table, kind, habitus, walk).deep;
                assert!(deep < 0.02, "{route:?} at {event}: {deep} m into the ground");
            }
        }
    });
}

/// The body of a zombie told every `gap` ticks of where `state` has it, drawn over frames of `frames` seconds after a
/// second's walk: each frame's move, in metres a second.
fn speeds_shown(state: impl Fn(f32) -> ActorState, gap: u32, frames: impl Iterator<Item = f32>) -> Vec<[f32; 3]> {
    let mut shown = Vec::new();
    with_zombie(|rigs, table, kind, _| {
        let ground = ground(Route::Steady);
        let mut remotes = eased_with(SHIPPED_EASING, HZ);
        let (mut now, mut due, mut last) = (0.0_f64, 0, origin().to(&state(0.0).position));
        for dt in frames {
            // A word reaches the client in the first frame that begins at its tick or after.
            while f64::from(due) <= now * f64::from(HZ) + 1e-6 {
                let wire = ActorWire {
                    id: 1,
                    incarnation: 1,
                    kind,
                    state: state(due as f32 / HZ as f32),
                    ..ActorWire::default()
                };
                remotes.follow(rigs, table, &[ToldActor { wire, silent: 0 }], u64::from(due) + 1, OWN, Some(&ground));
                due += gap;
            }
            remotes.advance(table, dt, false, Some(&ground));
            table.pump(rigs, dt, CAMERA, None).expect("pumps");
            let drawn = origin().to(&table.position_of(entry(&remotes, 1).handle).expect("drawn"));
            if now >= 1.0 {
                shown.push(std::array::from_fn(|axis| (drawn[axis] - last[axis]) / dt));
            }
            (last, now) = (drawn, now + f64::from(dt));
        }
        remotes.follow(rigs, table, &[], u64::from(due) + 1, OWN, Some(&ground));
    });
    shown
}

/// Frames of one length for four seconds.
fn even_frames(dt: f32) -> impl Iterator<Item = f32> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a few hundred frames
    let frames = (4.0 / dt) as usize;
    std::iter::repeat_n(dt, frames)
}

#[test]
fn a_climber_and_a_flier_rise_evenly_between_two_words() {
    for (mode, speed) in [(MorkMovementMode::Climb, 1.0), (MorkMovementMode::Fly, 3.0)] {
        let state = |seconds: f32| {
            let position = origin().moved([4.0, 0.5 + speed * seconds, 4.0]).expect("near");
            ActorState { position, velocity: [0.0, speed, 0.0], mode, ..ActorState::default() }
        };
        for (gap, fps) in [(1, 60.0), (1, 144.0), (15, 60.0), (15, 144.0)] {
            for [_, rise, _] in speeds_shown(state, gap, even_frames(1.0 / fps)) {
                let ratio = rise / speed;
                assert!((0.5..=1.5).contains(&ratio), "{mode:?} every {gap} at {fps}: rose at {ratio}");
            }
        }
    }
}

/// The frames of a display need not divide the time between two words: the one in which the next is due is whole.
#[test]
fn a_walker_told_twice_a_second_walks_evenly_whatever_the_frames() {
    for speed in [0.9, 3.0] {
        let state = |seconds: f32| {
            let position = origin().moved([1.0 + speed * seconds, 0.001, 4.0]).expect("near");
            ActorState { position, velocity: [speed, 0.0, 0.0], grounded: true, ..ActorState::default() }
        };
        let uneven = || (0..230_u16).map(|frame| f32::from(10 + frame * 7 % 15) / 1000.0);
        let even = [1.0 / 60.0, 1.0 / 75.0, 1.0 / 144.0, 1.0 / 165.0, 0.0165];
        let runs = even.map(|dt| (dt, speeds_shown(state, 15, even_frames(dt))));
        for (dt, run) in runs.into_iter().chain([(0.0, speeds_shown(state, 15, uneven()))]) {
            for [across, ..] in run {
                let ratio = across / speed;
                assert!((0.5..=1.5).contains(&ratio), "{speed} m/s, frames of {dt} s: walked at {ratio}");
            }
        }
    }
}

/// A walker of slot `id` told at `told` metres across, drawn for `frames` frames of `dt`, then told at `behind` metres
/// if so given, and for one more. Then `built` is the ground, for a second. Returns where it was drawn across when the
/// ground changed, the least and the farthest it was drawn from then on, and the last.
fn built_before(id: u16, dt: f32, told: f32, frames: u32, behind: Option<f32>, built: &Ground) -> [f32; 4] {
    let mut out = [0.0; 4];
    with_zombie(|rigs, table, kind, _| {
        let wire = |x: f32| {
            let position = origin().moved([x, 0.001, 4.0]).expect("near");
            let state = ActorState { position, velocity: [3.0, 0.0, 0.0], grounded: true, ..ActorState::default() };
            ToldActor { wire: ActorWire { id, incarnation: 1, kind, state, ..ActorWire::default() }, silent: 0 }
        };
        let open = ground(Route::Steady);
        let mut remotes = eased_with(SHIPPED_EASING, HZ);
        let frame = |remotes: &mut Remotes, table: &mut Table<'_>, ground: &Ground| {
            remotes.advance(table, dt, false, Some(ground));
            table.pump(rigs, dt, CAMERA, None).expect("pumps");
            origin().to(&table.position_of(entry(remotes, id).handle).expect("drawn"))[0]
        };
        remotes.follow(rigs, table, &[wire(told)], 1, OWN, Some(&open));
        let mut at = told;
        for _ in 0..frames {
            at = frame(&mut remotes, table, &open);
        }
        if let Some(behind) = behind {
            remotes.follow(rigs, table, &[wire(behind)], 5, OWN, Some(&open));
            at = frame(&mut remotes, table, &open);
        }
        remotes.placed_at(1);
        out = [at, at, at, at];
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a second of frames
        for _ in 0..(1.0 / dt) as u32 {
            out[3] = frame(&mut remotes, table, built);
            out[1] = out[1].min(out[3]);
            out[2] = out[2].max(out[3]);
        }
        remotes.follow(rigs, table, &[], 6, OWN, Some(&open));
    });
    out
}

/// A block placed on the way a walker has already been walked along, but not yet drawn along, stops it.
#[test]
fn a_block_put_right_before_a_walker_stops_it() {
    let radius = 0.35;
    let contact = FACE_X - radius;
    let built = ground(Route::Wall);
    for id in 0..8 {
        for fps in [60_u16, 144] {
            let dt = 1.0 / f32::from(fps);
            // The front 8 cm short of the face after the first frame's carry, or some way on.
            let near = (contact - 0.08, 1, None);
            let ahead = (contact - 0.5, u32::from(fps) / 8, Some(contact - 0.4));
            for (told, frames, behind) in [near, ahead] {
                let [at, _, farthest, last] = built_before(id, dt, told, frames, behind, &built);
                assert!(at <= contact, "slot {id} at {fps}: in the block's place before it was built");
                let inside = farthest - contact;
                assert!(inside <= SKIN, "slot {id} at {fps}, {behind:?}: {inside} m into the block");
                assert!(contact - last < 0.01, "slot {id} at {fps}: stands {} m short", contact - last);
            }
        }
    }
}

/// A flat floor at y = 0 and one solid axis-aligned box spanning `x`, `y` and `z`.
struct SolidBox {
    x: [f32; 2],
    y: [f32; 2],
    z: [f32; 2],
}

impl SolidBox {
    const fn wall(axis: usize, span: [f32; 2]) -> Self {
        let all = [f32::MIN, f32::MAX];
        if axis == 0 { Self { x: span, y: [0.0, 10.0], z: all } } else { Self { x: all, y: [0.0, 10.0], z: span } }
    }
}

impl Solids for SolidBox {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        let base = origin().voxel();
        #[allow(clippy::cast_precision_loss)] // voxels a few chunks off
        let middle = |v: i32, b: i32| (v - b) as f32 * VOXEL_METRES + VOXEL_METRES / 2.0;
        let (x, y, z) = (middle(voxel[0], base[0]), middle(voxel[1], base[1]), middle(voxel[2], base[2]));
        y < 0.0
            || ((self.x[0]..self.x[1]).contains(&x)
                && (self.y[0]..self.y[1]).contains(&y)
                && (self.z[0]..self.z[1]).contains(&z))
    }
}

impl Ladders for SolidBox {
    fn ladder(&self, _: [i32; 3]) -> Option<Facing> {
        None
    }
}

fn told_walker(id: u16, kind: u8, at: [f32; 3], velocity: [f32; 3]) -> ToldActor {
    let position = origin().moved(at).expect("near");
    let state = ActorState { position, velocity, grounded: true, ..ActorState::default() };
    ToldActor { wire: ActorWire { id, incarnation: 1, kind, state, ..ActorWire::default() }, silent: 0 }
}

/// Runs a walker drawn off its line by `off_line` along the axis perpendicular to `axis`, walking diagonally after one
/// frame at `fps` into a wall (`thin` one-voxel or thick) facing `axis` 6 cm before the told front.
#[allow(clippy::too_many_arguments)]
fn check_off_line_wall(
    rigs: &Rigs<'_>,
    table: &mut Table<'_>,
    kind: u8,
    habitus: &MorkHabitus,
    id: u16,
    fps: u16,
    axis: usize,
    sign: f32,
    other_sign: f32,
    off_line: f32,
    component_speed: f32,
    thin: bool,
) {
    let open = ground(Route::Steady);
    let other = 2 - axis;
    let dt = 1.0 / f32::from(fps);
    let contact = FACE_X - sign * habitus.radius;
    let mut told_at = [4.0, 0.001, 4.0];
    told_at[axis] = contact - sign * 0.06;
    let mut drawn_at = told_at;
    drawn_at[other] += other_sign * off_line;
    let mut velocity = [0.0; 3];
    velocity[axis] = sign * component_speed;
    velocity[other] = other_sign * component_speed;
    let span = match (sign > 0.0, thin) {
        (true, false) => [FACE_X, f32::MAX],
        (false, false) => [f32::MIN, FACE_X],
        (true, true) => [FACE_X, FACE_X + VOXEL_METRES],
        (false, true) => [FACE_X - VOXEL_METRES, FACE_X],
    };
    let built = SolidBox::wall(axis, span);
    let mut remotes = eased_with(SHIPPED_EASING, HZ);
    // Put the drawn body off-line along the other axis, then tell the diagonal walk a floor interval on.
    remotes.follow(rigs, table, &[told_walker(id, kind, drawn_at, [0.0; 3])], 1, OWN, Some(&open));
    remotes.follow(rigs, table, &[told_walker(id, kind, told_at, velocity)], 16, OWN, Some(&open));
    let start = origin().to(&table.position_of(entry(&remotes, id).handle).expect("drawn"));
    assert!(
        (start[axis] - told_at[axis]).abs() < 1e-4 && (start[other] - drawn_at[other]).abs() < 1e-4,
        "slot {id}: body was snapped instead of staying off its line: {start:?}",
    );
    remotes.advance(table, dt, false, Some(&open));
    table.pump(rigs, dt, CAMERA, None).expect("pumps");
    let before = origin().to(&table.position_of(entry(&remotes, id).handle).expect("drawn"))[axis];
    assert!(
        (before - contact) * sign <= 0.0,
        "slot {id} at {fps} (axis {axis}, sign {sign}): in the block's place before it was built",
    );
    remotes.placed_at(1);
    let mut farthest = (before - contact) * sign;
    for _ in 0..fps {
        remotes.advance(table, dt, false, Some(&built));
        table.pump(rigs, dt, CAMERA, None).expect("pumps");
        let at = origin().to(&table.position_of(entry(&remotes, id).handle).expect("drawn"))[axis];
        farthest = farthest.max((at - contact) * sign);
    }
    remotes.follow(rigs, table, &[], 17, OWN, Some(&open));
    assert!(
        farthest <= SKIN,
        "slot {id} at {fps} (axis {axis}, sign {sign}, other {other_sign}, thin {thin}): {farthest} m into the block",
    );
}

/// A walker of slot `id` moving diagonally at 3 m/s, drawn 0.4 m ahead of its told place along the other horizontal
/// axis and level with it along `axis`: after one frame at `fps`, a wall facing `axis` is put 6 cm before the told
/// front. Never drawn farther into the block than `SKIN`.
#[test]
fn a_block_put_before_an_off_line_walker_stops_it() {
    with_zombie(|rigs, table, kind, habitus| {
        let slanted = 3.0 * std::f32::consts::FRAC_1_SQRT_2;
        // The reviewer's case first.
        check_off_line_wall(rigs, table, kind, habitus, 7, 60, 0, 1.0, 1.0, 0.4, slanted, false);
        for id in 0..8 {
            for fps in [60_u16, 144] {
                for axis in [0, 2] {
                    for sign in [1.0, -1.0] {
                        for other_sign in [1.0, -1.0] {
                            check_off_line_wall(
                                rigs, table, kind, habitus, id, fps, axis, sign, other_sign, 0.4, slanted, false,
                            );
                        }
                    }
                }
            }
        }
        // Thin one-voxel wall with the body far enough off-line (1.4 m) that the cached carry already reaches clear
        // ground past the wall.
        for (axis, sign) in [(0, 1.0_f32), (0, -1.0), (2, 1.0), (2, -1.0)] {
            check_off_line_wall(rigs, table, kind, habitus, 7, 60, axis, sign, 1.0, 1.4, 3.0, true);
        }
        // A one-voxel pillar on the carry's line while the body is 1.4 m off-line and the cached carry already ends
        // clear past the pillar: easing curves toward the carry, so the pillar must still be respected.
        let open = ground(Route::Steady);
        let pillar = SolidBox { x: [10.5, 11.0], y: [0.0, 10.0], z: [3.0, 3.5] };
        let mut remotes = eased_with(SHIPPED_EASING, HZ);
        remotes.follow(rigs, table, &[told_walker(7, kind, [10.0, 0.001, 4.4], [0.0; 3])], 1, OWN, Some(&open));
        remotes.follow(rigs, table, &[told_walker(7, kind, [10.0, 0.001, 3.0], [2.8, 0.0, 2.8])], 16, OWN, Some(&open));
        remotes.advance(table, 1.0 / 60.0, false, Some(&open));
        table.pump(rigs, 1.0 / 60.0, CAMERA, None).expect("pumps");
        remotes.placed_at(1);
        for frame in 0..60 {
            remotes.advance(table, 1.0 / 60.0, false, Some(&pillar));
            table.pump(rigs, 1.0 / 60.0, CAMERA, None).expect("pumps");
            let pos = table.position_of(entry(&remotes, 7).handle).expect("drawn");
            assert!(
                !Collider::of(habitus, pos.chunk, &pillar).overlaps(pos.offset),
                "pillar frame {frame}: drawn inside pillar at {:?}",
                origin().to(&pos),
            );
        }
        remotes.follow(rigs, table, &[], 17, OWN, Some(&open));
        // A single 0.5 m step placed on flat ground ahead of a walker makes it climb onto the step instead of passing
        // through it at floor height.
        let step_block = Ground(vec![below(0.0), [[FACE_X, FACE_X + VOXEL_METRES], [0.0, VOXEL_METRES]]]);
        let mut remotes = eased_with(SHIPPED_EASING, HZ);
        let start = [FACE_X - habitus.radius - 0.15, 0.001, 4.0];
        remotes.follow(rigs, table, &[told_walker(7, kind, start, [3.0, 0.0, 0.0])], 1, OWN, Some(&open));
        remotes.advance(table, 1.0 / 60.0, false, Some(&open));
        table.pump(rigs, 1.0 / 60.0, CAMERA, None).expect("pumps");
        remotes.placed_at(1);
        let mut climbed = 0.0_f32;
        for _ in 0..30 {
            remotes.advance(table, 1.0 / 60.0, false, Some(&step_block));
            table.pump(rigs, 1.0 / 60.0, CAMERA, None).expect("pumps");
            climbed = climbed.max(origin().to(&table.position_of(entry(&remotes, 7).handle).expect("drawn"))[1]);
        }
        remotes.follow(rigs, table, &[], 2, OWN, Some(&open));
        assert!(climbed > 0.35, "did not climb onto the new step block: max y {climbed}");
    });
}

#[test]
fn a_block_put_behind_a_walker_does_not_draw_it_back() {
    let shared = SharedContent::load(&mork_test_support::content::compiled("base")).expect("the base content loads");
    let kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("the zombie");
    let habitus = *shared.actors().habitus_table().of(kind).expect("its habitus");
    // Told at 5.6 m, walked 26 frames at 60 Hz (1.3 m) to 6.9 m: the voxel [6.0, 6.5] is clear of both ends and fills
    // the part of the way already walked between them.
    let told = 5.6;
    let built = Ground(vec![below(0.0), [[6.0, 6.5], [0.0, 10.0]]]);
    let overlaps_at = |x: f32| {
        let pos = origin().moved([x, 0.001, 4.0]).expect("near");
        Collider::of(&habitus, pos.chunk, &built).overlaps(pos.offset)
    };
    assert!(!overlaps_at(told), "told place must be clear of the slab");
    assert!(overlaps_at(told + 0.1), "first walked part must be filled by the slab");
    for id in 0..8 {
        let [at, least, ..] = built_before(id, 1.0 / 60.0, told, 26, None, &built);
        assert!(!overlaps_at(at), "slot {id}: body at {at} m must be past the slab");
        assert!(least >= at - 1e-3, "slot {id}: drawn back {} m", at - least);
    }
    // A block behind the body AND a new wall ahead of it stops the walker at the front wall without pulling it back to
    // the rear block.
    let double = Ground(vec![below(0.0), [[6.0, 6.5], [0.0, 10.0]], [[7.5, f32::MAX], [0.0, 10.0]]]);
    let front_contact = 7.5 - habitus.radius;
    for id in 0..8 {
        let [at, least, farthest, _] = built_before(id, 1.0 / 60.0, told, 26, None, &double);
        assert!(least >= at - 1e-3, "double wall slot {id}: drawn back {} m", at - least);
        assert!(
            farthest <= front_contact + SKIN,
            "double wall slot {id}: {} m into front wall",
            farthest - front_contact
        );
    }
    // A body drawn 0.4 m ahead of its carry (still walking away from the slab behind it) is not pulled back through the
    // slab even though the carry's current point still overlaps it.
    with_zombie(|rigs, table, kind, _| {
        let open = ground(Route::Steady);
        let wire = |x: f32, vx: f32| {
            let position = origin().moved([x, 0.001, 4.0]).expect("near");
            let state = ActorState { position, velocity: [vx, 0.0, 0.0], grounded: true, ..ActorState::default() };
            ToldActor { wire: ActorWire { id: 0, incarnation: 1, kind, state, ..ActorWire::default() }, silent: 0 }
        };
        let mut remotes = eased_with(SHIPPED_EASING, HZ);
        remotes.follow(rigs, table, &[wire(8.0, 0.0)], 1, OWN, Some(&open));
        remotes.follow(rigs, table, &[wire(told, 3.0)], 29, OWN, Some(&open));
        let mut at = 0.0_f32;
        for _ in 0..18 {
            remotes.advance(table, 1.0 / 60.0, false, Some(&open));
            table.pump(rigs, 1.0 / 60.0, CAMERA, None).expect("pumps");
            at = origin().to(&table.position_of(entry(&remotes, 0).handle).expect("drawn"))[0];
        }
        assert!(!overlaps_at(at), "ahead body at {at} m must be past the slab");
        assert!(overlaps_at(told + 18.0 / 60.0 * 3.0), "carry point must still be in the slab");
        remotes.placed_at(1);
        let mut least = at;
        for _ in 0..60 {
            remotes.advance(table, 1.0 / 60.0, false, Some(&built));
            table.pump(rigs, 1.0 / 60.0, CAMERA, None).expect("pumps");
            least = least.min(origin().to(&table.position_of(entry(&remotes, 0).handle).expect("drawn"))[0]);
        }
        remotes.follow(rigs, table, &[], 30, OWN, Some(&open));
        assert!(least >= at - 1e-3, "ahead body drawn back {} m", at - least);
    });
}

/// A walker told in turn, drawn off its line, when a new pillar fills the carry's way: `go_back` judges the
/// eased path with `turn_left_percent`, so a tight share (5 %) curves into the pillar and is held before it while
/// a gentle share (80 %) stays clear and walks straight past. Either half of the easing falling back to 5 % fails
/// the 80 % case.
#[test]
fn a_block_filling_a_turn_walker_s_way_uses_the_content_s_easing_share() {
    with_zombie(|rigs, table, kind, habitus| {
        let open = ground(Route::Steady);
        let pillar = SolidBox { x: [10.5, 11.0], y: [0.0, 10.0], z: [3.0, 3.5] };
        let contact = 10.5 - habitus.radius;
        let dt = 1.0 / 60.0;
        for (percent, held_at_pillar) in [(5_u32, true), (80, false)] {
            let easing = MorkRemoteEasing { turn_left_percent: percent, ..SHIPPED_EASING };
            let mut remotes = eased_with(easing, HZ);
            remotes.follow(rigs, table, &[told_walker(7, kind, [10.0, 0.001, 4.0], [0.0; 3])], 1, OWN, Some(&open));
            remotes.follow(
                rigs,
                table,
                &[told_walker(7, kind, [10.0, 0.001, 3.0], [2.8, 0.0, 2.0])],
                16,
                OWN,
                Some(&open),
            );
            assert!(entry(&remotes, 7).in_turn, "told a floor interval after its last word");
            remotes.advance(table, dt, false, Some(&open));
            table.pump(rigs, dt, CAMERA, None).expect("pumps");
            remotes.placed_at(1);
            let mut at_quarter_second = 0.0_f32;
            for frame in 1..=29 {
                remotes.advance(table, dt, false, Some(&pillar));
                table.pump(rigs, dt, CAMERA, None).expect("pumps");
                let pos = table.position_of(entry(&remotes, 7).handle).expect("drawn");
                assert!(
                    !Collider::of(habitus, pos.chunk, &pillar).overlaps(pos.offset),
                    "turn_left_percent {percent}, frame {frame}: drawn inside pillar at {:?}",
                    origin().to(&pos),
                );
                if frame == 14 {
                    at_quarter_second = origin().to(&pos)[0];
                }
            }
            remotes.follow(rigs, table, &[], 17, OWN, Some(&open));
            if held_at_pillar {
                assert!(
                    at_quarter_second <= contact + SKIN,
                    "turn_left_percent {percent}: expected held before pillar ({contact}), reached {at_quarter_second}",
                );
            } else {
                assert!(
                    at_quarter_second > 10.6,
                    "turn_left_percent {percent}: expected clear past pillar, held at {at_quarter_second}",
                );
            }
        }
    });
}

/// How many the frame after two words counts as carried, and how far along x it moved the body: the first word stood it
/// `ahead` of where the second, ten ticks on, has it walking at `velocity`.
fn carried_in_a_frame(
    (rigs, table): (&Rigs<'_>, &mut Table<'_>),
    kind: u8,
    ahead: f32,
    velocity: f32,
    ground: Option<&Ground>,
) -> (u32, f32) {
    let mut remotes = eased_with(SHIPPED_EASING, HZ);
    let still = told_walker(7, kind, [4.0 + ahead, 0.001, 4.0], [0.0; 3]);
    remotes.follow(rigs, table, &[still], 1, OWN, ground);
    remotes.advance(table, 1.0 / 60.0, false, ground);
    table.pump(rigs, 1.0 / 60.0, CAMERA, None).expect("pumps");
    let before = table.position_of(entry(&remotes, 7).handle).expect("drawn");
    remotes.follow(rigs, table, &[told_walker(7, kind, [4.0, 0.001, 4.0], [velocity, 0.0, 0.0])], 11, OWN, ground);
    remotes.advance(table, 1.0 / 60.0, false, ground);
    table.pump(rigs, 1.0 / 60.0, CAMERA, None).expect("pumps");
    let moved = before.to(&table.position_of(entry(&remotes, 7).handle).expect("drawn"))[0];
    remotes.follow(rigs, table, &[], 12, OWN, ground);
    (remotes.carried(), moved)
}

#[test]
fn a_mob_counts_as_carried_by_its_own_walk_over_the_ground_and_not_by_how_it_is_eased() {
    with_zombie(|rigs, table, kind, _| {
        let floor = ground(Route::Steady);
        let mut frame =
            |kind, ahead, velocity, ground| carried_in_a_frame((rigs, &mut *table), kind, ahead, velocity, ground);
        let (carried, moved) = frame(kind, 0.3, 0.0, Some(&floor));
        assert!(carried == 0 && moved < -0.01, "one that stands, eased to its place: {carried}, {moved} m");
        let (carried, moved) = frame(kind, 0.0, 1.0, None);
        assert!(carried == 0 && moved > 0.01, "one carried straight, no ground held: {carried}, {moved} m");
        let (carried, moved) = frame(kind, 0.3, 0.4, Some(&floor));
        assert!(carried == 1 && moved < 0.0, "one that walks on, drawn back to its way: {carried}, {moved} m");
        assert_eq!(frame(kind, 0.0, 0.21, Some(&floor)).0, 1, "as slow as the crowd's slowest walker");
        assert_eq!(frame(kind, 0.0, 0.19, Some(&floor)).0, 0, "slower than any of them");
        let shared =
            SharedContent::load(&mork_test_support::content::compiled("base")).expect("the base content loads");
        assert_eq!(frame(shared.actors().player_kind(), 0.0, 1.0, Some(&floor)).0, 0, "a player");
    });
}

#[test]
fn the_carried_are_counted_afresh_each_frame_and_a_silent_one_stops_counting_at_its_way_s_end() {
    with_zombie(|rigs, table, kind, _| {
        let floor = ground(Route::Steady);
        let mut remotes = eased_with(SHIPPED_EASING, HZ);
        let walkers = [(3, 3.0), (5, 5.0)].map(|(id, z)| told_walker(id, kind, [4.0, 0.001, z], [1.0, 0.0, 0.0]));
        remotes.follow(rigs, table, &walkers, 1, OWN, Some(&floor));
        let mut counts = Vec::new();
        for _ in 0..60 {
            remotes.advance(table, 1.0 / 60.0, false, Some(&floor));
            table.pump(rigs, 1.0 / 60.0, CAMERA, None).expect("pumps");
            counts.push(remotes.carried());
        }
        assert!(counts[..29].iter().all(|&count| count == 2), "each frame of the way: {counts:?}");
        assert_eq!(counts[59], 0, "half a second past the way's end");
        remotes.advance(table, 0.0, false, Some(&floor));
        assert_eq!(remotes.carried(), 0, "no time passes");
        remotes.follow(rigs, table, &[], 2, OWN, Some(&floor));
    });
}
