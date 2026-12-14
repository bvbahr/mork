//! What a scripted player's walk and predicted builds came to over a visit, for the runs that judge
//! the cost of walking and building predicted (`scripts/frame-players.sh` `walk` and `eyes`, and
//! `tools/harness/src/{report,frames}.rs`). Observed inside `CoreApi` from the server's own words on the player and
//! formatted behind the C API (`mork_core_walk_report`, `mork_core_builds_report`) so that moving-phase
//! deltas come directly from `MorkPredictionCounts::since`, distance and moving speed from
//! `predict::evidence`, and build rollups from `MorkBuildCounts::rollup` (`D-EXHBTKQYWWCHTYMC`,
//! `D-GFA2WEPZTFD5MWA7`).

use std::fmt::{self, Write as _};

use mork_core::actors::position::MorkPosition;
use mork_core::predict::evidence::{MOVING_SPEED, horizontal_speed_of, path_between};
use mork_core::predict::{BuildReportLine, MorkPredictionCounts};

use crate::state::{MorkConnState, MorkPlayer, MorkSessionState};
use crate::walking::MorkPrediction;

/// Nanoseconds in a millisecond, for reporting the transport's round trip.
const NANOS_PER_MILLI: u64 = 1_000_000;

/// The longest the walk report's text is, both lines with its NUL; held by `worst_case_reports_fit_their_bounds`.
pub const MORK_WALK_REPORT_BYTES: usize = 2048;

/// Fixed buffer ceiling covering the longest predicted-builds summary line, with its NUL; held by
/// `worst_case_reports_fit_their_bounds`.
pub const MORK_BUILDS_REPORT_BYTES: usize = 1024;

/// Fixed-buffer `fmt::Write` writer with no heap allocation (`D-PSG42SGCEEZ762OS`); leaves room for a NUL byte.
struct BufWriter<'a> {
    buf: &'a mut [u8],
    len: usize,
    overflowed: bool,
}

impl<'a> BufWriter<'a> {
    fn new(buf: &'a mut [u8]) -> Self {
        Self { buf, len: 0, overflowed: false }
    }

    fn finish(self) -> Option<usize> {
        if self.overflowed || self.len >= self.buf.len() {
            return None;
        }
        Some(self.len)
    }
}

impl fmt::Write for BufWriter<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        // Reserve one byte for the NUL terminator.
        let room = self.buf.len().saturating_sub(1).saturating_sub(self.len);
        if bytes.len() > room {
            self.overflowed = true;
            return Err(fmt::Error);
        }
        self.buf[self.len..self.len + bytes.len()].copy_from_slice(bytes);
        self.len += bytes.len();
        Ok(())
    }
}

/// What a visit's walk and predicted builds came to, kept inline in `CoreApi` with zero heap allocation.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WalkReport {
    /// The tick of the last word read, and where it said the player is; 0 until the first.
    told_tick: u64,
    told_at: MorkPosition,
    /// The moving part, from when `moving` is set: the tick the moving span starts from (the word before
    /// the first moving word, or its own tick if none preceded it), the replays counted until just before
    /// that first moving word, and the path the server's words walked from it, in metres.
    moving: bool,
    moving_from_tick: u64,
    before: MorkPredictionCounts,
    path_metres: f64,
    /// The words read from the first moving one on.
    moving_words: u64,
    /// What the view said of the walk and predicted builds as of the last open-world frame read: ending
    /// the session clears `view.prediction`, and a visit's report is written after the session ended.
    last: MorkPrediction,
}

