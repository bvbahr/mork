//! Times the Rust over steps that were recorded where they were made (`stepped::given`), a sample each case, for the port
//! to Blood: `time FILE PASSES`, as an oracle's. `told FILE` says what they are. Both make every step again, and end where
//! one doesn't come to what it is recorded to. `pick FILE OUT CASE.STEP...` writes single steps of a recording, each as a
//! case with as much of its ground as it needs, to be kept beside the code.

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
        ["pick", file, out, ref picked @ ..] => {
            let bytes = fs::read(file)?;
            let (cases, mut written) = (split(&bytes)?, Vec::new());
            for name in picked {
                let (case, step) = name.split_once('.').ok_or("name a step as CASE.STEP")?;
                let (case, step) = (case.parse::<usize>()?, step.parse()?);
                let mut kept = made(case, cases.get(case).ok_or("no such case")?)?;
                kept.cut_to(step).ok_or("no such step")?;
                let mut bytes = Vec::new();
                kept.write(&mut bytes);
                written.extend(u32::try_from(bytes.len())?.to_le_bytes());
                written.extend(bytes);
                written.extend(kept.answer().to_le_bytes());
            }
            fs::write(out, written)?;
        }
        _ => return Err("name `time FILE PASSES`, `told FILE` or `pick FILE OUT CASE.STEP...`".into()),
    }
    Ok(())
}

/// A case's bytes and its answer.
type Recorded<'a> = (&'a [u8], u64);

fn read(file: &str) -> Result<Vec<Steps<GIVEN>>, Box<dyn Error>> {
    split(&fs::read(file)?)?.iter().enumerate().map(|(n, of)| made(n, of)).collect()
}

/// The cases of a recording, each after its length and before its answer.
fn split(mut rest: &[u8]) -> Result<Vec<Recorded<'_>>, Box<dyn Error>> {
    let mut out = Vec::new();
    while let Some((size, after)) = rest.split_first_chunk() {
        let (case, after) = after.split_at_checked(u32::from_le_bytes(*size) as usize).ok_or("cut short")?;
        let (told, after) = after.split_first_chunk().ok_or("cut short")?;
        out.push((case, u64::from_le_bytes(*told)));
        rest = after;
    }
    Ok(out)
}

fn made(n: usize, &(bytes, told): &Recorded<'_>) -> Result<Steps<GIVEN>, Box<dyn Error>> {
    let case = Steps::read(bytes).ok_or_else(|| format!("case {n} differs"))?;
    if told == case.answer() { Ok(case) } else { Err(format!("the answer of case {n} differs").into()) }
}
