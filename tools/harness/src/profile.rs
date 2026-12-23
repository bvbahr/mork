//! A play profile read back (capi/src/profile.rs writes it): what made it, its timings' summaries and
//! its frames' rows, of which it shows the frames that stood out, each with its systems and heap
//! counts beside the profile's usual ones. A play profile is a data point from a play session, never a
//! measurement: it names its build, content and machine but not the machine's load, governor or power,
//! so nothing here judges a figure against a budget (PILLARS.md, One reference machine).
//!
//! The harness links nothing of the workspace, so the writer and this reader are two files that must
//! agree: a line that does not read as its kind or comes out of its order, a column this reader does
//! not know and rows that count more than their summaries fail the read as a broken instrument, and
//! the suite's play run (`harness run window-play`) has the client write a profile and this read it.

use std::collections::BTreeMap;
use std::io::Write;

use crate::timing::{TIMINGS, broken, place, timing};
use crate::{Done, Exit};

/// A play profile's first line.
const PLAY: &str = "profile play, no measurement";

/// What made a profile, a part and its value a line, in the order the client writes them and this
/// reads them, after the first line and before the summaries.
const PARTS: [&str; 12] = [
    "build",
    "content",
    "view-distance-m",
    "session-view-distance-m",
    "fog-m",
    "host",
    "cpu-model",
    "threads",
    "gpu",
    "gpu-trail",
    "taken",
    "cause",
];

/// What the rows' lines begin with (capi/src/timings.rs): the line naming the columns, whose first
/// two are always these, a whole frame's row, and the row of the frame under way.
const COLUMNS: &str = "columns:";
const FIRST_COLUMNS: [&str; 2] = ["start-us", "capture"];
const WHOLE: &str = "whole";
const UNDER_WAY: &str = "under-way";

/// The clock the GPU's timings are read on, as their summaries name it. A row holds the GPU's times
/// of the frame the profile's trail of rows before it, as they arrive.
const GPU_TIMER: &str = "gpu timer";

/// The timings a frame stands out by: the wall time it took, the main thread's CPU on it, and the
/// GPU's time on it.
const STANDS_OUT_BY: [&str; 3] = ["frame-interval", "frame", "gpu"];

/// How many times its usual figure a frame takes to stand out: at a steady refresh, twice the usual
/// interval is a frame shown a refresh late, which is what a stutter is.
const STANDS_OUT: u64 = 2;

/// How many of the frames that stood out are shown: the worst, by how far they stood out.
const SHOWN: usize = 10;

/// Why a profile was written, as its `cause` part says (capi/src/profile.rs `MorkProfileCause`),
/// which decides what its last row, the frame under way, holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cause {
    /// The player pressed the key: the profile is written as the frame under way begins, before its
    /// work and before the GPU's times arrive in it, so its row is the capture's stall and holds no
    /// GPU time.
    Key,
    /// The client began to join again: the profile is written where the key's is.
    Rejoin,
    /// A run for play quit, or one that had rejoined: the profile is written after the last frame, so the frame under way is
    /// the game's, its CPU and the GPU's times arrived in it counted as in any other; the mark the
    /// writer gives it stalls no other frame. A quit on a failure cuts that frame short before its
    /// `frame` timing ends and before the GPU's times arrive, so a last row that counted no `frame`
    /// holds none of them, as a key's. A key pressed in the run's last frame marks the same row, and
    /// its stall is read as the game's: the writer does not tell the two apart, and it is rare.
    Quit,
}

/// A column of the rows, after the first two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Column {
    /// A timing, by its place in `TIMINGS`: the microseconds it counted in the frame and how many
    /// durations made them.
    Timing(usize),
    /// The Rust heap over the frame: its allocations, frees and bytes asked for.
    Allocations,
    Frees,
    Bytes,
    /// The Rust heap's bytes live at the frame's end.
    LiveBytes,
    /// The process's resident bytes as last read; 0 before the first reading.
    ResidentBytes,
}

/// The heap's columns by name, after the timings' (capi/src/timings.rs `HEAP_COLUMNS`).
const HEAP_COLUMNS: [(&str, Column); 5] = [
    ("allocations", Column::Allocations),
    ("frees", Column::Frees),
    ("bytes", Column::Bytes),
    ("live-bytes", Column::LiveBytes),
    ("resident-bytes", Column::ResidentBytes),
];

/// What one timing counted in a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Cell {
    micros: u64,
    count: u64,
}

/// What the heap counted in a frame (`Column`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Heap {
    allocations: u64,
    frees: u64,
    bytes: u64,
    live_bytes: i64,
    resident_bytes: u64,
}

