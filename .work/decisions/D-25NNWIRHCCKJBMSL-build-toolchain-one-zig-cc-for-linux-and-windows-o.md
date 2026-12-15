---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you change how the C client, core or server are built, linked or cross-compiled
  - you touch the toolchain, the linker wrapper, sanitizers or the Windows build
  - you add a second Rust library, a build system or commit a generated header
refs:
  - mise.toml
  - mise-tasks/setup
  - mise-tasks/prerequisites.tsv
  - scripts/build.sh
  - scripts/vendor.sh
  - scripts/deps.sh
  - scripts/embed.sh
  - scripts/zig-cc.sh
  - scripts/header.sh
  - scripts/glibc-floor.sh
  - capi/Cargo.toml
---

# D-25NNWIRHCCKJBMSL Build toolchain: one zig cc for Linux and Windows, one Rust static library per C binary, generated header

## Context
The stack spike built the C client, the Rust core and the server for Linux and Windows from one Linux host (D-EXHBTKQYWWCHTYMC), and measured what the build cost. Windows ran only under wine.

## Decision
- One C toolchain, zig cc pinned through mise, builds C for Linux and Windows. A thin linker wrapper sits between rustc and zig so that Rust's link lines work.
- System gcc is used only for ASan builds and the gcc `-fanalyzer` half of C static analysis (`scripts/lint-c.sh` also runs `clang-tidy` pinned through `uv`; D-4SQBHPR4NLSROU5T).
- Each C binary links exactly one Rust static library.
- The C header is generated from the core at build time and never committed; the build stamps it and the library with its checksum, `MORK_API_DIGEST`.
- Linux binaries keep a deliberate glibc floor, set through the zig target and checked on the produced binaries.
- The build is driven by mise tasks and small scripts. No CMake or Meson until a real need shows.

## Why
- One pinned toolchain gives the same compiler on every host and both targets, and cross-building needs no Windows machine or per-target sysroot.
- The wrapper exists because rustc's link lines name libraries that zig does not ship (mingw runtime pieces, the unwinder under another spelling). Dropping them and adding the unwinder is cheaper than a second toolchain.
- zig cannot link the ASan runtime, but it links UBSan; so ASan needs the system compiler, and gcc's `-fanalyzer` has no zig counterpart.
- Two Rust static libraries in one binary would each carry std and an allocator, duplicating state that must be single.
- A committed header drifts from the core; generating it makes the core the only source.
- The glibc floor decides which player machines run the binary at all, so it is chosen, not inherited from the build host.
- The build is small enough that a generator would add more moving parts than it removes, and the lean cycle (D-4DCUEZRCVRYPM5K4) depends on few of them.

## Consequences
- The windows-gnullvm Rust target matches zig's runtime model and may shrink the wrapper (B-7A4RHVOHXHVEHJ5V, not pursued).
- The wrapper strips flags by name, so it is brittle against rustc changes and response files; every Linux build and CI's Windows job link the real static library through it, so a rustc change that breaks it fails there.
- The cargo profiles leave `panic` at unwind: the panic hook aborts before unwinding anyway, and `abort` made test builds compile every dependency twice.
- Real Windows, not wine, is proven in CI's `windows-run` job (`.github/workflows/ci.yml`), which runs the cross-built Windows tests on a Windows runner.
- The build host's X11 and GL development headers are listed with the other prerequisites.
- Where build output and caches live is each host's choice. Repo files name only `MORK_BUILD`, which defaults to the checkout's ignored build folder; a host overrides it in its own user-level mise config, which, unlike a file in one checkout, reaches every worktree. A host path in a repo file breaks every other host.
