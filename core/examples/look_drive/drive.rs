//! Drives of a car: the trials on flat ground that it is tuned by, and the courses over the hill.

use std::sync::Arc;

use super::sim::{Input, Sim, TICKS};
use crate::car::{CAR, GRAVITY};
use crate::course::{Course, Frame, Report, Split, Way};
use crate::ground::{BLOCK, Ground};

/// The driver: steers for a place ahead on the line, holds a speed, and eases off when the wheels spin.
#[derive(Clone, Copy, Default)]
pub struct Driver {
    pub gathered: f64,
}

impl Driver {
    pub fn input(&mut self, sim: &Sim, car: usize, course: &Course, s: f64, asked: f64) -> Input {
        let axes = sim.axes(car);
        let at = sim.at(car, [0.0, 0.0, -CAR.half_base]);
        let v = sim.velocity(car, [0.0; 3]);
        let ahead = (0..3).map(|i| v[i] * axes[2][i]).sum::<f64>();
        let to = course.at(s + 2.5 + 0.5 * ahead.max(0.0) + CAR.half_base);
        let way = [to[0] - at[0], to[1] - at[2]];
        let forward = way[0] * axes[2][0] + way[1] * axes[2][2];
        let left = way[0] * axes[0][0] + way[1] * axes[0][2];
        let far = forward.hypot(left).max(0.5);
        let steer = (4.0 * CAR.half_base * (left / far) / far).atan();

        let short = asked - ahead;
        self.gathered = (self.gathered + short * 0.3 / TICKS).clamp(0.0, 1.0);
        // How far the wheels run ahead of the ground, each by what it bears: a lifted one spins as it will.
        let wheels = sim.cars[car].wheels.map(|w| (w.load as f64, w.spin as f64 * CAR.radius - ahead));
        let whole = wheels.iter().map(|w| w.0).sum::<f64>().max(1.0);
        let slip = wheels.iter().map(|w| w.0 * w.1).sum::<f64>() / whole;
        let eased = (1.0 - (slip - 0.6) / 1.5).clamp(0.1, 1.0);
        let throttle = (short * 0.5 + self.gathered).clamp(0.0, 1.0) * eased;
        let brake = if short < -0.5 { (-short - 0.5) * 0.3 } else { 0.0 };
        Input { throttle: if brake > 0.0 { 0.0 } else { throttle }, brake: brake.min(1.0), steer, handbrake: false }
    }
}

/// Puts a car at the start of a course, at rest on its wheels and then going at the asked speed.
pub fn start(ground: &Arc<Ground>, course: &Course, asked: f64, way: Way) -> Option<Sim> {
    let ground = &if way.split == Split::One {
        let places: Vec<[f64; 2]> = (0..=course.length() as u32).map(|s| course.at(f64::from(s))).collect();
        Arc::new(ground.around(&places, 16.0))
    } else {
        Arc::clone(ground)
    };
    let mut sim = Sim::new(Arc::clone(ground), way.split, way.steps);
    sim.moving = way.moving;
    let (a, b) = (course.at(0.0), course.at(1.0));
    let yaw = (b[0] - a[0]).atan2(b[1] - a[1]);
    // It is let down flat over the highest ground under its wheels, and finds its own lean.
    let mut top = f64::MIN;
    for (x, z) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0), (0.0, 0.0)] {
        let (x, z) = (x * CAR.half_track, z * CAR.half_base);
        let (px, pz) = (a[0] + x * yaw.cos() + z * yaw.sin(), a[1] - x * yaw.sin() + z * yaw.cos());
        top = top.max(ground.under(px, pz, 500.0)?.0);
    }
    if way.far != 0 {
        sim.origin = Sim::snapped([a[0], top, a[1]]);
        sim.origin[0] -= way.far;
        sim.origin[2] -= way.far;
    }
    sim.add([a[0], top + 0.05, a[1]], yaw, [0.0, 1.0, 0.0]);
    sim.cars[0].input = Input { brake: 1.0, handbrake: true, ..Input::default() };
    for _ in 0..(1.5 * TICKS) as u32 {
        sim.tick();
    }
    sim.launch(0, asked);
    Some(sim)
}

