//! One drive told tick by tick, with the driver and the car of `look_drive`, and what is read off it.

use std::sync::Arc;

use crate::car::{CAR, GRAVITY};
use crate::course::{Course, Way};
use crate::ground::Ground;
use crate::single::drive::{Driver, start};
use crate::single::sim::TICKS;

pub const TICK_RATE: f64 = TICKS;

#[derive(Clone, Copy)]
pub struct Tick {
    /// How far along the course, in metres.
    pub s: f64,
    pub at: [f64; 3],
    pub speed: f64,
    /// The seat's acceleration up and down in g.
    pub bump: f64,
    /// Sideways g of the centre of mass, across the way it goes.
    pub side: f64,
    pub throttle: f64,
    pub brake: f64,
    /// The mean speed of the wheels' treads.
    pub tread: f64,
    /// Where the wheels' middles are, front left, front right, rear left, rear right.
    pub wheels: [[f64; 3]; 4],
    pub on: [bool; 4],
    /// The speed the body lost to the ground in this tick, and whether it was the hull or a rim that met it.
    pub struck: f64,
    pub hull: bool,
    pub rim: bool,
}

pub struct Trip {
    pub ticks: Vec<Tick>,
    pub end: &'static str,
    /// A hash of the bits of every tick's body.
    pub bits: u64,
}

pub fn way() -> Way {
    Way { moving: true, ..Way::default() }
}

/// Drives `course` asking for `asked` m/s, from that speed or from a stand, and stops after `seconds` at the latest.
pub fn drive(ground: &Arc<Ground>, course: &Course, asked: f64, stand: bool, seconds: f64) -> Trip {
    let length = course.length();
    let Some(mut sim) = start(ground, course, asked, way()) else {
        return Trip { ticks: Vec::new(), end: "no ground", bits: 0 };
    };
    if stand {
        sim.launch(0, 0.0);
    }
    let mut driver = Driver::default();
    let mut ticks: Vec<Tick> = Vec::new();
    let mut s = 0.0;
    let mut bits = 0xcbf2_9ce4_8422_2325u64;
    let mut old_seat = sim.velocity(0, CAR.seat)[1];
    let mut old = sim.velocity(0, CAR.centre);
    let end = loop {
        sim.cars[0].input = driver.input(&sim, 0, course, s, asked);
        sim.tick();
        let at = sim.at(0, [0.0; 3]);
        let axes = sim.axes(0);
        let (now, off) = course.nearest(s, at[0], at[2]);
        s = now;
        let seat = sim.velocity(0, CAR.seat)[1];
        let bump = (seat - old_seat) * TICKS / GRAVITY;
        old_seat = seat;
        let v = sim.velocity(0, CAR.centre);
        let level = v[0].hypot(v[2]).max(1e-6);
        let side = ((v[0] - old[0]) * v[2] - (v[2] - old[2]) * v[0]) / level * TICKS / GRAVITY;
        old = v;
        let wheels = [0, 1, 2, 3].map(|i| {
            let x = if i % 2 == 0 { CAR.half_track } else { -CAR.half_track };
            let z = if i < 2 { CAR.half_base } else { -CAR.half_base };
            sim.at(0, [x, CAR.radius, z])
        });
        let told = sim.told[0];
        let car = &sim.cars[0];
        ticks.push(Tick {
            s,
            at,
            speed: v.iter().map(|c| c * c).sum::<f64>().sqrt(),
            bump,
            side,
            throttle: car.input.throttle,
            brake: car.input.brake,
            tread: car.wheels.iter().map(|w| w.spin as f64 * CAR.radius).sum::<f64>() / 4.0,
            wheels,
            on: car.wheels.map(|w| w.on),
            struck: told.struck,
            hull: told.hull,
            rim: told.hub && !told.hull,
        });
        for part in at.iter().chain(&sim.rotation(0)) {
            bits = (bits ^ part.to_bits()).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(23);
        }
        if s >= length - 1.0 {
            break "finished";
        }
        if axes[1][1] < 0.3 {
            break "rolled";
        }
        if off > 6.0 {
            break "off the line";
        }
        let n = ticks.len();
        if n > 150 && s - ticks[n - 121].s < 0.5 {
            break "stuck";
        }
        if n as f64 > seconds * TICKS {
            break "out of time";
        }
    };
    Trip { ticks, end, bits }
}

impl Trip {
    /// The speed when it first came `s` metres.
    pub fn speed_at(&self, s: f64) -> Option<f64> {
        self.ticks.iter().find(|t| t.s >= s).map(|t| t.speed)
    }
}

/// The RMS of the seat's bumps over the ticks.
pub fn rms(ticks: &[Tick]) -> f64 {
    (ticks.iter().map(|t| t.bump * t.bump).sum::<f64>() / ticks.len().max(1) as f64).sqrt()
}
