//! The look study's drive (U-KZHVP37SBDUUYH37, never merged): one car by Rapier over the stage's hill as facets, as
//! ramps and as plain half-metre steps. `bake` writes the grounds, which the other commands read, to the folder that
//! `LOOK_DRIVE` names.
#![allow(clippy::pedantic, dead_code, reason = "a study's tool, never merged")]
#![allow(clippy::duplicate_mod, clippy::unnecessary_cast, reason = "sim.rs is compiled once for each precision")]

mod car;
mod course;
mod double;
mod ground;
mod single;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use course::{Course, Report, Way};
use ground::Ground;
use mork_heap::HeapCounts;
use mork_test_support::CountingAllocator;

use mork_core::look_ground::SEED;
use mork_core::look_ground::field::{Field, GENTLE, Rough, STAGE_LOW, STAGE_SIZE, STEEP};
use mork_core::look_ground::rules::{Act, Stuff};

fn bake(folder: &Path) {
    let field = ground::stage_field();
    let acts = ground::acts(&field);
    let world = ground::world(field, &acts);
    for (name, ground) in ground::grounds(&world, &["facets", "ramps", "blocks"]) {
        println!("{name}: {} columns, {} triangles", ground.columns.len(), ground.count());
        ground.write(&folder.join(format!("{name}.ground"))).expect("the folder takes a file");
    }
}

/// Bakes a field of another roughness, as facets alone or as ramps too.
fn bake_field(folder: &Path, name: &str, rough: Rough, ramps: bool) {
    let field = Field::by(SEED, rough);
    let leans: Vec<f64> = (0..STAGE_SIZE[2])
        .flat_map(|j| (0..STAGE_SIZE[0]).map(move |i| [i + STAGE_LOW[0], j + STAGE_LOW[2]].map(f64::from)))
        .map(|p| field.lean(p[0], p[1]))
        .collect();
    let share = |low: f64, high: f64| {
        100.0 * leans.iter().filter(|l| (low..high).contains(l)).count() as f64 / leans.len() as f64
    };
    println!(
        "the land leans up to {GENTLE} degrees on {:.0}%, up to {STEEP} on {:.0}%, more on {:.0}% of the stage",
        share(0.0, GENTLE),
        share(GENTLE, STEEP),
        share(STEEP, 90.0)
    );
    let acts = ground::acts(&field);
    let world = ground::world(field, &acts);
    let wanted: &[&str] = if ramps { &["facets", "ramps"] } else { &["facets"] };
    for (kind, ground) in ground::grounds(&world, wanted) {
        let name = if kind == "facets" { name.to_string() } else { format!("{name}-{kind}") };
        println!("{name}: {} triangles", ground.count());
        ground.write(&folder.join(format!("{name}.ground"))).expect("the folder takes a file");
    }
}

/// Writes the height of a ground over the stage, a value each quarter metre, for a picture of it.
fn map(folder: &Path, name: &str) {
    let ground = ground::Ground::read(&folder.join(format!("{name}.ground"))).expect("a baked ground");
    let mut out = Vec::new();
    for j in 0..STAGE_SIZE[2] * 2 {
        for i in 0..STAGE_SIZE[0] * 2 {
            let at = [i, j].map(|c| (f64::from(c) + 0.5) * 0.25);
            let (x, z) = (f64::from(STAGE_LOW[0]) * 0.5 + at[0], f64::from(STAGE_LOW[2]) * 0.5 + at[1]);
            let (y, normal) = ground.under(x, z, 500.0).unwrap_or((f64::NAN, [0.0; 3]));
            for value in [y, normal[0], normal[1], normal[2]] {
                out.extend((value as f32).to_le_bytes());
            }
        }
    }
    std::fs::write(folder.join(format!("{name}.map")), out).expect("the folder takes a file");
}

#[global_allocator]
static COUNTING: CountingAllocator = CountingAllocator;

/// The process's allocations so far and their bytes.
fn counted() -> (u64, u64) {
    let now = HeapCounts::now();
    (now.allocations, now.bytes)
}

/// Bakes the calm field with an edit at the parked car: its front left wheel's block dug, one placed under its belly,
/// one placed against that wheel from the front and one placed into the wheel.
fn bake_edits(folder: &Path) {
    let [x, z] = single::checks::PARKED.map(|c| (c * 2.0) as i32);
    for (name, place) in
        [("dug", None), ("belly", Some([x, z])), ("before", Some([x + 1, z + 4])), ("into", Some([x + 1, z + 2]))]
    {
        let field = Field::with(SEED, 0.3, 0.0);
        let mut acts = ground::acts(&field);
        let top = |x: i32, z: i32| [x, field.surface(x, z), z];
        acts.push(match place {
            None => Act::Dig(top(x + 1, z + 2)),
            Some([x, z]) => Act::Against(top(x, z), [0, 1, 0], Stuff::Ground),
        });
        let world = ground::world(field, &acts);
        for (_, ground) in ground::grounds(&world, &["facets"]) {
            ground.write(&folder.join(format!("calm-{name}.ground"))).expect("the folder takes a file");
        }
    }
}

