// Rapier, in the precision of the module that includes this: one world with one body in it.

use super::super::geom::{Kind, Quat, V, WHEEL};
use super::super::{Options, Sim, State, Triangles};
use super::rapier::math::{AngVector, Pose, Real, Rotation, Vector};
use super::rapier::prelude::*;

pub(super) fn vector(v: V) -> Vector {
    Vector::new(v[0] as Real, v[1] as Real, v[2] as Real)
}

pub(super) fn wide(v: Vector) -> V {
    [v.x as f64, v.y as f64, v.z as f64]
}

pub(super) fn pose(at: V, q: Quat) -> Pose {
    let q = q.map(|c| c as Real);
    Pose::from_parts(vector(at), Rotation::from_xyzw(q[0], q[1], q[2], q[3]).normalize())
}

fn flags(options: Options) -> TriMeshFlags {
    let edges = if options.two_sided {
        TriMeshFlags::FIX_INTERNAL_EDGES_TWO_SIDED
    } else {
        TriMeshFlags::FIX_INTERNAL_EDGES
    };
    edges | TriMeshFlags::DELETE_DEGENERATE_TRIANGLES
}

/// `v` as far out as the run is.
fn out(v: V, options: Options) -> V {
    [v[0] + options.far, v[1], v[2] + options.far]
}

pub(super) fn shape(mesh: &Triangles, options: Options) -> SharedShape {
    let parted;
    let mesh = match options.parted {
        None => mesh,
        Some(none) => {
            parted = mesh.parted(none);
            &parted
        }
    };
    let here = Options { far: if options.placed { 0.0 } else { options.far }, ..options };
    let points: Vec<Vector> = mesh.points.iter().map(|&p| vector(out(p, here))).collect();
    SharedShape::trimesh_with_flags(points, mesh.indices.clone(), flags(options)).expect("a mesh with triangles")
}

/// The group the ground is of, so that a car's box can leave it out.
pub(super) const GROUND: Group = Group::GROUP_1;

/// How far from the ground a car's box, moved as far as a tick takes it, must stay to be clear of it, in metres.
const CLEAR: Real = 0.1;

/// How far another body can come within a tick, in metres: 40 m/s. One nearer than this may push the car by more than
/// the margin within a single step, before it is looked again.
const REACH: Real = 1.35;

/// Whether each car's box is clear of the ground and of every other body, asked once a tick, and again when a push has
/// changed its way.
#[derive(Clone, Copy, Default)]
pub(super) struct Look {
    steps_left: u32,
    velocity: Vector,
    spin: AngVector,
    clear: bool,
}

impl Look {
    /// Before a step: leaves the ground out for the box of `handle`, of `half`, as long as it stays clear of it.
    pub(super) fn step(&mut self, world: &mut PhysicsWorld, handle: RigidBodyHandle, half: Vector, steps: u32) {
        let body = &world.bodies[handle];
        // One that sleeps is asked for the ground, as whatever wakes it may push it in the same step.
        if body.is_sleeping() {
            self.steps_left = 0;
            self.set(world, handle, false);
            return;
        }
        let tick = world.integration_parameters.dt * steps as Real;
        let (velocity, spin) = (body.linvel(), body.angvel());
        // What a push adds to the way within the tick is within half the margin, or it is looked again.
        let turned_by = (spin - self.spin).length() * half.length();
        let pushed = self.clear && ((velocity - self.velocity).length() + turned_by) * tick > CLEAR / 2.0;
        if self.steps_left > 0 && !pushed {
            self.steps_left -= 1;
            return;
        }
        let at = *body.position();
        let way = velocity * tick;
        let along = at.rotation.inverse() * way;
        let turned = spin.length() * tick * half.length();
        let grown = half + along.abs() * 0.5 + Vector::splat(CLEAR + turned);
        let middle = Pose::from_parts(at.translation + way * 0.5, at.rotation);
        let queries = world.query_pipeline_with_filter(QueryFilter::only_fixed());
        let clear = queries.intersect_shape(middle, &Cuboid::new(grown)).next().is_none() && {
            let others = world.query_pipeline_with_filter(QueryFilter::only_dynamic().exclude_rigid_body(handle));
            others.intersect_shape(middle, &Cuboid::new(grown + Vector::splat(REACH))).next().is_none()
        };
        (self.steps_left, self.velocity, self.spin) = (steps - 1, velocity, spin);
        self.set(world, handle, clear);
    }

    /// Leaves the ground out for the box of `handle`, or not.
    fn set(&mut self, world: &mut PhysicsWorld, handle: RigidBodyHandle, clear: bool) {
        if clear != self.clear {
            self.clear = clear;
            let hull = world.bodies[handle].colliders()[0];
            let filter = if clear { Group::ALL.difference(GROUND) } else { Group::ALL };
            let groups = InteractionGroups::new(Group::ALL, filter, InteractionTestMode::And);
            world.colliders[hull].set_collision_groups(groups);
        }
    }
}

pub(super) fn of_the_ground() -> InteractionGroups {
    InteractionGroups::new(GROUND, Group::ALL, InteractionTestMode::And)
}

struct World {
    world: PhysicsWorld,
    /// The body's box, where it is a car's.
    hull: Option<Vector>,
    kind: Kind,
    look: Look,
    body: Option<RigidBodyHandle>,
    fixed: Vec<ColliderHandle>,
    options: Options,
    friction: f64,
}

