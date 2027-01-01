//! Jolt behind `Many`, for the loads test: the ground's chunks and many bodies, the cars on four rays each. The springs
//! and tyres are those of `loads_engine.rs`, ours, here over Jolt's ray cast.

use jolt_probe::World;
use mork_test_support::{thread_allocated_bytes, thread_live_bytes};

use super::geom::{self, V, add, cross, dot, mul, sub};
use super::jolt_engine::{config, flat, told};
use super::loads::{Body, Contacts, Kind, Many};
use super::{Options, Triangles};

pub(super) const CAR_HALF: V = [2.2, 0.6, 0.9];
pub(super) const CAR_MASS: f64 = 1200.0;
pub(super) const CRATE_HALF: f64 = 0.25;
pub(super) const CRATE_MASS: f64 = 30.0;
pub(super) const FRICTION: f64 = 0.5;
/// Where the rays begin on the body, and their length with a wheel hanging free.
pub(super) const MOUNT: V = [1.5, -0.3, 0.75];
pub(super) const RAY: f64 = 0.7;
/// The springs' own frequency, Hz, and the share of the critical damping.
pub(super) const SPRING_HZ: f64 = 1.5;
const DAMPING: f64 = 0.35;
const GRIP: f64 = 0.8;
/// Ground that faces further from the body's up than this holds no wheel up.
pub(super) const WALL: f64 = 0.35;
/// Jolt's room, given at the start: bodies, the ground's chunks among them; pairs and contacts; the stack of a step.
const MAX_BODIES: u32 = 512;
const ROOM: u32 = 4096;
const TEMP: u32 = 10 << 20;
/// The most pairs of bodies a step's contacts are told for.
const PAIRS: usize = 4096;

struct Car {
    body: u32,
    /// The speed it is driven at along its heading; `None` while it is parked.
    speed: Option<f64>,
    /// How far each tread is bent while parked, along and across.
    tread: [[f64; 2]; 4],
    /// The drive cut: the wheels roll free along and still hold across. `speed` is then `None`.
    coasts: bool,
}

pub(super) struct Loaded {
    world: World,
    bodies: Vec<u32>,
    cars: Vec<Car>,
    options: Options,
    pairs: Vec<[u64; 2]>,
    /// How many pairs the last step left.
    told: usize,
    dt: f64,
    /// What Jolt holds for its capacities alone.
    capacities: i64,
    /// What it holds for the ground, in bytes.
    ground: i64,
}

pub(super) fn new(double: bool, options: Options) -> Box<dyn Many> {
    Box::new(loaded(double, options))
}

pub(super) fn loaded(double: bool, options: Options) -> Loaded {
    let pairs = vec![[0; 2]; PAIRS];
    let before = jolt_probe::memory().1;
    let mut settings = config(options, true, MAX_BODIES, ROOM, TEMP);
    settings.listen = 1;
    let world = World::new(double, &settings);
    let capacities = jolt_probe::memory().1 - before;
    Loaded {
        world,
        bodies: Vec::with_capacity(128),
        cars: Vec::with_capacity(16),
        options,
        pairs,
        told: 0,
        dt: 1.0 / 30.0 / f64::from(options.substeps),
        capacities,
        ground: 0,
    }
}

/// `v` of length one, or nothing.
fn unit_or_zero(v: V) -> V {
    let long = geom::norm(v);
    if long > 1e-12 { mul(v, 1.0 / long) } else { [0.0; 3] }
}

