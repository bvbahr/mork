//! Makes one object of each level's two archives of Jolt, keeps only the shim's entry points global (under a name of
//! their own), and puts the newer level's static constructors in a section of their own, which main runs after it has
//! asked the processor. `TWO_LEVELS` names the folder with `plain/` and `avx2/`; `TWO_LEVELS_NAIVE` leaves a step out:
//! `ctors` keeps the constructors where the program's start runs them.

use std::process::Command;

const ENTRIES: [&str; 5] = ["jw_api", "jwd_api", "jw_built", "jw_asked", "jw_live"];

fn run(command: &mut Command) {
    assert!(command.status().expect("the tool starts").success(), "{command:?}");
}

fn main() {
    let levels = std::env::var("TWO_LEVELS").expect("TWO_LEVELS");
    let out = std::env::var("OUT_DIR").expect("OUT_DIR");
    let naive = std::env::var("TWO_LEVELS_NAIVE").unwrap_or_default();
    println!("cargo:rerun-if-env-changed=TWO_LEVELS");
    println!("cargo:rerun-if-env-changed=TWO_LEVELS_NAIVE");
    println!("cargo:rustc-check-cfg=cfg(naive_ctors)");
    if naive == "ctors" {
        println!("cargo:rustc-cfg=naive_ctors");
    }
    let mut objects = Vec::new();
    for level in ["plain", "avx2"] {
        let whole = format!("{out}/{level}-whole.o");
        let object = format!("{out}/{level}.o");
        run(Command::new("ld")
            .args(["-r", "--force-group-allocation", "-o", &whole, "--whole-archive"])
            .arg(format!("{levels}/{level}/libjolt_probe_f32.a"))
            .arg(format!("{levels}/{level}/libjolt_probe_f64.a")));
        let mut copy = Command::new("objcopy");
        for entry in ENTRIES {
            copy.arg(format!("--keep-global-symbol={entry}"));
        }
        if level == "avx2" && naive != "ctors" {
            copy.args(["--rename-section", ".init_array=jw_init_avx2"]);
        }
        run(copy.args([&whole, &object]));
        let mut rename = Command::new("objcopy");
        for entry in ENTRIES {
            rename.arg(format!("--redefine-sym={entry}={entry}_{level}"));
        }
        // GCC's unique globals (statics of templates and inline variables) can't be made local: each gets the
        // level's name instead.
        let names = Command::new("nm").args(["--defined-only", &object]).output().expect("nm");
        let unique: Vec<String> = String::from_utf8(names.stdout)
            .expect("nm's letters")
            .lines()
            .filter_map(|l| l.split_once(" u ").map(|(_, name)| format!("{name} {name}_{level}")))
            .collect();
        println!("cargo:warning={level}: {} unique globals renamed", unique.len());
        let list = format!("{out}/{level}-unique.txt");
        std::fs::write(&list, unique.join("\n") + "\n").expect("the list");
        rename.arg(format!("--redefine-syms={list}"));
        run(rename.arg(&object));
        objects.push(object);
    }
    let archive = format!("{out}/libtwo.a");
    let _ = std::fs::remove_file(&archive);
    run(Command::new("ar").args(["crs", &archive]).args(&objects));
    println!("cargo:rustc-link-search=native={out}");
    println!("cargo:rustc-link-lib=static:+whole-archive=two");
    println!("cargo:rustc-link-lib=dylib=stdc++");
}
