//! The gate's parts 2 and 3: a world built from a save, and the same inputs giving the same world.
//!
//! The save is what the gate names and nothing else. For each body: its number and kind (what the case's script knows it
//! by), place, turn, both speeds and whether it sleeps; for a car also what it is asked to do (the script's input), how
//! far each wheel's spring is pressed and how far each tyre is bent; and the tick. Nothing of the engine's own.
//!
//! The probe's spring has no state of its own: how far it is pressed follows from the car's place and turn, by the
//! wheel's ray. It is saved as the gate asks and no load needs it; `load` holds the new world's rays against it.

use super::geom::{self, V, add};
use super::jolt_loads::{Asked, Loaded, loaded};
use super::meetings::settings;
use jolt_probe::{Ground, State};

mod heap_judge;
mod kinds;

#[derive(Clone, Copy)]
pub(super) struct Saved {
    /// The number the script knows the body by.
    pub(super) key: u32,
    pub(super) car: bool,
    pub(super) state: State,
    pub(super) asked: Asked,
    pub(super) springs: [f64; 4],
    pub(super) tread: [[f64; 2]; 4],
}

/// What a body is now, all of it that is hashed and saved.
pub(super) fn snapshot(world: &Loaded, keys: &[u32]) -> Vec<Saved> {
    assert_eq!(world.count(), keys.len(), "a number for every body");
    let of = |(i, &key): (usize, &u32)| {
        let state = world.body_state(i);
        match world.car_of(i) {
            Some(c) => Saved {
                key,
                car: true,
                state,
                asked: world.asked_of(c),
                springs: world.springs(c),
                tread: world.tread(c),
            },
            None => Saved { key, car: false, state, asked: Asked::Parked, springs: [0.0; 4], tread: [[0.0; 2]; 4] },
        }
    };
    keys.iter().enumerate().map(of).collect()
}

const FNV: u64 = 0x0100_0000_01b3;
pub(super) const SEEDED: u64 = 0xcbf2_9ce4_8422_2325;

/// A body's number, place, turn, both speeds, sleep, and for a car its springs and tyres, folded into `hash` by all
/// their bits, the bodies in the order of their numbers.
pub(super) fn fold_all(mut hash: u64, bodies: &[Saved]) -> u64 {
    let mut order: Vec<&Saved> = bodies.iter().collect();
    order.sort_by_key(|b| b.key);
    for body in order {
        let s = &body.state;
        let numbers = s.at.iter().chain(&s.turn).chain(&s.velocity).chain(&s.spin);
        let numbers = numbers.chain(&body.springs).chain(body.tread.iter().flatten()).map(|v| v.to_bits());
        for value in [u64::from(body.key), u64::from(s.asleep != 0)].into_iter().chain(numbers) {
            hash = (hash ^ value).wrapping_mul(FNV);
        }
    }
    hash
}

/// The save: the tick and the bodies in the world's own order.
pub(super) fn save(world: &Loaded, keys: &[u32], tick: u64) -> Vec<u8> {
    let bodies = snapshot(world, keys);
    let mut out = Vec::with_capacity(16 + 240 * bodies.len());
    out.extend(tick.to_le_bytes());
    out.extend((bodies.len() as u32).to_le_bytes());
    for body in &bodies {
        out.extend(body.key.to_le_bytes());
        out.push(u8::from(body.car));
        let s = &body.state;
        for v in s.at.iter().chain(&s.turn).chain(&s.velocity).chain(&s.spin) {
            out.extend(v.to_le_bytes());
        }
        out.push(u8::from(s.asleep != 0));
        if body.car {
            let (drive, speed) = match body.asked {
                Asked::Parked => (0, 0.0),
                Asked::Driven(speed) => (1, speed),
                Asked::Coasts => (2, 0.0),
            };
            out.push(drive);
            for v in [speed].iter().chain(&body.springs).chain(body.tread.iter().flatten()) {
                out.extend(v.to_le_bytes());
            }
        }
    }
    out
}

struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn take<const N: usize>(&mut self) -> [u8; N] {
        let (head, rest) = self.0.split_first_chunk::<N>().expect("a whole save");
        self.0 = rest;
        *head
    }

    fn byte(&mut self) -> u8 {
        self.take::<1>()[0]
    }

    fn numbers<const N: usize>(&mut self) -> [f64; N] {
        std::array::from_fn(|_| f64::from_le_bytes(self.take()))
    }
}