/// What `count` edits of a ground in one body cost, a chunk's part each in turn: the shape's building, and the part's
/// replacing with what goes with it, each in ms, sorted.
pub(super) fn edit_costs(double: bool, options: Options, meshes: &[Triangles], count: usize) -> [Vec<f64>; 2] {
    let mut world = World::new(double, &config(options, true, MAX_BODIES, ROOM, TEMP));
    let flats: Vec<_> = meshes.iter().map(|mesh| flat(mesh, options)).collect();
    for (points, indices) in &flats {
        world.part(points, indices, [0.0; 3], FRICTION);
    }
    world.optimize();
    let mut costs = [Vec::with_capacity(count), Vec::with_capacity(count)];
    for i in 0..count {
        let part = i % flats.len();
        let (points, indices) = &flats[part];
        // wall: measure
        let began = std::time::Instant::now();
        world.prepare(points, indices);
        // wall: measure
        costs[0].push(began.elapsed().as_secs_f64() * 1000.0);
        // wall: measure
        let began = std::time::Instant::now();
        world.swap_part(part);
        // wall: measure
        costs[1].push(began.elapsed().as_secs_f64() * 1000.0);
    }
    for c in &mut costs {
        c.sort_by(f64::total_cmp);
    }
    costs
}

impl Loaded {
    fn ray_down(&self, from: V, way: V, most: f64) -> Option<(f64, V)> {
        self.world.ray(from, mul(way, most)).map(|(share, normal)| (share * most, normal))
    }

    /// Where wheel `i` of a car is mounted and which way its ray goes.
    fn mount(body: &jolt_probe::State, i: usize) -> (V, V) {
        let [ahead, up, side] = geom::axes(body.turn);
        let p = [
            if i < 2 { MOUNT[0] } else { -MOUNT[0] },
            MOUNT[1],
            if i.is_multiple_of(2) { MOUNT[2] } else { -MOUNT[2] },
        ];
        (add(body.at, add(add(mul(ahead, p[0]), mul(up, p[1])), mul(side, p[2]))), mul(up, -1.0))
    }

    /// The springs, dampers and tyres of car `c` over a step.
    fn car_wheels(&mut self, c: usize) {
        let car = &self.cars[c];
        let (id, speed, coasts) = (car.body, car.speed, car.coasts);
        let body = self.world.state(id);
        // A parked car that sleeps is left to sleep.
        if speed.is_none() && body.asleep != 0 {
            return;
        }
        let [ahead, up, _] = geom::axes(body.turn);
        let omega = std::f64::consts::TAU * SPRING_HZ;
        let carried = CAR_MASS / 4.0;
        let (rate, damper) = (carried * omega * omega, 2.0 * DAMPING * carried * omega);
        let mut pushes = [([0.0; 3], [0.0; 3]); 4];
        let mut tread = car.tread;
        for (i, (push, tread)) in pushes.iter_mut().zip(&mut tread).enumerate() {
            let (from, down) = Self::mount(&body, i);
            let Some((far, normal)) = self.ray_down(from, down, RAY).filter(|(_, normal)| dot(*normal, up) >= WALL)
            else {
                *tread = [0.0; 2];
                continue;
            };
            let point = sub(from, mul(up, far));
            let load = (rate * (RAY - far) - damper * dot(self.world.point_velocity(id, from), up)).max(0.0);
            let along = unit_or_zero(sub(ahead, mul(normal, dot(ahead, normal))));
            let left = cross(normal, along);
            let v = self.world.point_velocity(id, point);
            let v = [dot(v, along), dot(v, left)];
            let grip = GRIP * load;
            let mut force = if let Some(speed) = speed {
                // Across, the tyre holds the car to its course; along, it is pulled to its speed.
                *tread = [0.0; 2];
                [(speed - v[0]) * carried / 0.2, -v[1] * carried / 0.05]
            } else if coasts {
                *tread = [0.0; 2];
                [0.0, -v[1] * carried / 0.05]
            } else {
                // A parked tyre's tread is a spring, so that the car stands on a slope and can sleep.
                let hold = std::f64::consts::TAU * 1.5;
                let (bend, damp) = (carried * hold * hold, 2.0 * carried * hold);
                std::array::from_fn(|k| {
                    tread[k] += v[k] * self.dt;
                    -bend * tread[k] - damp * v[k]
                })
            };
            let whole = force[0].hypot(force[1]);
            if whole > grip {
                force = force.map(|f| if whole > 0.0 { f * grip / whole } else { 0.0 });
                if speed.is_none() {
                    *tread = [0.0; 2];
                }
            }
            *push = (add(mul(up, load), add(mul(along, force[0]), mul(left, force[1]))), point);
        }
        self.cars[c].tread = tread;
        let wake = speed.is_some();
        for (force, point) in pushes {
            if force != [0.0; 3] {
                self.world.force(id, force, point, wake);
            }
        }
    }
}

