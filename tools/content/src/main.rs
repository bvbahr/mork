//! `mork-content <out>`: compiles every set in this checkout's `content/sets` into `<out>/<set>`,
//! puts each in place once validated, and removes the folder of a set no longer in `content/sets`
//! (`mork_content::compile_sets`). A run is always every set: there is no run of some.

use std::path::Path;
use std::process::ExitCode;

use mork_content::Sets;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [out] = args.as_slice() else {
        eprintln!("usage: mork-content <out>");
        return ExitCode::from(2);
    };
    match mork_content::compile_sets(&Sets::Checkout, Path::new(out)) {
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
