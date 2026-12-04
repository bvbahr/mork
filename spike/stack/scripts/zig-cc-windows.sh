#!/bin/sh
# zig cc for x86_64-pc-windows-gnu, as cargo's linker and as the C compiler of crates' build
# scripts (ring), instead of a mingw-w64 install.
#
# As a linker: rustc's GNU target passes `-nodefaultlibs` plus GCC-flavoured runtime libraries
# by name. zig brings its own mingw-w64 CRT, libc and unwinder, and has no libgcc, libgcc_eh or
# libpthread.a, so those are dropped and zig's are used. Rust's std needs the unwinder.
set -eu
compiling=no
for arg in "$@"; do
    case "$arg" in
        -c|-E) compiling=yes ;;
    esac
    case "$arg" in
        # cc-rs sees clang behind zig and adds a Rust-triple --target that zig cannot parse.
        --target=*) ;;
        -nodefaultlibs|-lgcc|-lgcc_eh|-l:libpthread.a|-lmsvcrt|-lmingwex|-lmingw32) ;;
        *) set -- "$@" "$arg" ;;
    esac
    shift
done
if [ "$compiling" = yes ]; then
    exec zig cc -target x86_64-windows-gnu "$@"
fi
exec zig cc -target x86_64-windows-gnu "$@" -lunwind
