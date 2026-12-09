#!/usr/bin/env bash
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
ZIG_TARGET=$windows_target exec "$(dirname "$0")/zig-cc.sh" "$@"