pub fn drive(name: &str, ground: &Arc<Ground>, course: &Course, asked: f64, way: Way) -> Report {
    let mut out = Report {
        ground: name.into(),
        course: course.name.clone(),
        asked,
        steps: way.steps,
        length: course.length(),
        ..Report::default()
    };
    let Some(mut sim) = start(ground, course, asked, way) else {
        out.end = "no ground".into();
        return out;
    };
    let mut driver = Driver::default();
    let (mut s, mut bumps) = (0.0, Vec::new());
    let mut old = sim.velocity(0, CAR.seat)[1];
    let mut trail: Vec<f64> = Vec::new();
    let (mut quiet, mut quiet_rims) = (99, 99);
    let (mut one, mut two, mut four) = (0, 0, 0);
    out.bits = 0xcbf2_9ce4_8422_2325;
    let mut ticks = 0u32;
    out.end = loop {
        sim.cars[0].input = driver.input(&sim, 0, course, s, asked);
        sim.tick();
        ticks += 1;
        let at = sim.at(0, [0.0; 3]);
        let axes = sim.axes(0);
        let (now, off) = course.nearest(s, at[0], at[2]);
        s = now;
        out.off = out.off.max(off);
        out.last = at;

        let up = sim.velocity(0, CAR.seat)[1];
        let bump = (up - old) * TICKS / GRAVITY;
        old = up;
        bumps.push(bump.abs());
        let lifted = sim.cars[0].wheels.iter().filter(|w| !w.on).count();
        one += u32::from(lifted == 1);
        two += u32::from(lifted >= 2);
        four += u32::from(lifted == 4);
        out.pitch = out.pitch.max(axes[2][1].abs().min(1.0).asin().to_degrees());
        out.roll = out.roll.max(axes[0][1].abs().min(1.0).asin().to_degrees());

        for i in 0..4 {
            out.met |= sim.over(0, i, BLOCK);
        }
        let told = sim.told[0];
        if told.hull {
            out.strikes += u32::from(quiet > 3);
            out.struck = out.struck.max(told.struck);
            quiet = 0;
        } else {
            quiet += 1;
        }
        if told.hub && !told.hull {
            out.rims += u32::from(quiet_rims > 3);
            out.rimmed = out.rimmed.max(told.struck);
            quiet_rims = 0;
        } else {
            quiet_rims += 1;
        }
        out.capped += told.capped;
        out.capped_by = out.capped_by.max(told.capped_by);
        out.inside += told.inside;
        out.failed += told.failed;
        out.sweeps += 4 * way.steps;

        let rotation = sim.rotation(0);
        for bits in at.iter().chain(&rotation).map(|c| c.to_bits()) {
            out.bits = (out.bits ^ bits).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(23);
        }
        if way.frames {
            let wheels = sim.cars[0].wheels;
            out.frames.push(Frame {
                at,
                rotation,
                strut: wheels.map(|w| w.strut as f64),
                steer: wheels.map(|w| w.steer as f64),
                turned: wheels.map(|w| w.turned as f64),
                on: wheels.map(|w| w.on),
                speed: planar(sim.velocity(0, [0.0; 3])),
                bump,
                hull: told.hull,
                throttle: sim.cars[0].input.throttle,
                spin: wheels.map(|w| w.spin as f64 * CAR.radius),
                load: wheels.map(|w| w.load as f64),
            });
        }

        trail.push(s);
        if s >= out.length - 1.0 {
            break "finished";
        }
        if axes[1][1] < 0.3 {
            break "rolled";
        }
        if off > 6.0 {
            break "off the line";
        }
        if trail.len() > 120 && s - trail[trail.len() - 120] < 0.5 {
            break "stuck";
        }
        if f64::from(ticks) > 120.0 * TICKS {
            break "too slow";
        }
    }
    .into();
    let whole = f64::from(ticks);
    // A car that is stuck stood there for the last four seconds, which are no ride.
    let ridden = if out.end == "stuck" { bumps.len().saturating_sub(120).max(1) } else { bumps.len() };
    bumps.truncate(ridden);
    out.rms = (bumps.iter().map(|b| b * b).sum::<f64>() / bumps.len() as f64).sqrt();
    bumps.sort_by(f64::total_cmp);
    out.p99 = bumps[((bumps.len() as f64 * 0.99) as usize).min(bumps.len() - 1)];
    (out.one_off, out.two_off) = (f64::from(one) / whole, f64::from(two) / whole);
    out.four_off = f64::from(four) / whole;
    out.came = s;
    out.seconds = whole / TICKS;
    out.speed = s / out.seconds;
    out
}

