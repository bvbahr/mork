//! Jolt, both precisions of its places, behind the plain C functions of `shim.h`.

#![allow(
    unsafe_code,
    clippy::undocumented_unsafe_blocks,
    reason = "every unsafe block here is a call of the shim, on a world this thread made and holds"
)]

use std::ffi::c_void;

/// The `JwConfig` of shim.h.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Config {
    pub gravity: f64,
    pub max_bodies: u32,
    pub max_pairs: u32,
    pub max_contacts: u32,
    pub temp_bytes: u32,
    /// Jolt's own where negative, as the two below.
    pub slop: f32,
    pub cast_threshold: f32,
    pub sleep_velocity: f32,
    pub listen: i32,
}

/// The `JwBody` of shim.h.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Body {
    /// 0 a box of half sides `half`, 1 an upright cylinder of radius `half[0]` and half height `half[1]`.
    pub kind: i32,
    pub half: [f64; 3],
    pub at: [f64; 3],
    pub turn: [f64; 4],
    pub mass: f64,
    pub friction: f64,
    pub user: u64,
    pub linear_damping: f32,
    pub angular_damping: f32,
    /// Jolt's own where not positive.
    pub max_spin: f32,
    /// The rounding of the shape's edges, m; Jolt's own where negative.
    pub convex_radius: f32,
}

/// The `JwState` of shim.h.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct State {
    pub at: [f64; 3],
    pub turn: [f64; 4],
    pub velocity: [f64; 3],
    pub spin: [f64; 3],
    pub asleep: i32,
}

/// The `JwMoved` of shim.h: how one step moved a body.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Moved {
    /// The speed it was moved by.
    pub by: [f64; 3],
    /// Its pose after the move and the sweeps, before the first pass that pushes bodies apart.
    pub at: [f64; 3],
    pub turn: [f64; 4],
    ran: i32,
}

#[repr(C)]
struct Api {
    make: unsafe extern "C" fn(*const Config) -> *mut c_void,
    destroy: unsafe extern "C" fn(*mut c_void),
    mesh: unsafe extern "C" fn(*mut c_void, *const f64, u32, *const u32, u32, *const f64, f64) -> u32,
    reshape: unsafe extern "C" fn(*mut c_void, u32, *const f64, u32, *const u32, u32),
    remove: unsafe extern "C" fn(*mut c_void, u32),
    part: unsafe extern "C" fn(*mut c_void, *const f64, u32, *const u32, u32, *const f64, f64),
    prepare: unsafe extern "C" fn(*mut c_void, *const f64, u32, *const u32, u32),
    swap_part: unsafe extern "C" fn(*mut c_void, u32),
    remove_part: unsafe extern "C" fn(*mut c_void, u32),
    trunk: unsafe extern "C" fn(*mut c_void, *const f64, f64, f64, f64) -> u32,
    body: unsafe extern "C" fn(*mut c_void, *const Body) -> u32,
    velocity: unsafe extern "C" fn(*mut c_void, u32, *const f64, *const f64),
    place: unsafe extern "C" fn(*mut c_void, u32, *const f64, *const f64, *const f64),
    activate: unsafe extern "C" fn(*mut c_void, u32),
    state: unsafe extern "C" fn(*const c_void, u32, *mut State),
    point_velocity: unsafe extern "C" fn(*const c_void, u32, *const f64, *mut f64),
    force: unsafe extern "C" fn(*mut c_void, u32, *const f64, *const f64, i32),
    ray: unsafe extern "C" fn(*const c_void, *const f64, *const f64, *mut f64, *mut f64) -> i32,
    optimize: unsafe extern "C" fn(*mut c_void),
    step: unsafe extern "C" fn(*mut c_void, f32) -> u32,
    contacts: unsafe extern "C" fn(*mut c_void, *mut u64, u32) -> u32,
    temp_peak: unsafe extern "C" fn(*const c_void) -> u32,
    touching: unsafe extern "C" fn(*const c_void, *mut f64, u32) -> u32,
    share_ground: unsafe extern "C" fn(*mut c_void, *const c_void, f64),
    moved: unsafe extern "C" fn(*const c_void, u32, *mut Moved),
    restore: unsafe extern "C" fn(*mut c_void, *const Body, *const State) -> u32,
    shape: unsafe extern "C" fn(*const f64, u32, *const u32, u32) -> *mut c_void,
    free_shape: unsafe extern "C" fn(*mut c_void),
    part_shape: unsafe extern "C" fn(*mut c_void, *const c_void, *const f64, f64),
    swap_shape: unsafe extern "C" fn(*mut c_void, u32, *const c_void),
    parts: unsafe extern "C" fn(*const c_void) -> u32,
    part_where: unsafe extern "C" fn(*const c_void, u32, *const c_void, *mut f64) -> i32,
}

unsafe extern "C" {
    fn jw_api() -> *const Api;
    fn jwd_api() -> *const Api;
    fn jw_built() -> *const std::ffi::c_char;
    fn jw_asked() -> u64;
    fn jw_live() -> i64;
}

