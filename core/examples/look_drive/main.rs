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

use mork_core::look_ground::SEED;
use mork_core::look_ground::field::{Field, STAGE_LOW, STAGE_SIZE};

fn bake(folder: &Path) {
    let field = ground::stage_field();
    let acts = ground::acts(&field);
    let world = ground::world(field, &acts);
    for (name, ground) in ground::grounds(&world, &["facets", "ramps", "blocks"]) {
        println!("{name}: {} columns, {} triangles", ground.columns.len(), ground.count());
        ground.write(&folder.join(format!("{name}.ground"))).expect("the folder takes a file");
    }
}

/// Bakes a field with another throw of the noise and another share of the small bumps, as facets alone or as ramps too.
fn bake_field(folder: &Path, name: &str, push: f64, bumps: f64, ramps: bool) {
    let field = Field::with(SEED, push, bumps);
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
            bake_field(&folder, word(1), number(2), number(3), word(4) == "ramps");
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
            let Some(course) = course::courses().into_iter().find(|c| c.name == word(2)) else {
                return eprintln!("no such course");
            };
            let way = Way { steps: steps(4), frames: true, ..Way::default() };
            let report = single::drive::drive(word(1), &ground, &course, word(3).parse().unwrap_or(5.0), way);
            for f in &report.frames {
                println!("{}", serde_json::to_string(f).unwrap_or_default());
            }
            say(&[report]);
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
            "bake | field <name> <push> <bumps> [ramps] | map <ground> | one <ground> <course> <m/s> <steps> | \
             flat <single|double> <steps> | courses | rides | climbs, these <single|double> <steps> [<ground>...]"
        ),
    }
}
