//! Compiles Jolt, from the unpacked release `MORK_JOLT_SOURCE` names, and the shim, twice: places in single and in
//! double precision, the second with the namespace renamed so that both link into one program.
//!
//! `MORK_JOLT_LEVEL` names the processors the build may ask for: `plain`, the default and any 64-bit x86, which the
//! server is built for, `sse42`, or `avx2`. `MORK_JOLT_DETERMINISTIC=0` or `1` says whether Jolt is built to step the same on every platform, which leaves fused multiply-add out.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Whether Jolt is deterministic across platforms where `MORK_JOLT_DETERMINISTIC` doesn't say.
const DETERMINISTIC: bool = true;

/// A level's compiler flags and the `JPH_USE_*` names that go with them: one without the other builds something else.
fn level(name: &str) -> (&'static [&'static str], &'static [&'static str]) {
    match name {
        "avx2" => (
            &["-mavx2", "-mbmi", "-mpopcnt", "-mlzcnt", "-mf16c"],
            &["AVX2", "AVX", "SSE4_1", "SSE4_2", "LZCNT", "TZCNT", "F16C"],
        ),
        "sse42" => (&["-msse4.2", "-mpopcnt"], &["SSE4_1", "SSE4_2"]),
        "plain" => (&["-march=x86-64"], &[]),
        other => panic!("MORK_JOLT_LEVEL names no level: {other}"),
    }
}

fn sources(folder: &Path, out: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(folder).unwrap_or_else(|e| panic!("{}: {e}", folder.display()));
    for entry in entries {
        let path = entry.expect("a folder's entry").path();
        if path.is_dir() {
            // The GPU's compute, which physics of rigid bodies doesn't use and which wants GPU SDKs.
            if !["DX12", "VK", "MTL"].iter().any(|skip| path.ends_with(skip)) {
                sources(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "cpp") {
            out.push(path);
        }
    }
}

/// The one file of Jolt the probe changes, and the patch that does it: it records by which speed each body is moved, and
/// where it is before it is pushed out of what it is in. It only reads (`patches/moved.patch`).
const PATCHED: &str = "Jolt/Physics/PhysicsSystem.cpp";
const PATCH: &str = "patches/moved.patch";

/// A patched copy of Jolt's file under the build's own folder; the release is left as it was unpacked.
fn patched(source: &Path) -> PathBuf {
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets it")).join("patched");
    let file = out.join(PATCHED);
    std::fs::create_dir_all(file.parent().expect("a file in a folder")).expect("a folder for the patched file");
    // Copied by its bytes, so that the copy of an earlier build is never patched twice.
    std::fs::write(&file, std::fs::read(source.join(PATCHED)).expect("the file to patch")).expect("the copy");
    let ours = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets it")).join(PATCH);
    let done = Command::new("patch")
        .args(["-p1", "--fuzz=0", "--no-backup-if-mismatch", "-d"])
        .arg(&out)
        .arg("-i")
        .arg(&ours)
        .status()
        .expect("the patch program");
    assert!(done.success(), "{PATCH} does not apply to this Jolt");
    file
}

fn main() {
    println!("cargo:rerun-if-env-changed=MORK_JOLT_SOURCE");
    println!("cargo:rerun-if-env-changed=MORK_JOLT_DETERMINISTIC");
    println!("cargo:rerun-if-env-changed=MORK_JOLT_LEVEL");
    for ours in ["shim.h", "shim.cpp", "alloc.cpp", PATCH] {
        println!("cargo:rerun-if-changed={ours}");
    }
    let source = env::var_os("MORK_JOLT_SOURCE").map(PathBuf::from).expect(
        "MORK_JOLT_SOURCE is not set: it names the folder of Jolt's unpacked release, the one that holds Jolt/Jolt.h",
    );
    assert!(source.join("Jolt/Jolt.h").is_file(), "no Jolt/Jolt.h in {}", source.display());
    let deterministic = env::var("MORK_JOLT_DETERMINISTIC").map_or(DETERMINISTIC, |v| v != "0");
    let name = env::var("MORK_JOLT_LEVEL").unwrap_or_else(|_| "plain".to_owned());
    let (flags, sets) = level(&name);
    let windows = env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows");
    let mut jolt = Vec::new();
    sources(&source.join("Jolt"), &mut jolt);
    jolt.sort();
    // In its own place in the order, so that the link is as it was.
    let original = source.join(PATCHED);
    let at = jolt.iter().position(|path| *path == original).expect("the file to patch is among the sources");
    jolt[at] = patched(&source);

    for double in [false, true] {
        let mut build = cc::Build::new();
        build.cpp(true).std("c++17").opt_level(3).debug(false).warnings(false).include(&source).include(".");
        build.files(&jolt).file("shim.cpp").define("NDEBUG", None);
        for flag in ["-fno-exceptions", "-fno-rtti", "-mfpmath=sse"].iter().chain(flags) {
            build.flag(flag);
        }
        build.define("MORK_JOLT_LEVEL", format!("\"{name}\"").as_str());
        if !windows {
            build.flag("-pthread");
        }
        for set in sets {
            build.define(&format!("JPH_USE_{set}"), None);
        }
        if deterministic {
            build.define("JPH_CROSS_PLATFORM_DETERMINISTIC", None).flag("-ffp-contract=off");
        } else if name == "avx2" {
            build.define("JPH_USE_FMADD", None).flag("-mfma").flag("-ffp-contract=fast");
        }
        if double {
            build.define("JPH_DOUBLE_PRECISION", None).define("JPH", "JPHD").define("JW_DOUBLE", None);
        } else {
            build.file("alloc.cpp");
        }
        // The allocator's functions are in the first library alone: its shim pulls them in, and the second's
        // calls find them there.
        build.compile(if double { "jolt_probe_f64" } else { "jolt_probe_f32" });
    }
}
