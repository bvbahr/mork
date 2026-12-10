//! `mork-assets fetch <content> [--remote]`: makes sure the cache holds every file the pin names,
//! with the pinned digests, that the compiled content folder `<content>` and the pin agree, and that
//! every actor kind's model is a mob or a doll of the release in an asset pack the content lists, each
//! doll with its entry in `dolls.json` and no mob with one.
//! `--remote` also checks, with `git ls-remote`, that the release's tag still points at the pinned
//! commit.
//! `mork-assets unpack <content> <dir>`: fetches, then unpacks the asset packs into `<dir>` for the client
//! to load.
//! Run from the repository root; the cache location is `Cache::default_root`.

use std::error::Error;
use std::path::Path;
use std::process::ExitCode;

use mork_assets::{Cache, CacheError, Pin, PinnedFile, download, unpack, verify_tag};
use mork_core::actors::manifest::Manifest;
use mork_core::content::SharedContent;

const PIN: &str = "assets/skelly-release.json";

fn cache() -> Result<Cache, Box<dyn Error>> {
    let root = Cache::default_root().ok_or(
        "no cache folder: set MORK_CACHE, or LOCALAPPDATA on Windows, XDG_CACHE_HOME or HOME elsewhere, to an absolute path",
    )?;
    Ok(Cache::new(root))
}

fn unpack_into(content: &str, dir: &str) -> Result<(), Box<dyn Error>> {
    fetch(content, false)?;
    let pin = Pin::load(Path::new(PIN))?;
    if unpack(&cache()?, &pin, Path::new(dir))? {
        println!("unpacked {} into {dir}", pin.tag);
    }
    Ok(())
}

fn fetch(content: &str, remote: bool) -> Result<(), Box<dyn Error>> {
    let pin = Pin::load(Path::new(PIN))?;
    let shared = SharedContent::load(Path::new(content))?;
    pin.agrees_with(shared.assets())?;

    let cache = cache()?;
    let get = |name: &str, file: &PinnedFile| -> Result<Vec<u8>, CacheError> {
        let bytes = cache.ensure(file, || download(&pin, file))?;
        println!("{name}: {} ({} bytes)", file.sha256, bytes.len());
        Ok(bytes)
    };
    let manifest = get("manifest", &pin.manifest)?;
    for (name, file) in &pin.asset_packs {
        get(name, file)?;
    }
    Manifest::parse(&String::from_utf8(manifest)?)?.kinds(&shared)?;
    if remote {
        verify_tag(&pin)?;
        println!("tag {} points at {}", pin.tag, pin.commit);
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["fetch", content] => fetch(content, false),
        ["fetch", content, "--remote"] => fetch(content, true),
        ["unpack", content, dir] => unpack_into(content, dir),
        _ => {
            eprintln!("usage: mork-assets fetch <content> [--remote] | unpack <content> <dir>");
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
