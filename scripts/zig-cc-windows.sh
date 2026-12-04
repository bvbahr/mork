#!/bin/sh
. "$(dirname "$0")/env.sh"
ZIG_TARGET=$windows_target exec "$(dirname "$0")/zig-cc.sh" "$@"