/// What the meetings ask beyond `Many`.
impl Loaded {
    /// The world kept for its ground, the meshes as parts at their places.
    pub(super) fn ground_of<'a>(
        double: bool,
        options: Options,
        parts: impl Iterator<Item = (&'a Triangles, V)>,
    ) -> jolt_probe::Ground {
        let mut world = World::new(double, &config(options, true, 4, 64, 1 << 20));
        for (mesh, at) in parts {
            let (points, indices) = flat(mesh, options);
            world.part(&points, &indices, at, FRICTION);
        }
        jolt_probe::Ground::of(world)
    }

    pub(super) fn share(&mut self, ground: &jolt_probe::Ground) {
        self.world.share_ground(ground, FRICTION);
    }

    /// A car, whose hull `left_out` leaves out of every contact.
    pub(super) fn car(&mut self, at: V, turn: geom::Quat, left_out: bool) {
        let kind = if left_out { 2 } else { 0 };
        let mut body = told(self.options, kind, CAR_HALF, at, turn, CAR_MASS, FRICTION);
        body.user = self.bodies.len() as u64 + 1;
        let id = self.world.body(&body);
        self.cars.push(Car { body: id, speed: None, tread: [[0.0; 2]; 4], coasts: false });
        self.bodies.push(id);
    }

    /// Sends a car on its way: the speed it has at once and is driven at.
    pub(super) fn go(&mut self, car: usize, velocity: V, speed: f64) {
        self.world.velocity(self.cars[car].body, velocity, [0.0; 3]);
        self.drive(car, Some(speed));
    }

    /// Cuts a car's drive, if it has one: a parked car stays parked.
    pub(super) fn cut(&mut self, car: usize) {
        if self.cars[car].speed.take().is_some() {
            self.cars[car].coasts = true;
        }
    }

    pub(super) fn state(&self, car: usize) -> jolt_probe::State {
        self.world.state(self.cars[car].body)
    }

    /// How the engine says the last step moved a car.
    pub(super) fn record(&self, car: usize) -> Option<jolt_probe::Moved> {
        self.world.moved(self.cars[car].body)
    }

    /// Our tyres' own: how far each tread is bent.
    pub(super) fn tread(&self, car: usize) -> [[f64; 2]; 4] {
        self.cars[car].tread
    }

    /// For the judge's faults: a car somewhere else, and another speed, between two steps.
    pub(super) fn moved(&mut self, car: usize, by: V) {
        let now = self.state(car);
        self.world.place(self.cars[car].body, add(now.at, by), now.turn, now.velocity);
        self.world.velocity(self.cars[car].body, now.velocity, now.spin);
    }

    pub(super) fn sped(&mut self, car: usize, times: f64) {
        let now = self.state(car);
        self.world.velocity(self.cars[car].body, mul(now.velocity, times), now.spin);
    }
}

/// What a car is asked to do: the script's own knowledge.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Asked {
    Parked,
    Driven(f64),
    /// The drive cut: the wheels roll free along and hold across.
    Coasts,
}

/// What the restart and the scripted run ask beyond the meetings.
#[allow(dead_code, reason = "unfinished: part 3 takes the rest")]
impl Loaded {
    /// How many bodies there are.
    pub(super) fn count(&self) -> usize {
        self.bodies.len()
    }

