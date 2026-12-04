#!/bin/sh
# Cargo's linker for x86_64-pc-windows-gnu: zig cc instead of a mingw-w64 install.
exec zig cc -target x86_64-windows-gnu "$@"
