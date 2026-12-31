//! Whose the single dear ticks are: what each tick cost and what the kernel says of it, and a loop without the engine
//! timed the same way. `STRIKES_COSTS=<file>` appends a line a tick to the file, after the run; the kernel is asked
//! outside the timed span. Linux only: elsewhere the kernel's columns are zero.

// getrusage and sched_getcpu, read through the system's C interface.
#![allow(unsafe_code, reason = "two calls that read the calling thread's own counters")]

use std::fmt::Write as _;
use std::io::{Read as _, Seek as _, Write as _};
use std::time::Instant;

use crate::thread_cpu;

/// The interrupt kinds told apart; `dev` is every numbered line.
const KINDS: [&str; 9] = ["LOC", "NMI", "PMI", "IWI", "RES", "CAL", "TLB", "dev", "other"];
/// Involuntary and voluntary switches, minor and major page faults.
const USAGE: usize = 4;

#[derive(Clone, Copy, Default)]
pub(super) struct Cost {
    /// The thread's CPU time, `CLOCK_THREAD_CPUTIME_ID`.
    pub(super) ms: f64,
    wall_ms: f64,
    cpu: i32,
    usage: [i64; USAGE],
    interrupts: [u64; KINDS.len()],
}

/// The kernel's counters, read where `STRIKES_COSTS` asks for them.
pub(super) struct Kernel {
    interrupts: Option<std::fs::File>,
    text: Vec<u8>,
}

impl Kernel {
    pub(super) fn new() -> Self {
        let wanted = std::env::var_os("STRIKES_COSTS").is_some() && cfg!(target_os = "linux");
        let interrupts = wanted.then(|| std::fs::File::open("/proc/interrupts").expect("the interrupts' counts"));
        Self { interrupts, text: vec![0; 1 << 16] }
    }

    #[cfg(target_os = "linux")]
    fn usage() -> (i32, [i64; USAGE]) {
        // SAFETY: `of` is a valid rusage the call writes; sched_getcpu takes nothing.
        unsafe {
            let mut of: libc::rusage = std::mem::zeroed();
            assert_eq!(libc::getrusage(libc::RUSAGE_THREAD, &raw mut of), 0, "getrusage");
            (libc::sched_getcpu(), [of.ru_nivcsw, of.ru_nvcsw, of.ru_minflt, of.ru_majflt])
        }
    }

    #[cfg(not(target_os = "linux"))]
    fn usage() -> (i32, [i64; USAGE]) {
        (0, [0; USAGE])
    }

    /// The counts of one CPU's column.
    fn counts(&mut self, cpu: usize) -> [u64; KINDS.len()] {
        let mut out = [0; KINDS.len()];
        let Some(file) = self.interrupts.as_mut() else { return out };
        file.rewind().expect("the interrupts' counts");
        let mut filled = 0;
        loop {
            let n = file.read(&mut self.text[filled..]).expect("the interrupts' counts");
            if n == 0 {
                break;
            }
            filled += n;
            assert!(filled < self.text.len(), "the interrupts' counts are longer than the buffer");
        }
        let text = std::str::from_utf8(&self.text[..filled]).expect("plain letters");
        for line in text.lines().skip(1) {
            let mut words = line.split_ascii_whitespace();
            let Some(name) = words.next().and_then(|w| w.strip_suffix(':')) else { continue };
            let Some(count) = words.nth(cpu).and_then(|w| w.parse::<u64>().ok()) else { continue };
            let kind = if name.bytes().all(|b| b.is_ascii_digit()) {
                KINDS.len() - 2
            } else {
                KINDS.iter().position(|&k| k == name).unwrap_or(KINDS.len() - 1)
            };
            out[kind] += count;
        }
        out
    }

