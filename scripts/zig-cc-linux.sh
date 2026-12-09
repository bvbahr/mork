#!/usr/bin/env bash
# zig cc for the Linux target, with the glibc floor from env.sh.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
ZIG_TARGET=$linux_target exec "$(dirname "$0")/zig-cc.sh" "$@"
