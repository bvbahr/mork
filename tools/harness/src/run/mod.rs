//! Supervised runs executed directly by `mork-harness` (`harness run <name> [args]`).

pub mod client_test;
pub mod guards;

use std::io::Write;

use crate::layout::Variant;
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
        _ => Err(Exit::usage()),
    }
}
