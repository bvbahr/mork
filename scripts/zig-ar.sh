#!/usr/bin/env bash
# The archiver crates' build scripts use when cross-building with zig cc.
set -euo pipefail
shopt -s inherit_errexit
exec zig ar "$@"
