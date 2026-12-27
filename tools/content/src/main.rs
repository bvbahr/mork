//! `mork-content <out> [<view>]` or `mork-content --private <game-dir> <out>`: compiles every set
//! in this checkout's `content/sets` (or `<game-dir>/sets` with `--private`) into `<out>/<set>`,
//! puts each in place once validated, and removes the folder of a set no longer present
//! (`mork_content::compile_sets`, `mork_content::compile_private_sets`). A run is always every set:
//! there is no run of some. Given a view, the measured statement `content/measured/<view>.ts` stands
//! in for the shipped one in each of them (`mork_content::compile_measured_sets`).

use std::path::Path;
use std::process::ExitCode;

use mork_content::Sets;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (out, compiled) = match args.as_slice() {
        [flag, game_dir, out] if flag == "--private" => {
            (out.as_str(), mork_content::compile_private_sets(Path::new(game_dir), Path::new(out)))
        }
        [out] if !out.starts_with('-') => (out.as_str(), mork_content::compile_sets(&Sets::Checkout, Path::new(out))),
        [out, view] if !out.starts_with('-') && !view.starts_with('-') => {
            (out.as_str(), mork_content::compile_measured_sets(view, &Sets::Checkout, Path::new(out)))
        }
        _ => {
            eprintln!("usage: mork-content <out> [<view>] | mork-content --private <game-dir> <out>");
            return ExitCode::from(2);
        }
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
