//! `mork-assets fetch <content> [--remote]`: makes sure the cache holds every remote file the pin names,
//! verifies every locally baked figure pack under `MORK_FIGURES` (or `$MORK_OUT/figures`), checks that the
//! compiled content folder `<content>` and the combined inventory agree, and checks every actor kind's model
//! against the merged manifest and every resolved file in its pack.
//! `--remote` also checks, with `git ls-remote`, that skelly-assets' tag still points at the pinned commit.
//! `mork-assets unpack <content> <dir>`: fetches, then unpacks the remote archives, copies verified figure
//! packs, and places the merged manifest and stamp into `<dir>`.
//! `mork-assets ual`: ensures the pinned UAL source files (`assets/ual.json`) are in the cache, verifies
//! their byte lengths and digests, and prints `<name> <path>` for each.
//! Run from the repository root; the cache location is `Cache::default_root`.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use mork_assets::{
    Cache, CacheError, Inventory, PinnedFile, UalPin, download, download_ual, ensure_ual, unpack_inventory,
    verify_kind_files, verify_local_packs, verify_tag,
};
use mork_core::content::SharedContent;

const PIN: &str = "assets/skelly-release.json";
const FIGURES_PIN: &str = "assets/figures.json";
const UAL_PIN: &str = "assets/ual.json";

fn cache() -> Result<Cache, Box<dyn Error>> {
    let root = Cache::default_root().ok_or(
        "no cache folder: set MORK_CACHE, or LOCALAPPDATA on Windows, XDG_CACHE_HOME or HOME elsewhere, to an absolute path",
    )?;
    Ok(Cache::new(root))
}

fn figures_dir() -> Result<PathBuf, Box<dyn Error>> {
    if let Some(dir) = std::env::var_os("MORK_FIGURES").filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(dir));
    }
    if let Some(out) = std::env::var_os("MORK_OUT").filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(out).join("figures"));
    }
    Err("no figures folder: set MORK_FIGURES or MORK_OUT (run scripts/figures.sh first)".into())
}

fn unpack_into(content: &str, dir: &str) -> Result<(), Box<dyn Error>> {
    fetch(content, false)?;
    let inventory = Inventory::load(Path::new(PIN), Path::new(FIGURES_PIN))?;
    if unpack_inventory(&cache()?, &inventory, &figures_dir()?, Path::new(dir))? {
        println!("unpacked {} into {dir}", inventory.skelly.tag);
    }
    Ok(())
}

fn fetch(content: &str, remote: bool) -> Result<(), Box<dyn Error>> {
    let inventory = Inventory::load(Path::new(PIN), Path::new(FIGURES_PIN))?;
    let shared = SharedContent::load(Path::new(content))?;
    inventory.agrees_with(shared.assets())?;

    let cache = cache()?;
    let skelly = &inventory.skelly;
    let get = |name: &str, file: &PinnedFile| -> Result<Vec<u8>, CacheError> {
        let bytes = cache.ensure(file, || download(skelly, file))?;
        println!("{name}: {} ({} bytes)", file.sha256, bytes.len());
        Ok(bytes)
    };
    get("manifest", &skelly.manifest)?;
    for (name, file) in &skelly.asset_packs {
        get(name, file)?;
    }

    let local_packs = verify_local_packs(&inventory.figures, &figures_dir()?)?;
    for (name, pack) in &inventory.figures.packs {
        let total: u64 = pack.files.values().map(|f| f.bytes).sum();
        println!("{name}: {} ({total} bytes, {} files)", pack.sha256, pack.files.len());
    }

    verify_kind_files(&cache, &inventory, &local_packs, &shared)?;
    if remote {
        verify_tag(skelly)?;
        println!("tag {} points at {}", skelly.tag, skelly.commit);
    }
    Ok(())
}

fn ual() -> Result<(), Box<dyn Error>> {
    let pin = UalPin::load(Path::new(UAL_PIN))?;
    let cache = cache()?;
    let paths = ensure_ual(&cache, &pin, |file| download_ual(&pin, file))?;
    for (name, path) in paths {
        println!("{name} {}", path.display());
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["fetch", content] => fetch(content, false),
        ["fetch", content, "--remote"] => fetch(content, true),
        ["unpack", content, dir] => unpack_into(content, dir),
        ["ual"] => ual(),
        _ => {
            eprintln!("usage: mork-assets fetch <content> [--remote] | unpack <content> <dir> | ual");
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