    pub(super) fn body_state(&self, i: usize) -> jolt_probe::State {
        self.world.state(self.bodies[i])
    }

    /// Which car body `i` is, if it is one.
    pub(super) fn car_of(&self, i: usize) -> Option<usize> {
        self.cars.iter().position(|car| car.body == self.bodies[i])
    }

    pub(super) fn record_of(&self, i: usize) -> Option<jolt_probe::Moved> {
        self.world.moved(self.bodies[i])
    }

    pub(super) fn asked_of(&self, c: usize) -> Asked {
        match self.cars[c].speed {
            Some(speed) => Asked::Driven(speed),
            None if self.cars[c].coasts => Asked::Coasts,
            None => Asked::Parked,
        }
    }

    /// As `drive` and `cut` set it, without waking the car.
    pub(super) fn ask(&mut self, c: usize, asked: Asked) {
        (self.cars[c].speed, self.cars[c].coasts) = match asked {
            Asked::Parked => (None, false),
            Asked::Driven(speed) => (Some(speed), false),
            Asked::Coasts => (None, true),
        };
    }

    /// How far each of car `c`'s springs is pressed, as its wheels' rays find the ground now.
    pub(super) fn springs(&self, c: usize) -> [f64; 4] {
        let body = self.world.state(self.cars[c].body);
        let [_, up, _] = geom::axes(body.turn);
        std::array::from_fn(|i| {
            let (from, down) = Self::mount(&body, i);
            self.ray_down(from, down, RAY)
                .filter(|(_, normal)| dot(*normal, up) >= WALL)
                .map_or(0.0, |(far, _)| RAY - far)
        })
    }

    /// A body as a save told it, a car or a crate.
    pub(super) fn restore(&mut self, car: bool, state: &jolt_probe::State, asked: Asked, tread: [[f64; 2]; 4]) {
        let (half, mass) = if car { (CAR_HALF, CAR_MASS) } else { ([CRATE_HALF; 3], CRATE_MASS) };
        let mut body = told(self.options, 0, half, state.at, state.turn, mass, FRICTION);
        body.user = self.bodies.len() as u64 + 1;
        let id = self.world.restore(&body, state);
        self.bodies.push(id);
        if car {
            self.cars.push(Car { body: id, speed: None, tread, coasts: false });
            self.ask(self.cars.len() - 1, asked);
        }
    }

    /// A crate somewhere, awake and still.
    pub(super) fn crate_at(&mut self, at: V, turn: geom::Quat) {
        let mut body = told(self.options, 0, [CRATE_HALF; 3], at, turn, CRATE_MASS, FRICTION);
        body.user = self.bodies.len() as u64 + 1;
        let id = self.world.body(&body);
        self.bodies.push(id);
    }

    /// Takes body `i` out of the world; the bodies after it move up by one, and so do the cars after a car.
    pub(super) fn take_out(&mut self, i: usize) {
        if let Some(c) = self.car_of(i) {
            self.cars.remove(c);
        }
        self.world.remove(self.bodies.remove(i));
    }

    pub(super) fn set_velocity(&mut self, i: usize, velocity: V, spin: V) {
        self.world.velocity(self.bodies[i], velocity, spin);
    }

    pub(super) fn part_shape(&mut self, shape: &jolt_probe::Shape, at: V) {
        self.world.part_shape(shape, at, FRICTION);
    }

    pub(super) fn swap_shape(&mut self, index: usize, shape: &jolt_probe::Shape) {
        self.world.swap_shape(index, shape);
    }

    pub(super) fn remove_part(&mut self, index: usize) {
        self.world.remove_part(index);
    }

    pub(super) fn parts(&self) -> usize {
        self.world.parts()
    }

    pub(super) fn part_where(&self, index: usize, shape: &jolt_probe::Shape) -> (V, bool) {
        self.world.part_where(index, shape)
    }
}

