//! Supervised runs executed directly by `mork-harness` (`harness run <name> [args]`).

pub mod client_test;
pub mod common;
pub mod frame_run;
pub mod gate;
pub mod guards;
pub mod look_models;
pub mod play;
pub mod visit_run;
pub mod window_play;
pub mod window_smoke;
pub mod window_ui;

use std::io::Write;

use crate::layout::Variant;
use crate::runs::{self, How, Run};
use crate::{Done, Exit};

pub fn dispatch(words: &[&str], out: &mut dyn Write) -> Done {
    match words {
        ["client-test", variant] => {
            let variant = Variant::parse(variant).ok_or_else(|| Exit {
                status: 2,
                said: Some(format!("harness run client-test: unknown variant '{variant}' (linux, asan or windows)")),
            })?;
            client_test::run(variant, out)
        }
        ["window-smoke"] => window_smoke::run(out),
        ["window-ui"] => window_ui::run(out),
        ["window-play"] => window_play::run(out),
        ["play", words @ ..] => play::run(words, out),
        [name, words @ ..] => match runs::find(name) {
            Some(entry @ Run { how: How::Frames(def), .. }) => frame_run::run(*entry, def, words, out),
            Some(entry @ Run { how: How::Visits(def), .. }) => visit_run::run(*entry, def, words, out),
            Some(entry @ Run { how: How::LookModels | How::LookBlocks, .. }) if words.is_empty() => {
                look_models::run(*entry, out)
            }
            _ => Err(Exit::usage()),
        },
        _ => Err(Exit::usage()),
    }
}
