// Jolt, both precisions of its places, behind the plain C functions of `shim.h`.

#![allow(
    dead_code,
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
}

unsafe extern "C" {
    fn jw_api_plain() -> *const Api;
    fn jwd_api_plain() -> *const Api;
    fn jw_built_plain() -> *const std::ffi::c_char;
    fn jw_api_avx2() -> *const Api;
    fn jwd_api_avx2() -> *const Api;
    fn jw_built_avx2() -> *const std::ffi::c_char;
    static __start_jw_init_avx2: unsafe extern "C" fn();
    static __stop_jw_init_avx2: unsafe extern "C" fn();
}

/// Whether the processor has all that the AVX2 build asks for.
fn has_avx2() -> bool {
    is_x86_feature_detected!("avx2")
        && is_x86_feature_detected!("bmi1")
        && is_x86_feature_detected!("lzcnt")
        && is_x86_feature_detected!("popcnt")
        && is_x86_feature_detected!("f16c")
}

struct Level {
    name: &'static str,
    single: unsafe extern "C" fn() -> *const Api,
    double: unsafe extern "C" fn() -> *const Api,
    built: unsafe extern "C" fn() -> *const std::ffi::c_char,
}

fn level() -> &'static Level {
    static PLAIN: Level = Level { name: "plain", single: jw_api_plain, double: jwd_api_plain, built: jw_built_plain };
    static AVX2: Level = Level { name: "avx2", single: jw_api_avx2, double: jwd_api_avx2, built: jw_built_avx2 };
    static CHOSEN: std::sync::OnceLock<&Level> = std::sync::OnceLock::new();
    CHOSEN.get_or_init(|| {
        let asked = std::env::var("LEVEL").ok();
        if asked.as_deref() != Some("plain") && has_avx2() {
            // The AVX2 build's static constructors, which the program's start didn't run.
            #[cfg(not(naive_ctors))]
            unsafe {
                let mut at = &raw const __start_jw_init_avx2;
                while at < &raw const __stop_jw_init_avx2 {
                    (*at)();
                    at = at.add(1);
                }
            }
            &AVX2
        } else {
            &PLAIN
        }
    })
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
        let api = unsafe { &*if double { (level().double)() } else { (level().single)() } };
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

impl Drop for World {
    fn drop(&mut self) {
        unsafe { (self.api.destroy)(self.raw) }
    }
}

/// A box dropped on flat ground with a shove, 600 steps: the bits of where it ends.
fn main() {
    let chosen = level();
    let built = unsafe { std::ffi::CStr::from_ptr((chosen.built)()) }.to_str().expect("plain letters");
    println!("chosen: {} | {built}", chosen.name);
    let ground = [-50.0, 0.0, -50.0, 50.0, 0.0, -50.0, 50.0, 0.0, 50.0, -50.0, 0.0, 50.0];
    let triangles = [0, 2, 1, 0, 3, 2];
    for double in [false, true] {
        let config = Config {
            gravity: -9.81,
            max_bodies: 1024,
            max_pairs: 1024,
            max_contacts: 1024,
            temp_bytes: 8 << 20,
            slop: -1.0,
            cast_threshold: -1.0,
            sleep_velocity: -1.0,
            listen: 0,
        };
        let mut world = World::new(double, &config);
        world.mesh(&ground, &triangles, [0.0; 3], 0.6);
        let ids: Vec<u32> = (0..40_u32)
            .map(|i| {
                let k = f64::from(i);
                world.body(&Body {
                    kind: 0,
                    half: [0.25; 3],
                    at: [0.1 * (k % 3.0), 1.0 + 0.55 * k, 0.07 * (k % 5.0)],
                    turn: [0.0, 0.0, 0.0, 1.0],
                    mass: 20.0,
                    friction: 0.6,
                    user: u64::from(i) + 1,
                    linear_damping: 0.0,
                    angular_damping: 0.0,
                    max_spin: -1.0,
                    convex_radius: -1.0,
                })
            })
            .collect();
        world.optimize();
        for _ in 0..1800 {
            world.step(1.0 / 90.0);
        }
        let mut bits = 0_u64;
        for &id in &ids {
            let state = world.state(id);
            for v in state.at.into_iter().chain(state.turn).chain(state.velocity) {
                bits = (bits ^ v.to_bits()).wrapping_mul(0x0100_0000_01b3);
            }
        }
        println!("{} | bits {bits:016x}", if double { "f64" } else { "f32" });
    }
}