/// What the rows say of a frame's GPU times.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Gpu {
    /// Its times arrived, or the session timed no GPU, so none were awaited.
    Arrived,
    /// Its result arrived as none: the GPU did not time it (the session's first frame never is).
    Untimed,
    /// Its times had not arrived when the profile was written.
    #[default]
    NotArrived,
}

/// A frame's row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Frame {
    /// When it began, in microseconds on the client's monotonic clock.
    start_us: u64,
    /// A profile was written in it: its stall is the capture's, not the game's. A quit's frame under
    /// way is not, whatever its row says (`Cause::Quit`).
    capture: bool,
    /// The frame under way as the profile was written, the last: its interval, the jobs finished
    /// after its boundary and its heap are not counted.
    under_way: bool,
    /// By place in `TIMINGS`, the GPU's moved back to the frame they timed (`Profile::read`).
    cells: [Cell; TIMINGS.len()],
    gpu: Gpu,
    heap: Heap,
}

impl Frame {
    /// Whether it tells the game's usual frames: whole, and no profile written in it.
    fn steady(&self) -> bool {
        !self.under_way && !self.capture
    }
}

/// A play profile, read.
#[derive(Debug)]
struct Profile {
    /// Each part's value, by place in `PARTS`.
    made: Vec<String>,
    gpu_trail: usize,
    cause: Cause,
    frames: Vec<Frame>,
}

/// Whether the profile a run quit with, `quit`, counts anew from the rejoin that wrote `rejoin`: its
/// rows begin after that one's end, and every frame and GPU time it sums up is one of its own rows', so
/// that none of the ending session's is among them, a GPU result that arrived late included.
pub(crate) fn check_counted_anew(rejoin: &str, quit: &str) -> Result<(), String> {
    let (rejoin, after) = (Profile::read(rejoin)?, Profile::read(quit)?);
    if rejoin.cause != Cause::Rejoin || after.cause != Cause::Quit {
        return Err("the profiles are not a rejoin's and then a quit's".into());
    }
    let ended = rejoin.frames.last().ok_or("the rejoin's profile holds no frame")?.start_us;
    let began = after.frames.first().ok_or("the quit's profile holds no frame")?.start_us;
    if began <= ended {
        return Err(format!("the quit's profile begins at {began} us, before the rejoin's ends at {ended} us"));
    }
    for name in ["frame-interval", "frame", "gpu"] {
        let at = place(name);
        let held: u64 = after.frames.iter().map(|frame| frame.cells[at].count).sum();
        let summed = quit
            .lines()
            .filter_map(|line| timing(line))
            .find(|(timed, ..)| *timed == name)
            .map_or(0, |(.., summary)| summary.counted);
        if summed == 0 || summed != held {
            return Err(format!("the quit's profile sums up {summed} of {name}, and its frames hold {held}"));
        }
    }
    Ok(())
}

/// The rows' columns, after the first two, from their line; refused, saying which, for a column the
/// harness does not know, one named twice and one missing.
fn columns(line: &str) -> Result<Vec<Column>, String> {
    let words: Vec<&str> = line.split(' ').collect();
    if words.get(..3) != Some(&[COLUMNS, FIRST_COLUMNS[0], FIRST_COLUMNS[1]]) {
        return Err(broken(line));
    }
    let timings = TIMINGS.iter().enumerate().map(|(at, name)| (*name, Column::Timing(at)));
    let known: Vec<(&str, Column)> = timings.chain(HEAP_COLUMNS).collect();
    let mut columns = Vec::new();
    for word in &words[3..] {
        let (_, column) = known
            .iter()
            .find(|(name, _)| name == word)
            .ok_or_else(|| format!("the column '{word}' is none the harness knows"))?;
        if columns.contains(column) {
            return Err(format!("the column '{word}' is named twice"));
        }
        columns.push(*column);
    }
    if let Some((name, _)) = known.iter().find(|(_, column)| !columns.contains(column)) {
        return Err(format!("the rows have no column '{name}'"));
    }
    Ok(columns)
}

