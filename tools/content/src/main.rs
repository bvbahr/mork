//! `mork-content <sets> <out>`: compiles every set in the folder `<sets>` into `<out>/<set>`, the
//! set's file name without its `.jsonnet`, and validates each.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn compile_all(sets: &Path, out: &Path) -> Result<usize, String> {
    let listed = std::fs::read_dir(sets).map_err(|error| format!("{}: {error}", sets.display()))?;
    let mut paths: Vec<PathBuf> = listed
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "jsonnet"))
        .collect();
    paths.sort();
    for set in &paths {
        let name = set.file_stem().ok_or_else(|| format!("{} has no name", set.display()))?;
        let folder = out.join(name);
        mork_content::write(&mork_content::compile(set)?, &folder)?;
        mork_content::validate(&folder)?;
    }
    Ok(paths.len())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [sets, out] = args.as_slice() else {
        eprintln!("usage: mork-content <sets> <out>");
        return ExitCode::from(2);
    };
    match compile_all(Path::new(sets), Path::new(out)) {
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
