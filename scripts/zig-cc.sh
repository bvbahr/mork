#!/usr/bin/env bash
# zig cc as cargo's linker and as the C compiler of crates' build scripts (ring), for the
# target in $ZIG_TARGET; the zig-cc-<os>.sh wrappers set it. No gcc or mingw-w64 install needed.
#
# As a linker: rustc passes `-nodefaultlibs` (windows-gnu) and GCC-flavoured runtime libraries
# by name. zig brings its own libc and unwinder and has no libgcc, libgcc_s, libgcc_eh or
# libpthread.a, so those are dropped and zig's are used. Rust's std needs the unwinder.
# Linker settings zig ignores with a warning are dropped too: rustc's -Wl,-O1 (deprecated, zig says)
# and, for windows-gnu, -Wl,--disable-auto-image-base (unimplemented).
set -euo pipefail
shopt -s inherit_errexit
compiling=no
for arg in "$@"; do
    case "$arg" in
        -c|-E) compiling=yes ;;
    esac
    case "$arg" in
        # cc-rs sees clang behind zig and adds a Rust-triple --target that zig cannot parse.
        --target=*) ;;
        -nodefaultlibs|-lgcc|-lgcc_s|-lgcc_eh|-l:libpthread.a|-lmsvcrt|-lmingwex|-lmingw32|-Wl,-O1|-Wl,--disable-auto-image-base) ;;
        *) set -- "$@" "$arg" ;;
    esac
    shift
done
if [ "$compiling" = yes ]; then
    exec zig cc -target "$ZIG_TARGET" "$@"
fi
exec zig cc -target "$ZIG_TARGET" "$@" -lunwind