pub(super) fn read(bytes: &[u8]) -> (u64, Vec<Saved>) {
    let mut from = Bytes(bytes);
    let tick = u64::from_le_bytes(from.take());
    let count = u32::from_le_bytes(from.take());
    let bodies = (0..count)
        .map(|_| {
            let key = u32::from_le_bytes(from.take());
            let car = from.byte() != 0;
            let mut state = State {
                at: from.numbers(),
                turn: from.numbers(),
                velocity: from.numbers(),
                spin: from.numbers(),
                asleep: 0,
            };
            state.asleep = i32::from(from.byte());
            let (mut asked, mut springs, mut tread) = (Asked::Parked, [0.0; 4], [[0.0; 2]; 4]);
            if car {
                let drive = from.byte();
                let [speed] = from.numbers();
                asked = match drive {
                    0 => Asked::Parked,
                    1 => Asked::Driven(speed),
                    _ => Asked::Coasts,
                };
                springs = from.numbers();
                tread = std::array::from_fn(|_| from.numbers());
            }
            Saved { key, car, state, asked, springs, tread }
        })
        .collect();
    assert!(from.0.is_empty(), "nothing after the last body");
    (tick, bodies)
}

/// A planted fault of the load, or the order of the bodies changed.
#[derive(Clone, Copy, Default)]
pub(super) struct Spoil {
    /// Both speeds along the ground and up left out.
    pub(super) speeds: bool,
    pub(super) spin: bool,
    pub(super) springs: bool,
    pub(super) tread: bool,
    /// "Asleep" left out: all put in awake.
    pub(super) awake: bool,
    /// One body, by its number, put back so far off.
    pub(super) off: Option<(u32, V)>,
    /// One body turned by so many degrees about the world's up.
    pub(super) turned: Option<(u32, f64)>,
    /// The bodies put in in an order drawn from this seed.
    pub(super) order: Option<u64>,
}

impl Spoil {
    fn apply(self, bodies: &mut [Saved]) {
        for body in bodies.iter_mut() {
            if self.speeds {
                body.state.velocity = [0.0; 3];
            }
            if self.spin {
                body.state.spin = [0.0; 3];
            }
            if self.springs {
                body.springs = [0.0; 4];
            }
            if self.tread {
                body.tread = [[0.0; 2]; 4];
            }
            if self.awake {
                body.state.asleep = 0;
            }
            if let Some((_, by)) = self.off.filter(|&(key, _)| key == body.key) {
                body.state.at = add(body.state.at, by);
            }
            if let Some((_, degrees)) = self.turned.filter(|&(key, _)| key == body.key) {
                let by = geom::about([0.0, 1.0, 0.0], degrees.to_radians());
                body.state.turn = times(by, body.state.turn);
            }
        }
        if let Some(seed) = self.order {
            for i in (1..bodies.len()).rev() {
                bodies.swap(i, (super::meetings::mix(seed ^ i as u64) % (i as u64 + 1)) as usize);
            }
        }
    }
}

fn times(a: geom::Quat, b: geom::Quat) -> geom::Quat {
    let ([ax, ay, az, aw], [bx, by, bz, bw]) = (a, b);
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// A new world of the save's bodies on a ground `ground` puts in, and the numbers of its bodies in their order.
pub(super) fn load(
    bytes: &[u8],
    double: bool,
    ground: impl FnOnce(&mut Loaded),
    spoil: Spoil,
) -> (Loaded, Vec<u32>, u64) {
    let (tick, mut bodies) = read(bytes);
    let clean = bodies.clone();
    spoil.apply(&mut bodies);
    let mut world = loaded(double, settings());
    ground(&mut world);
    for body in &bodies {
        world.restore(body.car, &body.state, body.asked, body.tread);
    }
    let keys: Vec<u32> = bodies.iter().map(|b| b.key).collect();
    // The load is what it says: where nothing was spoiled, the new world reads back the save to the bit, and its wheels'
    // rays find the springs as they were saved.
    let spoiled = spoil.speeds || spoil.spin || spoil.springs || spoil.tread || spoil.awake;
    if !spoiled && spoil.off.is_none() && spoil.turned.is_none() {
        let back = snapshot(&world, &keys);
        assert_eq!(fold_all(SEEDED, &back), fold_all(SEEDED, &clean), "a load that reads back other than it was told");
    }
    (world, keys, tick)
}

/// A world on a shared ground, with no body yet.
pub(super) fn fresh(double: bool, ground: &Ground) -> Loaded {
    let mut world = loaded(double, settings());
    put_ground(&mut world, ground);
    world
}

pub(super) fn put_ground(world: &mut Loaded, ground: &Ground) {
    world.share(ground);
    super::loads::Many::seal(world);
}
