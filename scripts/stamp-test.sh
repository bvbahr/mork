#!/bin/sh
# Proves that the stamp's enforcement bites: each way a stamp can be wrong must make stamp.sh fail,
# and the line the client prints for its GPU must be one the stamp accepts.
set -eu
. "$(dirname "$0")/env.sh"
stamp=$here/scripts/stamp.sh
work=$run_dir/stamp-test
rm -rf "$work"
mkdir -p "$work"

failed=0
# fails <what> <command...>: the command must exit non-zero.
fails() {
    what=$1
    shift
    if "$@" > /dev/null 2>&1; then
        echo "stamp-test: $what was accepted" >&2
        failed=1
    fi
}
# passes <what> <command...>: the command must succeed.
passes() {
    what=$1
    shift
    "$@" > "$work/out" 2>&1 || { echo "stamp-test: $what was refused:" >&2; cat "$work/out" >&2; failed=1; }
}
# without <file> <pattern>: the file's lines that do not match the pattern.
without() { grep -v -e "$2" "$1" || true; }

radeon='gpu vendor AMD | renderer VERDE (radeonsi, , ACO, DRM 2.50, 6.12.111+deb13-amd64) | version 4.5 (Core Profile) Mesa 25.0.7-2+deb13u1'

# One real headless stamp, from which the broken ones are made.
good=$work/good.stamp
"$stamp" begin "$good" release $$
"$stamp" end "$good" $$ headless
passes "a complete headless stamp" "$stamp" verify "$good"

# An incomplete stamp: every part, taken out in turn, must be missed.
parts=$(cut -d' ' -f1 "$good" | sort -u)
for part in $parts; do
    without "$good" "^$part " > "$work/broken.stamp"
    fails "a stamp without '$part'" "$stamp" verify "$work/broken.stamp"
done
{ without "$good" '^cpu-model '; echo "cpu-model "; } > "$work/empty-cpu.stamp"
fails "an empty CPU model" "$stamp" verify "$work/empty-cpu.stamp"
{ without "$good" '^gpu '; echo "gpu vendor unknown | renderer unknown | version unknown"; } > "$work/unknown-gpu.stamp"
fails "a stamp whose GPU is unknown" "$stamp" verify "$work/unknown-gpu.stamp"
fails "a missing stamp" "$stamp" verify "$work/absent.stamp"

# A run that draws must name its GPU.
begun=$work/draws.stamp
"$stamp" begin "$begun" release $$
printf 'visit-result OK\n' > "$work/no-gpu.log"
fails "a drawing run whose client logged no GPU" "$stamp" end "$begun" $$ draws "$work/no-gpu.log"
printf 'gpu vendor unknown | renderer unknown (adapter not queried) | version unknown\n' > "$work/unknown.log"
fails "a drawing run on an unknown renderer" "$stamp" end "$begun" $$ draws "$work/unknown.log"
printf 'gpu vendor 0x1002 | renderer unknown | version Direct3D 11 feature level 0xb100\n' > "$work/unknown-d3d.log"
fails "a drawing run on an unknown adapter" "$stamp" end "$begun" $$ draws "$work/unknown-d3d.log"
printf '%s\n' "$radeon" > "$work/radeon.log"
passes "a drawing run on a named GPU" "$stamp" end "$begun" $$ draws "$work/radeon.log"

# The client prints its GPU line in the one format the stamp reads.
lines=$(grep -c '^ *printf("gpu vendor ' "$here/client/src/gpu.c")
prints=$(grep -c '^ *printf(' "$here/client/src/gpu.c")
[ "$lines" -eq "$prints" ] || { echo "stamp-test: client/src/gpu.c prints something besides its 'gpu vendor' line" >&2; failed=1; }

# A stamp ended by another script than the one that began it describes another run.
fails "a stamp ended by another script" "$stamp" end "$begun" 1 draws "$work/radeon.log"

# A client and a server built from different code, or by a build that did not finish, name nothing.
"$stamp" identity > "$work/identity-a"
{ cat "$work/identity-a"; echo "name other"; } > "$work/identity-b"
passes "one build's identity" "$stamp" built "$work/identity-a" "$work/identity-a"
fails "two different builds" "$stamp" built "$work/identity-a" "$work/identity-b"
fails "a build that left no identity" "$stamp" built "$work/identity-a" "$work/absent"

# A folder of results needs a stamp, and every stamp in it must hold.
mkdir "$work/empty"
fails "an empty folder" "$stamp" verify-folder "$work/empty"
mkdir "$work/folder"
cp "$good" "$work/folder/run.stamp"
passes "a folder of good stamps" "$stamp" verify-folder "$work/folder"
cp "$work/broken.stamp" "$work/folder/broken.stamp"
fails "a folder with a broken stamp" "$stamp" verify-folder "$work/folder"

exit "$failed"
