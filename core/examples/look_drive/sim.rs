//! Cars on a ground by Rapier, in the precision of the module that holds this one. A car is one body; each wheel is a
//! cylinder swept down from the body, on a spring, a damper and a tyre of its own, whose forces the body takes as
//! outside ones. The ideas are skelly's drive spike's: sweep the cylinder and cap it with a ray, read every wheel
//! before anything is pushed, clear torques as well as forces.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::rapier::math::{Pose, Real, Rotation, Vector};
use super::rapier::parry::query::{ShapeCastOptions, ShapeCastStatus};
use super::rapier::parry::shape::Cylinder;
use super::rapier::prelude::*;
use crate::car::{CAR, GRAVITY};
use crate::course::Split;
use crate::ground::{COLUMN, Column, Ground, VOXEL};

/// The server's ticks a second.
pub const TICKS: f64 = 30.0;
/// How far above its highest place a wheel's sweep starts.
const HEADROOM: f64 = 0.15;
/// Ground that faces further from the spring's way than this holds no wheel up: the wheel's own collider meets it.
const WALL: Real = 0.35;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Input {
    /// 0 to 1.
    pub throttle: f64,
    pub brake: f64,
    /// The asked angle of the front wheels in radians, to the left above zero.
    pub steer: f64,
    pub handbrake: bool,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Wheel {
    /// How far the spring is pressed in from where the wheel hangs free, in metres.
    pub strut: Real,
    /// Radians a second, rolling ahead above zero, and how far it has turned.
    pub spin: Real,
    pub turned: Real,
    /// How far the tread is bent, along the wheel and to its left.
    pub tread: [Real; 2],
    pub steer: Real,
    /// What the ground bears, in newtons, and whether it bears any.
    pub load: Real,
    pub on: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Driven {
    pub body: RigidBodyHandle,
    pub hull: [ColliderHandle; 3],
    pub hubs: [ColliderHandle; 4],
    /// Front left, front right, rear left, rear right.
    pub wheels: [Wheel; 4],
    /// The angle the front axle as a whole is steered by.
    pub steer: Real,
    pub input: Input,
}

/// What a car's own forces are over a step, the torque being about its centre of mass, and its state after it.
struct Pushes {
    force: Vector,
    torque: Vector,
    wheels: [Wheel; 4],
    steer: Real,
    told: Told,
}

/// Where a wheel meets the ground.
#[derive(Clone, Copy)]
struct Contact {
    point: Vector,
    normal: Vector,
    /// How far the ground lies above the place where the tyre of a free-hanging wheel ends.
    reach: Real,
}

/// What a step did to a car beside our own forces, and what Rapier's sweep missed.
#[derive(Clone, Copy, Debug, Default)]
pub struct Told {
    /// The change of speed that the contacts of the body made, in m/s.
    pub struck: f64,
    pub hull: bool,
    pub hub: bool,
    /// Wheels whose sweep found lower ground than the ray, or none, and by how much at most.
    pub capped: u32,
    pub capped_by: f64,
    /// Sweeps that started inside something, and ones that did not converge.
    pub inside: u32,
    pub failed: u32,
}

pub struct Sim {
    pub world: PhysicsWorld,
    pub cars: Vec<Driven>,
    /// The ground's colliders by column, and the shapes that were built for them.
    pub placed: BTreeMap<(i32, i32), ColliderHandle>,
    /// The place of the local frame in the world, in whole metres.
    pub origin: [i32; 3],
    pub ground: Arc<Ground>,
    pub split: Split,
    /// Whether the frame follows the first car.
    pub moving: bool,
    pub steps: u32,
    pub told: Vec<Told>,
    /// What each car's speed would be after a step without a contact.
    unhindered: Vec<Vector>,
    /// Columns built and taken away since the start, and how often the frame moved.
    pub built: u32,
    pub moved: u32,
}

fn vector(v: [f64; 3]) -> Vector {
    Vector::new(v[0] as Real, v[1] as Real, v[2] as Real)
}
pub fn wide(v: Vector) -> [f64; 3] {
    [v.x as f64, v.y as f64, v.z as f64]
}

/// The collider of a column, in the column's own metres.
pub fn collider(column: &Column) -> Option<ColliderBuilder> {
    if column.triangles.is_empty() {
        return None;
    }
    let points: Vec<Vector> = column.points.iter().map(|&p| vector(p)).collect();
    let flags = TriMeshFlags::FIX_INTERNAL_EDGES | TriMeshFlags::DELETE_DEGENERATE_TRIANGLES;
    let made = ColliderBuilder::trimesh_with_flags(points, column.triangles.clone(), flags).ok()?;
    Some(made.friction(CAR.hull_friction as Real).friction_combine_rule(CoefficientCombineRule::Min))
}

/// Where a wheel's middle is on the body at rest.
fn hub(i: usize) -> [f64; 3] {
    let side = if i.is_multiple_of(2) { 1.0 } else { -1.0 };
    let ahead = if i < 2 { 1.0 } else { -1.0 };
    [side * CAR.half_track, CAR.radius, ahead * CAR.half_base]
}
/// The mass a wheel carries at rest.
fn carried(i: usize) -> f64 {
    let front = 0.5 + CAR.centre[2] / (2.0 * CAR.half_base);
    CAR.mass * if i < 2 { front } else { 1.0 - front } / 2.0
}
fn omega(i: usize) -> f64 {
    std::f64::consts::TAU * CAR.spring_hz[i / 2]
}
/// How far a spring is pressed in at rest.
pub fn sag(i: usize) -> f64 {
    GRAVITY / omega(i).powi(2)
}

/// The brush of a tread bent by `x`, by the bend at which nothing sticks any more.
fn brush(x: Real) -> Real {
    if x >= 1.0 { 1.0 } else { x * (3.0 - 3.0 * x + x * x) }
}

impl Sim {
    pub fn new(ground: Arc<Ground>, split: Split, steps: u32) -> Self {
        let mut world = PhysicsWorld::new();
        world.gravity = Vector::new(0.0, -GRAVITY as Real, 0.0);
        world.integration_parameters.dt = (1.0 / TICKS / f64::from(steps)) as Real;
        Self {
            world,
            cars: Vec::new(),
            placed: BTreeMap::new(),
            origin: [0; 3],
            ground,
            split,
            moving: false,
            steps,
            told: Vec::new(),
            unhindered: Vec::new(),
            built: 0,
            moved: 0,
        }
    }

    /// Puts a car down with its origin at a place of the world, leaned as the ground is.
    pub fn add(&mut self, at: [f64; 3], yaw: f64, up: [f64; 3]) {
        if self.cars.is_empty() && self.placed.is_empty() && self.origin == [0; 3] {
            self.origin = Self::snapped(at);
        }
        let lean = Rotation::from_rotation_arc(Vector::Y, vector(up).normalize());
        let pose = Pose::from_parts(self.local(at), lean * Rotation::from_rotation_y(yaw as Real));
        let body = self.world.insert_body(RigidBodyBuilder::dynamic().pose(pose).additional_mass_properties(
            MassProperties::new(vector(CAR.centre), CAR.mass as Real, vector(CAR.inertia)),
        ));
        let hull = CAR.hull.map(|[half, middle]| {
            let part = ColliderBuilder::cuboid(half[0] as Real, half[1] as Real, half[2] as Real)
                .translation(vector(middle))
                .density(0.0)
                .friction(CAR.hull_friction as Real);
            self.world.insert_collider(part, Some(body))
        });
        // A wheel's rim at the top of its travel: what meets a wall, and what the car lies on when a tyre is flat.
        let hubs = [0, 1, 2, 3].map(|i| {
            let mut middle = hub(i);
            middle[1] += CAR.bump;
            let part = ColliderBuilder::cylinder((CAR.width / 2.0) as Real, (CAR.radius - CAR.tyre_flat) as Real)
                .position(Pose::from_parts(vector(middle), Self::lying()))
                .density(0.0)
                .friction(0.0)
                .friction_combine_rule(CoefficientCombineRule::Min);
            self.world.insert_collider(part, Some(body))
        });
        let wheels = [0, 1, 2, 3].map(|i| Wheel { strut: sag(i) as Real, ..Wheel::default() });
        self.cars.push(Driven { body, hull, hubs, wheels, steer: 0.0, input: Input::default() });
        self.told.push(Told::default());
        self.unhindered.push(Vector::ZERO);
    }

    /// Rapier's cylinders stand along y; an axle lies along x.
    fn lying() -> Rotation {
        Rotation::from_rotation_z(std::f64::consts::FRAC_PI_2 as Real)
    }

    pub fn snapped(at: [f64; 3]) -> [i32; 3] {
        at.map(|c| (c / f64::from(COLUMN)).floor() as i32 * COLUMN)
    }
    fn local(&self, at: [f64; 3]) -> Vector {
        vector([0, 1, 2].map(|i| at[i] - f64::from(self.origin[i])))
    }
    pub fn body(&self, car: usize) -> &RigidBody {
        &self.world.bodies[self.cars[car].body]
    }
    /// A point of the car's body in the world.
    pub fn at(&self, car: usize, on: [f64; 3]) -> [f64; 3] {
        let p = wide(self.body(car).position() * vector(on));
        [0, 1, 2].map(|i| p[i] + f64::from(self.origin[i]))
    }
    /// The way of the car's own axes in the world: left, up and ahead.
    pub fn axes(&self, car: usize) -> [[f64; 3]; 3] {
        let q = *self.body(car).rotation();
        [Vector::X, Vector::Y, Vector::Z].map(|a| wide(q * a))
    }
    pub fn rotation(&self, car: usize) -> [f64; 4] {
        let q = self.body(car).rotation();
        [q.x as f64, q.y as f64, q.z as f64, q.w as f64]
    }
    pub fn velocity(&self, car: usize, on: [f64; 3]) -> [f64; 3] {
        let body = self.body(car);
        wide(body.velocity_at_point(body.position() * vector(on)))
    }

    /// Whether a wheel's tyre would cut into a whole block on the ground at a column of voxels: how the lone block is
    /// known to have been met. Its height is the untouched ground's, asked of the ground a metre beside it.
    pub fn over(&self, car: usize, wheel: usize, column: [i32; 2]) -> bool {
        let mut middle = hub(wheel);
        middle[1] += self.cars[car].wheels[wheel].strut as f64 - sag(wheel);
        let at = self.at(car, middle);
        let (x, z) = (f64::from(column[0]) * VOXEL, f64::from(column[1]) * VOXEL);
        let near = |c: f64, low: f64| (low - c).max(c - low - VOXEL).max(0.0);
        let level = |dx: f64| self.ground.under(x + VOXEL / 2.0 + dx, z + VOXEL / 2.0, 500.0).map_or(f64::MIN, |h| h.0);
        let top = level(0.0).max(level(1.0).midpoint(level(-1.0)));
        near(at[0], x) < CAR.radius && near(at[2], z) < CAR.width / 2.0 && at[1] - CAR.radius < top - 0.05
    }

    fn place(&self, own: (i32, i32)) -> Vector {
        vector([
            f64::from(own.0 * COLUMN - self.origin[0]),
            f64::from(-self.origin[1]),
            f64::from(own.1 * COLUMN - self.origin[2]),
        ])
    }

    /// Sets a car going along its own axis at a speed, its wheels rolling with it.
    /// Lifts a car to another place, level and with its springs at rest, and sends it off.
    pub fn put(&mut self, car: usize, at: [f64; 3], yaw: f64, speed: f64) {
        let pose = Pose::from_parts(self.local(at), Rotation::from_rotation_y(yaw as Real));
        let handle = self.cars[car].body;
        self.world.bodies[handle].set_position(pose, true);
        self.cars[car].wheels = [0, 1, 2, 3].map(|i| Wheel { strut: sag(i) as Real, ..Wheel::default() });
        self.launch(car, speed);
    }
    pub fn launch(&mut self, car: usize, speed: f64) {
        let way = self.axes(car)[2].map(|c| c * speed);
        let handle = self.cars[car].body;
        self.world.bodies[handle].set_linvel(vector(way), true);
        self.world.bodies[handle].set_angvel(Vector::ZERO, true);
        for wheel in &mut self.cars[car].wheels {
            wheel.spin = (speed / CAR.radius) as Real;
        }
    }

    /// Moves the frame to the first car, builds the columns round the cars and takes away what lies behind them.
    pub fn follow(&mut self) {
        let mut changed = false;
        if self.moving && !self.cars.is_empty() {
            let to = Self::snapped(self.at(0, [0.0; 3]));
            if to != self.origin {
                let by = vector([0, 1, 2].map(|i| f64::from(self.origin[i] - to[i])));
                self.origin = to;
                self.moved += 1;
                changed = true;
                for car in &self.cars {
                    let body = &mut self.world.bodies[car.body];
                    let at = body.translation() + by;
                    body.set_translation(at, true);
                }
                for (&own, &handle) in &self.placed {
                    let at = self.place(own);
                    self.world.colliders[handle].set_translation(at);
                }
            }
        }
        if self.split == Split::One {
            if self.placed.is_empty() {
                let mut whole = Column::default();
                for (&(x, z), column) in &self.ground.columns {
                    let base = whole.points.len() as u32;
                    let low = [f64::from(x * COLUMN), 0.0, f64::from(z * COLUMN)];
                    whole.points.extend(column.points.iter().map(|p| [0, 1, 2].map(|i| p[i] + low[i])));
                    whole.triangles.extend(column.triangles.iter().map(|t| t.map(|i| i + base)));
                }
                self.insert((0, 0), &whole);
                changed = true;
            }
        } else {
            let own: Vec<(i32, i32)> = (0..self.cars.len())
                .map(|c| {
                    let at = self.at(c, [0.0; 3]);
                    ((at[0] / f64::from(COLUMN)).floor() as i32, (at[2] / f64::from(COLUMN)).floor() as i32)
                })
                .collect();
            let gone: Vec<(i32, i32)> = self
                .placed
                .keys()
                .copied()
                .filter(|k| own.iter().all(|c| (c.0 - k.0).abs() > 2 || (c.1 - k.1).abs() > 2))
                .collect();
            for key in gone {
                self.lift(key);
                changed = true;
            }
            let ground = Arc::clone(&self.ground);
            for (x, z) in own {
                for key in (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (x + dx, z + dz))) {
                    if let (false, Some(column)) = (self.placed.contains_key(&key), ground.columns.get(&key)) {
                        self.insert(key, column);
                        changed = true;
                    }
                }
            }
        }
        if changed {
            self.see();
        }
    }

    fn insert(&mut self, key: (i32, i32), column: &Column) {
        let Some(made) = collider(column) else { return };
        let at = self.place(key);
        let handle = self.world.insert_collider(made.translation(at), None);
        self.placed.insert(key, handle);
        self.built += 1;
    }
    fn lift(&mut self, key: (i32, i32)) {
        if let Some(handle) = self.placed.remove(&key) {
            self.world.remove_collider(handle);
        }
    }

    /// Puts another ground in the place of this one, and builds anew the columns that differ under the cars.
    pub fn edit(&mut self, ground: Arc<Ground>) {
        let old = std::mem::replace(&mut self.ground, ground);
        let keys: Vec<(i32, i32)> = self.placed.keys().copied().collect();
        for key in keys {
            let (a, b) = (old.columns.get(&key), self.ground.columns.get(&key));
            let same = match (a, b) {
                (Some(a), Some(b)) => a.points == b.points && a.triangles == b.triangles,
                _ => a.is_none() && b.is_none(),
            };
            if !same {
                self.lift(key);
            }
        }
        self.follow();
    }

    /// Builds every column anew from the same ground, as an edit that changes nothing would.
    pub fn rebuild(&mut self) {
        let keys: Vec<(i32, i32)> = self.placed.keys().copied().collect();
        for key in keys {
            self.lift(key);
        }
        self.follow();
    }

    /// The whole of the physics with the cars as bytes, and with it a drive that goes on from them.
    pub fn save(&self) -> Vec<u8> {
        bincode::serialize(&(&self.world, &self.cars, &self.placed, &self.origin)).expect("the world takes to bytes")
    }
    pub fn load(bytes: &[u8], ground: Arc<Ground>, steps: u32) -> Self {
        let mut sim = Self::new(ground, Split::Columns, steps);
        (sim.world, sim.cars, sim.placed, sim.origin) = bincode::deserialize(bytes).expect("the bytes of a save");
        sim.told = vec![Told::default(); sim.cars.len()];
        sim.unhindered = vec![Vector::ZERO; sim.cars.len()];
        sim
    }

    /// What mork itself would keep of the cars: where each is, how it moves and its wheels.
    pub fn save_cars(&self) -> Vec<u8> {
        let cars: Vec<_> = self
            .cars
            .iter()
            .map(|car| {
                let body = &self.world.bodies[car.body];
                (*body.position(), body.linvel(), body.angvel(), car.wheels, car.steer)
            })
            .collect();
        bincode::serialize(&(&self.origin, cars)).expect("the cars take to bytes")
    }
    pub fn load_cars(bytes: &[u8], ground: Arc<Ground>, steps: u32) -> Self {
        type Kept = ([i32; 3], Vec<(Pose, Vector, AngVector, [Wheel; 4], Real)>);
        let (origin, cars): Kept = bincode::deserialize(bytes).expect("the bytes of a save");
        let mut sim = Self::new(ground, Split::Columns, steps);
        sim.origin = origin;
        for (i, (pose, linear, angular, wheels, steer)) in cars.into_iter().enumerate() {
            sim.add([0.0; 3], 0.0, [0.0, 1.0, 0.0]);
            let handle = sim.cars[i].body;
            // A new body has no mass of its own until Rapier's next step, and our pushes come before that.
            let PhysicsWorld { bodies, colliders, .. } = &mut sim.world;
            let body = &mut bodies[handle];
            body.recompute_mass_properties_from_colliders(colliders);
            body.set_position(pose, true);
            body.set_linvel(linear, true);
            body.set_angvel(angular, true);
            sim.cars[i].wheels = wheels;
            sim.cars[i].steer = steer;
        }
        sim
    }

    /// Lays the first car on another side and sets it sliding, its wheels off: how the hull alone meets the ground.
    pub fn topple(&mut self, lean: f64, lift: f64, way: [f64; 3]) {
        let handle = self.cars[0].body;
        let body = &mut self.world.bodies[handle];
        let turn = *body.rotation() * Rotation::from_rotation_z(lean as Real);
        let at = body.center_of_mass() + Vector::Y * lift as Real;
        body.set_position(Pose::from_parts(at - turn * vector(CAR.centre), turn), true);
        body.set_linvel(vector(way), true);
        body.set_angvel(Vector::ZERO, true);
    }

    /// Rapier's queries find a new collider once its collisions are looked for again, not when it is put in.
    fn see(&mut self) {
        self.world.detect_collisions(&(), &());
    }

    pub fn tick(&mut self) {
        self.follow();
        for told in &mut self.told {
            *told = Told::default();
        }
        for _ in 0..self.steps {
            self.step();
        }
    }

    /// One step of physics, with every car's wheels read before anything is pushed.
    pub fn step(&mut self) {
        self.push();
        self.world.step();
        self.tell();
    }

    /// Our own half of a step: the wheels' sweeps and what the cars are pushed with.
    pub fn push(&mut self) {
        let dt = self.world.integration_parameters.dt;
        for c in 0..self.cars.len() {
            let Pushes { force, torque, wheels, steer, told } = self.pushes(c, dt);
            let car = &mut self.cars[c];
            car.wheels = wheels;
            car.steer = steer;
            let body = &mut self.world.bodies[car.body];
            body.reset_forces(false);
            body.reset_torques(false);
            body.add_force(force, true);
            body.add_torque(torque, true);
            self.unhindered[c] = body.linvel() + (self.world.gravity + force / CAR.mass as Real) * dt;
            let all = &mut self.told[c];
            all.capped += told.capped;
            all.capped_by = all.capped_by.max(told.capped_by);
            all.inside += told.inside;
            all.failed += told.failed;
        }
    }

    /// What Rapier's half did to the cars.
    pub fn tell(&mut self) {
        for c in 0..self.cars.len() {
            let car = &self.cars[c];
            let by = (self.world.bodies[car.body].linvel() - self.unhindered[c]).length() as f64;
            let touches = |handle: &ColliderHandle| {
                self.world.contact_pairs_with(*handle).any(|p| p.total_impulse_magnitude() > 0.0)
            };
            let (hull, hub) = (car.hull.iter().any(&touches), car.hubs.iter().any(&touches));
            let told = &mut self.told[c];
            if hull || hub {
                told.struck += by;
            }
            told.hull |= hull;
            told.hub |= hub;
        }
    }

    /// Finds the ground under a wheel: the cylinder's sweep, capped by a ray under the hub.
    fn contact(&self, c: usize, i: usize, steer: Real, told: &mut Told) -> Option<Contact> {
        let car = &self.cars[c];
        let pose = *self.world.bodies[car.body].position();
        let up = pose.rotation * Vector::Y;
        let mut start = hub(i);
        start[1] += CAR.bump + HEADROOM;
        let start = pose * vector(start);
        let turn = pose.rotation * Rotation::from_rotation_y(steer);
        let axle = turn * Vector::X;
        let radius = CAR.radius as Real;
        let free = (CAR.bump + HEADROOM + sag(i)) as Real;
        let queries = self.world.query_pipeline_with_filter(QueryFilter::default().exclude_rigid_body(car.body));
        let shape = Cylinder::new((CAR.width / 2.0) as Real, radius);
        let options = ShapeCastOptions {
            max_time_of_impact: free,
            target_distance: 0.0,
            stop_at_penetration: true,
            compute_impact_geometry_on_penetration: false,
        };
        let swept = queries.cast_shape(&Pose::from_parts(start, turn * Self::lying()), -up, &shape, options).and_then(
            |(_, hit)| {
                if hit.status == ShapeCastStatus::PenetratingOrWithinTargetDist || hit.time_of_impact <= 0.0 {
                    told.inside += 1;
                    return None;
                }
                if hit.status != ShapeCastStatus::Converged {
                    told.failed += 1;
                }
                if hit.normal1.dot(up) < WALL {
                    return None;
                }
                let middle = start - up * hit.time_of_impact;
                // The tyre's crown bears, wherever along its breadth the sweep says it touches.
                let point = hit.witness1 - axle * (hit.witness1 - middle).dot(axle);
                Some(Contact { point, normal: hit.normal1, reach: free - hit.time_of_impact })
            },
        );
        let under = queries.cast_ray_and_get_normal(&Ray::new(start, -up), free + radius, true).and_then(|(_, hit)| {
            (hit.normal.dot(up) >= WALL).then(|| Contact {
                point: start - up * hit.time_of_impact,
                normal: hit.normal,
                reach: free + radius - hit.time_of_impact,
            })
        });
        match (swept, under) {
            (Some(s), Some(u)) if u.reach > s.reach + 1e-3 => {
                told.capped += 1;
                told.capped_by = told.capped_by.max((u.reach - s.reach) as f64);
                Some(u)
            }
            (None, Some(u)) => {
                if u.reach > 1e-3 {
                    told.capped += 1;
                }
                Some(u)
            }
            (swept, _) => swept,
        }
    }

    /// What the wheels and the air push the car with over a step.
    fn pushes(&self, c: usize, dt: Real) -> Pushes {
        let r = |x: f64| x as Real;
        let car = &self.cars[c];
        let input = car.input;
        let body = &self.world.bodies[car.body];
        let (rotation, centre) = (*body.rotation(), body.center_of_mass());
        let up = rotation * Vector::Y;
        let mut told = Told::default();
        let mut wheels = car.wheels;
        let ahead = car.wheels.iter().map(|w| w.spin).sum::<Real>() / 4.0;

        // The front wheels turn about one point on the rear axle's line.
        let asked = r(input.steer.clamp(-CAR.steer, CAR.steer));
        let steer = car.steer + (asked - car.steer).clamp(-r(CAR.steer_speed) * dt, r(CAR.steer_speed) * dt);
        for (i, wheel) in wheels.iter_mut().take(2).enumerate() {
            let side = if i == 0 { 1.0 } else { -1.0 };
            let (base, track) = (r(2.0 * CAR.half_base), r(CAR.half_track));
            let bend = steer.tan() / base;
            wheel.steer = (base * bend / (1.0 - side * track * bend)).atan();
        }
        let contacts = [0, 1, 2, 3].map(|i| self.contact(c, i, wheels[i].steer, &mut told));

        // The springs: the hub is without mass, so the strut takes the length at which it bears what the tyre does.
        let mut presses: [Real; 4] = [0.0; 4];
        for i in 0..4 {
            let wheel = &mut wheels[i];
            let reach = contacts[i].map_or(Real::MIN, |c| c.reach);
            let rate = r(carried(i) * omega(i).powi(2));
            let critical = r(2.0 * carried(i) * omega(i));
            let most = r(sag(i) + CAR.bump);
            let partner = wheels_strut(&car.wheels, i);
            let spring = |x: Real| {
                let rubber = (x - (most - r(CAR.rubber))).max(0.0) * r(CAR.rubber_rate);
                rate * x + rubber + r(CAR.bar[i / 2]) * (x - partner)
            };
            let damper = |v: Real| {
                let rate = critical * r(CAR.damping[usize::from(v < 0.0)]);
                let knee = r(CAR.damper_knee);
                let much = v.abs();
                let force = if much < knee { much } else { knee + (much - knee) * r(CAR.damper_blown) };
                rate * force * v.signum()
            };
            let tyre = |x: Real| (reach - x).max(0.0) * r(CAR.tyre_rate);
            let old = wheel.strut;
            let over = |x: Real| spring(x) + damper((x - old) / dt) - tyre(x);
            let (mut low, mut high): (Real, Real) = (0.0, most);
            if over(low) >= 0.0 {
                high = low;
            } else if over(high) <= 0.0 {
                low = high;
            }
            for _ in 0..24 {
                let mid = low.midpoint(high);
                if over(mid) > 0.0 { high = mid } else { low = mid }
            }
            wheel.strut = low.midpoint(high);
            presses[i] = tyre(wheel.strut);
        }

        // The tyres, each by its own slip.
        let mut force = -body.linvel() * body.linvel().length() * r(CAR.air);
        let mut torque = Vector::ZERO;
        let wide_open = r(input.throttle.clamp(0.0, 1.0));
        let speed = (ahead * r(CAR.radius)).abs();
        let fade = ((r(CAR.top) - speed) / 1.0).clamp(0.0, 1.0);
        let pull = r(CAR.pull).min(r(CAR.power) / speed.max(1.0)) * fade * wide_open;
        let drag = if wide_open > 0.0 { 0.0 } else { r(CAR.engine_brake) * (ahead / 10.0).clamp(-1.0, 1.0) };
        for i in 0..4 {
            let wheel = &mut wheels[i];
            let radius = r(CAR.radius);
            let inertia = r(CAR.wheel_inertia);
            let mut load = 0.0;
            let (mut rolling, mut across) = (0.0, 0.0);
            let mut frame = None;
            if let Some(contact) = contacts[i].filter(|_| presses[i] > 0.0) {
                load = presses[i] / contact.normal.dot(up).max(WALL);
                let axle = rotation * (Rotation::from_rotation_y(wheel.steer) * Vector::X);
                let along = axle.cross(contact.normal).normalize();
                let left = contact.normal.cross(along);
                let v = body.velocity_at_point(contact.point);
                (rolling, across) = (v.dot(along), v.dot(left));
                frame = Some((contact, along, left));
            }
            wheel.load = load;
            wheel.on = load > 0.0;
            let slide = (wheel.spin * radius - rolling).hypot(across);
            let grip = r(CAR.grip) - r(CAR.grip - CAR.grip_sliding) * (slide / r(CAR.sliding_at)).min(1.0);
            // The bend at which the whole tread slides.
            let full = 3.0 * r(CAR.relaxation) * grip / r(CAR.slip_rate);
            let renewed = 1.0 + wheel.spin.abs() * radius * dt / r(CAR.relaxation);
            let standing = r(CAR.tread_damping * 2.0) * (r(CAR.slip_rate / CAR.relaxation / GRAVITY)).sqrt()
                / (1.0 + rolling.abs())
                * load;
            let bent = |spin: Real| {
                let mut tread = [
                    (wheel.tread[0] + (spin * radius - rolling) * dt) / renewed,
                    (wheel.tread[1] - across * dt) / renewed,
                ];
                let long = tread[0].hypot(tread[1]);
                if long > full {
                    tread = tread.map(|t| t * full / long);
                }
                let bend = tread[0].hypot(tread[1]);
                let much = grip * load * brush(bend / full);
                let mut push = if bend > 0.0 { tread.map(|t| t / bend * much) } else { [0.0; 2] };
                push[0] += standing * (spin * radius - rolling);
                push[1] -= standing * across;
                let whole = push[0].hypot(push[1]);
                if whole > grip * load {
                    push = push.map(|p| p * grip * load / whole);
                }
                (tread, push)
            };
            let drive = pull * radius / 4.0 - drag / 4.0;
            let mut hold = r(input.brake.clamp(0.0, 1.0) * CAR.brakes[i / 2]) + r(CAR.rolling) * load * radius;
            if input.handbrake && i >= 2 {
                hold += r(CAR.handbrake);
            }
            let left_over = |spin: Real| {
                let locked = (r(CAR.lock) * (ahead - spin)).clamp(-r(CAR.lock_most), r(CAR.lock_most));
                inertia * (spin - wheel.spin) / dt - drive - locked + radius * bent(spin).1[0]
            };
            // The brakes hold against either way: with them the wheel stands if they can bear what is left over.
            let at_rest = left_over(0.0);
            let spin = if at_rest.abs() <= hold {
                0.0
            } else {
                let way = -at_rest.signum();
                let most =
                    wheel.spin.abs() + (drive.abs() + r(CAR.lock_most) + hold + radius * grip * load) * dt / inertia;
                let (mut low, mut high): (Real, Real) = (0.0, most);
                for _ in 0..32 {
                    let mid = low.midpoint(high);
                    if (left_over(way * mid) + way * hold) * way > 0.0 { high = mid } else { low = mid }
                }
                way * low.midpoint(high)
            };
            let (tread, push) = bent(spin);
            wheel.spin = spin;
            wheel.turned = (wheel.turned + spin * dt) % r(std::f64::consts::TAU);
            wheel.tread = if frame.is_some() { tread } else { [0.0; 2] };
            if let Some((contact, along, left)) = frame {
                let all = contact.normal * load + along * push[0] + left * push[1];
                force += all;
                torque += (contact.point - centre).cross(all);
            }
        }
        Pushes { force, torque, wheels, steer, told }
    }
}

/// How far the spring of the axle's other wheel is pressed in.
fn wheels_strut(wheels: &[Wheel; 4], i: usize) -> Real {
    wheels[i ^ 1].strut
}
