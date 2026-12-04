#!/bin/sh
# Compiles third-party sources into <obj dir>, in parallel, and prints the objects:
# `vendor.sh <obj dir> <pin> <compiler and flags> <sources...>`, where <pin> names what the sources
# are, such as the dependency's pinned commit. They are never held to the client's own warnings. A
# cold build of Luau and ImGui is slow, so an object is rebuilt only when its source is newer, or
# when the pin or the command changed: a new pin changes headers that no object's time tracks.
set -eu
obj_dir=$1 pin=$2 command=$3
shift 3
mkdir -p "$obj_dir"
stamp=$obj_dir/stamp
built_from=$(printf '%s\n%s' "$pin" "$command")
if [ "$(cat "$stamp" 2> /dev/null || true)" != "$built_from" ]; then
    find "$obj_dir" -name '*.o' -delete
    printf '%s\n' "$built_from" > "$stamp"
fi
# An object is named by its source's path, as two folders of one dependency may share a file name.
object() { printf '%s/%s.o\n' "$obj_dir" "$(printf %s "$1" | tr / _)"; }
# shellcheck disable=SC2016 # the inner shell expands them, once per source
for source in "$@"; do
    obj=$(object "$source")
    [ "$obj" -nt "$source" ] || printf '%s\n%s\n' "$source" "$obj"
done | VENDOR_COMMAND=$command xargs -r -n 2 -P "$(nproc)" sh -c '$VENDOR_COMMAND -c "$1" -o "$2"' vendor
for source in "$@"; do object "$source"; done
