#!/bin/sh
# Proves that a bundle which cannot make a run it offers is refused (bundle-check.sh). A bundle laid
# out from this checkout's scripts, with a stand-in for each file the build gives it and a folder for
# every content set, passes; window-close is left out of it, as the bundle leaves it out, since no
# run the bundle offers closes a window. Then, in one bundle, each kind of need is taken from a
# different run: a binary named by a `*_binary` helper, one named through a function a script calls,
# one named as `$(variant_dir linux)/<file>`, a script, a content set, and a run's script itself;
# the check must fail, naming each run and what it lacks.
set -eu
. "$(dirname "$0")/env.sh"
check=$here/scripts/bundle-check.sh
work=$run_dir/bundle-test
rm -rf "$work"
mkdir -p "$work"

failed=0

# lay_out <folder>: a complete bundle, its stand-ins where env.sh's helpers name them in a bundle.
lay_out() {
    mkdir -p "$1/scripts" "$1/out/linux" "$1/out/cargo/release"
    cp "$here"/scripts/*.sh "$1/scripts/"
    (
        out=$1/out cargo_dir=$1/out/cargo
        for file in "$(client_binary linux)" "$(other_digest_client_binary linux)" "$(variant_dir linux)/client-window" \
            "$(variant_dir linux)/world-test" "$(client_identity linux)" "$(world_identity linux)" \
            "$(server_binary linux)" "$(server_identity linux)"; do
            : > "$file"
        done
    )
    for set in "$here"/content/sets/*.jsonnet; do
        mkdir -p "$1/out/content/$(basename "$set" .jsonnet)"
    done
}

lay_out "$work/complete"
"$check" "$work/complete" > "$work/complete.out" 2>&1 \
    || { echo "bundle-test: a complete bundle was refused:" >&2; cat "$work/complete.out" >&2; failed=1; }

broken=$work/broken
lay_out "$broken"
rm "$broken/out/linux/client-other-digest" "$broken/out/cargo/release/mork-server" "$broken/out/linux/world-test" \
    "$broken/scripts/frames.sh"
rm -r "$broken/out/content/skewed"
sed 's/^\([[:space:]]*\)shot).*/\1shot) ;;/' "$here/scripts/bundle-run.sh" > "$broken/scripts/bundle-run.sh"
if "$check" "$broken" > "$work/broken.out" 2>&1; then
    echo "bundle-test: a bundle that lacks what its runs need was accepted" >&2
    failed=1
fi
for said in \
    "run client-test needs out/linux/client-other-digest," \
    "run bench needs out/cargo/release/mork-server," \
    "run world needs out/linux/world-test," \
    "run frame needs scripts/frames.sh," \
    "run ui-screen needs out/content/skewed," \
    "names no script for run shot"; do
    grep -qF -- "$said" "$work/broken.out" \
        || { echo "bundle-test: the check did not say '$said':" >&2; cat "$work/broken.out" >&2; failed=1; }
done

exit "$failed"
