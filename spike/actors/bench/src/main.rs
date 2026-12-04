//! Compose time per actor and per frame of 300 actors, single thread: `actors-bench <mobs dir> <report.tsv>`.
//! The report is a TSV, one row per measure, so runs on different hosts line up by name.

use std::fmt::Write as _;
use std::hint::black_box;
use std::time::Instant;

use actors_core::{ActorInput, BoneXform, Humanoid, Scratch};

const ACTORS: usize = 300;
const FRAMES: usize = 2000;
const WARMUP_FRAMES: usize = 200;
const MOBS: [&str; 3] = ["shambler", "bogling", "gorehorn"];
/// One frame at the game's rate.
const DT: f64 = 1.0 / 60.0;

struct Actor {
    figure: usize,
    input: ActorInput,
    out: Vec<BoneXform>,
}

/// A deterministic crowd: a third attacking, a fifth flinching, speeds from standing to running.
fn crowd(figures: &[Humanoid]) -> Vec<Actor> {
    (0..ACTORS)
        .map(|n| {
            let figure = n % figures.len();
            let input = ActorInput {
                id: Some(n as u32),
                seed: n as f64,
                gait_phase: n as f64 * 0.7,
                speed: [0.0, 0.2, 0.9, 1.6, 3.0][n % 5],
                chasing: n % 7 == 0,
                attack_windup: if n % 3 == 0 { 0.4 } else { 0.0 },
                attack_windup_seconds: 0.6,
                idle_time: Some(n as f64 * 0.37),
                hit_flinch_time: (n % 5 == 4).then_some(0.1),
                head_yaw: [0.0, 0.3, -0.5][n % 3],
                ..ActorInput::default()
            };
            Actor { figure, input, out: vec![BoneXform::IDENTITY; figures[figure].body.bones.len()] }
        })
        .collect()
}

fn advance(actors: &mut [Actor], frame: usize) {
    for actor in actors {
        let input = &mut actor.input;
        input.gait_phase += input.speed * DT * 4.0;
        input.idle_time = input.idle_time.map(|t| t + DT);
        if input.attack_windup > 0.0 {
            input.attack_windup = 0.6 - (frame % 36) as f64 / 60.0;
        }
        if input.hit_flinch_time.is_some() {
            input.hit_flinch_time = Some((frame % 21) as f64 / 60.0);
        }
    }
}

#[derive(Default)]
struct Samples(Vec<f64>);

struct Row {
    n: usize,
    p50: f64,
    p99: f64,
    max: f64,
    mean: f64,
}

impl Samples {
    fn row(&self) -> Row {
        let mut sorted = self.0.clone();
        sorted.sort_by(f64::total_cmp);
        let n = sorted.len();
        let at = |q: f64| sorted[((n as f64 * q).ceil() as usize).clamp(1, n) - 1];
        Row { n, p50: at(0.5), p99: at(0.99), max: sorted[n - 1], mean: sorted.iter().sum::<f64>() / n as f64 }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [mobs_dir, report] = &args[..] else { panic!("usage: actors-bench <mobs dir> <report.tsv>") };
    let figures: Vec<Humanoid> = MOBS
        .iter()
        .map(|name| {
            let text = |kind: &str| std::fs::read_to_string(format!("{mobs_dir}/{name}.{kind}.json")).unwrap();
            Humanoid::from_json(&text("body"), &text("clips")).unwrap()
        })
        .collect();
    let mut scratches: Vec<Scratch> = figures.iter().map(Scratch::new).collect();
    let mut actors = crowd(&figures);

    let mut per_frame = Samples::default();
    let mut per_actor = Samples::default();
    for frame in 0..WARMUP_FRAMES + FRAMES {
        advance(&mut actors, frame);
        let measured = frame >= WARMUP_FRAMES;
        let frame_start = Instant::now();
        for actor in &mut actors {
            let start = Instant::now();
            figures[actor.figure].compose(&actor.input, &mut scratches[actor.figure], &mut actor.out);
            if measured {
                per_actor.0.push(start.elapsed().as_secs_f64() * 1e6);
            }
        }
        if measured {
            per_frame.0.push(frame_start.elapsed().as_secs_f64() * 1e6);
        }
        black_box(&actors);
    }
    // The frame's total includes the per-actor timer's own cost (two clock reads, about 0.05 us each actor),
    // so a second pass times the frame untimed per actor.
    let mut bare_frame = Samples::default();
    for frame in 0..FRAMES {
        advance(&mut actors, frame);
        let start = Instant::now();
        for actor in &mut actors {
            figures[actor.figure].compose(&actor.input, &mut scratches[actor.figure], &mut actor.out);
        }
        bare_frame.0.push(start.elapsed().as_secs_f64() * 1e6);
        black_box(&actors);
    }
    let per_bare_actor = Samples(bare_frame.0.iter().map(|t| t / ACTORS as f64).collect());

    let host = std::fs::read_to_string("/etc/hostname").unwrap_or_default().trim().to_string();
    let mut rows = String::new();
    for (measure, unit, samples) in [
        ("compose per actor, timed each", "us", &per_actor),
        ("compose per actor, frame total / 300", "us", &per_bare_actor),
        ("compose 300 actors, one frame", "us", &bare_frame),
        ("compose 300 actors, one frame, with per-actor timers", "us", &per_frame),
    ] {
        let r = samples.row();
        println!("{measure:<56} {unit:<3} n={:<6} p50={:<9.3} p99={:<9.3} max={:<9.3}", r.n, r.p50, r.p99, r.max);
        writeln!(rows, "{host}\t{measure}\t{unit}\t{}\t{}\t{}\t{}\t{}", r.n, r.p50, r.p99, r.max, r.mean).unwrap();
    }
    let empty = std::fs::metadata(report).map_or(true, |m| m.len() == 0);
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(report).unwrap();
    use std::io::Write as _;
    if empty {
        writeln!(file, "host\tmeasure\tunit\tn\tp50\tp99\tmax\tmean").unwrap();
    }
    file.write_all(rows.as_bytes()).unwrap();
}
