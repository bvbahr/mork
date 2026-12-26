---
created: 2026-12-26
priority: '3'
---

# B-N4WVEAKURMX75RPG A new commit does not rebuild the release core or the C client

## Why
A build by the scripts compiles more than its change asks for, twice over. The commit's name is compiled into `mork-core` (`core/build.rs`, `MORK_BUILD_ID`), so every new commit, one that touches a test or a picture too, builds the release core again and all that links it. And `scripts/build.sh` compiles every first-party C file on each run, for the Linux and the sanitizer variant. The suite's step "build linux" takes 3 to 5 s when nothing changed and 35 to 47 s on the measuring host after an update of the commit; on the loaded build host it took up to 201 s. The owner asked on 2026-12-26 whether builds can be made faster.

## Done-when
- a commit that touches nothing the core is made of leaves the release core as it is, and both ends still announce the build they are (D-SD7M4DRPYS7VCG7N)
- a C file whose inputs did not change is not compiled again, and a change of a header, a flag or the compiler compiles what it reaches
- the time of "build linux" and "build asan" is measured before and after, on the measuring host, for a commit that changes the core, one that changes a C file and one that changes neither

## Notes
- The id could be handed to the core by the two crates that ship (`mork-capi`, `mork-server`) instead of being a constant of the core (`core/src/identity/build_id.rs#BUILD_ID`).
- For the C files, ccache or a key of the inputs as `scripts/vendor.sh` has for the third-party objects. Not tried; only sccache for Rust was (L-FBDGKHULZJHTMU7T, whose times are from before the dev profile kept line tables only).
- Before B-VSGIVGFTQQNB42VU (the core split), whose gain for an edit nobody has measured.