fn planar(v: [f64; 3]) -> f64 {
    v[0].hypot(v[2])
}

/// What the car does on flat ground, by the step count.
pub fn trials(steps: u32) {
    let road = Arc::new(Ground::sheet(-2..2, -4..400, |_, _| 0.0));
    let field = Arc::new(Ground::sheet(-30..30, -30..30, |_, _| 0.0));
    let at = |sim: &Sim| sim.at(0, [0.0; 3]);
    let run = |sim: &mut Sim, seconds: f64, input: Input| {
        sim.cars[0].input = input;
        for _ in 0..(seconds * TICKS) as u32 {
            sim.tick();
        }
    };

    // At rest: dropped from 0.3 m, then left alone.
    let mut sim = Sim::new(Arc::clone(&road), Split::Columns, steps);
    sim.add([0.0, 0.3, 0.0], 0.0, [0.0, 1.0, 0.0]);
    run(&mut sim, 5.0, Input::default());
    let first = at(&sim);
    run(&mut sim, 20.0, Input::default());
    let last = at(&sim);
    println!(
        "rest: {:.4} m over the ground, moved {:.2} mm in 20 s, speed {:.1e} m/s, struts {:.3?}, loads {:.0?}, {} hull",
        last[1],
        planar([last[0] - first[0], 0.0, last[2] - first[2]]) * 1000.0,
        planar(sim.velocity(0, [0.0; 3])),
        sim.cars[0].wheels.map(|w| w.strut),
        sim.cars[0].wheels.map(|w| w.load),
        if sim.told[0].hull { "on its" } else { "off its" },
    );

    // Flat out, then all brakes.
    let mut marks = Vec::new();
    let start = at(&sim)[2];
    sim.cars[0].input = Input { throttle: 1.0, ..Input::default() };
    let mut top = 0.0f64;
    let (mut lifted, mut squat) = (0, 0.0f64);
    for tick in 0..(60.0 * TICKS) as u32 {
        sim.tick();
        let v = sim.velocity(0, [0.0; 3])[2];
        for goal in [50.0, 100.0, 130.0] {
            if v * 3.6 >= goal && !marks.iter().any(|&(g, _, _)| g == goal) {
                marks.push((goal, f64::from(tick) / TICKS, at(&sim)[2] - start));
            }
        }
        lifted += u32::from(sim.cars[0].wheels.iter().any(|w| !w.on));
        squat = squat.max(sim.axes(0)[2][1].asin().to_degrees());
        top = top.max(v * 3.6);
    }
    println!("flat out: (km/h, s, m) {marks:.1?}, top {top:.1} km/h, nose up {squat:.1} deg, {lifted} ticks lifted");
    for from in [100.0, 50.0] {
        while sim.velocity(0, [0.0; 3])[2] * 3.6 > from {
            run(&mut sim, 1.0 / TICKS, Input::default());
        }
        let begin = at(&sim)[2];
        let (mut dive, mut time) = (0.0f64, 0.0);
        sim.cars[0].input = Input { brake: 1.0, ..Input::default() };
        while sim.velocity(0, [0.0; 3])[2] > 0.05 && time < 20.0 {
            sim.tick();
            time += 1.0 / TICKS;
            dive = dive.min(sim.axes(0)[2][1].asin().to_degrees());
        }
        println!("brakes from {from} km/h: {:.1} m, {time:.2} s, nose down {dive:.1} deg", at(&sim)[2] - begin);
        run(&mut sim, 2.0, Input { throttle: 1.0, ..Input::default() });
        if from > 60.0 {
            run(&mut sim, 6.0, Input { throttle: 1.0, ..Input::default() });
        }
    }

    // Round a corner, steered harder and harder at a held speed.
    for (speed, steer) in
        [(5.0, 0.60), (10.0, 0.08), (10.0, 0.2), (10.0, 0.6), (15.0, 0.1), (15.0, 0.6), (25.0, 0.05), (25.0, 0.6)]
    {
        let mut sim = Sim::new(Arc::clone(&field), Split::Columns, steps);
        sim.add([-100.0, 0.0, -100.0], 0.0, [0.0, 1.0, 0.0]);
        run(&mut sim, 1.0, Input::default());
        sim.launch(0, speed);
        run(&mut sim, 1.0, Input { throttle: 0.2, ..Input::default() });
        let (mut roll, mut lifted, mut most, mut turned) = (0.0f64, 0, 0.0f64, 0.0);
        let mut old = sim.velocity(0, CAR.centre);
        for tick in 0..(6.0 * TICKS) as u32 {
            let v = planar(sim.velocity(0, [0.0; 3]));
            sim.cars[0].input = Input { throttle: ((speed - v) * 0.5).clamp(0.0, 1.0), steer, ..Input::default() };
            sim.tick();
            let now = sim.velocity(0, CAR.centre);
            let g = planar([now[0] - old[0], 0.0, now[2] - old[2]]) * TICKS / GRAVITY;
            old = now;
            if tick as f64 > 2.0 * TICKS {
                turned += g;
            }
            most = most.max(g);
            roll = roll.max(sim.axes(0)[0][1].abs().asin().to_degrees());
            lifted += u32::from(sim.cars[0].wheels.iter().any(|w| !w.on));
        }
        println!(
            "corner at {speed} m/s, steered {steer}: {:.2} g held ({most:.2} most) at {:.1} m/s, roll {roll:.1} deg, {lifted} ticks lifted, up {:.2}",
            turned / (4.0 * TICKS - 1.0),
            planar(sim.velocity(0, [0.0; 3])),
            sim.axes(0)[1][1],
        );
    }

    // A swerve left and right.
    for speed in [15.0, 25.0] {
        let mut sim = Sim::new(Arc::clone(&field), Split::Columns, steps);
        sim.add([-20.0, 0.0, -200.0], 0.0, [0.0, 1.0, 0.0]);
        run(&mut sim, 1.0, Input::default());
        sim.launch(0, speed);
        let (mut roll, mut lifted) = (0.0f64, 0);
        for tick in 0..(6.0 * TICKS) as u32 {
            let t = f64::from(tick) / TICKS;
            let steer = if t < 1.0 {
                0.3
            } else if t < 2.0 {
                -0.3
            } else {
                0.0
            };
            sim.cars[0].input = Input { throttle: 0.2, steer, ..Input::default() };
            sim.tick();
            roll = roll.max(sim.axes(0)[0][1].abs().asin().to_degrees());
            lifted += u32::from(sim.cars[0].wheels.iter().any(|w| !w.on));
        }
        println!("swerve at {speed} m/s: roll {roll:.1} deg, {lifted} ticks lifted, up {:.2}", sim.axes(0)[1][1]);
    }

    // Parked on an even slope, and driven up it from rest.
    for degrees in [15.0f64, 25.0, 30.0, 35.0, 38.0, 42.0] {
        let rise = degrees.to_radians().tan();
        let slope = Arc::new(Ground::sheet(-3..3, -8..40, move |_, z| z * rise));
        let up = [0.0, degrees.to_radians().cos(), -degrees.to_radians().sin()];
        let mut said = format!("slope of {degrees} deg:");
        for yaw in [0.0, 90.0f64] {
            let mut sim = Sim::new(Arc::clone(&slope), Split::Columns, steps);
            sim.add([4.0, 4.0 * rise + 0.05, 4.0], yaw.to_radians(), up);
            let held = Input { brake: 1.0, handbrake: true, ..Input::default() };
            run(&mut sim, 3.0, held);
            let first = at(&sim);
            run(&mut sim, 10.0, held);
            let last = at(&sim);
            let by = [0, 1, 2].map(|i| last[i] - first[i]);
            said += &format!(
                " {} it crept {:.1} mm in 10 s (up {:.2}),",
                if yaw == 0.0 { "up" } else { "across" },
                planar(by) * 1000.0,
                sim.axes(0)[1][1]
            );
            if yaw == 0.0 {
                run(&mut sim, 6.0, Input { throttle: 1.0, ..Input::default() });
                said += &format!(" climbed {:.1} m in 6 s,", at(&sim)[1] - last[1]);
            }
        }
        println!("{said}");
    }
}
