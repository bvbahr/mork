#!/bin/sh
# The import-library tool rustc uses for windows-gnu `raw-dylib` crates (windows-sys), in place
# of a mingw-w64 install's x86_64-w64-mingw32-dlltool.
exec zig dlltool "$@"