/// A frame's row: `whole|under-way <start-us> yes|no`, then a timing's cell as `<micros>/<count>` and
/// the heap's as a number, in the columns' order.
fn row(line: &str, columns: &[Column]) -> Option<Frame> {
    let mut words = line.split(' ');
    let mut frame = Frame {
        under_way: match words.next()? {
            WHOLE => false,
            UNDER_WAY => true,
            _ => return None,
        },
        start_us: words.next()?.parse().ok()?,
        capture: match words.next()? {
            "yes" => true,
            "no" => false,
            _ => return None,
        },
        ..Frame::default()
    };
    for column in columns {
        let word = words.next()?;
        let heap = &mut frame.heap;
        match *column {
            Column::Timing(at) => {
                let (micros, count) = word.split_once('/')?;
                frame.cells[at] = Cell { micros: micros.parse().ok()?, count: count.parse().ok()? };
            }
            Column::Allocations => heap.allocations = word.parse().ok()?,
            Column::Frees => heap.frees = word.parse().ok()?,
            Column::Bytes => heap.bytes = word.parse().ok()?,
            Column::LiveBytes => heap.live_bytes = word.parse().ok()?,
            Column::ResidentBytes => heap.resident_bytes = word.parse().ok()?,
        }
    }
    words.next().is_none().then_some(frame)
}

/// The median, which a few frames that stood out move less than they would a mean; the lower of the
/// middle two of an even count, so it is a frame's figure.
fn median(mut values: Vec<u64>) -> Option<u64> {
    values.sort_unstable();
    values.get(values.len().saturating_sub(1) / 2).copied()
}

/// A figure against its usual, as how many times it: `2.4x`.
fn times(figure: u64, usual: u64) -> String {
    #[allow(clippy::cast_precision_loss)] // microseconds a frame
    let times = figure as f64 / usual as f64;
    format!("{times:.1}x")
}

impl Profile {
    /// The profile in `text`; refused, saying why, when a line does not read as its kind or comes out
    /// of its order, or the rows count more than the summaries do.
    fn read(text: &str) -> Result<Self, String> {
        let mut lines = text.lines().peekable();
        if lines.next() != Some(PLAY) {
            return Err(format!("its first line is not '{PLAY}': it is no play profile"));
        }
        let mut made = Vec::with_capacity(PARTS.len());
        let (mut gpu_trail, mut cause) = (None, None);
        for part in PARTS {
            let line = lines.next().ok_or_else(|| format!("it ends before its part {part}"))?;
            let value = line
                .strip_prefix(part)
                .and_then(|rest| rest.strip_prefix(' '))
                .ok_or_else(|| format!("the line '{line}' is not the part {part}, which comes there"))?;
            match part {
                "gpu-trail" => gpu_trail = Some(value.parse().map_err(|_| broken(line))?),
                "cause" => {
                    cause = Some(match value {
                        "key" => Cause::Key,
                        "rejoin" => Cause::Rejoin,
                        "quit" => Cause::Quit,
                        _ => return Err(broken(line)),
                    });
                }
                _ => {}
            }
            made.push(value.to_owned());
        }
        let mut summaries = BTreeMap::new();
        while let Some(line) = lines.next_if(|line| line.starts_with("timing ")) {
            let (name, clock, summary) = timing(line).ok_or_else(|| broken(line))?;
            if !TIMINGS.contains(&name) {
                return Err(format!("the timing '{name}' is none the harness knows"));
            }
            if summaries.insert(name, (clock, summary.counted)).is_some() {
                return Err(format!("the timing '{name}' is summed up twice"));
            }
        }
        let columns = columns(lines.next().ok_or("it has no line naming the rows' columns")?)?;
        let mut frames: Vec<Frame> = Vec::new();
        for line in lines {
            let frame = row(line, &columns).ok_or_else(|| broken(line))?;
            if frames.last().is_some_and(|last| last.under_way || last.start_us >= frame.start_us) {
                return Err(format!(
                    "the row '{line}' follows the frame under way, or one that began no earlier than it"
                ));
            }
            frames.push(frame);
        }
        for (at, name) in TIMINGS.iter().enumerate() {
            let counted: u64 = frames.iter().map(|frame| frame.cells[at].count).sum();
            let summed = summaries.get(name).map_or(0, |(_, counted)| *counted);
            if counted > summed {
                return Err(format!("its rows count {counted} of {name}, which its summary counts {summed} of"));
            }
        }
        let cause = cause.expect("PARTS holds the cause");
        if cause == Cause::Quit
            && let Some(last) = frames.last_mut().filter(|last| last.under_way)
        {
            last.capture = false;
        }
        let gpu: Vec<usize> = (0..TIMINGS.len())
            .filter(|at| summaries.get(TIMINGS[*at]).map(|(clock, _)| *clock) == Some(GPU_TIMER))
            .collect();
        let mut profile = Self { made, gpu_trail: gpu_trail.expect("PARTS holds the trail"), cause, frames };
        profile.move_gpu_back(&gpu);
        Ok(profile)
    }

