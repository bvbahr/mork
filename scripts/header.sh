#!/usr/bin/env bash
# Generates the core's C header from the Rust source into the build folder. It is never committed.
# A failed generation leaves no header behind, so a stale one cannot pass for a fresh one.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"

mkdir -p "$include_dir"
header=$include_dir/mork_core.h
rm -f "$header"
if ! (cd "$here" && cbindgen --config capi/cbindgen.toml --crate mork-capi --output "$header" 2> "$header.log"); then
    cat "$header.log" >&2
    echo "header: generation failed" >&2
    exit 1
fi
rm -f "$header.log"
[ -s "$header" ] || { echo "header: generation made nothing" >&2; exit 1; }

# The header shares the C client's namespace, so every name in it carries the project's prefix.
unprefixed=$(grep -E '^#define ' "$header" | grep -vE '^#define MORK_' || true)
if [ -n "$unprefixed" ]; then
    rm -f "$header"
    echo "header: names without the MORK_ prefix would leak into C:" >&2
    echo "$unprefixed" >&2
    exit 1
fi
# A type's name too: a type that crosses the API is named so in Rust, never renamed for C.
types=$(sed -nE 's/^typedef [^{]*[ *]([A-Za-z_][A-Za-z0-9_]*);$/\1/p; s/^\} ([A-Za-z_][A-Za-z0-9_]*);$/\1/p' "$header")
unprefixed=$(printf '%s\n' "$types" | grep -vE '^Mork' || true)
if [ -n "$unprefixed" ]; then
    rm -f "$header"
    echo "header: types without the Mork prefix would leak into C:" >&2
    echo "$unprefixed" >&2
    exit 1
fi

# An error nobody reads becomes a crash somewhere else, so the compiler must make the caller look
# at everything a function returns.
unchecked=$(awk '/^[A-Za-z].*[ *]mork_[a-z_]+\(/ && !/^void / && !/^MORK_NODISCARD/ && previous != "MORK_NODISCARD" { print }
                 { previous = $0 }' "$header")
if [ -n "$unchecked" ]; then
    rm -f "$header"
    echo "header: functions returning a value need #[must_use = \"..\"] to carry MORK_NODISCARD:" >&2
    echo "$unchecked" >&2
    exit 1
fi

# The core never calls back: it is asked and it answers.
callbacks=$(grep -vE '^[[:space:]]*(/\*|\*)' "$header" | grep -E '\([[:space:]]*\*[[:space:]]*[A-Za-z_]*[[:space:]]*\)[[:space:]]*\(' || true)
if [ -n "$callbacks" ]; then
    rm -f "$header"
    echo "header: a function-pointer type would be a callback into C:" >&2
    echo "$callbacks" >&2
    exit 1
fi

# No `bool` crosses the API either way: a value Rust's `bool` forbids is undefined behaviour, so a
# flag is a `uint8_t`, 0 or 1, which the core checks like any other integer.
bools=$(grep -vE '^[[:space:]]*(/\*|\*)' "$header" | grep -E '(^|[^A-Za-z0-9_])bool([^A-Za-z0-9_]|$)' | grep -v 'stdbool' || true)
if [ -n "$bools" ]; then
    rm -f "$header"
    echo "header: a bool would cross the C API; a flag is a uint8_t, 0 or 1:" >&2
    echo "$bools" >&2
    exit 1
fi

# The header's digest names what crosses the C API. It is the checksum of the header as generated,
# taken before its own line goes in, and build.sh stamps the library built beside it with the same
# value (capi/build.rs), so a client whose header carries a different digest gets an error from
# its first call, mork_core_check_digest. 0 is an unstamped library's, which no header may carry.
digest=$(cksum < "$header" | cut -d' ' -f1)
if [ "$digest" = 0 ]; then
    rm -f "$header"
    echo "header: the header's checksum is 0, the digest of an unstamped library" >&2
    exit 1
fi
guard_end=$(grep -c '^#endif.*MORK_CORE_H' "$header" || true)
if [ "$guard_end" != 1 ]; then
    rm -f "$header"
    echo "header: no single end of the MORK_CORE_H include guard to stamp the digest before" >&2
    exit 1
fi
stamped=$header.stamped
awk -v digest="$digest" '/^#endif.*MORK_CORE_H/ {
        print "/* The digest of what crosses the C API: the checksum of this header, which the core built beside"
        print "   it carries too. A client whose header carries a different digest gets MorkResult_DigestMismatch"
        print "   from mork_core_check_digest, which it calls first: until that agrees, every call that takes or"
        print "   fills a struct this header lays out and takes no handle gets MorkResult_DigestMismatch too. */"
        print "#define MORK_API_DIGEST " digest "u"
        print ""
    }
    { print }' "$header" > "$stamped"
mv "$stamped" "$header"