    /// Times `work` on the thread's clock; the kernel's counters are read before the clock starts and after it stops.
    pub(super) fn time(&mut self, work: impl FnOnce()) -> Cost {
        let asked = self.interrupts.is_some();
        let (cpu, usage) = if asked { Self::usage() } else { (0, [0; USAGE]) };
        let interrupts = self.counts(usize::try_from(cpu).expect("a CPU"));
        // wall: measure
        let wall = asked.then(Instant::now);
        let began = thread_cpu::used().expect("the thread's CPU clock reads");
        work();
        let ms = thread_cpu::since(Some(began)).expect("the thread's CPU clock reads").as_secs_f64() * 1000.0;
        // wall: measure
        let wall_ms = wall.map_or(0.0, |w| w.elapsed().as_secs_f64() * 1000.0);
        let after = self.counts(usize::try_from(cpu).expect("a CPU"));
        let (ended_on, used) = if asked { Self::usage() } else { (0, [0; USAGE]) };
        Cost {
            ms,
            wall_ms,
            // Negative where the thread changed CPUs within the tick.
            cpu: if ended_on == cpu { cpu } else { -1 },
            usage: std::array::from_fn(|k| used[k] - usage[k]),
            interrupts: std::array::from_fn(|k| after[k].saturating_sub(interrupts[k])),
        }
    }
}

/// Appends a line a tick to `STRIKES_COSTS`, under `name`.
pub(super) fn write(name: &str, costs: impl Iterator<Item = Cost>) {
    let Some(path) = std::env::var_os("STRIKES_COSTS") else { return };
    let mut out = String::new();
    for (tick, c) in costs.enumerate() {
        let _ = write!(out, "{name} {tick} {:.6} {:.6} {}", c.ms, c.wall_ms, c.cpu);
        for (n, v) in ["nivcsw", "nvcsw", "minflt", "majflt"].iter().zip(c.usage) {
            let _ = write!(out, " {n}={v}");
        }
        for (n, v) in KINDS.iter().zip(c.interrupts) {
            let _ = write!(out, " {n}={v}");
        }
        out.push('\n');
    }
    let file = std::fs::OpenOptions::new().create(true).append(true).open(&path);
    file.and_then(|mut f| f.write_all(out.as_bytes())).expect("the costs' file takes them");
}

/// Ticks of fixed work without the engine: `STRIKES_LOOP_VISITS` reads and writes of one `f64` in each 64-byte line
/// of a 4 MiB buffer in turn, the same every tick, timed as a tick of the engine is.
#[test]
#[ignore = "a throwaway probe, run by name"]
fn machine_loop() {
    const WORDS: usize = (4 << 20) / 8;
    const WARM: usize = 300;
    let number = |name: &str, or: usize| std::env::var(name).map_or(or, |v| v.parse().expect("a number"));
    let (ticks, visits) = (number("STRIKES_LOOP_TICKS", 12_000), number("STRIKES_LOOP_VISITS", 100_000));
    let mut buffer = vec![1.0_f64; WORDS];
    let mut at = 0;
    let mut kept = 0.0_f64;
    let mut kernel = Kernel::new();
    let mut costs = Vec::with_capacity(ticks);
    for tick in 0..WARM + ticks {
        let cost = kernel.time(|| {
            for _ in 0..visits {
                let x = buffer[at];
                kept = x.mul_add(0.5, kept * 0.5);
                buffer[at] = x * 0.999_999 + 1e-6;
                at = (at + 8) % WORDS;
            }
        });
        std::hint::black_box(kept);
        if tick >= WARM {
            costs.push(cost);
        }
    }
    let mut ms: Vec<f64> = costs.iter().map(|c| c.ms).collect();
    ms.sort_by(f64::total_cmp);
    println!(
        "loop | ticks {ticks}, visits {visits}, 4 MiB | ms median {:.4}, p99 {:.4}, longest {:.4} | kept {kept:.6}",
        ms[ms.len() / 2],
        ms[ms.len() * 99 / 100],
        ms[ms.len() - 1]
    );
    write("loop", costs.into_iter());
}
