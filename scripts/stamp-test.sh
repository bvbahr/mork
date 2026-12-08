#!/bin/sh
# Proves that the stamp's enforcement bites: each way a stamp can be wrong must make stamp.sh fail,
# and the line the client prints for its GPU must be one the stamp accepts. Then that the suite's
# judgement of its own run (budget.sh's budget_judge) voids each run that does not count.
set -eu
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/budget.sh"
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

# One real headless stamp, from which every other case is made. Each begin and end samples the
# machine's load for a second, so there are only these two. The stamp is copied between them for
# the cases of a run that draws, which need a begun stamp, not a finished one.
good=$work/good.stamp
begun=$work/begun.stamp
"$stamp" begin "$good" release $$
cp "$good" "$begun"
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
{ without "$good" '^governor '; echo "governor unknown: 1 of 8 cores name none"; } > "$work/unknown-governor.stamp"
fails "a stamp whose CPU governor is unknown" "$stamp" verify "$work/unknown-governor.stamp"
{ without "$good" '^governor '; echo "governor none, the kernel scales no core's clock, not powersave"; } > "$work/no-governor.stamp"
passes "a stamp on a machine that scales no core's clock" "$stamp" verify "$work/no-governor.stamp"
fails "a missing stamp" "$stamp" verify "$work/absent.stamp"

# A run that draws must name its GPU.
printf 'visit-result OK\n' > "$work/no-gpu.log"
fails "a drawing run whose client logged no GPU" "$stamp" end "$begun" $$ draws "$work/no-gpu.log"
printf 'gpu vendor unknown | renderer unknown (adapter not queried) | version unknown\n' > "$work/unknown.log"
fails "a drawing run on an unknown renderer" "$stamp" end "$begun" $$ draws "$work/unknown.log"
printf 'gpu vendor 0x1002 | renderer unknown | version Direct3D 11 feature level 0xb100\n' > "$work/unknown-d3d.log"
fails "a drawing run on an unknown adapter" "$stamp" end "$begun" $$ draws "$work/unknown-d3d.log"
printf '%s\n' "$radeon" > "$work/radeon.log"
{ without "$good" '^gpu '; echo "$radeon"; } > "$work/radeon.stamp"
passes "a stamp that names a GPU" "$stamp" verify "$work/radeon.stamp"

# A run that draws must name how its frames reached a screen.
fails "a drawing run that names no render path" "$stamp" end "$begun" $$ draws "$work/radeon.log"

# The client prints its GPU line in the one format the stamp reads.
lines=$(grep -c '^ *printf("gpu vendor ' "$here/client/src/gpu.c")
prints=$(grep -c '^ *printf(' "$here/client/src/gpu.c")
[ "$lines" -eq "$prints" ] || { echo "stamp-test: client/src/gpu.c prints something besides its 'gpu vendor' line" >&2; failed=1; }

# A stamp ended by another script than the one that began it describes another run.
fails "a stamp ended by another script" "$stamp" end "$begun" 1 draws "$work/radeon.log" "window on X display :0"

# A run whose governor changed held it to two clocks. The begun stamp says it began on another one
# than the machine's.
{ without "$begun" '^governor '; echo "governor unlike any machine's"; } > "$work/governor-changed.stamp"
fails "a run whose CPU governor changed" "$stamp" end "$work/governor-changed.stamp" $$ draws "$work/radeon.log" \
    "window on X display :0"

