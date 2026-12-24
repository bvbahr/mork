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
    /// Every 15 ticks, then every tick from `event` on.
    Promoted,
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
            Self::Promoted => each(0, 15).take_while(|&tick| tick < event).chain(each(event, 1)).collect(),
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
    /// Metres the legs, which go by the told speed, part from the drawn place between two words, at most.
    drift: f32,
    /// Frames in which it walks and is drawn moving at under 0.3 m/s.
    drawn_idle: u32,
    /// How far across the chunk it is drawn in the last frame.
    last: f32,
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
    };
    let (mut told, mut last, mut legs): (_, Option<[f32; 2]>, f32) = ([0.0_f32; 2], None, 0.0);
    for frame in 0..=length * fps / HZ {
        // Whole numbers, so that a word of this frame's own time is not left to the next by rounding.
        let tick = frame * HZ / fps;
        let now = frame as f32 / fps as f32;
        while let Some(of) = words.next_if(|&of| of <= tick) {
            let wire = path.word(kind, of);
            remotes.follow(rigs, table, &[ToldActor { wire, silent: 0 }], u64::from(of) + 1, OWN, Some(&ground));
            (told, legs) = ([wire.state.velocity[0], wire.state.velocity[2]], 0.0);
        }
        remotes.advance(table, dt, false, Some(&ground));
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
            out.true_air += if true_y - support(&ground, true_x, radius) > AIR_METRES { dt } else { 0.0 };
            let moved = [drawn[0] - last[0], drawn[1] - last[1]];
            let distance = moved[0].hypot(moved[1]);
            let told_speed = told[0].hypot(told[1]);
            let along =
                if told_speed > 0.0 { (moved[0] * told[0] + moved[1] * told[1]) / told_speed } else { -distance };
            legs += told_speed * dt - along;
            out.drift = out.drift.max(legs.abs());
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

/// The carry stops the goal, and the table's pump takes the body on past it until the easing holds it: by its speed
/// over the rate, and a frame's share more.
#[test]
fn a_silent_walker_is_carried_on_past_its_goal_by_its_speed_over_the_rate() {
    with_zombie(|rigs, table, kind, habitus| {
        let walk = Walk { route: Route::Steady, speed: 3.0, words: Words::Turns(&[1, 600]), fps: 60, event: SETTLED };
        let goal = 1.0 + walk.speed * (1.0 / HZ as f32 + 0.25);
        let past = shown(rigs, table, kind, habitus, walk).last - goal;
        let ease = 1.0 - (-12.0_f32 / 60.0).exp();
        assert!((past - walk.speed / 60.0 / ease).abs() < 0.01, "carried {past} m past its goal");
    });
}

/// What the easing must keep: a walker told every tick or every 4 walks evenly, up a step too.
#[test]
fn a_walker_told_often_is_shown_at_its_own_pace() {
    with_zombie(|rigs, table, kind, habitus| {
        for (route, speed, gap, fps) in [
            (Route::Steady, 0.9, 1, 60),
            (Route::Steady, 3.0, 1, 144),
            (Route::Steady, 0.9, 4, 144),
            (Route::Steady, 3.0, 4, 60),
            (Route::Step, 3.0, 4, 144),
        ] {
            let walk = Walk { route, speed, words: Words::Every(gap), fps, event: SETTLED + 7 };
            let run = shown(rigs, table, kind, habitus, walk);
            assert!(run.outside == 0, "{route:?} {speed} m/s every {gap}: shown {} to {}", run.least, run.greatest);
        }
    });
}

/// The unevenness this unit is about, as it is: what mends it turns this round.
#[test]
fn a_walker_told_twice_a_second_stands_and_hurries_between_two_words() {
    with_zombie(|rigs, table, kind, habitus| {
        for words in [Words::Every(15), Words::Turns(&[15, 14, 15, 15]), Words::LostOne, Words::Demoted] {
            let walk = Walk { route: Route::Steady, speed: 3.0, words, fps: 60, event: SETTLED };
            let run = shown(rigs, table, kind, habitus, walk);
            assert!(run.least < 0.5 && run.greatest > 1.5, "{words:?}: shown {} to {}", run.least, run.greatest);
            // The legs walk at the told speed all the while.
            assert!(run.drift > 0.4 && run.drawn_idle > 0, "{words:?}: legs {} m off", run.drift);
        }
    });
}

/// Today's walk over terrain told twice a second: under the ground up a stair, and out over a ledge at its height.
#[test]
fn a_walker_is_carried_into_a_stair_and_out_over_a_ledge() {
    with_zombie(|rigs, table, kind, habitus| {
        let walk = Walk { route: Route::Stair, speed: 3.0, words: Words::Every(15), fps: 60, event: SETTLED };
        let stair = shown(rigs, table, kind, habitus, walk);
        assert!(stair.deep > 2.0 * VOXEL_METRES, "{} m under the stair", stair.deep);
        let ledge = shown(rigs, table, kind, habitus, Walk { route: Route::Ledge(4), ..walk });
        assert!(ledge.high > 3.5 && ledge.air > ledge.true_air, "{} m up, {} s", ledge.high, ledge.air);
        let up = shown(rigs, table, kind, habitus, Walk { route: Route::SlopeUp, ..walk });
        let down = shown(rigs, table, kind, habitus, Walk { route: Route::SlopeDown, ..walk });
        assert!(up.deep > VOXEL_METRES && down.high > VOXEL_METRES, "{} m under, {} m up", up.deep, down.high);
    });
}

/// Today's ends of a walk told twice a second: less than a floor interval's walk past its place, and into a wall.
#[test]
fn a_walker_that_stops_or_turns_is_carried_past_its_place_and_into_a_wall() {
    with_zombie(|rigs, table, kind, habitus| {
        for route in [Route::Stop, Route::Turn, Route::Wall, Route::Slide] {
            let walk = Walk { route, speed: 3.0, words: Words::Promoted, fps: 60, event: SETTLED + 1 };
            let often = shown(rigs, table, kind, habitus, walk);
            let run = shown(rigs, table, kind, habitus, Walk { words: Words::Every(15), ..walk });
            assert!(often.past < run.past && run.past < 1.5, "{route:?}: {} m, told often {} m", run.past, often.past);
            let walled = matches!(route, Route::Wall | Route::Slide);
            assert_eq!(run.inside > 0.5, walled, "{route:?}: {} m into the wall", run.inside);
            assert!(run.fastest > 5.0, "{route:?}: at most {} m/s", run.fastest);
        }
    });
}
