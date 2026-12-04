#!/bin/sh
# Fails when a binary needs a newer glibc than the floor the Linux build promises (env.sh): the
# link is against the zig-provided libc headers, but a symbol that slipped in from elsewhere would
# only show up on an older machine. `glibc-floor.sh <binary>...`
set -eu
. "$(dirname "$0")/env.sh"

failed=0
for binary in "$@"; do
    # The versioned symbols the binary imports, as "GLIBC_2.34" and so on.
    newest=$(readelf --dyn-syms -W "$binary" | grep -o 'GLIBC_[0-9][0-9.]*' | sed 's/^GLIBC_//' | sort -uV | tail -n 1)
    [ -n "$newest" ] || continue
    highest=$(printf '%s\n%s\n' "$newest" "$glibc_floor" | sort -V | tail -n 1)
    if [ "$highest" != "$glibc_floor" ]; then
        echo "glibc-floor: $binary needs glibc $newest, above the floor $glibc_floor" >&2
        failed=1
    fi
done
exit "$failed"
