//! Compiles Jolt, from the unpacked release `MORK_JOLT_SOURCE` names, and the shim, twice: places in single and in
//! double precision, the second with the namespace renamed so that both link into one program.
//!
//! `MORK_JOLT_LEVEL` names the processors the build may ask for: `avx2`, the default and the reference machine's
//! (i5-7500: AVX2, FMA, no AVX-512), `sse42`, or `plain`, which is any 64-bit x86. `MORK_JOLT_DETERMINISTIC=0` or `1`
//! says whether Jolt is built to step the same on every platform, which leaves fused multiply-add out.

use std::env;
use std::path::{Path, PathBuf};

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

fn main() {
    println!("cargo:rerun-if-env-changed=MORK_JOLT_SOURCE");
    println!("cargo:rerun-if-env-changed=MORK_JOLT_DETERMINISTIC");
    println!("cargo:rerun-if-env-changed=MORK_JOLT_LEVEL");
    for ours in ["shim.h", "shim.cpp", "alloc.cpp"] {
        println!("cargo:rerun-if-changed={ours}");
    }
    let source = env::var_os("MORK_JOLT_SOURCE").map(PathBuf::from).expect(
        "MORK_JOLT_SOURCE is not set: it names the folder of Jolt's unpacked release, the one that holds Jolt/Jolt.h",
    );
    assert!(source.join("Jolt/Jolt.h").is_file(), "no Jolt/Jolt.h in {}", source.display());
    let deterministic = env::var("MORK_JOLT_DETERMINISTIC").map_or(DETERMINISTIC, |v| v != "0");
    let name = env::var("MORK_JOLT_LEVEL").unwrap_or_else(|_| "avx2".to_owned());
    let (flags, sets) = level(&name);
    let windows = env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows");
    let mut jolt = Vec::new();
    sources(&source.join("Jolt"), &mut jolt);
    jolt.sort();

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
