//! Every rule of the meetings' judge shown to fail, each by the smallest fault of its own, and the clean cases clean.
//! No engine runs here: two cars are told to the judge place by place, on the ground it judges by. A car's speed is
//! what its places make it, so no rule is broken by the telling itself; a fault says where it is not.
//!
//! `cargo test --release -p mork-core --lib strikes::meet_faults -- --ignored --nocapture`

use std::collections::BTreeSet;

use super::geom::{self, V, add, mul, sub};
use super::meet_judge::{Car, Record, Referee, Rule, STEP};
use super::meetings::{Built, Terrain, build};

/// The step in which the cars of most plants meet.
const MEET: usize = 45;
/// A car's middle over the flat ground.
const RIDE: f64 = 4.89;
/// Middle to middle, nose to nose, with nothing between the hulls.
const NOSE: f64 = 4.4;

/// A car's places: where it is at certain steps, straight and even between them, and at rest after the last.
type Keys = Vec<(usize, V)>;

fn at(keys: &Keys, i: usize) -> V {
    let next = keys.iter().position(|&(step, _)| step >= i);
    match next {
        None => keys.last().expect("a key").1,
        Some(0) => keys[0].1,
        Some(k) => {
            let ((a, p), (b, q)) = (keys[k - 1], keys[k]);
            add(p, mul(sub(q, p), (i - a) as f64 / (b - a) as f64))
        }
    }
}

/// Two cars on their way, and what is done to the telling of a step.
struct Plant {
    name: &'static str,
    land: Terrain,
    keys: [Keys; 2],
    /// The step in which the cars meet.
    meet: usize,
    tweak: Box<dyn Fn(usize, &mut [Car; 2])>,
    /// What must be found, and nothing else.
    finds: &'static [Rule],
    /// The steps that must be told as pushed over 5 mm.
    told: usize,
}

/// Two cars `x` m from the middle, closing at `speed` each, and stopped `gap` m apart in step `MEET`.
fn stop(speed: f64, gap: f64) -> [Keys; 2] {
    [-1.0, 1.0].map(|side: f64| {
        let end = side * (NOSE + gap) / 2.0;
        let from = end + side * speed * STEP * MEET as f64;
        vec![(0, [from, RIDE, 0.0]), (MEET, [end, RIDE, 0.0])]
    })
}

/// The same, and they go back as fast as they came until step 135.
fn bounce() -> [Keys; 2] {
    let mut keys = stop(10.0, 0.01);
    for (side, keys) in [-1.0, 1.0].into_iter().zip(&mut keys) {
        let end = keys[1].1;
        keys.push((135, add(end, [side * 10.0 * STEP * 90.0, 0.0, 0.0])));
    }
    keys
}

/// The stopped cars, and the first car goes on through these places.
fn then(more: &[(usize, V)]) -> [Keys; 2] {
    let mut keys = stop(10.0, 0.01);
    keys[0].extend_from_slice(more);
    keys
}

/// The first car's place when stopped, with the gap, and `deep` m further in.
fn first(deep: f64) -> V {
    [-(NOSE + 0.01) / 2.0 + deep, RIDE, 0.0]
}

/// The first car moved from the gap it stopped at to `depth` m into the other and back.
fn pushed_in(depth: f64, from: usize, full: usize, held: usize, back: usize) -> [Keys; 2] {
    let into = first(0.01 + depth);
    then(&[(from, first(0.0)), (full, into), (held, into), (back, first(0.0))])
}

/// A car going past a parked one with `over` m of their widths shared.
fn past(over: f64, speed: f64) -> [Keys; 2] {
    let aside = 1.8 - over;
    let from = -10.0;
    let steps = 200;
    [
        vec![(0, [from, RIDE, aside]), (steps, [from + speed * STEP * steps as f64, RIDE, aside])],
        vec![(0, [0.0, RIDE, 0.0])],
    ]
}

/// A car overtaking a parked one, a centimetre of their widths shared, that is pushed aside as it touches.
fn scrape() -> (usize, [Keys; 2]) {
    let meet = 45;
    let speed = 5.0;
    // In step `meet` the hulls come within 5 cm: 0.115 m from corner to corner along the way, 9 cm across.
    let near = [-(4.3 + 0.115), RIDE, 1.79];
    let back = |k: usize| add(near, [-speed * STEP * k as f64, 0.0, 0.0]);
    let touch = add(near, [speed * STEP * 2.0, 0.0, 0.0]);
    // Then slower along, and away from the other.
    let away: V = [3.0, 0.0, 3.5];
    let gone = add(touch, mul(away, STEP * 90.0));
    (meet, [vec![(0, back(meet)), (meet + 2, touch), (meet + 92, gone)], vec![(0, [0.0, RIDE, 0.0])]])
}

