#!/bin/sh
# Compiles third-party sources into <obj dir>, in parallel, and prints the objects:
# `vendor.sh <obj dir> <compiler and flags> <sources...>`. They are never held to the client's own
# warnings. A pinned dependency changes only with its pin, so an object is rebuilt only when its
# source is newer or the command that builds it changed; a cold build of Luau and ImGui is slow.
set -eu
obj_dir=$1 command=$2
shift 2
mkdir -p "$obj_dir"
stamp=$obj_dir/command
if [ "$(cat "$stamp" 2> /dev/null || true)" != "$command" ]; then
    find "$obj_dir" -name '*.o' -delete
    printf '%s\n' "$command" > "$stamp"
fi
# An object is named by its source's path, as two folders of one dependency may share a file name.
object() { printf '%s/%s.o\n' "$obj_dir" "$(printf %s "$1" | tr / _)"; }
# shellcheck disable=SC2016 # the inner shell expands them, once per source
for source in "$@"; do
    obj=$(object "$source")
    [ "$obj" -nt "$source" ] || printf '%s\n%s\n' "$source" "$obj"
done | VENDOR_COMMAND=$command xargs -r -n 2 -P "$(nproc)" sh -c '$VENDOR_COMMAND -c "$1" -o "$2"' vendor
for source in "$@"; do object "$source"; done
