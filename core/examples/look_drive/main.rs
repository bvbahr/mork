//! The look study's drive (U-KZHVP37SBDUUYH37, never merged): one car by Rapier over the stage's hill as facets, as
//! ramps and as plain half-metre steps. `bake` writes the grounds, which the other commands read, to the folder that
//! `LOOK_DRIVE` names.
#![allow(clippy::pedantic, dead_code, reason = "a study's tool, never merged")]
#![allow(clippy::duplicate_mod, clippy::unnecessary_cast, reason = "sim.rs is compiled once for each precision")]

mod car;
mod double;
mod ground;
mod single;

use std::path::{Path, PathBuf};

use mork_core::look_ground::field::{STAGE_LOW, STAGE_SIZE};

fn bake(folder: &Path) {
    let field = ground::stage_field();
    let acts = ground::acts(&field);
    let world = ground::world(field, &acts);
    for (name, ground) in ground::grounds(&world, &["facets", "ramps", "blocks"]) {
        println!("{name}: {} columns, {} triangles", ground.columns.len(), ground.count());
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

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let word = |i: usize| words.get(i).map(String::as_str).unwrap_or_default();
    let steps = |i: usize| word(i).parse().unwrap_or(4);
    let folder = PathBuf::from(std::env::var("LOOK_DRIVE").unwrap_or_else(|_| ".".into()));
    match word(0) {
        "bake" => bake(&folder),
        "map" => map(&folder, word(1)),
        "flat" if word(1) == "double" => double::drive::trials(steps(2)),
        "flat" => single::drive::trials(steps(2)),
        _ => eprintln!("bake | map <ground> | flat <single|double> <steps>"),
    }
}