/// The first car goes 20 cm into the other, is thrown aside until 5 mm of their widths are shared, and goes on past.
fn aside_and_past() -> [Keys; 2] {
    let deep = first(0.21);
    let beside = add(deep, [0.0, 0.0, 1.795]);
    then(&[(47, deep), (74, beside), (205, [6.7, RIDE, 1.795])])
}

fn none() -> Box<dyn Fn(usize, &mut [Car; 2])> {
    Box::new(|_, _| {})
}

fn plants() -> Vec<Plant> {
    let plant =
        |name, keys, finds| Plant { name, land: Terrain::Level, keys, meet: MEET, tweak: none(), finds, told: 0 };
    // 9 cm to the side in each of ten steps, told without any speed.
    let mut creeps = plant(
        "9 cm a step sideways without speed",
        then(&[(135, first(0.0)), (145, add(first(0.0), [0.0, 0.0, 0.9]))]),
        &[Rule::Jumped],
    );
    creeps.tweak = Box::new(|i, cars| {
        if (136..=145).contains(&i) {
            cars[0].velocity = [0.0; 3];
        }
    });
    // A step to the side that the speed knows nothing of, taken where both are at rest: with the cars 29 cm over the
    // ground and far apart, or with their hulls 1 cm over it. `push`: the engine records it as a push.
    let stepped = |name, height: f64, by: f64, push: bool, finds, told| {
        let mut keys = bounce();
        for key in keys.iter_mut().flatten() {
            key.1[1] = height;
        }
        let rest = keys[0].last().expect("a key").1;
        keys[0].extend([(199, rest), (200, add(rest, [0.0, 0.0, by]))]);
        let mut stepped = plant(name, keys, finds);
        stepped.tweak = Box::new(move |i, cars| {
            if i == 200 {
                cars[0].velocity = [0.0; 3];
                if push {
                    let before = sub(cars[0].at, [0.0, 0.0, by]);
                    cars[0].record = Some(Record { by: [0.0; 3], at: before, turn: cars[0].turn });
                }
            }
        });
        stepped.told = told;
        stepped
    };
    let on_ground = 4.0 + 0.6 + 0.01;
    // At 10 m/s on the way in, one step goes twice as far, by a recorded speed of twice as much.
    let mut twice = plant("a recorded speed twice the others", stop(10.0, 0.01), &[Rule::Jumped]);
    twice.tweak = Box::new(|i, cars| {
        if i == 30 {
            let by = mul(cars[0].velocity, 2.0);
            cars[0].at = add(cars[0].at, mul(cars[0].velocity, STEP));
            cars[0].record = Some(Record { by, at: cars[0].at, turn: cars[0].turn });
        }
    });
    let mut out = vec![
        creeps,
        twice,
        stepped("1.5 cm in a step near nothing", RIDE, 0.015, false, &[Rule::Jumped], 0),
        stepped("2.5 cm in a step on the ground", on_ground, 0.025, false, &[Rule::Jumped], 0),
        stepped("1.5 cm in a step on the ground, not recorded", on_ground, 0.015, false, &[Rule::Jumped], 0),
        stepped("told: 1.5 cm pushed on the ground", on_ground, 0.015, true, &[], 1),
        stepped("3 cm pushed off nothing", RIDE, 0.03, true, &[Rule::Jumped], 1),
        plant("clean: stop at 1 cm", stop(10.0, 0.01), &[]),
        plant("clean: there and back", bounce(), &[]),
        plant("missed: stop at 6 cm", stop(10.0, 0.06), &[Rule::Missed]),
        plant("6 cm in the other 5 s after", pushed_in(0.06, 477, 495, 495, 513), &[Rule::InCarLate]),
        plant("6 cm in the other for 47 steps", pushed_in(0.06, 200, 220, 262, 282), &[Rule::Long]),
        plant("26 cm in the other", pushed_in(0.26, 100, 125, 125, 150), &[Rule::Deep]),
        plant(
            "a middle inside the other",
            pushed_in(2.3, 60, 270, 270, 480),
            &[Rule::Deep, Rule::Long, Rule::MiddleInside],
        ),
        plant(
            "bottom 6 cm in the ground 5 s after",
            then(&[(395, first(0.0)), (495, add(first(0.0), [0.0, -0.35, 0.0])), (595, first(0.0))]),
            &[Rule::InGroundLate],
        ),
        plant(
            "middle under the floor",
            then(&[(135, first(0.0)), (225, add(first(0.0), [0.0, -0.99, 0.0]))]),
            &[Rule::ThroughGround, Rule::InGroundLate],
        ),
        plant(
            "through the other",
            past(1.0, 10.0),
            &[Rule::PassedThrough, Rule::NoResponse, Rule::Deep, Rule::Long, Rule::MiddleInside],
        ),
        plant("a 1 cm scrape that nothing answers", past(0.01, 10.0), &[Rule::NoResponse]),
        // Side by side they are 1.748 m apart, so their widths share 5.2 cm from end to end.
        plant(
            "through the other, 5.2 cm deep",
            past(0.052, 10.0),
            &[Rule::PassedThrough, Rule::NoResponse, Rule::Long],
        ),
        plant("clean: 20 cm deep, thrown aside, past 5 mm deep", aside_and_past(), &[]),
    ];
    // The first ride in at 0.45 m/s each and go on for 4 steps after they are near.
    let mut slow = plant("no response: closing goes on for 4 steps", stop(0.45, 0.01), &[Rule::NoResponse]);
    slow.meet = 41;
    out.push(slow);
    // 40 m/s into a parked car, and 50 cm to the side in one step on the way.
    let step = 40.0 * STEP;
    let end = -(NOSE + 0.01) / 2.0;
    let way = |i: usize, z: f64| [end - step * (MEET - i) as f64, RIDE, z];
    let mut aside = plant(
        "50 cm sideways in a step at 40 m/s",
        [
            vec![(0, way(0, 0.0)), (29, way(29, 0.0)), (30, way(30, 0.5)), (MEET, way(MEET, 0.5))],
            vec![(0, [-end, RIDE, 0.0])],
        ],
        &[Rule::Jumped],
    );
    aside.tweak = Box::new(move |i, cars| {
        if i == 30 {
            cars[0].velocity = [40.0, 0.0, 0.0];
        }
    });
    out.push(aside);
    let mut nan = plant("one place not a number", stop(10.0, 0.01), &[Rule::NotANumber]);
    nan.tweak = Box::new(|i, cars| {
        if i == 135 {
            cars[0].at[0] = f64::NAN;
        }
    });
    out.push(nan);
    let mut tread = plant("one tread not a number", stop(10.0, 0.01), &[Rule::NotANumber]);
    tread.tweak = Box::new(|i, cars| {
        if i == 135 {
            cars[1].tread[2][1] = f64::NAN;
        }
    });
    out.push(tread);
    // 1.5 % of the moving energy before contact, in one step, to a car that has stopped.
    let mut rose = plant("energy rises 1.5 % in a step", stop(10.0, 0.01), &[Rule::EnergyStep]);
    rose.tweak = Box::new(|i, cars| {
        if i == 135 {
            cars[0].velocity = [(0.015_f64 * 2.0).sqrt() * 10.0 * std::f64::consts::SQRT_2, 0.0, 0.0];
        }
    });
    out.push(rose);
    // Three steps of 0.75 % each on top of what was there before contact.
    let mut stands = plant("energy creeps 2.25 % above before", bounce(), &[Rule::EnergyStands]);
    stands.tweak = Box::new(|i, cars| {
        if (60..70).contains(&i) {
            let more = 0.0075 * (i - 59).min(3) as f64;
            // Both cars' share of the moving energy, all given to the first.
            cars[0].velocity = [-10.0 * (1.0 + 2.0 * more).sqrt(), 0.0, 0.0];
        }
    });
    out.push(stands);
    let (meet, keys) = scrape();
    let mut graze = plant("clean: a 1 cm scrape", keys, &[]);
    graze.meet = meet;
    out.push(graze);
    // The house wall, 1.5 m beside the cars' line: the first car goes through it, or over it.
    let up = 3.3;
    let mut over = plant(
        "clean: over the wall",
        then(&[
            (135, first(0.0)),
            (435, add(first(0.0), [0.0, up, 0.0])),
            (795, add(first(0.0), [0.0, up, 4.0])),
            (1095, add(first(0.0), [0.0, 0.0, 4.0])),
        ]),
        &[],
    );
    over.land = Terrain::WallAlong;
    out.push(over);
    let mut through = plant(
        "through the wall",
        then(&[(135, first(0.0)), (540, add(first(0.0), [0.0, 0.0, 4.5]))]),
        &[Rule::ThroughGround],
    );
    through.land = Terrain::WallAlong;
    out.push(through);
    // Turned across, its nose level, and driven at the wall until it stands 4 cm out of the far face; then back.
    let back = add(first(0.0), [0.0, 0.0, -1.0]);
    let out_by = add(first(0.0), [0.0, 0.0, -0.16]);
    let mut nose = plant(
        "a nose 4 cm out of the wall's far face",
        then(&[(135, first(0.0)), (199, back), (300, out_by), (320, out_by), (420, back)]),
        &[Rule::ThroughGround],
    );
    nose.land = Terrain::WallAlong;
    nose.tweak = Box::new(|i, cars| {
        if i >= 200 {
            cars[0].turn = geom::about([0.0, 1.0, 0.0], std::f64::consts::FRAC_PI_2);
        }
    });
    out.push(nose);
    out
}