/// The processor level this build of Jolt was asked for, and what Jolt says it was built with.
pub fn built() -> &'static str {
    unsafe { std::ffi::CStr::from_ptr(jw_built()) }.to_str().expect("plain letters")
}

/// The bytes Jolt has asked its allocator for on this thread, and those it holds now.
pub fn memory() -> (u64, i64) {
    unsafe { (jw_asked(), jw_live()) }
}

/// One world of Jolt.
pub struct World {
    api: &'static Api,
    raw: *mut c_void,
}

/// A mesh's triangles as the shim takes them.
fn count(points: &[f64], indices: &[u32]) -> (u32, u32) {
    let of = |n: usize| u32::try_from(n / 3).expect("a chunk's mesh");
    (of(points.len()), of(indices.len()))
}

impl World {
    pub fn new(double: bool, config: &Config) -> Self {
        let api = unsafe { &*if double { jwd_api() } else { jw_api() } };
        let raw = unsafe { (api.make)(config) };
        assert!(!raw.is_null(), "a world");
        Self { api, raw }
    }

    /// A static mesh: three numbers a point, three indices a triangle.
    pub fn mesh(&mut self, points: &[f64], indices: &[u32], at: [f64; 3], friction: f64) -> u32 {
        let (p, t) = count(points, indices);
        unsafe { (self.api.mesh)(self.raw, points.as_ptr(), p, indices.as_ptr(), t, at.as_ptr(), friction) }
    }

    /// Another mesh for a static body, which wakes what lies by it.
    pub fn reshape(&mut self, id: u32, points: &[f64], indices: &[u32]) {
        let (p, t) = count(points, indices);
        unsafe { (self.api.reshape)(self.raw, id, points.as_ptr(), p, indices.as_ptr(), t) }
    }

    pub fn remove(&mut self, id: u32) {
        unsafe { (self.api.remove)(self.raw, id) }
    }

    /// Another part of the ground's one body: a mesh at `at`.
    pub fn part(&mut self, points: &[f64], indices: &[u32], at: [f64; 3], friction: f64) {
        let (p, t) = count(points, indices);
        unsafe { (self.api.part)(self.raw, points.as_ptr(), p, indices.as_ptr(), t, at.as_ptr(), friction) }
    }

    /// Takes `ground`'s parts as this world's ground, sharing the shape. No part may be added or changed after.
    pub fn share_ground(&mut self, ground: &Ground, friction: f64) {
        unsafe { (self.api.share_ground)(self.raw, ground.0.raw, friction) }
    }

    /// How the last step moved a body; `None` where it did not, as the body slept.
    pub fn moved(&self, id: u32) -> Option<Moved> {
        let mut out = Moved::default();
        unsafe { (self.api.moved)(self.raw, id, &raw mut out) };
        (out.ran != 0).then_some(out)
    }

    /// Builds a mesh's shape for the next [`Self::swap_part`].
    pub fn prepare(&mut self, points: &[f64], indices: &[u32]) {
        let (p, t) = count(points, indices);
        unsafe { (self.api.prepare)(self.raw, points.as_ptr(), p, indices.as_ptr(), t) }
    }

    /// Puts the prepared shape in the place of part `index`, which wakes what lies by it.
    pub fn swap_part(&mut self, index: usize) {
        unsafe { (self.api.swap_part)(self.raw, u32::try_from(index).expect("a part")) }
    }

    pub fn remove_part(&mut self, index: usize) {
        unsafe { (self.api.remove_part)(self.raw, u32::try_from(index).expect("a part")) }
    }

    /// A body as a save told it; asleep if it was.
    pub fn restore(&mut self, body: &Body, state: &State) -> u32 {
        unsafe { (self.api.restore)(self.raw, body, state) }
    }

    /// Another part of the ground's one body, of a shape built before.
    pub fn part_shape(&mut self, shape: &Shape, at: [f64; 3], friction: f64) {
        assert!(std::ptr::eq(self.api, shape.api), "a shape of the world's own precision");
        unsafe { (self.api.part_shape)(self.raw, shape.raw, at.as_ptr(), friction) }
    }

    /// Puts a shape in the place of part `index`, which wakes what lies by it.
    pub fn swap_shape(&mut self, index: usize, shape: &Shape) {
        assert!(std::ptr::eq(self.api, shape.api), "a shape of the world's own precision");
        unsafe { (self.api.swap_shape)(self.raw, u32::try_from(index).expect("a part"), shape.raw) }
    }

    pub fn parts(&self) -> usize {
        unsafe { (self.api.parts)(self.raw) as usize }
    }

    /// Where part `index` is as the engine holds it, and whether it is `shape`.
    pub fn part_where(&self, index: usize, shape: &Shape) -> ([f64; 3], bool) {
        let mut at = [0.0; 3];
        let index = u32::try_from(index).expect("a part");
        let is = unsafe { (self.api.part_where)(self.raw, index, shape.raw, at.as_mut_ptr()) };
        (at, is != 0)
    }

