//! `mork-content <out> [<view>]`: compiles every set in this checkout's `content/sets` into `<out>/<set>`,
//! puts each in place once validated, and removes the folder of a set no longer in `content/sets`
//! (`mork_content::compile_sets`). A run is always every set: there is no run of some. Given a view,
//! the measured statement `content/measured/<view>.ts` stands in for the shipped one in each of them
//! (`mork_content::compile_measured_sets`).

use std::path::Path;
use std::process::ExitCode;

use mork_content::Sets;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (out, view) = match args.as_slice() {
        [out] => (out, None),
        [out, view] => (out, Some(view)),
        _ => {
            eprintln!("usage: mork-content <out> [<view>]");
            return ExitCode::from(2);
        }
    };
    let compiled = match view {
        None => mork_content::compile_sets(&Sets::Checkout, Path::new(out)),
        Some(view) => mork_content::compile_measured_sets(view, &Sets::Checkout, Path::new(out)),
    };
    match compiled {
        Ok(count) => {
            println!("compiled {count} content sets into {out}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("mork-content: {why}");
            ExitCode::FAILURE
        }
    }
}
