//! The car's numbers, all in SI units, and nothing else: an upright 4x4 estate of the 1980s, some 1.9 tonnes and 100 kW.
//! Its body's origin lies on the ground at the middle between the axles, +x its left, +y up, +z ahead, as the look
//! study's model has it (client/look/vehicle.mjs). "Model" below is that file, "guess" is my own and unmeasured.
//! Tuned once on flat ground and frozen before any drive over the hill (the commit says when).

use std::sync::LazyLock;

#[derive(Clone, Copy)]
pub struct Car {
    /// Kerb weight and a driver. The brief.
    pub mass: f64,
    /// The centre of mass over the ground and ahead of the middle: 0.70 m is usual of tall 4x4s (0.65 to 0.75), and 53
    /// percent of the weight on the front wheels usual with the engine ahead of them.
    pub centre: [f64; 3],
    /// Roll about z, pitch about x and yaw about y, given by axis: x, y, z. Usual of a 4x4 of this weight.
    pub inertia: [f64; 3],
    /// The body as boxes, [half sizes, middle]: the chassis rails with what hangs between them, the body from the
    /// sills to the windows, and the cabin. Model; the rails' height of 0.33 m is a guess.
    pub hull: [[[f64; 3]; 2]; 3],
    /// The hull's friction on the ground: steel on earth, a guess.
    pub hull_friction: f64,

    /// Half the track, half the wheelbase, the tyre's free radius and its width. Model; the width of a 235 tyre.
    pub half_track: f64,
    pub half_base: f64,
    pub radius: f64,
    pub width: f64,
    /// The springs' own frequency at the front and at the rear, in Hz: 1.3 to 1.7 is usual, the rear a little quicker.
    pub spring_hz: [f64; 2],
    /// The damper by its share of the critical one, as it is pressed in and as it goes out: usual.
    pub damping: [f64; 2],
    /// The speed past which the damper's valve blows off, and the share of its rate that is left: usual, a guess.
    pub damper_knee: f64,
    pub damper_blown: f64,
    /// How far a wheel rises from its place at rest until the axle meets the rail, and over how much of the end a
    /// rubber takes part, of this rate. A wheel drops by its spring's sag, some 0.10 m: 0.24 m of travel in all.
    pub bump: f64,
    pub rubber: f64,
    pub rubber_rate: f64,
    /// The tyre's own spring: 200 to 250 kN/m is usual at road pressure.
    pub tyre_rate: f64,
    /// How far a tyre is pressed flat before its rim stands on the ground, where the hull's own contact takes over.
    pub tyre_flat: f64,
    /// A bar's rate between the wheels of an axle, front and rear, in N per m of difference. None was needed.
    pub bar: [f64; 2],

    /// The tyre's grip at its best and sliding: dry firm earth with an all-terrain tyre, 0.7 to 0.9. A guess for every
    /// ground here alike.
    pub grip: f64,
    pub grip_sliding: f64,
    /// The sliding speed at which the grip has sunk to the lower one.
    pub sliding_at: f64,
    /// How stiff the tread answers slip, by the load: 10 to 15 per radian is usual.
    pub slip_rate: f64,
    /// How far a tyre rolls until its force is there.
    pub relaxation: f64,
    /// The share of the critical damping of a standing tyre's tread. A guess: it lets a parked car come to rest.
    pub tread_damping: f64,
    /// Rolling resistance by the load: firm turf or gravel, 0.02 to 0.05.
    pub rolling: f64,
    /// A wheel's inertia with its share of the shafts.
    pub wheel_inertia: f64,

    /// Power at the wheels: 100 kW less a quarter for two axles' gears.
    pub power: f64,
    /// The most the wheels pull in all: the lowest gear of the low range, short of what the grip can take anyway. No
    /// gears are modelled: the driver is always in the right one.
    pub pull: f64,
    /// Where the highest gear ends: 140 km/h. The brief.
    pub top: f64,
    /// The engine's drag on all wheels with the pedal up, N m.
    pub engine_brake: f64,
    /// How strongly the locked transfer case and a limited slip in the axles hold the wheels to one speed, N m s, and
    /// the most it passes to a wheel, N m. A guess.
    pub lock: f64,
    pub lock_most: f64,
    /// The brakes' torque on a front and on a rear wheel, N m: some 0.9 g in all.
    pub brakes: [f64; 2],
    /// The handbrake's on a rear wheel.
    pub handbrake: f64,
    /// The most a front wheel steers, and how fast, in radians.
    pub steer: f64,
    pub steer_speed: f64,
    /// Air: half its density by the drag area of a box, 0.5 * 1.2 * 1.35 m2.
    pub air: f64,

    /// The driver's seat on the body: left-hand drive.
    pub seat: [f64; 3],
}

pub const GRAVITY: f64 = 9.81;

/// The car of the drive: the frozen one, or in its place the soft one for a diagnosis.
pub static CAR: LazyLock<Car> = LazyLock::new(|| match std::env::var("LOOK_DRIVE_CAR").as_deref() {
    Ok("soft") => SOFT,
    _ => FROZEN,
});

/// The frozen car with the legs of a good off-roader, to find what of a bad ride is the car's: never in a table of
/// the grounds. 0.35 m of travel, springs of 1.2 and 1.3 Hz, and tyres let down to some 1 bar, half as stiff.
pub const SOFT: Car = Car {
    spring_hz: [1.20, 1.30],
    bump: 0.19,
    rubber: 0.08,
    rubber_rate: 100_000.0,
    tyre_rate: 120_000.0,
    tyre_flat: 0.12,
    ..FROZEN
};

pub const FROZEN: Car = Car {
    mass: 1900.0,
    centre: [0.0, 0.70, 0.08],
    inertia: [2900.0, 3100.0, 750.0],
    hull: [
        [[0.45, 0.12, 1.60], [0.0, 0.45, -0.05]],
        [[0.85, 0.30, 2.15], [0.0, 0.84, -0.13]],
        [[0.72, 0.28, 1.30], [0.0, 1.42, -0.90]],
    ],
    hull_friction: 0.5,
    half_track: 0.775,
    half_base: 1.275,
    radius: 0.385,
    width: 0.235,
    spring_hz: [1.45, 1.60],
    damping: [0.25, 0.45],
    damper_knee: 0.4,
    damper_blown: 0.35,
    bump: 0.14,
    rubber: 0.06,
    rubber_rate: 150_000.0,
    tyre_rate: 230_000.0,
    tyre_flat: 0.08,
    bar: [0.0, 0.0],
    grip: 0.80,
    grip_sliding: 0.65,
    sliding_at: 4.0,
    slip_rate: 12.0,
    relaxation: 0.35,
    tread_damping: 0.3,
    rolling: 0.03,
    wheel_inertia: 1.4,
    power: 75_000.0,
    pull: 15_000.0,
    top: 38.9,
    engine_brake: 350.0,
    lock: 60.0,
    lock_most: 600.0,
    brakes: [2100.0, 1150.0],
    handbrake: 1600.0,
    steer: 0.60,
    steer_speed: 0.70,
    air: 0.81,
    seat: [0.37, 1.05, -0.10],
};
