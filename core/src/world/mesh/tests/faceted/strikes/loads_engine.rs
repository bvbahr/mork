// Rapier for the loads test, in the precision of the module that includes this: one world with the ground's chunks
// and many bodies, the cars on four rays each.

use super::super::geom::V;
use super::super::loads::{Body, Contacts, Kind, Many};
use super::super::{Options, Triangles};
use super::engine::{pose, shape, vector, wide};
use super::rapier::math::{Real, Vector};
use super::rapier::prelude::*;

const CAR_HALF: [Real; 3] = [2.2, 0.6, 0.9];
const CAR_MASS: Real = 1200.0;
const CRATE_HALF: Real = 0.25;
const CRATE_MASS: f64 = 30.0;
const FRICTION: Real = 0.5;
/// Where the rays begin on the body, and their length with a wheel hanging free.
const MOUNT: [f64; 3] = [1.5, -0.3, 0.75];
const RAY: Real = 0.7;
/// The springs' own frequency, Hz, and the share of the critical damping.
const SPRING_HZ: f64 = 1.5;
const DAMPING: Real = 0.35;
const GRIP: Real = 0.8;
/// Ground that faces further from the body's up than this holds no wheel up.
const WALL: Real = 0.35;

struct Car {
    body: RigidBodyHandle,
    /// The speed it is driven at along its heading; `None` while it is parked.
    speed: Option<Real>,
    /// How far each tread is bent while parked, along and across.
    tread: [[Real; 2]; 4],
}

struct World {
    world: PhysicsWorld,
    bodies: Vec<RigidBodyHandle>,
    cars: Vec<Car>,
    /// Where each body was when it last had moved 5 cm or 3 degrees, and for how many ticks it has not since.
    still: Vec<(Pose, u32)>,
    options: Options,
}

pub(in super::super) fn new(options: Options) -> Box<dyn Many> {
    let mut world = PhysicsWorld::new();
    world.gravity = Vector::new(0.0, -9.81, 0.0);
    if let Some(hertz) = options.stiff {
        world.integration_parameters.static_contact_softness.natural_frequency = hertz as Real;
    }
    if options.no_reuse {
        world.integration_parameters.normalized_contact_recycle_distance = 0.0;
    }
    world.integration_parameters.dt = (1.0 / 30.0 / f64::from(options.substeps)) as Real;
    Box::new(World { world, bodies: Vec::new(), cars: Vec::new(), still: Vec::new(), options })
}

/// Which body a collider is of, counted from one; the ground's are zero.
fn of(world: &PhysicsWorld, collider: ColliderHandle) -> Option<usize> {
    (world.colliders[collider].user_data as usize).checked_sub(1)
}

impl World {
    fn ray(&self, from: Vector, way: Vector, most: Real) -> Option<(Real, Vector)> {
        let queries = self.world.query_pipeline_with_filter(QueryFilter::only_fixed());
        let hit = queries.cast_ray_and_get_normal(&Ray::new(from, way), most, true);
        hit.map(|(_, hit)| (hit.time_of_impact, hit.normal))
    }

