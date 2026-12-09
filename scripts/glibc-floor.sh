#!/usr/bin/env bash
# Fails when a binary needs a newer glibc than the floor the Linux build promises (env.sh): the
# link is against the zig-provided libc headers, but a symbol that slipped in from elsewhere would
# only show up on an older machine. `glibc-floor.sh <binary>...`
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"

failed=0
for binary in "$@"; do
    [ -f "$binary" ] || { echo "glibc-floor: $binary does not exist" >&2; exit 1; }
    # A binary that cannot be read must fail the check, not pass it: so readelf runs on its own,
    # where `set -e` sees its status, and not at the head of a pipeline.
    symbols=$(readelf --dyn-syms -W "$binary") || { echo "glibc-floor: cannot read $binary" >&2; exit 1; }
    # The versioned symbols the binary imports, as "GLIBC_2.34" and so on; a static binary has none.
    newest=$(printf '%s\n' "$symbols" | grep -o 'GLIBC_[0-9][0-9.]*' | sed 's/^GLIBC_//' | sort -uV | tail -n 1 || true)
    [ -n "$newest" ] || continue
    highest=$(printf '%s\n%s\n' "$newest" "$glibc_floor" | sort -V | tail -n 1)
    if [ "$highest" != "$glibc_floor" ]; then
        echo "glibc-floor: $binary needs glibc $newest, above the floor $glibc_floor" >&2
        failed=1
    fi
done
exit "$failed"
