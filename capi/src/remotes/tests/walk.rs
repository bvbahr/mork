//! How a zombie is shown between the words of it: the client's easing and the table's pump, driven as a frame runs
//! them, with words of a body whose path is known at every tick.

#![allow(clippy::cast_precision_loss)] // ticks and frames of a few seconds

use super::*;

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
}

/// Where the walker is at each tick, across and along in metres from the chunk's corner, and the velocity it moved
/// there at.
struct Path {
    ticks: Vec<([f32; 2], [f32; 2])>,
    route: Route,
    radius: f32,
}

impl Path {
    fn new(route: Route, speed: f32, event: u32, radius: f32, length: u32) -> Self {
        let slanted = speed * std::f32::consts::FRAC_1_SQRT_2;
        let mut velocity = if route == Route::Slide { [slanted, slanted] } else { [speed, 0.0] };
        let contact = FACE_X - radius;
        let start = match route {
            Route::Wall | Route::Slide | Route::Step => contact - velocity[0] * event as f32 / HZ as f32,
            _ => 1.0,
        };
        let mut at = [start, 4.0];
        let mut ticks = vec![(at, velocity)];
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
            ticks.push((at, velocity));
        }
        Self { ticks, route, radius }
    }

    /// The word of `tick`.
    fn word(&self, kind: u8, tick: u32) -> ActorWire {
        let ([x, z], [vx, vz]) = self.ticks[tick as usize];
        // A walker is up a step as soon as its front is over it.
        let up = self.route == Route::Step && x + self.radius > FACE_X;
        let position = origin().moved([x, if up { VOXEL_METRES } else { 0.0 } + 0.001, z]).expect("near");
        let state = ActorState { position, velocity: [vx, 0.0, vz], grounded: true, ..ActorState::default() };
        ActorWire { id: 1, incarnation: 1, kind, state, ..ActorWire::default() }
    }

    /// The velocity it has `seconds` in.
    fn velocity(&self, seconds: f32) -> [f32; 2] {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let tick = (seconds * HZ as f32).floor() as usize;
        self.ticks[(tick + 1).min(self.ticks.len() - 1)].1
    }
}

fn origin() -> MorkPosition {
    MorkPosition { offset: [0.0; 3], ..CAMERA }
}

/// A floor under the walker, and the wall or step of a route that has one.
fn ground(route: Route) -> Ground {
    let mut slabs = vec![below(0.0)];
    let top = match route {
        Route::Wall | Route::Slide => Some(10.0),
        Route::Step => Some(VOXEL_METRES),
        _ => None,
    };
    slabs.extend(top.map(|top| [[FACE_X, f32::MAX], [0.0, top]]));
    Ground(slabs)
}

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

/// The zombie's table and rigs, and its kind's number and radius.
fn with_zombie(run: impl FnOnce(&Rigs<'_>, &mut Table<'_>, u8, f32)) {
    let shared = SharedContent::load(&mork_test_support::content::compiled("base")).expect("the base content loads");
    let kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("the zombie");
    let radius = shared.actors().habitus_table().of(kind).expect("its habitus").radius;
    with_tables(|rigs, table, _, _| run(rigs, table, kind, radius));
}

/// The walker drawn frame by frame for `walk`, one table for all walks, emptied after each.
fn shown(rigs: &Rigs<'_>, table: &mut Table<'_>, kind: u8, radius: f32, walk: Walk) -> Shown {
    let Walk { route, speed, words, fps, event } = walk;
    let length = event + 60;
    let path = Path::new(route, speed, event, radius, length + 1);
    let ground = ground(route);
    let mut remotes = eased_with(SHIPPED_EASING, HZ);
    let mut words = words.ticks(event, length).into_iter().peekable();
    let dt = 1.0 / fps as f32;
    let end = path.ticks[length as usize].0;
    let mut out = Shown {
        least: f32::MAX,
        greatest: f32::MIN,
        outside: 0,
        past: 0.0,
        inside: 0.0,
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
        let drawn = [drawn[0], drawn[2]];
        out.last = drawn[0];
        let velocity = path.velocity(now - dt / 2.0);
        let true_speed = velocity[0].hypot(velocity[1]);
        if tick >= SETTLED
            && let Some(last) = last
        {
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
    with_zombie(|rigs, table, kind, radius| {
        let walk = Walk { route: Route::Steady, speed: 3.0, words: Words::Turns(&[1, 600]), fps: 60, event: SETTLED };
        let goal = 1.0 + walk.speed * (1.0 / HZ as f32 + 0.25);
        let past = shown(rigs, table, kind, radius, walk).last - goal;
        let ease = 1.0 - (-12.0_f32 / 60.0).exp();
        assert!((past - walk.speed / 60.0 / ease).abs() < 0.01, "carried {past} m past its goal");
    });
}

/// What the easing must keep: a walker told every tick or every 4 walks evenly, up a step too.
#[test]
fn a_walker_told_often_is_shown_at_its_own_pace() {
    with_zombie(|rigs, table, kind, radius| {
        for (route, speed, gap, fps) in [
            (Route::Steady, 0.9, 1, 60),
            (Route::Steady, 3.0, 1, 144),
            (Route::Steady, 0.9, 4, 144),
            (Route::Steady, 3.0, 4, 60),
            (Route::Step, 3.0, 4, 144),
        ] {
            let walk = Walk { route, speed, words: Words::Every(gap), fps, event: SETTLED + 7 };
            let run = shown(rigs, table, kind, radius, walk);
            assert!(run.outside == 0, "{route:?} {speed} m/s every {gap}: shown {} to {}", run.least, run.greatest);
        }
    });
}

/// The unevenness this unit is about, as it is: what mends it turns this round.
#[test]
fn a_walker_told_twice_a_second_stands_and_hurries_between_two_words() {
    with_zombie(|rigs, table, kind, radius| {
        for words in [Words::Every(15), Words::Turns(&[15, 14, 15, 15]), Words::LostOne, Words::Demoted] {
            let walk = Walk { route: Route::Steady, speed: 3.0, words, fps: 60, event: SETTLED };
            let run = shown(rigs, table, kind, radius, walk);
            assert!(run.least < 0.5 && run.greatest > 1.5, "{words:?}: shown {} to {}", run.least, run.greatest);
            // The legs walk at the told speed all the while.
            assert!(run.drift > 0.4 && run.drawn_idle > 0, "{words:?}: legs {} m off", run.drift);
        }
    });
}

/// Today's ends of a walk told twice a second: less than a floor interval's walk past its place, and into a wall.
#[test]
fn a_walker_that_stops_or_turns_is_carried_past_its_place_and_into_a_wall() {
    with_zombie(|rigs, table, kind, radius| {
        for route in [Route::Stop, Route::Turn, Route::Wall, Route::Slide] {
            let walk = Walk { route, speed: 3.0, words: Words::Promoted, fps: 60, event: SETTLED + 1 };
            let often = shown(rigs, table, kind, radius, walk);
            let run = shown(rigs, table, kind, radius, Walk { words: Words::Every(15), ..walk });
            assert!(often.past < run.past && run.past < 1.5, "{route:?}: {} m, told often {} m", run.past, often.past);
            let walled = matches!(route, Route::Wall | Route::Slide);
            assert_eq!(run.inside > 0.5, walled, "{route:?}: {} m into the wall", run.inside);
        }
    });
}
