#!/bin/sh
# zig cc for the Linux target, with the glibc floor from env.sh.
. "$(dirname "$0")/env.sh"
ZIG_TARGET=$linux_target exec "$(dirname "$0")/zig-cc.sh" "$@"