pub(in super::super) fn new(options: Options, friction: f64, gravity: bool) -> Box<dyn Sim> {
    let mut world = PhysicsWorld::new();
    world.gravity = Vector::new(0.0, if gravity { -9.81 } else { 0.0 }, 0.0);
    if let Some(hertz) = options.stiff {
        world.integration_parameters.static_contact_softness.natural_frequency = hertz as Real;
    }
    if options.no_reuse {
        world.integration_parameters.normalized_contact_recycle_distance = 0.0;
    }
    if let Some(passes) = options.passes {
        world.integration_parameters.num_solver_iterations = passes;
    }
    world.integration_parameters.dt = (1.0 / 30.0 / f64::from(options.substeps)) as Real;
    Box::new(World { world, hull: None, kind: Kind::Crate, look: Look::default(), body: None, fixed: Vec::new(), options, friction })
}

impl World {
    fn fixed(&mut self, collider: ColliderBuilder) -> usize {
        let made = collider.friction(self.friction as Real).restitution(0.0).collision_groups(of_the_ground());
        self.fixed.push(self.world.insert_collider(made, None));
        self.fixed.len() - 1
    }
}

impl Sim for World {
    fn mesh(&mut self, mesh: &Triangles) -> usize {
        let at = if self.options.placed { out([0.0; 3], self.options) } else { [0.0; 3] };
        let made = ColliderBuilder::new(shape(mesh, self.options)).translation(vector(at));
        self.fixed(made)
    }

    fn reshape(&mut self, id: usize, mesh: &Triangles) {
        let made = shape(mesh, self.options);
        self.world.colliders.get_mut(self.fixed[id]).expect("held").set_shape(made);
    }

    fn remove(&mut self, id: usize) {
        self.world.remove_collider(self.fixed[id]);
    }

    fn trunk(&mut self, centre: V, half: f64, radius: f64) -> usize {
        let made = ColliderBuilder::cylinder(half as Real, radius as Real).translation(vector(out(centre, self.options)));
        self.fixed(made)
    }

    fn body(&mut self, kind: Kind, at: V, q: Quat) {
        let body = RigidBodyBuilder::dynamic()
            .pose(pose(out(at, self.options), q))
            .ccd_enabled(true)
            .soft_ccd_prediction(self.options.soft_sweep as Real);
        let half = kind.half().map(|h| h as Real);
        let made = match kind {
            Kind::Wheel if self.options.wheel_hull => {
                let ring = (0..16).flat_map(|i| {
                    let (sin, cos) = (std::f64::consts::TAU * f64::from(i) / 16.0).sin_cos();
                    [-WHEEL[1], WHEEL[1]].map(|y| vector([WHEEL[0] * cos, y, WHEEL[0] * sin]))
                });
                ColliderBuilder::convex_hull(&ring.collect::<Vec<_>>()).expect("a hull")
            }
            Kind::Wheel => ColliderBuilder::cylinder(WHEEL[1] as Real, WHEEL[0] as Real),
            Kind::Crate | Kind::Hull => ColliderBuilder::cuboid(half[0], half[1], half[2]),
        };
        let made = made.mass(kind.mass() as Real).friction(self.friction as Real).restitution(0.0);
        let handle = self.world.insert_body(body);
        self.world.insert_collider(made, Some(handle));
        // A body is swept when a step takes it half its thinnest collider's least half extent: a speck in its middle,
        // weighing nothing and touching nothing, makes that any step.
        if self.options.forced_sweep {
            let thinnest = kind.half().into_iter().fold(f64::INFINITY, f64::min);
            let groups = if self.options.mute { InteractionGroups::none() } else { InteractionGroups::all() };
            let speck = ColliderBuilder::ball(self.options.speck_in(thinnest) as Real).density(0.0).collision_groups(groups);
            self.world.insert_collider(speck, Some(handle));
        }
        if let Some(rest) = self.options.rest {
            self.world.bodies[handle].activation_mut().normalized_linear_threshold = rest as Real;
        }
        self.kind = kind;
        self.hull = matches!(kind, Kind::Hull).then(|| Vector::new(half[0], half[1], half[2]));
        self.look = Look::default();
        // The look asks the engine's tree, which holds no ground before a first pass.
        if self.options.clear {
            self.world.detect_collisions(&(), &());
        }
        self.body = Some(handle);
    }

    fn launch(&mut self, velocity: V, spin: V) {
        let body = &mut self.world.bodies[self.body.expect("a body")];
        body.set_linvel(vector(velocity), true);
        body.set_angvel(vector(spin), true);
    }

    fn step(&mut self) {
        if let (true, Some(half), Some(body)) = (self.options.clear, self.hull, self.body) {
            self.look.step(&mut self.world, body, half, self.options.substeps);
        }
        if let (Some(cap), Kind::Wheel, Some(body)) = (self.options.cap, self.kind, self.body) {
            let body = &mut self.world.bodies[body];
            let (velocity, cap) = (body.linvel(), cap as Real);
            if velocity.length() > cap {
                body.set_linvel(velocity * (cap / velocity.length()), true);
            }
        }
        self.world.step();
    }

    fn state(&self) -> State {
        let body = &self.world.bodies[self.body.expect("a body")];
        let p = body.position();
        let q = p.rotation;
        State {
            at: out(wide(p.translation), Options { far: -self.options.far, ..self.options }),
            turn: [q.x as f64, q.y as f64, q.z as f64, q.w as f64],
            velocity: wide(body.linvel()),
            sleeping: body.is_sleeping(),
            swept: body.is_ccd_active(),
        }
    }
}