impl WalkReport {
    pub(crate) const fn new() -> Self {
        Self {
            told_tick: 0,
            told_at: MorkPosition { chunk: [0; 3], offset: [0.0; 3] },
            moving: false,
            moving_from_tick: 0,
            before: MorkPredictionCounts {
                eligible: 0,
                seeds: 0,
                resets: 0,
                comparable: 0,
                corrections: 0,
                corrections_on_wire: 0,
                state_corrections: 0,
                unmatched_unshown: 0,
                unmatched_overtaken: 0,
                stalls: 0,
                fallbacks_entered: 0,
                fallbacks_exited: 0,
                fallback_jumps: 0,
                ring_overflows: 0,
                holes: 0,
                fenced: 0,
                too_far: 0,
                refusals: 0,
                steps: 0,
                steps_high_water: 0,
                distance_max: 0.0,
                distance_sum: 0.0,
                distances: [0; 32],
            },
            path_metres: 0.0,
            moving_words: 0,
            last: MorkPrediction {
                rtt_ns: 0,
                lead_ticks: 0,
                clipped: 0,
                pending: 0,
                pending_builds: 0,
                live: 0,
                counts: MorkPredictionCounts {
                    eligible: 0,
                    seeds: 0,
                    resets: 0,
                    comparable: 0,
                    corrections: 0,
                    corrections_on_wire: 0,
                    state_corrections: 0,
                    unmatched_unshown: 0,
                    unmatched_overtaken: 0,
                    stalls: 0,
                    fallbacks_entered: 0,
                    fallbacks_exited: 0,
                    fallback_jumps: 0,
                    ring_overflows: 0,
                    holes: 0,
                    fenced: 0,
                    too_far: 0,
                    refusals: 0,
                    steps: 0,
                    steps_high_water: 0,
                    distance_max: 0.0,
                    distance_sum: 0.0,
                    distances: [0; 32],
                },
                builds: mork_core::predict::MorkBuildCounts::NONE,
                builds_rollup: mork_core::predict::MorkBuildRollup {
                    unjudged: 0,
                    judged_denied: 0,
                    outcomes_denied: 0,
                    outcomes_heard: 0,
                    mispredicted: 0,
                },
            },
        }
    }

    /// Resets the report for a fresh connection.
    pub(crate) fn reset(&mut self) {
        *self = Self::new();
    }

    /// Clears the report mid-session (e.g. when a settled window opens), reseeding the pose and
    /// moving phase when connected to an open world session with a placed player.
    pub(crate) fn clear(
        &mut self,
        state: MorkConnState,
        session: MorkSessionState,
        player: &MorkPlayer,
        prediction: &MorkPrediction,
    ) {
        *self = Self { last: *prediction, ..Self::new() };
        if state == MorkConnState::Connected && session == MorkSessionState::Open && player.tick != 0 {
            self.told_tick = player.tick;
            self.told_at = player.told_position;
            self.moving = horizontal_speed_of(player.velocity) > MOVING_SPEED;
            self.moving_from_tick = if self.moving { player.tick } else { 0 };
        }
    }

    /// Reads the server's word of the player and the current prediction snapshot after a pump or walk.
    /// Only updates while connected to an open world session with a placed player (`player.tick != 0`).
    pub(crate) fn observe(
        &mut self,
        state: MorkConnState,
        session: MorkSessionState,
        player: &MorkPlayer,
        prediction: &MorkPrediction,
    ) {
        if state != MorkConnState::Connected || session != MorkSessionState::Open || player.tick == 0 {
            return;
        }
        if player.tick <= self.told_tick {
            self.last = *prediction;
            return;
        }
        if !self.moving && horizontal_speed_of(player.velocity) > MOVING_SPEED {
            self.moving = true;
            self.moving_from_tick = if self.told_tick != 0 { self.told_tick } else { player.tick };
            self.before = self.last.counts;
        }
        self.last = *prediction;
        if self.moving {
            self.moving_words = self.moving_words.saturating_add(1);
            if self.told_tick != 0 {
                self.path_metres += path_between(&self.told_at, &player.told_position);
            }
        }
        self.told_tick = player.tick;
        self.told_at = player.told_position;
    }

    /// Formats the two walk report lines (`walk moving: ...\nwalk stationary: ...\n`) into `buf`,
    /// returning the byte length written (excluding the NUL byte) or `None` if it does not fit.
    pub(crate) fn format_walk(&self, buf: &mut [u8]) -> Option<usize> {
        let mut writer = BufWriter::new(buf);
        self.write_walk(&mut writer).ok()?;
        writer.finish()
    }

    /// Formats the predicted-builds summary line (`builds predicted: ...\n`) into `buf`,
    /// returning the byte length written (excluding the NUL byte) or `None` if it does not fit.
    pub(crate) fn format_builds(&self, buf: &mut [u8]) -> Option<usize> {
        let mut writer = BufWriter::new(buf);
        write!(writer, "{}", BuildReportLine(&self.last.builds)).ok()?;
        writer.finish()
    }