/// Tells the judge a plant's run. `narrow`: the states as 32 bits hold them. The drive counts as cut `lead` steps
/// before the cars meet.
fn judged(built: &Built, plant: &Plant, narrow: bool, lead: usize) -> super::meet_judge::Verdict {
    let told = |v: f64| if narrow { f64::from(v as f32) } else { v };
    let cars = |i: usize| {
        let mut cars = [0, 1].map(|c| {
            let keys = &plant.keys[c];
            let (before, now) = if i == 0 { (at(keys, 0), at(keys, 1)) } else { (at(keys, i - 1), at(keys, i)) };
            Car {
                at: at(keys, i).map(told),
                turn: geom::LEVEL,
                velocity: mul(sub(now, before), 1.0 / STEP).map(told),
                spin: [0.0; 3],
                tread: [[0.0; 2]; 4],
                record: None,
            }
        });
        (plant.tweak)(i, &mut cars);
        // Where a plant records nothing else, the car was moved where it is, by the speed it is told with.
        for car in &mut cars {
            car.record.get_or_insert(Record { by: car.velocity, at: car.at, turn: car.turn });
        }
        cars
    };
    let mut referee = Referee::new(built.site, &built.held, plant.meet + 1, plant.meet - lead);
    let mut i = 0;
    let mut over = referee.step(0, &cars(0));
    while !over && i < referee.end() {
        i += 1;
        over = referee.step(i, &cars(i));
    }
    referee.verdict()
}

