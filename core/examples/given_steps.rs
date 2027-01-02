//! Times the Rust over steps that were recorded where they were made (`stepped::given`), a sample each case, for the port
//! to Blood: `time FILE PASSES`, as an oracle's. `told FILE` says what they are. Both make every step again, and end where
//! one doesn't come to what it is recorded to.

use std::error::Error;
use std::fs;

use mork_core::world;

mod drawn;
mod stepped;

use drawn::Case;
use stepped::cases::{GIVEN, Steps};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["told", file] => {
            let cases = read(file)?;
            let asks = cases.iter().map(Steps::count_of_all).sum::<usize>();
            let sweeps = cases.iter().map(Steps::sweeps_of_all).sum::<i64>();
            println!("{:>9} cases, {asks} steps, {sweeps} sweeps", cases.len());
            let mut told = Vec::new();
            for case in &cases {
                drawn::add(&mut told, case.rare());
            }
            for (name, count) in told {
                println!("{count:>9} {name}");
            }
        }
        ["time", file, passes] => drawn::time(&read(file)?, passes.parse()?),
        _ => return Err("name `time FILE PASSES` or `told FILE`".into()),
    }
    Ok(())
}

/// The cases of a recording, each after its length and before its answer.
fn read(file: &str) -> Result<Vec<Steps<GIVEN>>, Box<dyn Error>> {
    let bytes = fs::read(file)?;
    let (mut rest, mut out) = (&bytes[..], Vec::new());
    while let Some((size, after)) = rest.split_first_chunk() {
        let size = u32::from_le_bytes(*size) as usize;
        let case = after.get(..size).and_then(Steps::read).ok_or_else(|| format!("case {} differs", out.len()))?;
        let (told, after) = after[size..].split_first_chunk().ok_or("cut short")?;
        if u64::from_le_bytes(*told) != case.answer() {
            return Err(format!("the answer of case {} differs", out.len()).into());
        }
        out.push(case);
        rest = after;
    }
    Ok(out)
}
