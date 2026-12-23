//! Drives of a car: the trials on flat ground that it is tuned by, and the courses over the hill.

use std::sync::Arc;

use super::sim::{Input, Sim, Split, TICKS};
use crate::car::{CAR, GRAVITY};
use crate::ground::Ground;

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