    /// Moves the cells of the GPU's timings, `gpu` by place in `TIMINGS`, back by the trail, to the
    /// frames they timed, and says of each frame whether its times arrived: a frame under way cut
    /// short holds none (`Cause`), so the frames whose times would arrive in it have none.
    fn move_gpu_back(&mut self, gpu: &[usize]) {
        let arrivals = self.frames.len() - usize::from(self.cut_short());
        let frame_gpu = place("gpu");
        let timed = gpu.contains(&frame_gpu);
        for at in 0..self.frames.len() {
            let arrived = Some(at + self.gpu_trail).filter(|row| *row < arrivals).map(|row| self.frames[row].cells);
            let frame = &mut self.frames[at];
            frame.gpu = match arrived {
                _ if !timed => Gpu::Arrived,
                Some(cells) if cells[frame_gpu].count > 0 => Gpu::Arrived,
                Some(_) => Gpu::Untimed,
                None => Gpu::NotArrived,
            };
            for timing in gpu {
                frame.cells[*timing] = arrived.map_or_else(Cell::default, |cells| cells[*timing]);
            }
        }
    }

    /// Whether the last row is a frame under way that did not reach its GPU's times: a key's always,
    /// a quit's when it counted no `frame`, the quit a failure's (`Cause`).
    fn cut_short(&self) -> bool {
        self.frames.last().is_some_and(|last| {
            last.under_way
                && (matches!(self.cause, Cause::Key | Cause::Rejoin) || last.cells[place("frame")].count == 0)
        })
    }

    /// Each timing's usual figure, by place in `TIMINGS`: the median of what it counted in the steady
    /// frames that counted it.
    fn usual(&self) -> [Option<u64>; TIMINGS.len()] {
        std::array::from_fn(|at| {
            let counted = self.frames.iter().filter(|frame| frame.steady()).map(|frame| frame.cells[at]);
            median(counted.filter(|cell| cell.count > 0).map(|cell| cell.micros).collect())
        })
    }

    /// The frames that stood out, by place, with how far: the most any of `STANDS_OUT_BY` took of its
    /// usual, in thousandths, where that is at least `STANDS_OUT` times. A frame a profile was written
    /// in is passed over, as its stall is the capture's.
    fn stood_out(&self, usual: &[Option<u64>; TIMINGS.len()]) -> Vec<(usize, u64)> {
        let by = STANDS_OUT_BY.map(place);
        self.frames
            .iter()
            .enumerate()
            .filter(|(_, frame)| !frame.capture)
            .filter_map(|(at, frame)| {
                let most = by
                    .iter()
                    .filter_map(|timing| {
                        let usual = usual[*timing].filter(|usual| *usual > 0)?;
                        let cell = frame.cells[*timing];
                        (cell.count > 0 && cell.micros >= STANDS_OUT * usual).then(|| cell.micros * 1000 / usual)
                    })
                    .max()?;
                Some((at, most))
            })
            .collect()
    }