    /// The springs, dampers and tyres of car `c` over a step.
    fn car_wheels(&mut self, c: usize, dt: Real) {
        let car = &self.cars[c];
        let (handle, speed) = (car.body, car.speed);
        let body = &self.world.bodies[handle];
        // A parked car that sleeps is left to sleep.
        if speed.is_none() && body.is_sleeping() {
            return;
        }
        let at = *body.position();
        let up = at.rotation * Vector::Y;
        let ahead = at.rotation * Vector::X;
        let omega = (std::f64::consts::TAU * SPRING_HZ) as Real;
        let carried = CAR_MASS / 4.0;
        let (rate, damper) = (carried * omega * omega, 2.0 * DAMPING * carried * omega);
        let mut pushes = [(Vector::ZERO, Vector::ZERO); 4];
        let mut tread = car.tread;
        for (i, (push, tread)) in pushes.iter_mut().zip(&mut tread).enumerate() {
            let mount = [
                if i < 2 { MOUNT[0] } else { -MOUNT[0] },
                MOUNT[1],
                if i % 2 == 0 { MOUNT[2] } else { -MOUNT[2] },
            ];
            let from = at * vector(mount);
            let Some((far, normal)) = self.ray(from, -up, RAY).filter(|(_, normal)| normal.dot(up) >= WALL) else {
                *tread = [0.0; 2];
                continue;
            };
            let point = from - up * far;
            let load = (rate * (RAY - far) - damper * body.velocity_at_point(from).dot(up)).max(0.0);
            let along = (ahead - normal * ahead.dot(normal)).normalize_or_zero();
            let left = normal.cross(along);
            let v = body.velocity_at_point(point);
            let v = [v.dot(along), v.dot(left)];
            let grip = GRIP * load;
            let mut force = if let Some(speed) = speed {
                // Across, the tyre holds the car to its course; along, it is pulled to its speed.
                *tread = [0.0; 2];
                [(speed - v[0]) * carried / 0.2, -v[1] * carried / 0.05]
            } else {
                // A parked tyre's tread is a spring, so that the car stands on a slope and can sleep.
                // Soft, as at 2 steps a tick a spring of 3 Hz rocks a parked car until it walks.
                let hold = (std::f64::consts::TAU * 1.5) as Real;
                let (bend, damp) = (carried * hold * hold, 2.0 * carried * hold);
                std::array::from_fn(|k| {
                    tread[k] += v[k] * dt;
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
            *push = (up * load + along * force[0] + left * force[1], point);
        }
        self.cars[c].tread = tread;
        let wake = speed.is_some();
        let body = &mut self.world.bodies[handle];
        body.reset_forces(false);
        body.reset_torques(false);
        for (force, point) in pushes {
            body.add_force_at_point(force, point, wake);
        }
    }
}

impl Many for World {
    fn ground(&mut self, mesh: &Triangles) {
        let made = ColliderBuilder::new(shape(mesh, self.options)).friction(FRICTION).restitution(0.0);
        self.world.insert_collider(made, None);
    }

    fn seal(&mut self) {
        self.world.detect_collisions(&(), &());
    }

    fn height(&self, x: f64, z: f64) -> Option<f64> {
        let from = vector([x, 60.0, z]);
        self.ray(from, -Vector::Y, 100.0).map(|(far, _)| 60.0 - far as f64)
    }

    fn add(&mut self, kind: Kind, at: V) {
        let body = RigidBodyBuilder::dynamic().pose(pose(at, [0.0, 0.0, 0.0, 1.0])).ccd_enabled(true);
        let made = match kind {
            Kind::Car => ColliderBuilder::cuboid(CAR_HALF[0], CAR_HALF[1], CAR_HALF[2]).mass(CAR_MASS),
            Kind::Crate => ColliderBuilder::cuboid(CRATE_HALF, CRATE_HALF, CRATE_HALF).mass(CRATE_MASS as Real),
        };
        let made = made.friction(FRICTION).restitution(0.0).user_data(self.bodies.len() as u128 + 1);
        let handle = self.world.insert_body(body);
        self.world.insert_collider(made, Some(handle));
        if self.options.forced_sweep {
            let groups = if self.options.mute { InteractionGroups::none() } else { InteractionGroups::all() };
            let speck = ColliderBuilder::ball(self.options.speck as Real).density(0.0).collision_groups(groups);
            let speck = speck.user_data(self.bodies.len() as u128 + 1);
            self.world.insert_collider(speck, Some(handle));
        }
        if matches!(kind, Kind::Car) {
            self.cars.push(Car { body: handle, speed: None, tread: [[0.0; 2]; 4] });
        }
        self.bodies.push(handle);
        self.still.push((pose(at, [0.0, 0.0, 0.0, 1.0]), 0));
    }

    fn put(&mut self, id: usize, at: V, yaw: f64, velocity: V) {
        let (sin, cos) = (yaw / 2.0).sin_cos();
        let body = &mut self.world.bodies[self.bodies[id]];
        body.set_position(pose(at, [0.0, sin, 0.0, cos]), true);
        body.set_linvel(vector(velocity), true);
        body.set_angvel(Vector::ZERO, true);
        body.reset_forces(false);
        body.reset_torques(false);
        if let Some(car) = self.cars.get_mut(id) {
            car.tread = [[0.0; 2]; 4];
        }
    }

    fn drive(&mut self, car: usize, speed: Option<f64>) {
        self.cars[car].speed = speed.map(|s| s as Real);
        self.world.bodies[self.cars[car].body].wake_up(true);
    }

    fn wheels(&mut self) {
        let dt = self.world.integration_parameters.dt;
        for c in 0..self.cars.len() {
            self.car_wheels(c, dt);
        }
    }

    fn step(&mut self) {
        self.world.step();
    }

    fn doze(&mut self) {
        if !self.options.own_sleep {
            return;
        }
        for (id, (&handle, (was, ticks))) in self.bodies.iter().zip(&mut self.still).enumerate() {
            let body = &mut self.world.bodies[handle];
            if body.is_sleeping() || self.cars.get(id).is_some_and(|car| car.speed.is_some()) {
                *ticks = 0;
                continue;
            }
            let at = *body.position();
            let turned = [Vector::X, Vector::Y].map(|a| (at.rotation * a).dot(was.rotation * a));
            if (at.translation - was.translation).length() > 0.05 || turned.iter().any(|&t| t < 0.9986) {
                (*was, *ticks) = (at, 0);
                continue;
            }
            *ticks += 1;
            if *ticks >= 90 {
                // The engine's own word for putting a body to rest: no clock is read, the ticks above are counted.
                body.sleep(); // wall: count
                *ticks = 0;
            }
        }
    }

    fn body(&self, id: usize) -> Body {
        let body = &self.world.bodies[self.bodies[id]];
        let at = body.position();
        Body {
            at: wide(at.translation),
            axes: [Vector::X, Vector::Y, Vector::Z].map(|a| wide(at.rotation * a)),
            velocity: wide(body.linvel()),
            sleeping: body.is_sleeping(),
        }
    }

    fn contacts(&self) -> Contacts {
        let mut told = Contacts::default();
        for pair in self.world.contact_pairs().filter(|pair| pair.has_any_active_contact()) {
            told.pairs += 1;
            let (a, b) = (of(&self.world, pair.collider1), of(&self.world, pair.collider2));
            let car = |id: Option<usize>| id.filter(|&id| id < self.cars.len());
            for id in [car(a), car(b)].into_iter().flatten() {
                told.cars |= 1 << id;
            }
            if let (Some(a), Some(b)) = (a, b) {
                let awake = |id: usize| !self.world.bodies[self.bodies[id]].is_sleeping();
                told.moving |= awake(a) || awake(b);
                // A car against a body that is none.
                for (one, other) in [(a, b), (b, a)] {
                    if one < self.cars.len() && other >= self.cars.len() {
                        told.cars_on_crates |= 1 << one;
                    }
                }
            }
        }
        told
    }
}
