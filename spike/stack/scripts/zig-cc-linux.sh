#!/bin/sh
. "$(dirname "$0")/env.sh"
ZIG_TARGET=$linux_target exec "$(dirname "$0")/zig-cc.sh" "$@"
