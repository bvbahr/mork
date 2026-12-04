//! `mork-assets fetch [--remote]`: makes sure the cache holds every file the pin names, with the
//! pinned digests, and that content and pin agree. `--remote` also checks, with `git ls-remote`,
//! that the release's tag still points at the pinned commit.
//! Run from the repository root; the cache location is `Cache::default_root`.

use std::error::Error;
use std::path::Path;
use std::process::ExitCode;

use mork_assets::{AssetContent, Cache, CacheError, Pin, PinnedFile, download, verify_tag};

const PIN: &str = "assets/skelly-release.json";
const CONTENT: &str = "content/assets.json";

fn fetch(remote: bool) -> Result<(), Box<dyn Error>> {
    let pin = Pin::load(Path::new(PIN))?;
    let content = AssetContent::load(Path::new(CONTENT))?;
    pin.agrees_with(&content)?;

    let root = Cache::default_root().ok_or("no cache folder: set MORK_CACHE, XDG_CACHE_HOME or HOME")?;
    let cache = Cache::new(root);
    let get = |name: &str, file: &PinnedFile| -> Result<Vec<u8>, CacheError> {
        let bytes = cache.ensure(file, || download(&pin, file))?;
        println!("{name}: {} ({} bytes)", file.sha256, bytes.len());
        Ok(bytes)
    };
    let manifest = get("manifest", &pin.manifest)?;
    for (name, file) in &pin.packs {
        get(name, file)?;
    }
    content.check_models(&String::from_utf8(manifest)?)?;
    if remote {
        verify_tag(&pin)?;
        println!("tag {} points at {}", pin.tag, pin.commit);
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["fetch"] => fetch(false),
        ["fetch", "--remote"] => fetch(true),
        _ => {
            eprintln!("usage: mork-assets fetch [--remote]");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("mork-assets: {error}");
            ExitCode::FAILURE
        }
    }
}
