//! The stamped-run gate (`D-V5L3RY3OGNJDL3DT`): fixes the order of a stamped run once so no run
//! can reorder it or escape between `stamp::begin` and `verdict::stamp_end`.

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use crate::{Done, Exit, process, stamp, sys, verdict, wait};

/// Result of a stamped run's supervised body: the exit status it reached and the render path
/// reported by the windowed client (empty when no client started).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shot {
    pub status: u8,
    pub render_path: String,
}

type WaitStep<'a> = Box<dyn FnOnce(&mut dyn Write) -> Done + 'a>;

type JudgeStep<'a> = Box<dyn FnOnce(&Shot, &mut dyn Write) -> Done + 'a>;

/// Injectable steps of the stamped-run gate, so unit tests can record step order and drive every
/// failure and signal path without spawning processes or mutating environment variables.
struct Steps<'a, T> {
    run_dir: &'a Path,
    preflight: Box<dyn FnOnce() -> Result<T, Exit> + 'a>,
    wait: WaitStep<'a>,
    truncate: Box<dyn FnOnce() -> Done + 'a>,
    begin: Box<dyn FnOnce() -> Done + 'a>,
    reap: Box<dyn FnOnce() + 'a>,
    end: Box<dyn FnOnce(&Shot) -> Done + 'a>,
    judge: JudgeStep<'a>,
    caught: Box<dyn FnMut() -> Option<i32> + 'a>,
}

/// Refusals run before `run_dir` is created; the client log is truncated before `stamp::begin`
/// so a truncate error leaves no begun stamp and a failed start sees no stale `gpu` line;
/// descendants are reaped before `stamp_end` so orphan CPU is charged to the stamp.
fn run_steps<T>(mut steps: Steps<'_, T>, body: impl FnOnce(T) -> Shot, out: &mut dyn Write) -> Done {
    let ready = (steps.preflight)()?;
    fs::create_dir_all(steps.run_dir)?;
    (steps.wait)(out)?;
    if let Some(sig) = (steps.caught)() {
        return Err(sys::signal_exit(sig));
    }
    (steps.truncate)()?;
    (steps.begin)()?;
    let shot = body(ready);
    (steps.reap)();
    if let Some(sig) = (steps.caught)() {
        return Err(sys::signal_exit(sig));
    }
    (steps.end)(&shot)?;
    (steps.judge)(&shot, out)
}

/// Live parameters for a stamped run on this machine.
pub struct StampedRun<'a> {
    pub name: &'a str,
    pub root: &'a Path,
    pub run_dir: &'a Path,
    pub stamp: &'a Path,
    pub profile: &'a str,
    pub identity_files: &'a [&'a Path],
    pub client_log: &'a Path,
    /// The compiled set whose ground the run's world is on, which the stamp names.
    pub content: &'a Path,
}

fn truncate_log(path: &Path) -> Done {
    File::create(path)?;
    Ok(())
}

