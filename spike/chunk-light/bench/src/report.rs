//! Samples, their summary, and the TSV report: one row per measure, so runs on different hosts
//! line up by name.

use std::fmt::Write as _;
use std::time::Instant;

pub struct Samples(Vec<f64>);

impl Samples {
    pub fn new() -> Self {
        Self(Vec::new())
    }

    pub fn push(&mut self, value: f64) {
        self.0.push(value);
    }

    /// Runs `f`, records its time in microseconds, and returns its result.
    pub fn time<T>(&mut self, f: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let out = f();
        self.0.push(start.elapsed().as_secs_f64() * 1e6);
        out
    }

    fn summary(&self) -> Summary {
        let mut sorted = self.0.clone();
        sorted.sort_by(f64::total_cmp);
        let n = sorted.len();
        if n == 0 {
            return Summary::default();
        }
        let at = |q: f64| sorted[((n as f64 * q).ceil() as usize).clamp(1, n) - 1];
        Summary { n, p50: at(0.5), p99: at(0.99), max: sorted[n - 1], mean: sorted.iter().sum::<f64>() / n as f64 }
    }
}

#[derive(Default)]
struct Summary {
    n: usize,
    p50: f64,
    p99: f64,
    max: f64,
    mean: f64,
}

pub struct Report {
    edge: usize,
    rows: String,
}

pub const HEADER: &str = "edge\tmeasure\tunit\tn\tp50\tp99\tmax\tmean";

impl Report {
    pub fn new(edge: usize) -> Self {
        Self { edge, rows: String::new() }
    }

    pub fn samples(&mut self, measure: &str, unit: &str, samples: &Samples) {
        let s = samples.summary();
        println!(
            "{:>2}  {measure:<44} {unit:<6} n={:<6} p50={:<12.2} p99={:<12.2} max={:<12.2}",
            self.edge, s.n, s.p50, s.p99, s.max
        );
        writeln!(self.rows, "{}\t{measure}\t{unit}\t{}\t{}\t{}\t{}\t{}", self.edge, s.n, s.p50, s.p99, s.max, s.mean)
            .expect("string write");
    }

    pub fn value(&mut self, measure: &str, unit: &str, value: f64) {
        let mut one = Samples::new();
        one.push(value);
        self.samples(measure, unit, &one);
    }

    /// Appends the rows to `path`, with the header if the file is empty.
    pub fn append(&self, path: &str, preamble: &str) -> std::io::Result<()> {
        use std::io::Write as _;
        let empty = std::fs::metadata(path).map_or(true, |m| m.len() == 0);
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
        if empty {
            writeln!(file, "{preamble}{HEADER}")?;
        }
        file.write_all(self.rows.as_bytes())
    }
}

/// Prints the report at `path` with the edges side by side: p50 / p99 / max per measure.
pub fn compare(path: &str) -> std::io::Result<()> {
    let text = std::fs::read_to_string(path)?;
    let mut measures: Vec<(String, String)> = Vec::new();
    let mut cells = std::collections::HashMap::new();
    for line in text.lines().filter(|l| !l.starts_with('#') && !l.starts_with("edge\t")) {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 8 {
            continue;
        }
        let key = (f[1].to_string(), f[2].to_string());
        if !measures.contains(&key) {
            measures.push(key.clone());
        }
        let num = |s: &str| s.parse::<f64>().unwrap_or(f64::NAN);
        let cell = if f[3] == "1" {
            format!("{}", fmt(num(f[4])))
        } else {
            format!("{} / {} / {}", fmt(num(f[4])), fmt(num(f[5])), fmt(num(f[6])))
        };
        cells.insert((f[0].to_string(), key), cell);
    }
    println!("\n{:<44} {:<6} {:<32} {:<32}", "measure (p50 / p99 / max)", "unit", "16", "32");
    for key in &measures {
        let get = |edge: &str| cells.get(&(edge.to_string(), key.clone())).cloned().unwrap_or_default();
        println!("{:<44} {:<6} {:<32} {:<32}", key.0, key.1, get("16"), get("32"));
    }
    Ok(())
}

fn fmt(v: f64) -> String {
    if v.abs() >= 100.0 || v.fract() == 0.0 { format!("{v:.0}") } else { format!("{v:.2}") }
}