    /// Shows what made the profile, that it is no measurement, its frames, their usual figures and
    /// the heap over them, and the frames that stood out, the worst `SHOWN` in the order they came.
    fn show(&self, out: &mut dyn Write) -> Done {
        writeln!(
            out,
            "{PLAY}: a play session's frames, data points judged against no budget; the machine's load, governor \
             and power are not known"
        )?;
        for (part, value) in PARTS.iter().zip(&self.made) {
            writeln!(out, "{part} {value}")?;
        }
        let (Some(first), Some(last)) = (self.frames.first(), self.frames.last()) else {
            writeln!(out, "frames: none")?;
            return Ok(());
        };
        #[allow(clippy::cast_precision_loss)] // microseconds of a play session
        let since = |frame: &Frame| (frame.start_us - first.start_us) as f64 / 1000.0;
        let captured = self.frames.iter().filter(|frame| frame.capture).count();
        writeln!(
            out,
            "frames: {} over {:.1} ms{}; {captured} in which a profile was written, passed over; the GPU's times \
             moved back {} frames, to the frames they timed",
            self.frames.len(),
            since(last),
            match (last.under_way, self.cut_short()) {
                (false, _) => "",
                (true, false) => ", the last under way",
                (true, true) => ", the last under way, cut short",
            },
            self.gpu_trail,
        )?;
        let usual = self.usual();
        let usuals: Vec<String> =
            TIMINGS.iter().zip(&usual).filter_map(|(name, usual)| Some(format!("{name} {} us", (*usual)?))).collect();
        writeln!(out, "usual, the median a frame that counted it: {}", usuals.join(", "))?;
        self.show_heap(out)?;

        let mut stood_out = self.stood_out(&usual);
        let count = stood_out.len();
        stood_out.sort_by_key(|(at, most)| (std::cmp::Reverse(*most), *at));
        stood_out.truncate(SHOWN);
        stood_out.sort_unstable();
        let shown = if count > SHOWN { format!("; the {SHOWN} that stood out most") } else { String::new() };
        writeln!(
            out,
            "stood out: {count} frames whose {} took {STANDS_OUT} times its usual or more{shown}",
            STANDS_OUT_BY.join(", ")
        )?;
        for (at, _) in stood_out {
            let frame = &self.frames[at];
            writeln!(out, "frame {at} at {:.1} ms{}", since(frame), Self::unsaid(frame))?;
            let mut systems: Vec<usize> = (0..TIMINGS.len()).filter(|timing| frame.cells[*timing].count > 0).collect();
            systems.sort_by_key(|timing| (std::cmp::Reverse(frame.cells[*timing].micros), *timing));
            let systems: Vec<String> = systems
                .into_iter()
                .map(|timing| {
                    let Cell { micros, count } = frame.cells[timing];
                    let durations = if count > 1 { format!(" in {count}") } else { String::new() };
                    let against = usual[timing]
                        .filter(|usual| *usual > 0)
                        .map_or_else(String::new, |usual| format!(" {}", times(micros, usual)));
                    format!("{} {micros} us{durations}{against}", TIMINGS[timing])
                })
                .collect();
            writeln!(out, "  systems: {}", systems.join(", "))?;
            let Heap { allocations, frees, bytes, live_bytes, resident_bytes } = frame.heap;
            if frame.under_way {
                writeln!(out, "  heap: not counted; resident {resident_bytes} bytes")?;
            } else {
                writeln!(
                    out,
                    "  heap: {allocations} allocations, {frees} frees, {bytes} bytes; live {live_bytes} bytes, resident \
                     {resident_bytes} bytes"
                )?;
            }
        }
        Ok(())
    }

    /// What a frame's row does not say: a quit's last frame's interval, jobs and heap, and the GPU's
    /// times that had not arrived or arrived as none.
    fn unsaid(frame: &Frame) -> String {
        let mut unsaid = String::new();
        if frame.under_way {
            unsaid.push_str(
                ", the last as the run quit: its interval, the jobs after its boundary and its heap not counted",
            );
        }
        unsaid.push_str(match frame.gpu {
            Gpu::Arrived => "",
            Gpu::Untimed => ", untimed on the GPU",
            Gpu::NotArrived => ", its GPU's times not arrived",
        });
        unsaid
    }

    /// The heap over the whole frames: what was allocated, freed and asked for, how the live and
    /// resident bytes went, the resident from its first reading, and the usual a steady frame.
    fn show_heap(&self, out: &mut dyn Write) -> Done {
        let whole: Vec<&Heap> = self.frames.iter().filter(|frame| !frame.under_way).map(|frame| &frame.heap).collect();
        let (Some(first), Some(last)) = (whole.first(), whole.last()) else {
            return Ok(writeln!(out, "heap: no whole frame")?);
        };
        let resident = match whole.iter().map(|heap| heap.resident_bytes).find(|bytes| *bytes > 0) {
            Some(read) => format!("resident {read} to {} bytes", last.resident_bytes),
            None => "resident not read".to_owned(),
        };
        let steady = || self.frames.iter().filter(|frame| frame.steady()).map(|frame| frame.heap);
        writeln!(
            out,
            "heap: {} allocations, {} frees, {} bytes over the whole frames, usual {} allocations and {} bytes a frame; \
             live {} to {} bytes, {resident}",
            whole.iter().map(|heap| heap.allocations).sum::<u64>(),
            whole.iter().map(|heap| heap.frees).sum::<u64>(),
            whole.iter().map(|heap| heap.bytes).sum::<u64>(),
            median(steady().map(|heap| heap.allocations).collect()).unwrap_or(0),
            median(steady().map(|heap| heap.bytes).collect()).unwrap_or(0),
            first.live_bytes,
            last.live_bytes,
        )?;
        Ok(())
    }
}

