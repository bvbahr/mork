#!/bin/sh
# The archiver crates' build scripts use when cross-building with zig cc.
exec zig ar "$@"
