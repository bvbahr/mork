#!/bin/sh
ZIG_TARGET=x86_64-windows-gnu exec "$(dirname "$0")/zig-cc.sh" "$@"