    fn write_walk(&self, out: &mut impl fmt::Write) -> fmt::Result {
        let walk = &self.last;
        let moving = if self.moving { walk.counts.since(&self.before) } else { MorkPredictionCounts::default() };
        let still = if self.moving { self.before } else { walk.counts };
        let ticks = if self.moving { self.told_tick.saturating_sub(self.moving_from_tick) } else { 0 };
        write!(
            out,
            "walk moving: path {:.3} m over {} ticks ({} words), ",
            self.path_metres, ticks, self.moving_words
        )?;
        write_counts(out, &moving)?;
        write!(
            out,
            ", steps at most {} for one base, the visit's largest correction {:.6} m, round trip {} ms, \
             inputs {} ticks ahead ({} clipped)\nwalk stationary: ",
            walk.counts.steps_high_water,
            f64::from(walk.counts.distance_max),
            walk.rtt_ns / NANOS_PER_MILLI,
            walk.lead_ticks,
            walk.clipped
        )?;
        write_counts(out, &still)?;
        writeln!(out)
    }
}

impl Default for WalkReport {
    fn default() -> Self {
        Self::new()
    }
}

fn write_counts(out: &mut impl fmt::Write, part: &MorkPredictionCounts) -> fmt::Result {
    write!(
        out,
        "eligible {}, comparable {}, corrected {} ({} on the wire, {} state only), \
         unmatched {} unshown and {} overtaken, stalls {}, \
         fallbacks {} entered and {} left ({} jumps), \
         ring overflows {}, holes {}, fenced {}, too far {}, refusals {}, seeds {}, resets {}, steps {}",
        part.eligible,
        part.comparable,
        part.corrections,
        part.corrections_on_wire,
        part.state_corrections,
        part.unmatched_unshown,
        part.unmatched_overtaken,
        part.stalls,
        part.fallbacks_entered,
        part.fallbacks_exited,
        part.fallback_jumps,
        part.ring_overflows,
        part.holes,
        part.fenced,
        part.too_far,
        part.refusals,
        part.seeds,
        part.resets,
        part.steps,
    )
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use mork_core::predict::{DENIED_REASONS, MorkBuildCounts};

    use super::*;

    fn word(tick: u64, z: f32, speed: f32) -> MorkPlayer {
        MorkPlayer {
            tick,
            grounded: 1,
            velocity: [0.0, 0.0, speed],
            told_position: MorkPosition { chunk: [0, 0, 1], offset: [1.0, 2.0, z] },
            ..MorkPlayer::default()
        }
    }

    fn walk_string(report: &WalkReport) -> String {
        let mut buf = [0u8; MORK_WALK_REPORT_BYTES];
        let len = report.format_walk(&mut buf).expect("walk report fits");
        String::from_utf8(buf[..len].to_vec()).expect("utf8")
    }

    fn builds_string(report: &WalkReport) -> String {
        let mut buf = [0u8; MORK_BUILDS_REPORT_BYTES];
        let len = report.format_builds(&mut buf).expect("builds report fits");
        String::from_utf8(buf[..len].to_vec()).expect("utf8")
    }

    #[test]
    fn walk_report_observes_moving_phase_using_since_and_preserves_last_on_close() {
        let mut report = WalkReport::new();
        let mut pred = MorkPrediction {
            counts: MorkPredictionCounts { eligible: 4, comparable: 3, seeds: 1, steps: 10, ..Default::default() },
            ..Default::default()
        };
        let still = word(1, 1.0, 0.0);
        report.observe(MorkConnState::Connected, MorkSessionState::Open, &still, &pred);
        report.observe(MorkConnState::Connected, MorkSessionState::Open, &still, &pred);
        assert!(!report.moving && report.path_metres == 0.0);

        // Tick 0 is ignored.
        let none = word(0, 5.0, 9.0);
        report.observe(MorkConnState::Connected, MorkSessionState::Open, &none, &pred);
        assert!(!report.moving);

        // First moving word starts moving span from previous tick and counts.
        let m1 = word(2, 1.2, 5.0);
        pred.counts = MorkPredictionCounts { eligible: 5, comparable: 4, seeds: 1, steps: 12, ..Default::default() };
        report.observe(MorkConnState::Connected, MorkSessionState::Open, &m1, &pred);
        assert!(report.moving && report.moving_from_tick == 1 && report.before.eligible == 4);
        assert!((report.path_metres - 0.2).abs() < 1e-6);

        // Duplicate tick updates last without double-counting words or path.
        report.observe(MorkConnState::Connected, MorkSessionState::Open, &m1, &pred);
        let m2 = word(3, 1.5, 5.0);
        pred.counts = MorkPredictionCounts {
            eligible: 9,
            comparable: 7,
            corrections: 2,
            seeds: 1,
            steps: 30,
            steps_high_water: 6,
            distance_max: 0.25,
            ..Default::default()
        };
        pred.rtt_ns = 104_000_000;
        pred.lead_ticks = 4;
        report.observe(MorkConnState::Connected, MorkSessionState::Open, &m2, &pred);
        let mut across = word(4, 0.5, 5.0);
        across.told_position.chunk[2] = 2;
        report.observe(MorkConnState::Connected, MorkSessionState::Open, &across, &pred);
        assert!((report.path_metres - (0.2 + 0.3 + 7.0)).abs() < 1e-4 && report.moving_words == 3);

        let text = walk_string(&report);
        assert!(
            text.contains("walk moving: path 7.500 m over 3 ticks (3 words), eligible 5, comparable 4, corrected 2")
        );
        assert!(text.contains(
            "steps 20, steps at most 6 for one base, the visit's largest correction 0.250000 m, \
             round trip 104 ms, inputs 4 ticks ahead (0 clipped)"
        ));
        assert!(text.contains("walk stationary: eligible 4, comparable 3, corrected 0"));

        // Ending/closed/absent session preserves the last open-world snapshot.
        let empty = MorkPrediction::default();
        report.observe(MorkConnState::Connected, MorkSessionState::Ending, &across, &empty);
        report.observe(MorkConnState::Closed, MorkSessionState::Absent, &across, &empty);
        report.observe(MorkConnState::Connected, MorkSessionState::Open, &MorkPlayer::default(), &empty);
        assert_eq!(walk_string(&report), text);

        // Idle player reports zeroes for moving and full counts for stationary.
        let mut idle = WalkReport::new();
        let stood_pred = MorkPrediction {
            counts: MorkPredictionCounts { eligible: 8, comparable: 6, ..Default::default() },
            ..Default::default()
        };
        idle.observe(MorkConnState::Connected, MorkSessionState::Open, &word(1, 1.0, 0.0), &stood_pred);
        let idle_text = walk_string(&idle);
        assert!(idle_text.contains("walk moving: path 0.000 m over 0 ticks (0 words), eligible 0, comparable 0"));
        assert!(idle_text.contains("walk stationary: eligible 8, comparable 6"));

        let mut small = [0u8; 16];
        assert!(idle.format_walk(&mut small).is_none());
        assert!(idle.format_builds(&mut small).is_none());
    }

    #[test]
    fn worst_case_reports_fit_their_bounds() {
        let mut report = WalkReport::new();
        let maxed_counts = MorkPredictionCounts {
            eligible: u64::MAX,
            seeds: u64::MAX,
            resets: u64::MAX,
            comparable: u64::MAX,
            corrections: u64::MAX,
            corrections_on_wire: u64::MAX,
            state_corrections: u64::MAX,
            unmatched_unshown: u64::MAX,
            unmatched_overtaken: u64::MAX,
            stalls: u64::MAX,
            fallbacks_entered: u64::MAX,
            fallbacks_exited: u64::MAX,
            fallback_jumps: u64::MAX,
            ring_overflows: u64::MAX,
            holes: u64::MAX,
            fenced: u64::MAX,
            too_far: u64::MAX,
            refusals: u64::MAX,
            steps: u64::MAX,
            steps_high_water: u32::MAX,
            distance_max: 9999.999,
            distance_sum: 9999.999,
            distances: [u32::MAX; 32],
        };
        let maxed_builds = MorkBuildCounts {
            sent: u64::MAX,
            judged_landed: u64::MAX,
            judged_denied: [u64::MAX; DENIED_REASONS],
            unjudged_fallback: u64::MAX,
            unjudged_unready: u64::MAX,
            unjudged_crowded: u64::MAX,
            unjudged_full_frame: u64::MAX,
            unjudged_no_slot: u64::MAX,
            unjudged_table_full: u64::MAX,
            outcomes_landed: u64::MAX,
            outcomes_denied: [u64::MAX; DENIED_REASONS],
            outcomes_unstored: u64::MAX,
            outcomes_dropped: u64::MAX,
            outcomes_refused: u64::MAX,
            mispredicted_denied: [u64::MAX; DENIED_REASONS],
            mispredicted_landed: u64::MAX,
            denials_after_stamp_gap: u64::MAX,
            rollbacks: u64::MAX,
            missed: u64::MAX,
            entries_high_water: u32::MAX,
            shown_slots_high_water: u32::MAX,
            shown_slot_waits: u64::MAX,
            shown_slot_wait_ns_total: u64::MAX,
            shown_slot_wait_ns_max: u64::MAX,
            overlay_jobs: u64::MAX,
            shown_remeshes: u64::MAX,
        };
        report.moving = true;
        report.told_tick = u64::MAX;
        report.moving_words = u64::MAX;
        report.path_metres = 999_999.999;
        report.before = maxed_counts;
        report.last = MorkPrediction {
            rtt_ns: u64::MAX,
            lead_ticks: u32::MAX,
            clipped: u64::MAX,
            pending: u32::MAX,
            pending_builds: u32::MAX,
            live: 1,
            counts: maxed_counts,
            builds: maxed_builds,
            builds_rollup: maxed_builds.rollup(),
        };
        let walk = walk_string(&report);
        assert!(walk.len() < MORK_WALK_REPORT_BYTES, "walk len {}", walk.len());
        let builds = builds_string(&report);
        assert!(builds.len() < MORK_BUILDS_REPORT_BYTES, "builds len {}", builds.len());
    }

    fn workspace_root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("capi sits under the workspace root")
    }

    /// Runs `frames_walk_gates` from `scripts/frame-players.sh` on `log_body` and returns `(ok, output)`.
    fn run_frames_walk_gates(log_body: &str, least_metres: u32, least_counts: u32) -> (bool, String) {
        let root = workspace_root();
        let script = root.join("scripts/frame-players.sh");
        let output = Command::new("bash")
            .arg("-euc")
            .arg(
                r#"
                log=$(mktemp)
                trap 'rm -f "$log"' EXIT
                cat > "$log"
                . "$1"
                frames_client_log=$log
                frames_walk_path_least_metres=$2
                frames_walk_least=$3
                frames_walk_gates
                "#,
            )
            .arg(root.join("scripts/walk-report-agreement"))
            .arg(&script)
            .arg(least_metres.to_string())
            .arg(least_counts.to_string())
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .and_then(|mut child| {
                use std::io::Write as _;
                child.stdin.take().expect("piped stdin").write_all(log_body.as_bytes())?;
                child.wait_with_output()
            })
            .expect("bash runs frames_walk_gates");
        let combined =
            format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        (output.status.success(), combined)
    }

    /// Agreement: `capi/src/walk_report.rs` ↔ `scripts/frame-players.sh#frames_walk_gates`.
    #[test]
    fn walk_report_text_satisfies_frames_walk_gates() {
        let timings = "\
timing pump [wall]: p50 10..20 us, p99 30..40 us, max 50 us, 80 counted
timing actors-script [wall]: p50 10..20 us, p99 30..40 us, max 50 us, 80 counted
timing frame [wall]: p50 10..20 us, p99 30..40 us, max 50 us, 80 counted
";
        let mut report = WalkReport::new();
        let mut pred = MorkPrediction {
            counts: MorkPredictionCounts { eligible: 5, comparable: 5, steps: 5, ..Default::default() },
            ..Default::default()
        };
        report.observe(MorkConnState::Connected, MorkSessionState::Open, &word(1, 0.0, 0.0), &pred);
        pred.counts = MorkPredictionCounts { eligible: 80, comparable: 75, steps: 95, ..Default::default() };
        report.observe(MorkConnState::Connected, MorkSessionState::Open, &word(2, 3.5, 4.0), &pred);

        let passing_log = format!("{}{}", walk_string(&report), timings);
        let (ok, out) = run_frames_walk_gates(&passing_log, 1, 60);
        assert!(ok, "frames_walk_gates rejected valid walk report:\n{out}");

        // An idle report must fail on path distance.
        let mut idle = WalkReport::new();
        idle.observe(MorkConnState::Connected, MorkSessionState::Open, &word(1, 0.0, 0.0), &pred);
        let (ok, out) = run_frames_walk_gates(&format!("{}{}", walk_string(&idle), timings), 1, 60);
        assert!(!ok && out.contains("stood still"), "idle walk must fail path gate:\n{out}");

        // A walk with too few comparable replays must fail on comparable.
        let mut sparse = WalkReport::new();
        let mut low = MorkPrediction {
            counts: MorkPredictionCounts { eligible: 5, comparable: 5, steps: 5, ..Default::default() },
            ..Default::default()
        };
        sparse.observe(MorkConnState::Connected, MorkSessionState::Open, &word(1, 0.0, 0.0), &low);
        low.counts = MorkPredictionCounts { eligible: 10, comparable: 10, steps: 100, ..Default::default() };
        sparse.observe(MorkConnState::Connected, MorkSessionState::Open, &word(2, 3.5, 4.0), &low);
        let (ok, out) = run_frames_walk_gates(&format!("{}{}", walk_string(&sparse), timings), 1, 60);
        assert!(!ok && out.contains("comparable"), "sparse walk must fail comparable gate:\n{out}");

        // A walk with too few steps must fail on steps.
        let mut few_steps = WalkReport::new();
        let mut low_steps = MorkPrediction {
            counts: MorkPredictionCounts { eligible: 5, comparable: 5, steps: 5, ..Default::default() },
            ..Default::default()
        };
        few_steps.observe(MorkConnState::Connected, MorkSessionState::Open, &word(1, 0.0, 0.0), &low_steps);
        low_steps.counts = MorkPredictionCounts { eligible: 100, comparable: 100, steps: 20, ..Default::default() };
        few_steps.observe(MorkConnState::Connected, MorkSessionState::Open, &word(2, 3.5, 4.0), &low_steps);
        let (ok, out) = run_frames_walk_gates(&format!("{}{}", walk_string(&few_steps), timings), 1, 60);
        assert!(!ok && out.contains("steps"), "few-steps walk must fail steps gate:\n{out}");
    }

    /// Agreement: `core/src/predict/builds.rs#BuildReportLine` (and `capi/src/walk_report.rs`) ↔
    /// `tools/harness/src/report.rs` (`ClientReport::read`, `parse_builds_predicted`).
    #[test]
    fn builds_report_line_matches_frames_judge() {
        let mut report = WalkReport::new();
        let pred = MorkPrediction {
            builds: MorkBuildCounts {
                sent: 14,
                judged_landed: 10,
                judged_denied: [1, 2, 0, 0, 0, 0, 0, 0],
                unjudged_crowded: 1,
                outcomes_landed: 9,
                outcomes_denied: [1, 1, 1, 0, 0, 0, 0, 0],
                outcomes_unstored: 1,
                outcomes_refused: 1,
                mispredicted_denied: [0, 1, 0, 0, 0, 0, 0, 0],
                mispredicted_landed: 1,
                rollbacks: 2,
                shown_slots_high_water: 3,
                shown_slot_waits: 4,
                shown_slot_wait_ns_total: 1_250_000,
                shown_slot_wait_ns_max: 500_000,
                overlay_jobs: 11,
                shown_remeshes: 29,
                ..MorkBuildCounts::NONE
            },
            ..Default::default()
        };
        report.observe(MorkConnState::Connected, MorkSessionState::Open, &word(1, 0.0, 0.0), &pred);

        let walk_text = walk_string(&report);
        let builds_text = builds_string(&report);
        let log_body = format!("{walk_text}{builds_text}");

        let parsed = mork_harness::report::ClientReport::read(&log_body)
            .expect("harness report reader must parse walk and builds report lines");
        assert_eq!(parsed.walk_moving.as_deref(), walk_text.lines().next());
        assert_eq!(parsed.walk_stationary.as_deref(), walk_text.lines().nth(1));
        let builds = parsed.builds_predicted.as_ref().expect("builds predicted line parsed");
        assert_eq!(
            builds,
            &mork_harness::report::BuildsReport {
                raw: builds_text.trim_end().to_owned(),
                sent: 14,
                judged_landed: 10,
                judged_denied: 3,
                judged_unjudged: 1,
                unjudged_causes: mork_harness::report::UnjudgedCauses { crowded: 1, ..Default::default() },
                outcomes_landed: 9,
                outcomes_denied: 3,
                outcomes_unstored: 1,
                outcomes_dropped: 0,
                outcomes_refused: 1,
                rollbacks: 2,
                mispredicted: 2,
                missed: 0,
                overlays: 11,
                remeshes: 29,
                slots_peak: 3,
                waits: 4,
                wait_total_us: 1250,
                wait_max_us: 500,
            }
        );
    }

    fn run_frames_build_gates(log: &str) -> (bool, String) {
        let root = workspace_root();
        let output = Command::new("bash")
            .arg("-euc")
            .arg(
                r#"
                tmp=$(mktemp)
                trap 'rm -f "$tmp"' EXIT
                cat > "$tmp"
                . "$1/scripts/env.sh"
                . "$1/scripts/frame-players.sh"
                frames_client_log=$tmp
                frames_build_gates
                "#,
            )
            .arg(root.join("scripts/frames-build-gates-agreement"))
            .arg(root)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .and_then(|mut child| {
                use std::io::Write as _;
                child.stdin.take().expect("piped stdin").write_all(log.as_bytes())?;
                child.wait_with_output()
            })
            .expect("bash runs frames_build_gates");
        let combined =
            format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        (output.status.success(), combined)
    }

    /// Agreement: `core/src/predict/builds.rs#BuildReportLine` (and `capi/src/walk_report.rs`) ↔
    /// `scripts/frame-players.sh#frames_build_gates`.
    #[test]
    fn builds_report_line_satisfies_frames_build_gates() {
        let format_counts = |builds: MorkBuildCounts| {
            let mut report = WalkReport::new();
            let pred = MorkPrediction { builds, ..Default::default() };
            report.observe(MorkConnState::Connected, MorkSessionState::Open, &word(1, 0.0, 0.0), &pred);
            builds_string(&report)
        };

        let active = MorkBuildCounts {
            sent: 11,
            judged_landed: 4,
            unjudged_fallback: 1,
            unjudged_unready: 2,
            unjudged_crowded: 1,
            unjudged_full_frame: 1,
            unjudged_no_slot: 1,
            unjudged_table_full: 1,
            outcomes_landed: 4,
            overlay_jobs: 4,
            ..MorkBuildCounts::NONE
        };
        let active_line = format_counts(active);
        assert!(
            active_line
                .contains("7 unjudged (1 fallback / 2 unready / 1 crowded / 1 full-frame / 1 no-slot / 1 table-full)"),
            "builds report line missing unjudged causes: {active_line}"
        );
        let (ok, out) = run_frames_build_gates(&active_line);
        assert!(ok, "active predicted builds should pass frames_build_gates:\n{out}");

        let no_predicted = MorkBuildCounts { judged_landed: 0, ..active };
        let (ok, out) = run_frames_build_gates(&format_counts(no_predicted));
        assert!(!ok && out.contains("predicted 0 builds"), "zero predicted builds must fail:\n{out}");

        let no_outcomes = MorkBuildCounts { outcomes_landed: 0, ..active };
        let (ok, out) = run_frames_build_gates(&format_counts(no_outcomes));
        assert!(!ok && out.contains("0 build outcomes land"), "zero landed outcomes must fail:\n{out}");

        let no_overlays = MorkBuildCounts { overlay_jobs: 0, ..active };
        let (ok, out) = run_frames_build_gates(&format_counts(no_overlays));
        assert!(!ok && out.contains("0 overlay jobs"), "zero overlay jobs must fail:\n{out}");
    }
}
