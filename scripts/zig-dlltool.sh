#!/usr/bin/env bash
# The import-library tool rustc uses for windows-gnu `raw-dylib` crates (windows-sys), in place
# of a mingw-w64 install's x86_64-w64-mingw32-dlltool.
set -euo pipefail
shopt -s inherit_errexit
exec zig dlltool "$@"