#[test]
#[ignore = "a throwaway probe, run by name"]
fn every_rule() {
    let grounds = [Terrain::Level, Terrain::WallAlong].map(|land| (land, build(land)));
    let ground = |land: Terrain| &grounds.iter().find(|(l, _)| *l == land).expect("built").1;
    let mut shown = BTreeSet::new();
    let mut wrong = Vec::new();
    for narrow in [false, true] {
        let precision = if narrow { "f32" } else { "f64" };
        println!(
            "\n== {precision}\nplant | contact step | closest, cm | found (first step, worst step, value) | must find | steps told, largest mm"
        );
        for plant in plants() {
            let verdict = judged(ground(plant.land), &plant, narrow, 4);
            let found: BTreeSet<Rule> = verdict.found.iter().map(|f| f.rule).collect();
            let must: BTreeSet<Rule> = plant.finds.iter().copied().collect();
            let told: Vec<String> = verdict
                .found
                .iter()
                .map(|f| format!("{} ({}, {}, {:.3})", f.rule.name(), f.step, f.worst, f.value))
                .collect();
            let expected: Vec<&str> = must.iter().map(|r| r.name()).collect();
            println!(
                "{} | {} | {:.1} | {}{} | {} | {}, {:.1}",
                plant.name,
                verdict.contact.map_or("none".to_owned(), |c| c.to_string()),
                100.0 * verdict.closest,
                if told.is_empty() { "nothing".to_owned() } else { told.join("; ") },
                verdict.invalid.as_ref().map_or_else(String::new, |why| format!(" INVALID: {why}")),
                if expected.is_empty() { "nothing".to_owned() } else { expected.join(", ") },
                verdict.told_steps,
                1000.0 * verdict.told_most,
            );
            if found != must || verdict.invalid.is_some() || verdict.told_steps != plant.told {
                wrong.push(format!("{precision} {}", plant.name));
            }
            shown.extend(found);
        }
        // A run too short between the cut and contact, and a car that leaves the built ground, are invalid.
        let mut plant = plants().remove(0);
        let verdict = judged(ground(plant.land), &plant, narrow, 2);
        println!("cut 2 steps before contact | invalid: {:?}", verdict.invalid);
        if verdict.invalid.is_none() {
            wrong.push(format!("{precision} a late cut"));
        }
        plant.tweak = Box::new(|i, cars| {
            if i == 135 {
                cars[0].at[0] = -1000.0;
            }
        });
        let verdict = judged(ground(plant.land), &plant, narrow, 4);
        println!("off the built ground | invalid: {:?}, found {}", verdict.invalid, verdict.found.len());
        if verdict.invalid.is_none() || !verdict.found.is_empty() {
            wrong.push(format!("{precision} off the ground"));
        }
    }
    let unshown: Vec<&str> = Rule::ALL.iter().filter(|r| !shown.contains(r)).map(|r| r.name()).collect();
    println!("\nrules never found: {unshown:?}");
    assert!(unshown.is_empty(), "rules never shown to fail: {unshown:?}");
    assert!(wrong.is_empty(), "the judge did not answer as it must: {wrong:?}");
}