impl Many for Loaded {
    fn ground(&mut self, mesh: &Triangles) {
        let before = jolt_probe::memory().1;
        let (points, indices) = flat(mesh, self.options);
        if self.options.one_body {
            self.world.part(&points, &indices, [0.0; 3], FRICTION);
        } else {
            self.world.mesh(&points, &indices, [0.0; 3], FRICTION);
        }
        self.ground += jolt_probe::memory().1 - before;
    }

    fn seal(&mut self) {
        self.world.optimize();
    }

    fn height(&self, x: f64, z: f64) -> Option<f64> {
        self.ray_down([x, 60.0, z], [0.0, -1.0, 0.0], 100.0).map(|(far, _)| 60.0 - far)
    }

    fn add(&mut self, kind: Kind, at: V) {
        let (half, mass) = match kind {
            Kind::Car => (CAR_HALF, CAR_MASS),
            Kind::Crate => ([CRATE_HALF; 3], CRATE_MASS),
        };
        let mut body = told(self.options, 0, half, at, geom::LEVEL, mass, FRICTION);
        body.user = self.bodies.len() as u64 + 1;
        let id = self.world.body(&body);
        if matches!(kind, Kind::Car) {
            self.cars.push(Car { body: id, speed: None, tread: [[0.0; 2]; 4], coasts: false });
        }
        self.bodies.push(id);
    }

    fn put(&mut self, id: usize, at: V, yaw: f64, velocity: V) {
        let turn = geom::about([0.0, 1.0, 0.0], yaw);
        self.world.place(self.bodies[id], at, turn, velocity);
        if let Some(car) = self.cars.get_mut(id) {
            car.tread = [[0.0; 2]; 4];
        }
    }

    fn drive(&mut self, car: usize, speed: Option<f64>) {
        self.cars[car].speed = speed;
        self.cars[car].coasts = false;
        self.world.activate(self.cars[car].body);
    }

    fn wheels(&mut self) {
        for c in 0..self.cars.len() {
            self.car_wheels(c);
        }
    }

    fn step(&mut self) {
        self.world.step(self.dt as f32);
    }

    fn body(&self, id: usize) -> Body {
        let now = self.world.state(self.bodies[id]);
        Body {
            at: now.at,
            turn: now.turn,
            axes: geom::axes(now.turn),
            velocity: now.velocity,
            sleeping: now.asleep != 0,
        }
    }

    fn contacts(&mut self) -> Contacts {
        let mut out = Contacts::default();
        self.told = self.world.contacts(&mut self.pairs);
        for &pair in &self.pairs[..self.told] {
            out.pairs += 1;
            let [a, b] = pair.map(|user| (user as usize).checked_sub(1));
            let car = |id: Option<usize>| id.filter(|&id| id < self.cars.len());
            for id in [car(a), car(b)].into_iter().flatten() {
                out.cars |= 1 << id;
            }
            if let (Some(a), Some(b)) = (a, b) {
                let awake = |id: usize| self.world.state(self.bodies[id]).asleep == 0;
                out.moving |= awake(a) || awake(b);
                // A car against a body that is none.
                for (one, other) in [(a, b), (b, a)] {
                    if one < self.cars.len() && other >= self.cars.len() {
                        out.cars_on_crates |= 1 << one;
                    }
                }
            }
        }
        out
    }

    fn asked(&self) -> u64 {
        thread_allocated_bytes() + jolt_probe::memory().0
    }

    fn live(&self) -> i64 {
        thread_live_bytes() + jolt_probe::memory().1
    }

    fn own_memory(&self) -> Option<String> {
        let kib = |bytes: i64| bytes as f64 / 1024.0;
        Some(format!(
            "Jolt holds: for its capacities {:.0} KiB, for the ground {:.0} KiB; its step's stack at its fullest {:.0} KiB",
            kib(self.capacities),
            kib(self.ground),
            kib(i64::from(self.world.temp_peak()))
        ))
    }
}