/// Reads the play profile `text`, from the file `path`, and shows it; fails, saying why, when it does
/// not read.
pub fn show(path: &str, text: &str, out: &mut dyn Write) -> Done {
    let profile = Profile::read(text).map_err(|why| Exit::fail(format!("profile: {path}: {why}")))?;
    profile.show(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fmt::Write as _;

    /// What made the made-up profile, as the client writes it, but its cause.
    const MADE: &str = "build 0123456789-abcdef01\ncontent 0000000000000001 00000000000000ab\n\
                        view-distance-m 128 48 coarse 48 96\n\
                        session-view-distance-m 128 48 bound nothing\nfog-m 80 128\nhost a-host\n\
                        cpu-model a CPU\nthreads 16\ngpu a GPU\ngpu-trail 2\ntaken 1765000000.000000005\n";

    /// A row: each timing in `cells` counted one duration of its microseconds, every other nothing;
    /// then the heap's columns.
    fn row(kind: &str, start_us: u64, capture: bool, cells: &[(&str, u64)], heap: &str) -> String {
        let mut line = format!("{kind} {start_us} {}", if capture { "yes" } else { "no" });
        for name in TIMINGS {
            match cells.iter().find(|(cell, _)| *cell == name) {
                Some((_, micros)) => write!(line, " {micros}/1").unwrap(),
                None => line.push_str(" 0/0"),
            }
        }
        format!("{line} {heap}")
    }

    /// The rows' columns line, as the client writes it.
    fn columns_line() -> String {
        let heap = HEAP_COLUMNS.map(|(name, _)| name);
        format!("{COLUMNS} start-us capture {} {}", TIMINGS.join(" "), heap.join(" "))
    }

    /// A profile written for `cause`, of 20 frames 10 ms apart, each 3 ms on the main thread and 8 ms
    /// on the GPU, whose times arrive two rows later. The sixth frame took 25 ms; the eighth's GPU
    /// result arrived as none, in the tenth row; the eleventh frame's GPU took 20 ms, in the thirteenth
    /// row; the sixteenth is an earlier key's capture, 40 ms; the last is under way and marked the
    /// capture's, as the writer marks it: for a key it is the stall and holds nothing yet, for a quit
    /// the last frame whole, of 30 ms on the main thread. The first frame allocated 50 times before
    /// the first resident reading, each other once.
    fn made_up(cause: &str) -> String {
        let mut text = format!("{PLAY}\n{MADE}cause {cause}\n");
        for (name, clock) in [("frame-interval", "wall"), ("frame", "thread cpu"), ("gpu", GPU_TIMER)] {
            writeln!(text, "timing {name} [{clock}]: p50 1..1 p95 1..1 p99 1..1 max 1 mean 1 us, 20 counted").unwrap();
        }
        writeln!(text, "{}", columns_line()).unwrap();
        for at in 0..20_u64 {
            let interval = match at {
                5 => 25_000,
                15 => 40_000,
                _ => 10_000,
            };
            let gpu = if at == 12 { 20_000 } else { 8000 };
            let heap = if at == 0 { "50 2 4000 5000 0" } else { "1 1 100 5000 90000" };
            let line = if at < 19 {
                let mut cells = vec![("frame-interval", interval), ("frame", 3000)];
                if at != 9 {
                    cells.push(("gpu", gpu));
                }
                row(WHOLE, at * 10_000, at == 15, &cells, heap)
            } else if cause == "key" {
                row(UNDER_WAY, at * 10_000, true, &[], "0 0 0 0 90000")
            } else {
                row(UNDER_WAY, at * 10_000, true, &[("frame", 30_000), ("gpu", gpu)], "0 0 0 0 90000")
            };
            writeln!(text, "{line}").unwrap();
        }
        text
    }

    fn shown(text: &str) -> String {
        let mut out = Vec::new();
        show("made-up.txt", text, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    /// The heap's columns are the ones the writer names, read from its own list.
    #[test]
    fn the_heaps_columns_are_the_ones_the_writer_names() {
        let source =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../capi/src/timings.rs")).unwrap();
        let line = source.lines().find(|line| line.starts_with("const HEAP_COLUMNS")).unwrap();
        let named: Vec<&str> = line.split('"').skip(1).step_by(2).collect();
        assert_eq!(named, HEAP_COLUMNS.map(|(name, _)| name));
    }

    #[test]
    fn a_quits_profile_reads_its_last_frame_as_the_games_and_the_gpus_times_moved_back_by_the_trail() {
        let profile = Profile::read(&made_up("quit")).unwrap();
        assert_eq!((profile.cause, profile.gpu_trail, profile.frames.len()), (Cause::Quit, 2, 20));
        let gpu = |frame: usize| profile.frames[frame].cells[place("gpu")].micros;
        assert_eq!((gpu(10), gpu(12)), (20_000, 8000), "the thirteenth row's GPU time is the eleventh frame's");
        assert_eq!(gpu(17), 8000, "the quit's frame under way holds the GPU's times arrived in it");
        let said: Vec<Gpu> = profile.frames.iter().map(|frame| frame.gpu).collect();
        assert_eq!(
            (said[7], said[17], said[18], said[19]),
            (Gpu::Untimed, Gpu::Arrived, Gpu::NotArrived, Gpu::NotArrived)
        );
        assert_eq!(profile.frames[18].cells[place("gpu")], Cell::default());
        let last = &profile.frames[19];
        assert!(last.under_way && !last.capture, "a quit's last frame stalls no other");
        assert!(profile.frames[15].capture, "an earlier key's capture stays one");
        assert_eq!(
            profile.frames[0].heap,
            Heap { allocations: 50, frees: 2, bytes: 4000, live_bytes: 5000, resident_bytes: 0 }
        );
    }

    #[test]
    fn a_keys_profile_passes_its_frame_under_way_over_and_no_gpu_time_arrived_in_it() {
        let profile = Profile::read(&made_up("key")).unwrap();
        assert_eq!(profile.cause, Cause::Key);
        assert!(profile.frames[19].capture, "the key's stall");
        let said: Vec<Gpu> = profile.frames.iter().map(|frame| frame.gpu).collect();
        assert_eq!((said[16], said[17]), (Gpu::Arrived, Gpu::NotArrived), "the eighteenth's would arrive in the last");
        let said = shown(&made_up("key"));
        assert!(said.contains("; 2 in which a profile was written, passed over;"), "{said}");
        assert!(said.contains("stood out: 2 frames whose"), "{said}");
        assert!(!said.contains("frame 19 at") && !said.contains("frame 15 at"), "the captures' stalls: {said}");
    }

    #[test]
    fn a_rejoins_frame_under_way_is_cut_short_as_a_keys_is() {
        // Written while the client runs on, so its frame under way is not the game's, whatever it counted.
        let text = made_up("quit").replacen("cause quit", "cause rejoin", 1);
        let profile = Profile::read(&text).unwrap();
        assert_eq!(profile.cause, Cause::Rejoin);
        assert!(profile.cut_short());
    }

    #[test]
    fn a_failed_quits_last_frame_is_cut_short_and_no_gpu_time_arrived_in_it() {
        // The key's last row, empty, is what a quit on a failure leaves: its `frame` never ended.
        let text = made_up("key").replacen("cause key", "cause quit", 1);
        let profile = Profile::read(&text).unwrap();
        assert!(profile.cut_short() && !profile.frames[19].capture);
        let said: Vec<Gpu> = profile.frames.iter().map(|frame| frame.gpu).collect();
        assert_eq!((said[16], said[17]), (Gpu::Arrived, Gpu::NotArrived), "the eighteenth's would arrive in the last");
        assert!(shown(&text).contains("frames: 20 over 190.0 ms, the last under way, cut short; 1 in which"));
        assert!(!Profile::read(&made_up("quit")).unwrap().cut_short(), "a clean quit's last frame ran whole");
    }

    #[test]
    fn the_frames_that_stand_out_are_found_the_quits_last_among_them_and_a_capture_passed_over() {
        let said = shown(&made_up("quit"));
        assert!(
            said.starts_with(&format!("{PLAY}: a play session's frames, data points judged against no budget")),
            "{said}"
        );
        assert!(said.contains(&format!("{MADE}cause quit\n")), "what made it, as the file says it: {said}");
        assert!(
            said.contains("frames: 20 over 190.0 ms, the last under way; 1 in which a profile was written"),
            "{said}"
        );
        assert!(
            said.contains(
                "usual, the median a frame that counted it: frame 3000 us, frame-interval 10000 us, gpu 8000 us\n"
            ),
            "{said}"
        );
        assert!(said.contains("heap: 68 allocations, 20 frees, 5800 bytes over the whole frames, usual 1 allocations and 100 bytes a frame; live 5000 to 5000 bytes, resident 90000 to 90000 bytes\n"), "{said}");
        assert!(
            said.contains("stood out: 3 frames whose frame-interval, frame, gpu took 2 times its usual or more\n"),
            "{said}"
        );
        assert!(
            said.contains(
                "frame 5 at 50.0 ms\n  systems: frame-interval 25000 us 2.5x, gpu 8000 us 1.0x, frame 3000 us 1.0x\n"
            ),
            "{said}"
        );
        assert!(
            said.contains("frame 10 at 100.0 ms\n  systems: gpu 20000 us 2.5x, frame-interval 10000 us 1.0x"),
            "{said}"
        );
        assert!(
            said.contains("  heap: 1 allocations, 1 frees, 100 bytes; live 5000 bytes, resident 90000 bytes\n"),
            "{said}"
        );
        assert!(said.contains("frame 19 at 190.0 ms, the last as the run quit: its interval, the jobs after its boundary and its heap not counted, its GPU's times not arrived\n  systems: frame 30000 us 10.0x\n  heap: not counted; resident 90000 bytes\n"), "{said}");
        assert!(!said.contains("frame 15 at"), "the capture's stall is not the game's: {said}");
    }

    #[test]
    fn only_the_worst_frames_are_shown_in_the_order_they_came() {
        let mut text = format!("{PLAY}\n{MADE}cause quit\n");
        writeln!(text, "timing frame-interval [wall]: p50 1..1 p95 1..1 p99 1..1 max 1 mean 1 us, 100 counted")
            .unwrap();
        writeln!(text, "{}", columns_line()).unwrap();
        for at in 0..100_u64 {
            // Every fifth frame stands out, each later one by more.
            let interval = if at % 5 == 4 { 20_000 + at * 100 } else { 10_000 };
            writeln!(text, "{}", row(WHOLE, at * 10_000, false, &[("frame-interval", interval)], "0 0 0 0 0")).unwrap();
        }
        let said = shown(&text);
        assert!(said.contains("stood out: 20 frames whose frame-interval, frame, gpu took 2 times its usual or more; the 10 that stood out most\n"), "{said}");
        let frames: Vec<&str> = said
            .lines()
            .filter(|line| line.starts_with("frame "))
            .map(|line| line.split(' ').nth(1).unwrap())
            .collect();
        assert_eq!(frames, ["54", "59", "64", "69", "74", "79", "84", "89", "94", "99"]);
        assert!(said.contains("frame 99 at 990.0 ms\n"), "a session that timed no GPU awaited none: {said}");
        assert!(said.contains("resident not read"), "{said}");
    }

    #[test]
    fn a_line_that_does_not_read_as_its_kind_or_comes_out_of_its_order_fails_the_read() {
        let text = made_up("quit");
        let last_row = text.lines().last().unwrap();
        let broken = [
            text.replacen(PLAY, "profile measured", 1),
            text.replacen("cause quit\n", "", 1),
            text.replacen("cause quit\n", "cause quit\ncause key\n", 1),
            text.replacen("cause quit", "cause boredom", 1),
            text.replacen("host a-host\n", "host a-host\nweather fine\n", 1),
            text.replacen("host a-host\ncpu-model a CPU\n", "cpu-model a CPU\nhost a-host\n", 1),
            text.replacen("gpu-trail 2", "gpu-trail two", 1),
            text.replacen("timing frame [thread cpu]", "timing frames [thread cpu]", 1),
            text.replacen("timing frame [thread cpu]", "timing frame-interval [thread cpu]", 1),
            text.replacen("mean 1 us, 20 counted", "mean 1 us", 1),
            text.replacen(last_row, &last_row[..last_row.rfind(' ').unwrap()], 1),
            text.replacen(" 3000/1 ", " 3000 ", 1),
            text.replacen("whole 10000 no", "hole 10000 no", 1),
            text.replacen("whole 10000 no", "whole 10000 maybe", 1),
            text.replacen("whole 20000 ", "whole 10000 ", 1),
            format!("{text}{}\n", row(WHOLE, 200_000, false, &[], "0 0 0 0 0")),
            text.replacen(&columns_line(), "", 1),
            text.replacen(&format!("{}\n", columns_line()), "", 1),
        ];
        for text in broken {
            assert!(Profile::read(&text).is_err(), "{text}");
        }
        assert!(Profile::read(&made_up("quit")).is_ok());
    }

    #[test]
    fn a_column_the_harness_does_not_know_is_refused_and_so_is_one_missing_or_twice() {
        let text = made_up("quit");
        let columns = columns_line();
        let refused = |from: &str, to: &str| {
            Profile::read(&text.replacen(&columns, &columns.replacen(from, to, 1), 1)).unwrap_err()
        };
        assert_eq!(refused(" allocations ", " allocs "), "the column 'allocs' is none the harness knows");
        assert_eq!(refused(" light-job ", " frame "), "the column 'frame' is named twice");
        assert_eq!(refused(" resident-bytes", ""), "the rows have no column 'resident-bytes'");
    }

    #[test]
    fn rows_that_count_more_than_their_summary_disagree_with_it() {
        let text = made_up("quit").replacen("mean 1 us, 20 counted", "mean 1 us, 18 counted", 1);
        assert_eq!(
            Profile::read(&text).unwrap_err(),
            "its rows count 19 of frame-interval, which its summary counts 18 of"
        );
    }
}
