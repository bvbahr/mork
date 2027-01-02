//! What the oracles of a body's way over the ground draw their cases from: numbers, and the two patches of the trial's
//! ground (`core/src/movement/facets/patches.rs`, which only tests have). A time is taken on the patches alone, as the
//! noise beside them asks for what no ground does.

#![allow(dead_code, reason = "each oracle draws what it needs")]
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "what is drawn is under its bound"
)]

use std::error::Error;
use std::fs;
use std::hint::black_box;
use std::time::Instant;

pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 16
    }

    /// A number from 0 to under `n`.
    pub fn to(&mut self, n: i32) -> i32 {
        (self.next() % n as u64) as i32
    }

    /// A number from `low` to `high`.
    pub fn within(&mut self, low: i32, high: i32) -> i32 {
        (i64::from(low) + (self.next() % (i64::from(high) - i64::from(low) + 1) as u64) as i64) as i32
    }

    pub fn one<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.to(of.len() as i32) as usize]
    }
}

/// Corners along x and z of a patch, one more than its cells.
pub const ALONG: usize = 17;

/// The depths at the corners of each patch's cells.
pub const PATCHES: [&[u8]; 2] = [
    include_bytes!("../../src/movement/facets/patches/rough.nodes"),
    include_bytes!("../../src/movement/facets/patches/calm.nodes"),
];

/// Corners up a patch.
pub const fn layers(nodes: &[u8]) -> usize {
    nodes.len() / 2 / ALONG / ALONG
}

pub fn depth(nodes: &[u8], at: [usize; 3]) -> i16 {
    let byte = 2 * (at[0] + ALONG * (at[2] + ALONG * at[1]));
    i16::from_le_bytes([nodes[byte], nodes[byte + 1]])
}

/// How the depth grows along x, y and z at a place where the patches' surface runs through.
pub fn facet(r: &mut Rng) -> [i32; 3] {
    loop {
        let nodes = r.one(&PATCHES);
        let mut at = [ALONG, layers(nodes), ALONG].map(|corners| r.to(corners as i32 - 1) as usize);
        let depth = |at: [usize; 3]| i32::from(depth(nodes, at));
        // From the cell's low corner to its high one, along the axes in any order.
        let first = r.to(3) as usize;
        let second = (first + 1 + r.to(2) as usize) % 3;
        let mut depths = [depth(at); 4];
        let mut grows = [0; 3];
        for (i, axis) in [first, second, 3 - first - second].into_iter().enumerate() {
            at[axis] += 1;
            depths[i + 1] = depth(at);
            grows[axis] = depths[i + 1] - depths[i];
        }
        if depths.iter().any(|&d| d > 0) && depths.iter().any(|&d| d <= 0) {
            return grows;
        }
    }
}

/// Folds what a case came to into one number, which one differing word changes.
pub fn fold(words: impl IntoIterator<Item = i64>) -> u64 {
    words.into_iter().fold(0xcbf2_9ce4_8422_2325, |hash, word| (hash ^ word as u64).wrapping_mul(0x100_0000_01b3))
}

/// What an oracle asks at once, and how it lies in a recording.
pub trait Case: Sized {
    /// The oracle's own numbers to draw from.
    const SEED: u64;
    /// Draws a case: from the patches' ground for kinds 0 and 1, and for 2 and 3 from noise.
    fn drawn(r: &mut Rng, kind: usize) -> Self;
    /// Whether it is from the patches.
    fn ground(&self) -> bool;
    fn write(&self, out: &mut Vec<u8>);
    fn answer(&self) -> u64;
    /// The cases in a sample of the time, so many that the clock is not what is timed.
    const AT_ONCE: usize = 64;
    /// What is timed, where that is less than the whole answer.
    fn timed(&self) -> u64 {
        self.answer()
    }
    /// The questions in a case.
    const ASKS: usize = 1;
    /// How many of its questions are of each kind that a recording is to have. Every case names them all, in one order.
    fn kinds(&self) -> Vec<(&'static str, usize)>;
    /// Of each kind there is to be one question in so many at least. A change to what is drawn could else lose a kind,
    /// and the port would still agree on all that is asked.
    const RAREST: usize = 200;
    /// What is told beside the kinds and needn't be there.
    fn rare(&self) -> Vec<(&'static str, usize)> {
        Vec::new()
    }
}

/// A recording of fewer than so many times `RAREST`, as is kept beside the code, may miss a kind by chance.
const ENOUGH: usize = 50;

/// An oracle's `main`: `write FILE CASES` writes the cases, each after its length (u32) and before its answer (u64),
/// and says how many questions are of each kind; `time CASES PASSES` prints the nanoseconds that each `AT_ONCE` of
/// those from the patches took, and a sum of what came out.
pub fn run<C: Case>() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let made = |count: &str| -> Result<_, Box<dyn Error>> {
        let mut r = Rng(C::SEED);
        Ok((0..count.parse()?).map(move |n: usize| C::drawn(&mut r, n % 4)))
    };
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["write", file, count] => {
            let mut out = Vec::new();
            let mut bytes = Vec::new();
            let (mut kinds, mut rare) = (Vec::new(), Vec::new());
            let mut questions = 0;
            for case in made(count)? {
                bytes.clear();
                case.write(&mut bytes);
                out.extend((bytes.len() as u32).to_le_bytes());
                out.extend(&bytes);
                out.extend(case.answer().to_le_bytes());
                questions += C::ASKS;
                add(&mut kinds, case.kinds());
                add(&mut rare, case.rare());
            }
            for (name, count) in &kinds {
                eprintln!("{count:>9} {name}");
            }
            for (name, count) in &rare {
                eprintln!("{count:>9} ({name})");
            }
            let least = if questions < ENOUGH * C::RAREST { 0 } else { questions / C::RAREST };
            if let Some((name, count)) = kinds.iter().find(|(_, count)| *count < least) {
                return Err(format!("only {count} of {questions} questions are of the kind `{name}`").into());
            }
            fs::write(file, out)?;
        }
        ["time", count, passes] => time(&made(count)?.filter(C::ground).collect::<Vec<_>>(), passes.parse()?),
        _ => return Err("name `write FILE CASES` or `time CASES PASSES`".into()),
    }
    Ok(())
}

pub fn add(sums: &mut Vec<(&'static str, usize)>, of: Vec<(&'static str, usize)>) {
    sums.resize(of.len(), ("", 0));
    for (sum, (name, count)) in sums.iter_mut().zip(of) {
        *sum = (name, sum.1 + count);
    }
}

/// Prints the nanoseconds that each `AT_ONCE` of `cases` took, a line each, and last a sum of what came out.
pub fn time<C: Case>(cases: &[C], passes: usize) {
    let mut samples = Vec::with_capacity(cases.len() / C::AT_ONCE * passes);
    let mut sum = 0_u64;
    for _ in 0..passes {
        for cases in cases.chunks_exact(C::AT_ONCE) {
            let start = Instant::now();
            sum = black_box(cases).iter().fold(sum, |sum, case| sum.wrapping_add(case.timed()));
            samples.push(start.elapsed().as_nanos());
        }
    }
    for sample in samples {
        println!("{sample}");
    }
    println!("sum {sum}");
}
