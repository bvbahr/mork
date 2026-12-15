//! What the frames runner and the visit runner do alike: keep how their body failed for the judge to
//! tell once the verdict is said, finish a windowed client, and refuse before anything is made.

use std::cell::{Cell, RefCell};
use std::io::Write;
use std::os::unix::process::ExitStatusExt;
use std::process::ExitStatus;
use std::time::Duration;

use crate::layout::Layout;
use crate::process::WaitOutcome;
use crate::run::gate::Shot;
use crate::window::WindowClient;
use crate::{Exit, sys, verdict};

/// What set a run's non-zero body status, used to verify a darkened run failed for its client's own
/// exit alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    None,
    Client,
    Other,
}

/// How a run's body failed: its cause, and what it said of it. The reasons are kept for the judge to
/// tell once the verdict has said whether the run counts: a run the machine spoiled is void, and what
/// failed in it is not what it is told for (D-V5L3RY3OGNJDL3DT).
pub struct Failure {
    cause: Cell<Cause>,
    said: RefCell<Vec<String>>,
}

impl Failure {
    pub fn new() -> Self {
        Self { cause: Cell::new(Cause::None), said: RefCell::new(Vec::new()) }
    }

    pub fn set(&self, cause: Cause) {
        self.cause.set(cause);
    }

    pub fn get(&self) -> Cause {
        self.cause.get()
    }

    pub fn say(&self, said: String) {
        self.said.borrow_mut().push(said);
    }

    /// Says what was kept to `told`, once: a second call finds nothing left.
    pub fn tell_to(&self, told: &mut dyn Write) {
        for said in self.said.take() {
            let _ = writeln!(told, "{said}");
        }
    }

    /// Says what was kept on the standard error.
    pub fn tell(&self) {
        self.tell_to(&mut std::io::stderr());
    }

    /// Says what was kept unless the run ended void: for a run whose stamp could not be ended, which
    /// returns before its judge.
    pub fn tell_unless_void(&self, exit: &Exit) {
        if exit.status != verdict::VOID {
            self.tell();
        }
    }
}

pub fn exit_status_code(status: ExitStatus) -> u8 {
    if let Some(code) = status.code() {
        u8::try_from(code).unwrap_or(1)
    } else if let Some(sig) = status.signal() {
        u8::try_from(128 + sig).unwrap_or(1)
    } else {
        1
    }
}

/// Keeps the failure `err` of the body's step as the run's, unless a signal ended the run: that is
/// the supervisor's to say.
pub fn report_err(err: Exit, status: &mut u8, failure: &Failure) {
    if sys::caught_signal().is_none() {
        if let Some(said) = err.said {
            failure.say(said);
        }
        *status = err.status;
        failure.set(Cause::Other);
    }
}

/// Waits for `client` to exit within `guard` and keeps its status and render path in `shot`. A client
/// that outlives its guard is failed with `hint` after the words that say so.
pub fn finish_client(client: WindowClient, guard: Duration, hint: &str, shot: &mut Shot, failure: &Failure) {
    match client.finish(guard) {
        Ok((WaitOutcome::Exited(status), render_path)) => {
            shot.render_path = render_path;
            shot.status = exit_status_code(status);
            if shot.status == 1 {
                failure.set(Cause::Client);
            } else if shot.status != 0 {
                failure.set(Cause::Other);
            }
        }
        Ok((WaitOutcome::TimedOut, render_path)) => {
            shot.render_path = render_path;
            shot.status = 124;
            failure.set(Cause::Other);
            if sys::caught_signal().is_none() {
                failure.say(format!("the client outlived its guard of {} s{hint}", guard.as_secs()));
            }
        }
        Err(err) => report_err(err, &mut shot.status, failure),
    }
}

/// Refuses a run that draws on a real display when it has neither one nor a software renderer asked
/// for, with exit 2.
pub fn refuse_without_display(name: &str, drawn: bool, display: &str, software: bool) -> Result<(), Exit> {
    if drawn && display.is_empty() && !software {
        return Err(Exit {
            status: 2,
            said: Some(format!(
                "{name} draws on a real display: set MORK_DISPLAY, or MORK_SOFTWARE_RENDER=1 for a software run"
            )),
        });
    }
    Ok(())
}

/// Fails a run whose assets are not unpacked.
pub fn require_unpacked_assets(name: &str, layout: &Layout) -> Result<(), Exit> {
    if !layout.assets_unpacked() {
        return Err(Exit::fail(format!(
            "{name}: no unpacked assets in {}; mise run assets unpacks them",
            layout.assets_dir().display()
        )));
    }
    Ok(())
}