    pub fn trunk(&mut self, centre: [f64; 3], half: f64, radius: f64, friction: f64) -> u32 {
        unsafe { (self.api.trunk)(self.raw, centre.as_ptr(), half, radius, friction) }
    }

    pub fn body(&mut self, body: &Body) -> u32 {
        unsafe { (self.api.body)(self.raw, body) }
    }

    pub fn velocity(&mut self, id: u32, linear: [f64; 3], angular: [f64; 3]) {
        unsafe { (self.api.velocity)(self.raw, id, linear.as_ptr(), angular.as_ptr()) }
    }

    /// Puts a body somewhere, moving, with no spin and no force on it, awake.
    pub fn place(&mut self, id: u32, at: [f64; 3], turn: [f64; 4], linear: [f64; 3]) {
        unsafe { (self.api.place)(self.raw, id, at.as_ptr(), turn.as_ptr(), linear.as_ptr()) }
    }

    pub fn activate(&mut self, id: u32) {
        unsafe { (self.api.activate)(self.raw, id) }
    }

    pub fn state(&self, id: u32) -> State {
        let mut out = State::default();
        unsafe { (self.api.state)(self.raw, id, &raw mut out) };
        out
    }

    pub fn point_velocity(&self, id: u32, point: [f64; 3]) -> [f64; 3] {
        let mut out = [0.0; 3];
        unsafe { (self.api.point_velocity)(self.raw, id, point.as_ptr(), out.as_mut_ptr()) };
        out
    }

    pub fn force(&mut self, id: u32, force: [f64; 3], point: [f64; 3], wake: bool) {
        unsafe { (self.api.force)(self.raw, id, force.as_ptr(), point.as_ptr(), i32::from(wake)) }
    }

    /// The nearest static body from `from` along the whole of `way`: the share of `way` and the normal there.
    pub fn ray(&self, from: [f64; 3], way: [f64; 3]) -> Option<(f64, [f64; 3])> {
        let (mut share, mut normal) = (0.0, [0.0; 3]);
        let hit = unsafe { (self.api.ray)(self.raw, from.as_ptr(), way.as_ptr(), &raw mut share, normal.as_mut_ptr()) };
        (hit != 0).then_some((share, normal))
    }

    pub fn optimize(&mut self) {
        unsafe { (self.api.optimize)(self.raw) }
    }

    /// One step. A run in which Jolt reports a full buffer, and with it a dropped contact, is void: it ends here.
    pub fn step(&mut self, dt: f32) {
        let errors = unsafe { (self.api.step)(self.raw, dt) };
        assert_eq!(errors, 0, "void: Jolt reports a full buffer (EPhysicsUpdateError)");
    }

    /// The pairs of bodies of the last step's contacts, by their `user`, into `out`; how many.
    pub fn contacts(&mut self, out: &mut [[u64; 2]]) -> usize {
        let capacity = u32::try_from(out.len()).expect("a list");
        unsafe { (self.api.contacts)(self.raw, out.as_mut_ptr().cast(), capacity) as usize }
    }

    /// Each contact of the last step: the normal that pushes the moving body, and the depth.
    pub fn touching(&self) -> Vec<([f64; 3], f64)> {
        let mut out = [[0.0_f64; 4]; 64];
        let n = unsafe { (self.api.touching)(self.raw, out.as_mut_ptr().cast(), 64) };
        out.iter().take(n as usize).map(|&[x, y, z, deep]| ([x, y, z], deep)).collect()
    }

    /// How full the stack allocator of a step has been, in bytes.
    pub fn temp_peak(&self) -> u32 {
        unsafe { (self.api.temp_peak)(self.raw) }
    }
}

/// A mesh's shape that stands apart from any world: any thread may build one, and a world holds on to what it takes.
pub struct Shape {
    api: &'static Api,
    raw: *mut c_void,
}

impl Shape {
    pub fn new(double: bool, points: &[f64], indices: &[u32]) -> Self {
        let api = unsafe { &*if double { jwd_api() } else { jw_api() } };
        let (p, t) = count(points, indices);
        let raw = unsafe { (api.shape)(points.as_ptr(), p, indices.as_ptr(), t) };
        Self { api, raw }
    }
}

// Nothing changes a shape once it is built, and Jolt counts its holders atomically.
unsafe impl Send for Shape {}
unsafe impl Sync for Shape {}

impl Drop for Shape {
    fn drop(&mut self) {
        unsafe { (self.api.free_shape)(self.raw) }
    }
}

/// A world kept only for its ground, which other worlds share, on any thread.
pub struct Ground(World);

impl Ground {
    pub fn of(world: World) -> Self {
        Self(world)
    }
}

// Sharing reads the shape and counts its holders, which Jolt does atomically; nothing changes it once it is a `Ground`.
unsafe impl Send for Ground {}
unsafe impl Sync for Ground {}

impl Drop for World {
    fn drop(&mut self) {
        unsafe { (self.api.destroy)(self.raw) }
    }
}
