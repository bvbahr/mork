//! `mork-content <sets> <out>`: compiles every set in the folder `<sets>` into `<out>/<set>`, the
//! set's file name without its `.jsonnet`, puts each in place once validated, and removes the folder
//! of a set no longer in `<sets>` (`mork_content::compile_sets`). A run is always every set: there is no run of some.

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [sets, out] = args.as_slice() else {
        eprintln!("usage: mork-content <sets> <out>");
        return ExitCode::from(2);
    };
    match mork_content::compile_sets(Path::new(sets), Path::new(out), &[]) {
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