/// Runs a live stamped run on this machine through the gate.
pub fn run_stamped<T>(
    run: &StampedRun<'_>,
    preflight: impl FnOnce() -> Result<T, Exit>,
    body: impl FnOnce(T) -> Shot,
    judge: impl FnOnce(&Shot, &mut dyn Write) -> Done,
    out: &mut dyn Write,
) -> Done {
    let pid = std::process::id();
    let name = run.name;
    let root = run.root;
    let stamp_path = run.stamp;
    let profile = run.profile;
    let identity_files = run.identity_files;
    let client_log = run.client_log;
    let content = run.content;
    run_steps(
        Steps {
            run_dir: run.run_dir,
            preflight: Box::new(preflight),
            wait: Box::new(move |out| wait::run_wait(name, None, out)),
            truncate: Box::new(move || truncate_log(client_log)),
            begin: Box::new(move || {
                stamp::begin(root, stamp_path, profile, pid, identity_files)?;
                stamp::ground(stamp_path, content)
            }),
            reap: Box::new(|| process::reap_descendants(process::DEFAULT_GRACE)),
            end: Box::new(move |shot| {
                verdict::stamp_end(stamp_path, pid, shot.status, Some((client_log, &shot.render_path)))
            }),
            judge: Box::new(judge),
            caught: Box::new(sys::caught_signal),
        },
        body,
        out,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frames::{self, JudgeOptions, Mode, Pictured, Sync};
    use crate::runs;
    use crate::stamp::tests::{begun, work};
    use std::cell::RefCell;
    use std::rc::Rc;

    fn recording_steps<'a>(
        run_dir: &'a Path,
        log: &Rc<RefCell<Vec<String>>>,
        preflight_res: Result<(), Exit>,
        wait_res: Done,
        truncate_res: Done,
        caught_seq: Vec<Option<i32>>,
    ) -> Steps<'a, ()> {
        let l1 = Rc::clone(log);
        let l2 = Rc::clone(log);
        let l3 = Rc::clone(log);
        let l4 = Rc::clone(log);
        let l5 = Rc::clone(log);
        let l6 = Rc::clone(log);
        let l7 = Rc::clone(log);
        let mut caught_iter = caught_seq.into_iter();
        let run_dir_check = run_dir.to_path_buf();
        Steps {
            run_dir,
            preflight: Box::new(move || {
                l1.borrow_mut().push("preflight".into());
                preflight_res
            }),
            wait: Box::new(move |_| {
                if run_dir_check.is_dir() {
                    l2.borrow_mut().push("run_dir".into());
                }
                l2.borrow_mut().push("wait".into());
                wait_res
            }),
            truncate: Box::new(move || {
                l3.borrow_mut().push("truncate".into());
                truncate_res
            }),
            begin: Box::new(move || {
                l4.borrow_mut().push("begin".into());
                Ok(())
            }),
            reap: Box::new(move || {
                l5.borrow_mut().push("reap".into());
            }),
            end: Box::new(move |shot| {
                l6.borrow_mut().push(format!("end:{}", shot.status));
                Ok(())
            }),
            judge: Box::new(move |shot, _| {
                l7.borrow_mut().push(format!("judge:{}", shot.status));
                if shot.status == 0 { Ok(()) } else { Err(Exit::status(shot.status)) }
            }),
            caught: Box::new(move || caught_iter.next().unwrap_or(None)),
        }
    }

    #[test]
    fn gate_runs_steps_in_fixed_order() {
        let folder = work("gate-order");
        let run_dir = folder.join("run");
        let log = Rc::new(RefCell::new(Vec::new()));
        let steps = recording_steps(&run_dir, &log, Ok(()), Ok(()), Ok(()), vec![None, None]);
        let body_log = Rc::clone(&log);
        let mut out = Vec::new();
        run_steps(
            steps,
            |()| {
                body_log.borrow_mut().push("body".into());
                Shot { status: 0, render_path: String::new() }
            },
            &mut out,
        )
        .unwrap();
        assert_eq!(
            *log.borrow(),
            vec!["preflight", "run_dir", "wait", "truncate", "begin", "body", "reap", "end:0", "judge:0"]
        );
    }

    #[test]
    fn gate_preflight_refusal_creates_no_run_dir_and_skips_wait_and_begin() {
        for status in [1u8, 2] {
            let folder = work(&format!("gate-preflight-{status}"));
            let run_dir = folder.join("run");
            let log = Rc::new(RefCell::new(Vec::new()));
            let steps = recording_steps(&run_dir, &log, Err(Exit::status(status)), Ok(()), Ok(()), vec![]);
            let mut out = Vec::new();
            let err = run_steps(steps, |()| panic!("body must not run"), &mut out).unwrap_err();
            assert_eq!(err.status, status);
            assert!(!run_dir.exists(), "preflight failure {status} must not create run_dir");
            assert_eq!(*log.borrow(), vec!["preflight"]);
        }
    }

    #[test]
    fn gate_void_at_wait_skips_begin_and_body() {
        let folder = work("gate-wait-void");
        let run_dir = folder.join("run");
        let log = Rc::new(RefCell::new(Vec::new()));
        let steps = recording_steps(&run_dir, &log, Ok(()), Err(Exit::status(verdict::VOID)), Ok(()), vec![]);
        let mut out = Vec::new();
        let err = run_steps(steps, |()| panic!("body must not run"), &mut out).unwrap_err();
        assert_eq!(err.status, verdict::VOID);
        assert_eq!(*log.borrow(), vec!["preflight", "run_dir", "wait"]);
    }

    #[test]
    fn gate_signal_after_wait_exits_128_plus_n_without_truncate_begin_or_body() {
        let folder = work("gate-sig-wait");
        let run_dir = folder.join("run");
        let log = Rc::new(RefCell::new(Vec::new()));
        let steps = recording_steps(&run_dir, &log, Ok(()), Ok(()), Ok(()), vec![Some(15)]);
        let mut out = Vec::new();
        let err = run_steps(steps, |()| panic!("body must not run"), &mut out).unwrap_err();
        assert_eq!(err.status, 143);
        assert!(err.said.is_none());
        assert_eq!(*log.borrow(), vec!["preflight", "run_dir", "wait"]);
    }

    #[test]
    fn gate_truncate_failure_ends_before_begin() {
        let folder = work("gate-truncate-fail");
        let run_dir = folder.join("run");
        let log = Rc::new(RefCell::new(Vec::new()));
        let steps = recording_steps(&run_dir, &log, Ok(()), Ok(()), Err(Exit::fail("cannot truncate")), vec![None]);
        let mut out = Vec::new();
        let err = run_steps(steps, |()| panic!("body must not run"), &mut out).unwrap_err();
        assert_eq!(err.status, 1);
        assert_eq!(*log.borrow(), vec!["preflight", "run_dir", "wait", "truncate"]);
    }

    #[test]
    fn gate_body_failure_still_reaps_ends_and_judges() {
        let folder = work("gate-body-fail");
        let run_dir = folder.join("run");
        let log = Rc::new(RefCell::new(Vec::new()));
        let steps = recording_steps(&run_dir, &log, Ok(()), Ok(()), Ok(()), vec![None, None]);
        let body_log = Rc::clone(&log);
        let mut out = Vec::new();
        let err = run_steps(
            steps,
            |()| {
                body_log.borrow_mut().push("body".into());
                Shot { status: 1, render_path: String::new() }
            },
            &mut out,
        )
        .unwrap_err();
        assert_eq!(err.status, 1);
        assert_eq!(
            *log.borrow(),
            vec!["preflight", "run_dir", "wait", "truncate", "begin", "body", "reap", "end:1", "judge:1"]
        );
    }

    #[test]
    fn gate_signal_after_body_reaps_and_exits_143_without_end_or_judge() {
        let folder = work("gate-sig-body");
        let run_dir = folder.join("run");
        let log = Rc::new(RefCell::new(Vec::new()));
        let steps = recording_steps(&run_dir, &log, Ok(()), Ok(()), Ok(()), vec![None, Some(15)]);
        let body_log = Rc::clone(&log);
        let mut out = Vec::new();
        let err = run_steps(
            steps,
            |()| {
                body_log.borrow_mut().push("body".into());
                Shot { status: 0, render_path: String::new() }
            },
            &mut out,
        )
        .unwrap_err();
        assert_eq!(err.status, 143);
        assert!(err.said.is_none());
        assert_eq!(*log.borrow(), vec!["preflight", "run_dir", "wait", "truncate", "begin", "body", "reap"]);
    }

    #[test]
    fn gate_empties_stale_client_log_before_body_starts() {
        let folder = work("gate-stale-log");
        let run_dir = folder.join("run");
        fs::create_dir_all(&run_dir).unwrap();
        let client_log = run_dir.join("stale-client.log");
        fs::write(&client_log, "gpu vendor Mesa | renderer llvmpipe | version 4.5\n").unwrap();

        let observed = Rc::new(RefCell::new(None::<String>));
        let obs = Rc::clone(&observed);
        let log_for_trunc = client_log.clone();
        let log_for_body = client_log.clone();
        let mut out = Vec::new();
        run_steps(
            Steps {
                run_dir: &run_dir,
                preflight: Box::new(|| Ok(())),
                wait: Box::new(|_| Ok(())),
                truncate: Box::new(move || truncate_log(&log_for_trunc)),
                begin: Box::new(|| Ok(())),
                reap: Box::new(|| {}),
                end: Box::new(|_| Ok(())),
                judge: Box::new(|_, _| Ok(())),
                caught: Box::new(|| None),
            },
            |()| {
                *obs.borrow_mut() = Some(fs::read_to_string(&log_for_body).unwrap());
                Shot { status: 0, render_path: String::new() }
            },
            &mut out,
        )
        .unwrap();
        assert_eq!(observed.borrow().as_deref(), Some(""), "client log must be empty when body starts");
    }

    /// End-to-end in-process proof of D-V5L3RY3OGNJDL3DT: a measuring run whose body fails with
    /// status 1 still reaches `stamp_end` and `frames::judge_with`, which voids it (exit 3) when
    /// the host was not quiet, rather than reporting the body's status 1.
    #[test]
    fn gate_voids_failed_measuring_run_before_reporting_failure() {
        let folder = work("gate-void-before-failed");
        let run_dir = folder.join("run");
        fs::create_dir_all(&run_dir).unwrap();
        let stamp_path = begun(&run_dir, "frame.stamp", &[]);
        let client_log = run_dir.join("frame-client.log");
        let server_log = run_dir.join("frame-server.log");
        fs::write(&client_log, "gpu vendor Mesa | renderer llvmpipe | version 4.5\n").unwrap();
        fs::write(&server_log, "").unwrap();

        let entry = *runs::find("frame").unwrap();
        assert_eq!(entry.measures_in(":0", false), verdict::Measures::Yes);

        let pid = std::process::id();
        let mut out = Vec::new();
        let err = run_steps(
            Steps {
                run_dir: &run_dir,
                preflight: Box::new(|| Ok(())),
                wait: Box::new(|_| Ok(())),
                truncate: Box::new(|| truncate_log(&client_log)),
                begin: Box::new(|| Ok(())),
                reap: Box::new(|| {}),
                end: Box::new(|shot| {
                    verdict::stamp_end(&stamp_path, pid, shot.status, Some((&client_log, &shot.render_path)))
                }),
                judge: Box::new(|shot, out| {
                    let options = JudgeOptions {
                        name: entry.name,
                        stamp: &stamp_path,
                        client_status: shot.status,
                        client_log: &client_log,
                        server_log: &server_log,
                        mode: Mode::Ticks,
                        sync: Sync::Synced,
                        render_path: &shot.render_path,
                        eyes: false,
                        pictured: Pictured::Terrain,
                        viewpoints: &[],
                        check: false,
                        check_needs: &[],
                        check_floors: &[],
                        on_work_timings: frames::REPORTED_ON_WORK_TIMINGS,
                        beam_exposure: false,
                    };
                    // Negative others limit makes any CPU share by other processes void the run
                    // without touching process environment variables.
                    frames::judge_with(&options, entry, ":0", false, "", &|| Ok(-1.0), &|_| Some("60".into()), out)
                }),
                caught: Box::new(|| None),
            },
            |()| Shot { status: 1, render_path: String::new() },
            &mut out,
        )
        .unwrap_err();
        let stdout = String::from_utf8(out).unwrap();
        assert_eq!(err.status, verdict::VOID, "expected void (3), got {err:?}; stdout:\n{stdout}");
        assert!(stdout.contains("frame is void, neither pass nor fail:"), "stdout:\n{stdout}");
        let stamp_text = fs::read_to_string(&stamp_path).unwrap();
        assert!(stamp_text.contains("gpu none:"), "failed start with empty log must stamp headless:\n{stamp_text}");
        assert!(
            stamp_text.contains("render-path none: headless"),
            "failed start with empty log must stamp headless render-path:\n{stamp_text}"
        );
    }
}
