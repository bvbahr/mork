//! Jolt behind `Sim`: one world with one body in it, in either precision of Jolt's places.

use jolt_probe::{Body, Config, World};

use super::geom::{Kind, Quat, V, WHEEL, sub};
use super::{Options, Sim, State, Triangles};

/// The settings Jolt is made with: its own but where the options name another.
pub(super) fn config(options: Options, gravity: bool, max_bodies: u32, room: u32, temp_bytes: u32) -> Config {
    Config {
        gravity: if gravity { -9.81 } else { 0.0 },
        max_bodies,
        max_pairs: room,
        max_contacts: room,
        temp_bytes,
        slop: options.slop.map_or(-1.0, |s| s as f32),
        cast_threshold: if options.swept_all { 0.0 } else { -1.0 },
        sleep_velocity: options.rest.map_or(-1.0, |r| r as f32),
        listen: 0,
    }
}

/// A body as Jolt is asked for it: like Rapier's, with no damping and no bound on spin, which `damped` leaves at
/// Jolt's own. Its edges are rounded by Jolt's own 0.05 m: on flat ground an edge then stands 1 mm lower than a sharp
/// one (`flat`).
pub(super) fn told(options: Options, kind: i32, half: V, at: V, turn: Quat, mass: f64, friction: f64) -> Body {
    let damping = if options.damped { 0.05 } else { 0.0 };
    Body {
        kind,
        half,
        at,
        turn,
        mass,
        friction,
        user: 0,
        linear_damping: damping,
        angular_damping: damping,
        max_spin: if options.damped { 0.0 } else { 500.0 },
        convex_radius: if options.sharp { 0.0 } else { -1.0 },
    }
}

/// A mesh's points and indices flat, its hollow edges parted where the options say so.
pub(super) fn flat(mesh: &Triangles, options: Options) -> (Vec<f64>, Vec<u32>) {
    let parted;
    let mesh = match options.parted {
        None => mesh,
        Some(none) => {
            parted = mesh.parted(none);
            &parted
        }
    };
    (mesh.points.iter().flatten().copied().collect(), mesh.indices.iter().flatten().copied().collect())
}

/// `v` as far out as the run is.
fn out(v: V, far: f64) -> V {
    [v[0] + far, v[1], v[2] + far]
}

struct One {
    world: World,
    body: Option<u32>,
    fixed: Vec<u32>,
    /// With `one_body`: the ids of `fixed` that are parts of the ground's body, in the parts' order.
    parts: Vec<usize>,
    options: Options,
    friction: f64,
    dt: f32,
    optimized: bool,
}

pub(super) fn new(double: bool, options: Options, friction: f64, gravity: bool) -> Box<dyn Sim> {
    let mut settings = config(options, gravity, 1024, 2048, 8 << 20);
    // The contacts of each step are kept only for a path that asks for them.
    settings.listen = if std::env::var_os("STRIKES_CONTACTS").is_some() { 2 } else { 0 };
    let world = World::new(double, &settings);
    let dt = (1.0 / 30.0 / f64::from(options.substeps)) as f32;
    Box::new(One { world, body: None, fixed: Vec::new(), parts: Vec::new(), options, friction, dt, optimized: false })
}

impl One {
    fn fixed(&mut self, id: u32) -> usize {
        self.fixed.push(id);
        self.fixed.len() - 1
    }

    fn part_of(&self, id: usize) -> Option<usize> {
        self.parts.iter().position(|&p| p == id)
    }
}

impl Sim for One {
    fn mesh(&mut self, mesh: &Triangles) -> usize {
        // The ground's points at their chunks' own place and the body there, or both at the world's corner.
        let (mut points, indices) = flat(mesh, self.options);
        let at = if self.options.placed { out([0.0; 3], self.options.far) } else { [0.0; 3] };
        if !self.options.placed {
            let far = self.options.far;
            points.as_chunks_mut::<3>().0.iter_mut().for_each(|p| (p[0], p[2]) = (p[0] + far, p[2] + far));
        }
        if self.options.one_body {
            self.world.part(&points, &indices, at, self.friction);
            // No body of its own.
            let id = self.fixed(u32::MAX);
            self.parts.push(id);
            return id;
        }
        let id = self.world.mesh(&points, &indices, at, self.friction);
        self.fixed(id)
    }

    fn reshape(&mut self, id: usize, mesh: &Triangles) {
        let (points, indices) = flat(mesh, self.options);
        match self.part_of(id) {
            Some(part) => {
                self.world.prepare(&points, &indices);
                self.world.swap_part(part);
            }
            None => self.world.reshape(self.fixed[id], &points, &indices),
        }
    }

    fn remove(&mut self, id: usize) {
        match self.part_of(id) {
            Some(part) => {
                self.parts.remove(part);
                self.world.remove_part(part);
            }
            None => self.world.remove(self.fixed[id]),
        }
    }

    fn trunk(&mut self, centre: V, half: f64, radius: f64) -> usize {
        let id = self.world.trunk(out(centre, self.options.far), half, radius, self.friction);
        self.fixed(id)
    }

    fn body(&mut self, kind: Kind, at: V, turn: Quat) {
        let (shape, half) = match kind {
            Kind::Wheel => (1, [WHEEL[0], WHEEL[1], 0.0]),
            Kind::Crate | Kind::Hull => (0, kind.half()),
        };
        let at = out(at, self.options.far);
        let body = told(self.options, shape, half, at, turn, kind.mass(), self.friction);
        self.body = Some(self.world.body(&body));
    }

    fn launch(&mut self, velocity: V, spin: V) {
        self.world.velocity(self.body.expect("a body"), velocity, spin);
    }

    fn step(&mut self) {
        if !self.optimized {
            self.world.optimize();
            self.optimized = true;
        }
        self.world.step(self.dt);
    }

    fn touching(&self) -> Vec<(V, f64)> {
        self.world.touching()
    }

    fn state(&self) -> State {
        let now = self.world.state(self.body.expect("a body"));
        State {
            at: sub(now.at, [self.options.far, 0.0, self.options.far]),
            turn: now.turn,
            velocity: now.velocity,
            sleeping: now.asleep != 0,
            swept: false,
        }
    }
}
