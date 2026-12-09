#!/usr/bin/env bash
# Compiles third-party sources into the store (env.sh's third_party), in parallel, and prints the
# objects: `vendor.sh <variant> <name> <pin> <compiler and flags> <sources...>`, where <pin> names
# what the sources are, such as the dependency's folder (env.sh's dep_identity) and a header forced
# into them. They
# are never held to the client's own warnings. A cold build of Luau and ImGui is slow, so the
# objects are kept in a folder keyed by all they are made from: the pin, the compiler's version, the
# command, the sources and this script, which lays the folder out. The key spells the checkout's path and the store's by name, since they
# differ between checkouts that share the objects. A folder that exists holds every object.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
variant=$1 name=$2 pin=$3 command=$4
shift 4

# portable <text>: the text with the store's path and the checkout's named, in that order, as the
# store may lie inside the checkout.
portable() {
    printf '%s\n' "$1" | STORE=$third_party HERE=$here awk '
        function name(text, path, as,   named, at) {
            named = ""
            while ((at = index(text, path)) > 0) {
                named = named substr(text, 1, at - 1) as
                text = substr(text, at + length(path))
            }
            return named text
        }
        { print name(name($0, ENVIRON["STORE"], "<store>"), ENVIRON["HERE"], "<checkout>") }'
}
compiler=$(compiler_identity "${command%% *}")
recipe=$(cksum < "$0")
description=$(printf '%s\n' "$pin" "$compiler" "$(portable "$command")" "$(portable "$*")" "$recipe")
dir=$third_party/vendor/$variant/$name-$(printf '%s\n' "$description" | store_key)

# An object is named by its source's path in the store, as two folders of one dependency may share
# a file name.
object() { printf '%s/%s.o\n' "$1" "$(printf %s "${2#"$third_party"/}" | tr / _)"; }

if [ ! -d "$dir" ]; then
    mkdir -p "$(dirname "$dir")"
    made=$(mktemp -d "$dir.XXXXXX")
    trap 'rm -rf -- "$made"' EXIT
    # An interrupted build leaves no half folder in the store: an interrupt exits, which runs the EXIT trap.
    trap 'exit 130' INT
    trap 'exit 143' TERM
    # shellcheck disable=SC2016 # the inner shell expands them, once per source
    for source in "$@"; do printf '%s\n%s\n' "$source" "$(object "$made" "$source")"; done \
        | VENDOR_COMMAND=$command xargs -r -n 2 -P "$(nproc)" sh -c '$VENDOR_COMMAND -c "$1" -o "$2"' vendor
    printf '%s\n' "$description" > "$made/stamp"
    store_put "$made" "$dir"
    trap - EXIT
fi
for source in "$@"; do object "$dir" "$source"; done