# The identity: clean reads clean, and any change in content changes it, an untracked file too,
# while undoing the change brings it back. It runs as a copy of the script in a throwaway repository.
repo=$work/repo
mkdir -p "$repo/scripts"
git -C "$repo" init -q
cp "$stamp" "$repo/scripts/stamp.sh"
echo one > "$repo/file"
git -C "$repo" add -A
git -C "$repo" -c user.name=test -c user.email=test@test commit -q -m first
changes() { "$repo/scripts/stamp.sh" identity | awk '$1 == "changes" { print $2 }'; }
[ "$(changes)" = clean ] || { echo "stamp-test: a clean checkout does not read clean" >&2; failed=1; }
echo two > "$repo/file"
edited=$(changes)
[ "$edited" != clean ] || { echo "stamp-test: an edit left the checkout clean" >&2; failed=1; }
echo three > "$repo/file"
[ "$(changes)" != "$edited" ] || { echo "stamp-test: two different edits have one hash" >&2; failed=1; }
echo one > "$repo/file"
[ "$(changes)" = clean ] || { echo "stamp-test: undoing an edit does not read clean" >&2; failed=1; }
echo new > "$repo/untracked"
[ "$(changes)" != clean ] || { echo "stamp-test: an untracked file left the checkout clean" >&2; failed=1; }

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

# The suite's judgement of its own run: it counts only with a stamp that holds, names the governor
# and shows other processes within their share, and with the lock held exclusively; otherwise it is
# void, whatever its time. The machine's own share and governor vary, so the stamps judged are the
# good one with those parts set.
judged_stamp() {
    without "$good" '^governor \|^others '
    echo "governor $1"
    echo "others 7.0 cpu-seconds over 50.0 s on 8 threads, $2 % of the machine's CPU, the run itself 300.0"
}
judged_stamp powersave 1.7 > "$work/counts.stamp"
judged_stamp powersave 7.1 > "$work/busy.stamp"
judged_stamp "none, the kernel scales no core's clock" 1.7 > "$work/no-governor-judged.stamp"
lock=$work/measure.lock
: > "$lock"
# judged <status> <what> <seconds spent> <stamp> <exclusive|shared|none> [lock named]: budget_judge,
# run with the lock taken as said by its parent, must exit with the status, and say void on a line
# of its own exactly when the status is budget_void's.
judged() {
    want=$1 what=$2 spent=$3 file=$4 taken=$5 named=${6-$lock}
    case $taken in
        exclusive) set -- flock -x "$lock" ;;
        shared) set -- flock -s "$lock" ;;
        *) set -- ;;
    esac
    status=0
    # The judge runs in a shell of its own, under the flock(1) that holds the lock, as the suite does.
    # shellcheck disable=SC2016 # that shell expands the arguments
    "$@" sh -c 'here=$1; . "$here/scripts/budget.sh"; budget_spent=$2; budget_judge "the run" 120 "$3" 7 "$4"' \
        judged "$here" "$spent" "$file" "$named" > "$work/out" 2>&1 || status=$?
    [ "$status" -eq "$want" ] || { echo "stamp-test: $what exited $status, not $want:" >&2; cat "$work/out" >&2; failed=1; }
    voids=$(grep -c '^the run is void, neither pass nor fail: ' "$work/out" || true)
    [ "$voids" -eq "$([ "$want" -eq "$budget_void" ] && echo 1 || echo 0)" ] \
        || { echo "stamp-test: $what said void $voids times:" >&2; cat "$work/out" >&2; failed=1; }
}
judged 0 "a run that counts, within its time" 100 "$work/counts.stamp" exclusive
judged 1 "a run that counts, over its time" 130 "$work/counts.stamp" exclusive
judged "$budget_void" "a run beside busy other processes" 100 "$work/busy.stamp" exclusive
judged "$budget_void" "a run beside busy other processes, over its time" 130 "$work/busy.stamp" exclusive
judged "$budget_void" "a run whose stamp names no governor" 100 "$work/no-governor-judged.stamp" exclusive
judged "$budget_void" "a run whose stamp does not hold" 100 "$work/unknown-governor.stamp" exclusive
judged "$budget_void" "a run that held the lock shared" 100 "$work/counts.stamp" shared
judged "$budget_void" "a run that did not hold the lock" 100 "$work/counts.stamp" none
judged "$budget_void" "a run on a host that names no lock" 100 "$work/counts.stamp" exclusive ""

exit "$failed"