const GROUNDS: [&str; 3] = ["facets", "ramps", "blocks"];

fn read(folder: &Path, name: &str) -> Arc<Ground> {
    Arc::new(Ground::read(&folder.join(format!("{name}.ground"))).expect("a baked ground"))
}

/// Runs many drives over a few threads and gives their reports in the order they were asked for.
fn all(drives: &[(String, Arc<Ground>, Course, f64)], double: bool, way: Way) -> Vec<Report> {
    let next = AtomicUsize::new(0);
    let done = Mutex::new(vec![Report::default(); drives.len()]);
    std::thread::scope(|scope| {
        for _ in 0..6 {
            scope.spawn(|| {
                while let Some((name, ground, course, speed)) = drives.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let i = drives.iter().position(|d| std::ptr::eq(&d.2, course)).unwrap_or_default();
                    let report = if double {
                        double::drive::drive(name, ground, course, *speed, way)
                    } else {
                        single::drive::drive(name, ground, course, *speed, way)
                    };
                    if let Ok(mut done) = done.lock() {
                        done[i] = report;
                    }
                }
            });
        }
    });
    done.into_inner().unwrap_or_default()
}

fn say(reports: &[Report]) {
    for report in reports {
        println!("{}", serde_json::to_string(report).unwrap_or_default());
    }
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let word = |i: usize| words.get(i).map(String::as_str).unwrap_or_default();
    let steps = |i: usize| word(i).parse().unwrap_or(4);
    let folder = PathBuf::from(std::env::var("LOOK_DRIVE").unwrap_or_else(|_| ".".into()));
    // The grounds that are named from a word on, or the three.
    let named = |from: usize| -> Vec<&str> {
        let own: Vec<&str> = words.iter().skip(from).map(String::as_str).collect();
        if own.is_empty() { GROUNDS.to_vec() } else { own }
    };
    match word(0) {
        "bake" => bake(&folder),
        "field" => {
            let number = |i: usize| word(i).parse().expect("a number");
            let (rough, last) = if word(2) == "leaning" {
                (Rough::Leaning, word(3))
            } else {
                (Rough::Even { push: number(2), bumps: number(3) }, word(4))
            };
            bake_field(&folder, word(1), rough, last == "ramps");
        }
        "map" => map(&folder, word(1)),
        "flat" if word(1) == "double" => double::drive::trials(steps(2)),
        "flat" => single::drive::trials(steps(2)),
        // Every course on every ground at every speed.
        "courses" => {
            let mut drives = Vec::new();
            for &name in &named(3) {
                let ground = read(&folder, name);
                for course in course::courses() {
                    for speed in [5.0, 10.0, 15.0] {
                        drives.push((name.to_string(), Arc::clone(&ground), course.clone(), speed));
                    }
                }
            }
            say(&all(&drives, word(1) == "double", Way { steps: steps(2), ..Way::default() }));
        }
        // One drive told tick by tick: the ground, the course and the speed, as `courses` names them.
        "one" => {
            let ground = read(&folder, word(1));
            let facets = read(&folder, "facets");
            let all = course::courses()
                .into_iter()
                .chain(course::rides(&facets, 200, 22.0))
                .chain(course::climbs(&facets, 600).into_iter().map(|(_, c)| c));
            let Some(course) = all.into_iter().find(|c| c.name == word(2)) else {
                return eprintln!("no such course");
            };
            let way = Way { steps: steps(4), frames: true, ..Way::default() };
            let report = single::drive::drive(word(1), &ground, &course, word(3).parse().unwrap_or(5.0), way);
            for f in &report.frames {
                println!("{}", serde_json::to_string(f).unwrap_or_default());
            }
            say(&[report]);
        }
        "bake-edits" => bake_edits(&folder),
        "seams" if word(1) == "double" => double::checks::seams(steps(2)),
        "seams" => single::checks::seams(steps(2)),
        // The gentle lines beside the same with one thing of the way they are run changed.
        "ways" => {
            let facets = read(&folder, "facets");
            let lines = course::rides(&facets, 200, 22.0);
            for name in ["calm", "facets"] {
                let ground = read(&folder, name);
                let drives: Vec<_> = lines
                    .iter()
                    .flat_map(|c| [5.0, 10.0, 15.0].map(|v| (name.to_string(), Arc::clone(&ground), c.clone(), v)))
                    .collect();
                let way = Way { steps: steps(2), ..Way::default() };
                let mut ways = vec![
                    ("plain", false, way),
                    ("again", false, way),
                    ("double", true, way),
                    ("one-collider", false, Way { split: course::Split::One, ..way }),
                    ("moving-frame", false, Way { moving: true, ..way }),
                    ("double-moving", true, Way { moving: true, ..way }),
                    ("double-one", true, Way { split: course::Split::One, ..way }),
                ];
                ways.extend([1_000, 8_000, 64_000].map(|far| match far {
                    1_000 => ("far-1-km", false, Way { far, ..way }),
                    8_000 => ("far-8-km", false, Way { far, ..way }),
                    _ => ("far-64-km", false, Way { far, ..way }),
                }));
                for (named, double, way) in ways {
                    let reports = all(&drives, double, way);
                    let lines: Vec<String> =
                        reports.iter().map(|r| serde_json::to_string(r).unwrap_or_default()).collect();
                    let file = folder.join(format!("way-{name}-{named}.jsonl"));
                    std::fs::write(file, lines.join("\n")).expect("the folder takes a file");
                }
            }
        }
        "edits" => {
            let after = [
                ("a block dug under the front left wheel", "calm-dug"),
                ("a block placed under the belly", "calm-belly"),
                ("a block placed half a metre before that wheel", "calm-before"),
                ("a block placed into that wheel", "calm-into"),
            ]
            .map(|(said, name)| (said, read(&folder, name)));
            single::checks::edits(&read(&folder, "calm"), &after, steps(1));
        }
        "saves" => {
            let lines = course::rides(&read(&folder, "facets"), 200, 22.0);
            for name in ["calm", "facets"] {
                println!("{name}:");
                for speed in [5.0, 10.0] {
                    single::checks::saves(&read(&folder, name), &lines, speed, steps(1));
                }
            }
        }
        "allocations" => {
            let lines = course::rides(&read(&folder, "facets"), 200, 22.0);
            for name in ["calm", "facets"] {
                single::checks::allocations(name, &read(&folder, name), &lines, steps(1), counted);
            }
        }
        // For the measuring host: under a minute, and nothing beside it.
        "time" => {
            let lines = course::rides(&read(&folder, "facets"), 200, 22.0);
            for name in ["calm", "facets", "calm-ramps", "blocks"] {
                single::checks::times(name, &read(&folder, name), &lines, steps(1));
            }
            println!("in double precision:");
            double::checks::times("calm", &read(&folder, "calm"), &lines, steps(1));
        }
        "costs" => {
            let lines = course::rides(&read(&folder, "facets"), 200, 22.0);
            for name in ["calm", "facets"] {
                single::checks::costs(name, &read(&folder, name), &lines, steps(1));
            }
        }
        // The lone block from several run-ups and a little to either side, to find a start from which it is met.
        "blocks" => {
            let mut drives = Vec::new();
            for &name in &named(3) {
                let ground = read(&folder, name);
                for (run, aside) in [3.0, 4.0, 5.0, 6.0].into_iter().flat_map(|r| [-0.15, 0.0, 0.15].map(|a| (r, a))) {
                    for speed in [5.0, 10.0, 15.0] {
                        let course = course::to_block(run, aside);
                        drives.push((name.to_string(), Arc::clone(&ground), course, speed));
                    }
                }
            }
            say(&all(&drives, word(1) == "double", Way { steps: steps(2), ..Way::default() }));
        }
        // Many lines that are chosen by the facets' own heights and driven on every ground.
        "rides" | "climbs" => {
            let facets = read(&folder, "facets");
            let lines: Vec<(f64, Course)> = if word(0) == "rides" {
                course::rides(&facets, 200, 22.0).into_iter().map(|c| (0.0, c)).collect()
            } else {
                course::climbs(&facets, 600)
            };
            let speeds: &[f64] = if word(0) == "rides" { &[2.5, 5.0, 10.0, 15.0] } else { &[5.0, 10.0] };
            let mut drives = Vec::new();
            for &name in &named(3) {
                let ground = read(&folder, name);
                for (steep, course) in &lines {
                    let named = Course { name: format!("{} {steep:.1}", course.name), points: course.points.clone() };
                    for &speed in speeds {
                        drives.push((name.to_string(), Arc::clone(&ground), named.clone(), speed));
                    }
                }
            }
            say(&all(&drives, word(1) == "double", Way { steps: steps(2), ..Way::default() }));
        }
        _ => eprintln!(
            "bake | bake-edits | seams | ways <single|double> <steps> | edits | saves | allocations | time | costs, these <steps> | field <name> <push> <bumps>|leaning [ramps] | map <ground> | one <ground> <course> <m/s> <steps> | \
             flat <single|double> <steps> | courses | rides | climbs, these <single|double> <steps> [<ground>...]"
        ),
    }
}
