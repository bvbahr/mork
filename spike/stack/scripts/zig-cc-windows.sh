#!/bin/sh
# Cargo's linker for x86_64-pc-windows-gnu: zig cc instead of a mingw-w64 install.
#
# rustc's GNU target passes `-nodefaultlibs` plus the GCC-flavoured runtime libraries by name.
# zig brings its own mingw-w64 CRT, libc and unwinder, and has no libgcc, libgcc_eh or
# libpthread.a, so those are dropped and zig's are used.
set -eu
for arg in "$@"; do
    case "$arg" in
        -nodefaultlibs|-lgcc|-lgcc_eh|-l:libpthread.a|-lmsvcrt|-lmingwex|-lmingw32) ;;
        *) set -- "$@" "$arg" ;;
    esac
    shift
done
exec zig cc -target x86_64-windows-gnu "$@" -lunwind
