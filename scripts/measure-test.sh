#!/usr/bin/env bash
# Proves the scripts' side of the measurement law, whose rules the harness's own tests prove
# (tools/harness): that a bundle waits for a build that ran after its caller's and refuses it if it
# is of other code, and refuses a checkout that moved since its build; that a frame run is judged
# void before anything fails it (frames_judge), while evidence, which measures nothing
# (budget_run_measures), is neither waited for nor judged void, nor is a software-drawn run, which a
# run that draws with no display must ask for by name (display_needed), refused otherwise, bundled
# or not, before it waits or starts anything (budget_run_display), and deployed, with no logs to fetch;
# while one drawn by a software renderer on a named display is refused before its verdict (the
# harness's gate), and every stamped drawn run (frames, ui-screen, the shot) hands the gate its
# render path, though the harness's drawn list, which the display refusal asks, is not itself
# checked against the scripts that draw; and a stamped run whose server, seat or window does not
# start reaches the verdict with its stamp ended; that a world run's log puts each line its scenarios
# print at the start of its own line (libtest_lines); and that the measurement lock the harness
# takes on the script's descriptor stays the script's (budget_wait_quiet), that a run that measures
# does not wait again once it holds the lock (budget_run_wait), while one that measures nothing
# takes it without the wait (budget_lock_exclusive); that deploy and bundle-archive bundle the build
# they made, by the identity it handed
# them; and that deploy holds a run's logs to its stamp by the answer the run wrote into them
# (budget_run_tell, `harness logs-hold`), a software shot's not, and fails when they do not come
# back whole, keeping what arrived (deploy.sh, run against a stand-in target), that the suite's run
# on the measuring host passes its status back, waits for another's and starts in no checkout with
# changes of its own (suite-measure.sh, against the same target), and that a harness
# run through cargo, as a deploy from a checkout runs it, builds nothing outside the build; and that
# a trial is the measurement its rung runs are, each rung run in a folder of its own (MORK_RUN_DIR),
# and that a trial run from a bundle leaves its results archive however it ended, keys left out
# (trial.sh); and that the size trend records each archive once, by its commit (sizes.sh).
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
# frames.sh sources budget.sh, and gives the lines a frame run reports.
. "$(dirname "$0")/frames.sh"
# Each run works in a folder of its own under the run folder, removed however the run ends: two suites
# of one checkout at once would otherwise clear and fill each other's. Everything the glue writes goes
# under it (its stand-ins' MORK_OUT, MORK_RUN_DIR, locks and deploy target among it); what else it
# touches is cargo's tree, which cargo locks itself.
mkdir -p "$run_dir"
work=$(mktemp -d "$run_dir/measure-test.XXXXXX")
# env.sh's, as the script's EXIT trap is, so a helper that stops a process at exit keeps the removal.
remove_on_exit "$work"
trap 'exit 130' INT
trap 'exit 143' TERM

# The harness's status for a void run.
void=3
failed=0

# without <file> <pattern>: the file's lines that do not match the pattern.
without() { grep -v -e "$2" "$1" || true; }

radeon='gpu vendor AMD | renderer VERDE (radeonsi, , ACO, DRM 2.50, 6.12.111+deb13-amd64) | version 4.5 (Core Profile) Mesa 25.0.7-2+deb13u1'

# judged_stamp <governor> <others' CPU-seconds>: a complete stamp of a run of 50 s on 8 threads, so
# that other processes' share in percent is their CPU-seconds over 4.
judged_stamp() {
    printf '%s\n' "commit 0123456789abcdef" "changes clean" "name 0123456789" "checkout current" "profile release" \
        "host test" "cpu-model a CPU" "threads 8" "governor $1" "power profile none, on AC" "load-before 0.1 0.2 0.3" \
        "busiest-before 1.0% a" "ticks-before 0 0 0 1 0 1000.0" "load-after 0.1 0.2 0.3" "busiest-after 1.0% a" \
        "ticks-after $(awk -v others="$2" -v hz="$(getconf CLK_TCK)" 'BEGIN { print others * hz }') 0 0 1 0 1050.0" \
        "others $2 cpu-seconds over 50.0 s on 8 threads" "gpu none: the headless client opens no graphics context" \
        "render-path none: headless"
}
judged_stamp powersave 6.8 > "$work/counts.stamp"
judged_stamp powersave 28.16 > "$work/busy.stamp"
# The same, drawn by llvmpipe as the client's gpu line names it.
llvmpipe='gpu vendor Mesa | renderer llvmpipe (LLVM 19.1.7, 256 bits) | version 4.5 (Core Profile) Mesa 25.0.7-2+deb13u1'
{ without "$work/counts.stamp" '^gpu '; echo "$llvmpipe"; } > "$work/llvmpipe.stamp"
{ without "$work/busy.stamp" '^gpu '; echo "$llvmpipe"; } > "$work/llvmpipe-busy.stamp"

# machine <name> <governor>: a made-up machine of two cores on that governor, for MORK_STAMP_SYS.
machine() {
    for core in cpu0 cpu1; do
        mkdir -p "$work/$1/devices/system/cpu/$core/cpufreq"
        echo "$2" > "$work/$1/devices/system/cpu/$core/cpufreq/scaling_governor"
    done
}
machine cpus-powersave powersave
machine cpus-performance performance
lock=$work/measure.lock
: > "$lock"
# The waits sample the machine's load for a twentieth of a second, not ten.
export MORK_QUIET_SAMPLE=0.05

# bundle.sh holds the build it finds to the identity the caller's build handed over, here one that
# names code the checkout is not, `moved`, and refuses before it takes anything. A later build of the
# checkout runs between the caller's build and its bundle, holding build_lock, which the test takes
# in its place and lets go once it has written that build's identity files: bundle.sh waits for it,
# then takes a build of the caller's code as the caller's, so that the checkout that moved since is
# what is refused, and refuses a build of other code as that. Its output folder is the test's own,
# so no build's files are read; cargo, which builds the harness bundle.sh calls, keeps to the
# checkout's own folder, which it reads from CARGO_BUILD_TARGET_DIR as well, where env.sh reads
# CARGO_TARGET_DIR alone.
harness stamp identity > "$work/identity"
{ without "$work/identity" '^name '; echo "name moved"; } > "$work/moved.identity"
{ without "$work/identity" '^name '; echo "name other"; } > "$work/other.identity"
mkdir -p "$work/bundle-out/linux" "$work/bundle-out/cargo/release"
# waitfor <line>: keep the child's output up to and including that line. Read its pipe so an
# early exit ends the wait at EOF, without a poll or a dependency on the host's waitfor tool.
waitfor() {
    local line
    while IFS= read -r line; do
        printf '%s\n' "$line"
        [ "$line" != "$1" ] || return 0
    done
    return 1
}
# bundled <what> <the identity the later build records> <the refusal wanted>
bundled() {
    local output bundling status=0
    output=$(mktemp "$work/bundle.XXXXXX")
    exec 7>> "$work/bundle-out/build.lock"
    flock -x 7
    # Guard the whole child against a hang, including a silent wait on the lock we hold.
    exec 6< <(exec timeout 120 env -u CARGO_TARGET_DIR MORK_OUT="$work/bundle-out" CARGO_BUILD_TARGET_DIR="$cargo_dir" \
        "$here/scripts/bundle.sh" "$(cat "$work/moved.identity")" 2>&1 7>&-)
    bundling=$!
    stop_on_exit "$bundling"
    if ! waitfor 'bundle: waiting for another build of this checkout to finish' <&6 > "$output"; then
        wait "$bundling" || status=$?
        echo "measure-test: bundle.sh exited $status before reporting its wait for $1:" >&2
        cat "$output" >&2
        exit 1
    fi
    for made in linux/identity linux/world-test.identity cargo/release/identity; do
        cp "$2" "$work/bundle-out/$made"
    done
    exec 7>&-
    cat <&6 >> "$output"
    exec 6<&-
    wait "$bundling" || status=$?
    if [ "$status" -ne 1 ] || ! grep -q -- "$3" "$output" \
        || [ -n "$(find "$work/bundle-out" -maxdepth 1 -name 'bundle.*')" ]; then
        echo "measure-test: bundle.sh exited $status without the expected refusal for $1 or left a bundle:" >&2
        cat "$output" >&2
        failed=1
    fi
}
bundled "a build of the caller's code that ran after its build" "$work/moved.identity" \
    'no longer moved, the code the build recorded'
bundled "a build of other code that ran after the caller's" "$work/other.identity" \
    '^bundle: the build is other, not moved, the build this bundle is of'

# A frame run that measures is judged void before anything fails it (frames_judge): a power line
# that changed during it, or a window that closed short, voids it even when its client failed or its
# frames fail a gate, while one that holds fails by that gate. Each case is a window run whose GPU
# left half its frames untimed. How a stamp ends is the harness's to prove, and each end samples the
# machine's load, so here the stamps have ended already, and the end before the judgement does
# nothing.
{ without "$work/counts.stamp" '^power '; echo "power unknown: it changed during the run, from 'profile balanced, on AC' to 'profile performance, on battery'"; } \
    > "$work/frames-power-changed.stamp"
# frames_log <window line> [<untimed>]: a window run's client log, every line it reports there and its
# memory at exit, the GPU leaving <untimed> of its 100 frames untimed, 50 unless given.
frames_log() {
    printf '%s\n' "$radeon" "$1"
    printf '%s\n' "$frames_reported" | without - '^timing gpu \[\|^untimed gpu frames:'
    echo "timing gpu [gpu timer]: p50 1..2 us, 10 counted"
    echo "untimed gpu frames: ${2:-50} of 100"
    echo "memory at exit: resident 123 bytes; gpu memory unknown"
}
frames_log "window: 1200 frames over 20000 ms, 60 fps" > "$work/frames-whole.log"
frames_log "window: 900 frames over 60000 ms, 15 fps; short of 300 frames" > "$work/frames-short.log"
: > "$work/frame-server.log"
: > "$work/doll-grounded-server.log"
# frames_judged <exit wanted> <what> <ended stamp> <client log> <client status> <line wanted> [<run> [<display>]]:
# the run is frame, a measurement, unless named, on X display :0 unless one is given, empty for none;
# others' limit is 7 %, which counts.stamp keeps to and busy.stamp passes.
frames_judged() {
    want=$1 what=$2 log=$4 ran=$5 said=$6 frames_judged_run=${7:-frame} frames_judged_display=${8-:0}
    cp "$3" "$work/frames.stamp"
    status=0
    # It exits with its verdict, so it runs in a shell of its own, unmeasured, whose $0 is in scripts/
    # for env.sh to find the checkout by.
    # shellcheck disable=SC2016 # that shell expands the arguments
    frames_eyes=${frames_judged_eyes:-0} MORK_DISPLAY=$frames_judged_display TEST_OTHERS_PERCENT=7 MORK_MEASURE_LOCK='' \
        bash -euc \
        '. "$1/scripts/env.sh"; . "$here/scripts/frames.sh"
        eval "harness_real() $(declare -f harness | tail -n +2)"
        harness() { [ "$1" = stamp-end ] || harness_real "$@"; }
        run_dir=$2 frames_client_log=$3 frames_ticks=window frames_sync=unsynced render_path="window on X display :0"
        frames_judge "$6" "$4" "$5"' \
        "$here/scripts/frames-judged" "$here" "$work" "$log" "$work/frames.stamp" "$ran" "$frames_judged_run" \
        > "$work/out" 2>&1 || status=$?
    [ "$status" -eq "$want" ] || { echo "measure-test: $what exited $status, not $want:" >&2; cat "$work/out" >&2; failed=1; }
    grep -q "^$said" "$work/out" || { echo "measure-test: $what did not say '$said':" >&2; cat "$work/out" >&2; failed=1; }
    ! grep -q " is void, " "$work/out" || [ "$want" -eq "$void" ] \
        || { echo "measure-test: $what said it was void:" >&2; cat "$work/out" >&2; failed=1; }
}
frames_judged 1 "a frame run that holds, whose frames fail a gate" "$work/counts.stamp" "$work/frames-whole.log" 0 \
    "the GPU left 50 of 100 frames untimed"
frames_judged "$void" "a frame run whose power changed, whose frames fail a gate" \
    "$work/frames-power-changed.stamp" "$work/frames-whole.log" 0 \
    "frame is void, neither pass nor fail: its stamp does not hold; run it again"
frames_judged "$void" "a frame run whose window closed short, whose frames fail a gate" "$work/counts.stamp" \
    "$work/frames-short.log" 0 \
    "frame is void, neither pass nor fail: its measured window closed short of 300 frames; run it again"
frames_judged "$void" "a frame run whose power changed, whose client failed" \
    "$work/frames-power-changed.stamp" "$work/frames-whole.log" 124 \
    "frame is void, neither pass nor fail: its stamp does not hold; run it again"
frames_judged "$void" "a frame run whose window closed short, whose client failed" "$work/counts.stamp" \
    "$work/frames-short.log" 124 \
    "frame is void, neither pass nor fail: its measured window closed short of 300 frames; run it again"
frames_judged 124 "a frame run that holds, whose client failed" "$work/counts.stamp" "$work/frames-whole.log" 124 \
    "other processes used "
# A frame run on a named display whose GL is llvmpipe is refused before its verdict and its client's
# failure (the harness's gate): on a loaded host, its client failed, it is neither void nor failed as
# its client did.
frames_judged 2 "a frame run drawn by llvmpipe on a named display, loaded, whose client failed" \
    "$work/llvmpipe-busy.stamp" "$work/frames-whole.log" 124 "frame drew with a software renderer on X display :0"
# On a host past the load limit, a measurement is void, while evidence (doll-grounded), which measures
# nothing, is not judged: it fails as its frames or its client did, and is never void.
frames_judged "$void" "a measured frame run on a loaded host, whose frames fail a gate" "$work/busy.stamp" \
    "$work/frames-whole.log" 0 \
    "frame is void, neither pass nor fail: other processes used more than 7 % of the machine's CPU; run it again"
frames_judged 1 "an evidence frame run on a loaded host, whose frames fail a gate" "$work/busy.stamp" \
    "$work/frames-whole.log" 0 "the GPU left 50 of 100 frames untimed" doll-grounded
frames_judged 124 "an evidence frame run on a loaded host, whose client failed" "$work/busy.stamp" \
    "$work/frames-whole.log" 124 "window: 1200 frames" doll-grounded
frames_judged 1 "an evidence frame run whose window closed short, whose frames fail a gate" "$work/counts.stamp" \
    "$work/frames-short.log" 0 "doll-grounded is not judged, as it measures nothing: its measured window closed short" \
    doll-grounded

# A frame run fails, as its last gate, unless it shot a viewpoint and shot each with its session held
# (frames_held). Each case is an evidence run off any display whose GPU timed all but 2 of its frames,
# so that every gate before passes; the run whose shots were held is the control: the same log passes.
frames_log "window: 1200 frames over 20000 ms, 60 fps" 2 > "$work/frames-unshot.log"
{ cat "$work/frames-unshot.log"; echo "shot: viewpoint near, 10 runs of 64 quads drawn, session held"; } \
    > "$work/frames-held.log"
{ cat "$work/frames-held.log"; echo "shot: viewpoint far, 10 runs of 64 quads drawn, session ended"; } \
    > "$work/frames-ended.log"
frames_judged 0 "a frame run whose every viewpoint was shot with its session held" "$work/counts.stamp" \
    "$work/frames-held.log" 0 "window: 1200 frames" doll-grounded ""
# Nor does one pass whose client did not say its memory at exit as the harness reads it.
without "$work/frames-held.log" '^memory at exit: ' > "$work/frames-silent.log"
{ cat "$work/frames-silent.log"; echo "memory at exit: resident unknown; gpu memory 5 bytes"; } > "$work/frames-unread.log"
frames_judged 1 "a frame run whose client did not say its memory at exit" "$work/counts.stamp" \
    "$work/frames-silent.log" 0 "the client did not report its memory at exit" doll-grounded ""
frames_judged 1 "a frame run whose client could not read its resident" "$work/counts.stamp" \
    "$work/frames-unread.log" 0 "the client did not report its memory at exit" doll-grounded ""
frames_judged 1 "a frame run that shot no viewpoint" "$work/counts.stamp" \
    "$work/frames-unshot.log" 0 "the client shot no viewpoint" doll-grounded ""
frames_judged 1 "a frame run that shot a viewpoint after its session ended" "$work/counts.stamp" \
    "$work/frames-ended.log" 0 "a viewpoint was shot after the session ended" doll-grounded ""
# A run from the eyes (frames_eyes=1) shoots no viewpoint, and passes on its one shot from the eyes, taken while
# its session held; it fails when that shot is missing, or was taken once its session ended.
eyes_shot="shot: eyes, 6539 runs of 16 quads drawn, 1 builds asked, the last 210 ms before"
{ cat "$work/frames-unshot.log"; echo "$eyes_shot, session held"; } > "$work/frames-eyes-held.log"
{ cat "$work/frames-unshot.log"; echo "$eyes_shot, session ended"; } > "$work/frames-eyes-ended.log"
frames_judged_eyes=1 frames_judged 0 "a run from the eyes shot while its session held" "$work/counts.stamp" \
    "$work/frames-eyes-held.log" 0 "window: 1200 frames" doll-grounded ""
frames_judged_eyes=1 frames_judged 1 "a run from the eyes that shot nothing" "$work/counts.stamp" \
    "$work/frames-unshot.log" 0 "the client did not shoot from its eyes while its session held" doll-grounded ""
frames_judged_eyes=1 frames_judged 1 "a run from the eyes shot after its session ended" "$work/counts.stamp" \
    "$work/frames-eyes-ended.log" 0 "the client did not shoot from its eyes while its session held" doll-grounded ""
# Evidence drawn by llvmpipe is refused on a named display as a measurement is, and is not off one,
# where a software renderer is what was asked for.
frames_judged 2 "an evidence frame run drawn by llvmpipe on a named display" "$work/llvmpipe.stamp" \
    "$work/frames-held.log" 0 "doll-grounded drew with a software renderer on X display :0" doll-grounded
frames_judged 0 "an evidence frame run drawn by llvmpipe off any display" "$work/llvmpipe.stamp" \
    "$work/frames-held.log" 0 "window: 1200 frames" doll-grounded ""

# An unsynced run's frames on a 60 Hz screen (frames_unsynced_gates), each case its median interval and
# the slower of its GPU's and main thread's work, in microseconds: light work whose frames come a
# presenting cost behind it passes, as the view trial's 32 m rung on the reference machine's integrated
# GPU (887 against 575) and on its Radeon (3,551 against 2,495) did, while a frame limiter at 120 fps
# over the same light work, which beats the refresh, is still caught, and so is the first interval past
# the work's share and the presenting allowance (D-5Z5Q2DZOX7OJWKY5).
# paced <exit wanted> <what> <interval> <work> <line wanted>
paced() {
    status=0
    (frames_client_log=/dev/null; frames_unsynced_gates "$3" "$4" 60) > "$work/out" 2>&1 || status=$?
    [ "$status" -eq "$1" ] || { echo "measure-test: $2 exited $status, not $1:" >&2; cat "$work/out" >&2; failed=1; }
    grep -qF -- "$5" "$work/out" || { echo "measure-test: $2 did not say '$5':" >&2; cat "$work/out" >&2; failed=1; }
}
slower="slower than $frames_interval_tenths_limit tenths of the 575 us of work in them"
paced 0 "light work a presenting cost behind, on an integrated GPU" 887 575 "unsynced: frames beat the 60 Hz refresh"
paced 0 "light work a presenting cost behind, on a Radeon" 3551 2495 "unsynced: frames beat the 60 Hz refresh"
paced 1 "a 120 fps frame limiter over light work on a 60 Hz screen" 8333 575 "frames came every 8333 us at their median, $slower"
past=$((575 * frames_interval_tenths_limit / 10 + frames_present_allowance_us + 1))
paced 1 "frames just past the work's share and the presenting allowance" "$past" 575 "frames came every $past us at their median, $slower"
paced 0 "frames at the work's share and the presenting allowance" "$((past - 1))" 575 "unsynced: frames beat the 60 Hz refresh"

# A world run's log (libtest_lines): libtest's announcement of a test is ended where the scenario's
# first line follows it on the same line, as the players trial's first rung on the reference machine
# printed it (its figures cut short here; tools/harness/src/trial/logs.rs reads the whole line from the
# log this makes), and where a test's result follows it, so that the result stands alone; libtest's
# other lines are left as they are.
players_said='players: 1 seated, 1 of 1 at their places when the window opened; steady 79 kbit/s to the busiest'
printf '%s\n' "" "running 2 tests" "test players_limit ... $players_said" "trial: holds" "ok" \
    "test quiet ... ok" "" "test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 25 filtered out" \
    | libtest_lines > "$work/world.log"
printf '%s\n' "" "running 2 tests" "test players_limit ..." "$players_said" "trial: holds" "ok" \
    "test quiet ..." "ok" "" "test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 25 filtered out" \
    > "$work/world-wanted.log"
cmp -s "$work/world.log" "$work/world-wanted.log" \
    || { echo "measure-test: libtest_lines did not end libtest's announcements:" >&2; diff "$work/world-wanted.log" "$work/world.log" >&2 || true; failed=1; }

# Each drawn run hands the gate its render path, by which the gate checks what drew: the frame runs,
# ui-screen and the shot.
for script in frames.sh ui-screen.sh play.sh; do
    grep -Eq '^ *budget_run_verdict .* "\$\{?render_path' "$here/scripts/$script" \
        || { echo "measure-test: $script does not hand budget_run_verdict its render path" >&2; failed=1; }
done

# Whether a run measures (budget_run_measures): a measurement does, unless it draws and is drawn in
# software; evidence does not; a measurement that draws nothing measures even with software asked
# for, and a name the harness's run table does not know ends the run (exit 2).
# measures <yes|no|unknown> <run> <MORK_DISPLAY> <MORK_SOFTWARE_RENDER>
measures() {
    case $1 in
        yes) want=0 ;;
        no) want=1 ;;
        unknown) want=2 ;;
    esac
    status=0
    # shellcheck disable=SC2016 # that shell expands the arguments
    MORK_DISPLAY=$3 MORK_SOFTWARE_RENDER=$4 bash -euc '. "$1/scripts/env.sh"; . "$here/scripts/budget.sh"; budget_run_measures "$2"' \
        "$here/scripts/measures" "$here" "$2" > "$work/out" 2>&1 || status=$?
    [ "$status" -eq "$want" ] \
        || { echo "measure-test: $2 (display '$3', software '$4') measures: exit $status, not $want ($1)" >&2; failed=1; }
}
measures yes frame :0 ""
measures yes crowd :0 1
measures no doll-grounded :0 ""
measures no pitch :0 ""
measures no frame "" 1
measures no doll-grounded "" 1
measures yes scenario-world "" ""
measures yes scenario-world "" 1
measures yes scenarios :0 ""
measures no scenarios "" 1
measures yes world "" 1
measures yes shot :0 ""
measures no shot "" 1
measures no client-test "" ""
measures unknown frames :0 ""
# A trial is the measurement its rung runs are: the drawn trials draw, the players trial does not.
measures yes trial-view :0 ""
measures no trial-view "" 1
measures no trial-actors "" 1
measures yes trial-players "" 1

# A missing or failing harness must never silently read as "measures nothing" or "not listed", even
# inside `!` or `if !` where bash disables errexit.
broken_harness=$work/broken-harness
printf '%s\n' '#!/usr/bin/env bash' 'exit 101' > "$broken_harness"
chmod +x "$broken_harness"
status=0
# shellcheck disable=SC2016 # that shell expands the arguments
MORK_HARNESS=$broken_harness bash -euc '. "$1/scripts/env.sh"; . "$here/scripts/budget.sh"; if ! budget_run_measures frame; then exit 0; fi' \
    "$here/scripts/measures" "$here" > "$work/out" 2>&1 || status=$?
[ "$status" -eq 101 ] \
    || { echo "measure-test: failing harness in budget_run_measures exited $status, not 101" >&2; failed=1; }
status=0
# shellcheck disable=SC2016 # that shell expands the arguments
MORK_HARNESS=$broken_harness bash -euc '. "$1/scripts/env.sh"; . "$here/scripts/budget.sh"; ! budget_run_listed --drawn frame || true' \
    "$here/scripts/measures" "$here" > "$work/out" 2>&1 || status=$?
[ "$status" -eq 101 ] \
    || { echo "measure-test: failing harness in budget_run_listed exited $status, not 101" >&2; failed=1; }

# A bundle with no harness binary fails loudly at its own out/linux/mork-harness rather than leaking
# the caller's MORK_OUT.
missing_bundle=$work/missing-harness-bundle
caller_out=$work/caller-out
mkdir -p "$missing_bundle/scripts" "$caller_out/linux"
cp "$here/scripts/env.sh" "$here/scripts/bundle-run.sh" "$missing_bundle/scripts/"
printf '%s\n' '#!/usr/bin/env bash' 'echo leaked' > "$caller_out/linux/mork-harness"
chmod +x "$caller_out/linux/mork-harness"
status=0
MORK_OUT=$caller_out "$missing_bundle/scripts/bundle-run.sh" --list > "$work/out" 2>&1 || status=$?
if [ "$status" -eq 0 ] || grep -q '^leaked$' "$work/out" || ! grep -Fq "$missing_bundle/out/linux/mork-harness" "$work/out"; then
    echo "measure-test: bundle-run.sh --list with missing bundle harness leaked caller MORK_OUT (exit $status):" >&2
    cat "$work/out" >&2
    failed=1
fi

# A trial's driver gives each rung run a folder of its own (MORK_RUN_DIR), where the run's logs and
# stamp go in place of the checkout's run folder (env.sh's run_dir).
# shellcheck disable=SC2016 # that shell expands the arguments
MORK_RUN_DIR=$work/rung bash -euc '. "$1/scripts/env.sh"; [ "$run_dir" = "$2" ]' "$here/scripts/run-dir" "$here" "$work/rung" \
    || { echo "measure-test: MORK_RUN_DIR does not move a run's folder" >&2; failed=1; }

# A trial run from a bundle rewrites its results archive whatever the trial ended in, and says its path
# and size: the trials' results and the bundle's provenance, named by the host and the build, never the
# folders a run keeps its keys in. A stand-in harness plays a trial that ends void and leaves such a
# folder.
bundle=$work/trial-bundle
mkdir -p "$bundle/scripts" "$bundle/out/linux"
cp "$here/scripts/env.sh" "$here/scripts/budget.sh" "$here/scripts/bundle-run.sh" "$here/scripts/trial.sh" \
    "$bundle/scripts/"
echo "name trial-test" > "$bundle/provenance"
# shellcheck disable=SC2016 # the stand-in expands its own arguments
printf '%s\n' '#!/usr/bin/env bash' \
    'case $1 in' \
    '    trial) mkdir -p "$4/rungs/32-1/frame-unsynced-data" && echo key > "$4/rungs/32-1/frame-unsynced-data/key"' \
    '        echo report > "$4/report.md"; exit 3 ;;' \
    '    stamp) echo trial-test ;;' \
    '    runs) [ -z "${MORK_HARNESS:-}" ] || exec "$MORK_HARNESS" "$@"' \
    "        CARGO_TARGET_DIR='$cargo_dir' exec cargo run --quiet --manifest-path '$here/Cargo.toml' -p mork-harness -- \"\$@\" ;;" \
    'esac' > "$bundle/out/linux/mork-harness"
chmod +x "$bundle/out/linux/mork-harness"
archive=$bundle/out/trials-$(uname -n)-trial-test.tar.gz
status=0
# A software trial, as the view trial draws and would be refused with no display.
MORK_OUT=$bundle/out MORK_RUN_DIR="" MORK_DISPLAY="" MORK_SOFTWARE_RENDER=1 "$bundle/scripts/trial.sh" view \
    > "$work/out" 2>&1 || status=$?
[ "$status" -eq "$void" ] || { echo "measure-test: a void trial exited $status, not $void" >&2; cat "$work/out" >&2; failed=1; }
grep -qxF "trial: results archive $archive ($(du -h "$archive" | cut -f1))" "$work/out" \
    || { echo "measure-test: a trial did not say its archive and size:" >&2; cat "$work/out" >&2; failed=1; }
tar -tzf "$archive" > "$work/archived" 2>&1 || true
for held in trials/view/report.md provenance; do
    grep -qx "$held" "$work/archived" || { echo "measure-test: the trial archive lacks $held" >&2; failed=1; }
done
! grep -q -- '-data' "$work/archived" || { echo "measure-test: the trial archive holds a key folder" >&2; failed=1; }

# Both stores use the project's shelf unless overridden. Shadow dert for the whole block, even
# when the host sets overrides. A missing run shows which folder pin looked in without writing it.
shelf=$work/shelf
mkdir -p "$work/shelf-bin" "$shelf" "$work/override" "$work/no-dert"
for tool in bash dirname sha256sum cut; do
    ln -s "$(command -v "$tool")" "$work/no-dert/$tool"
done
# A nonzero exit must invalidate even an otherwise usable answer.
printf '%s\n' '#!/usr/bin/env bash' '[ "$*" = shelf ] || exit 1' "echo \"\$TEST_SHELF\"" "exit \"\$TEST_DERT_STATUS\"" \
    > "$work/shelf-bin/dert"
chmod +x "$work/shelf-bin/dert"
saved_path=$PATH
export PATH="$work/shelf-bin:$PATH" TEST_SHELF=$shelf TEST_DERT_STATUS=0
unset MORK_SCENARIOS_STORE MORK_SIZES_STORE
store_refusal() {
    local reason=$1
    shift
    if "$@" > "$work/out" 2>&1 || ! grep -qF "$reason" "$work/out"; then
        echo "measure-test: $* did not fail with '$reason':" >&2
        cat "$work/out" >&2
        failed=1
    fi
}
store_refusal "$shelf/scenarios/runs/missing/" "$here/scripts/scenarios-store.sh" pin missing
MORK_SCENARIOS_STORE=$work/override store_refusal "$work/override/runs/missing/" \
    "$here/scripts/scenarios-store.sh" pin missing

# The size trend records a bundle archive and a results archive once each, keyed to the commit their
# provenance names, in a store on a shelf of the test's own, a git repository with no origin: each
# line added is a commit there, the first with the store's merge attribute, whose push fails and is
# said, and a recording that adds nothing commits nothing; one built from uncommitted changes is
# refused and adds nothing, and a store in a repository git refuses fails with git's words (sizes.sh,
# shelf.sh, `harness sizes`). The refused repository is named by override, not by dert.
made=$work/sizes-made
sizes=$shelf/sizes/sizes.jsonl
commit=$(git -C "$here" rev-parse HEAD)
git init -q "$shelf"
git -C "$shelf" config user.name measure-test
git -C "$shelf" config user.email measure-test@localhost
git -C "$shelf" config commit.gpgsign false
mkdir -p "$made/mork-bundle-sizes-test/out/assets" "$made/results/trials/view"
printf '%s\n' "commit $commit" "changes clean" "name sizes-test" > "$made/mork-bundle-sizes-test/provenance"
echo asset > "$made/mork-bundle-sizes-test/out/assets/asset"
tar -C "$made" -czf "$made/mork-bundle-sizes-test.tar.gz" mork-bundle-sizes-test
cp "$made/mork-bundle-sizes-test/provenance" "$made/results/"
echo shot > "$made/results/trials/view/shot.png"
tar -C "$made/results" -czf "$made/trials-test-sizes-test.tar.gz" provenance trials
# A lookup failure must stop both writers before they create even a folder. Give each a
# separate empty shelf and keep the missing override inside it so either write is visible.
refuse_lookup() {
    local variable=$1 empty=$work/empty-$1 reason="dert shelf did not name a shelf and $1 names no store"
    shift
    mkdir "$empty"
    store_refusal "$reason" env PATH="$work/no-dert" "$@"
    store_refusal "$reason" env TEST_SHELF='' "$@"
    store_refusal "$reason" env TEST_SHELF="$empty" TEST_DERT_STATUS=1 "$@"
    store_refusal "$variable is empty" env TEST_SHELF="$empty" "$variable=" "$@"
    store_refusal "$variable is not an existing directory: $empty/missing" \
        env TEST_SHELF="$empty" "$variable=$empty/missing" "$@"
    if ! rmdir "$empty"; then
        echo "measure-test: a refused lookup for $variable wrote into $empty" >&2
        failed=1
    fi
}
mkdir "$work/store-logs"
echo 1 > "$work/store-logs/status"
refuse_lookup MORK_SCENARIOS_STORE "$here/scripts/scenarios-store.sh" record "$work/store-logs"
refuse_lookup MORK_SIZES_STORE "$here/scripts/sizes.sh" results "$made/trials-test-sizes-test.tar.gz"

# recorded <recorded|already> <bundle|results> <archive>
recorded() {
    status=0
    "$here/scripts/sizes.sh" "$2" "$3" > "$work/out" 2>&1 || status=$?
    case $1 in
        recorded) said=" recorded in $sizes: " pushed="sizes: the store's commit \"sizes: $(basename "$3")\" is not pushed yet" ;;
        already) said=" is recorded in $sizes already" pushed="" ;;
    esac
    { [ "$status" -eq 0 ] && grep -qF "$said" "$work/out" && { [ -z "$pushed" ] || grep -qxF "$pushed" "$work/out"; }; } \
        || { echo "measure-test: $3 was not $1 (exit $status):" >&2; cat "$work/out" >&2; failed=1; }
}
recorded recorded bundle "$made/mork-bundle-sizes-test.tar.gz"
[[ $(stat -c %A "$shelf/sizes") == ?????w* ]] \
    || { echo "measure-test: the shelf's sizes folder lacks group write" >&2; failed=1; }
recorded already bundle "$made/mork-bundle-sizes-test.tar.gz"
recorded recorded results "$made/trials-test-sizes-test.tar.gz"
recorded already results "$made/trials-test-sizes-test.tar.gz"
printf '%s\n' "commit $commit" "changes 4b825dc642cb6eb9a060e54bf8d69288fbee4904" "name sizes-test" \
    > "$made/mork-bundle-sizes-test/provenance"
tar -C "$made" -czf "$made/mork-bundle-sizes-test.tar.gz" mork-bundle-sizes-test
if "$here/scripts/sizes.sh" bundle "$made/mork-bundle-sizes-test.tar.gz" > "$work/out" 2>&1 \
    || ! grep -q "built from uncommitted changes" "$work/out"; then
    echo "measure-test: a bundle of uncommitted changes was not refused:" >&2
    cat "$work/out" >&2
    failed=1
fi
[ -f "$sizes" ] && [ "$(grep -c "\"commit\":\"$commit\"" "$sizes" || true)" -eq 2 ] && [ "$(wc -l < "$sizes")" -eq 2 ] \
    || { echo "measure-test: the size trend holds other than one bundle and one results line:" >&2; cat "$sizes" >&2; failed=1; }
git -C "$shelf" log --format=%s > "$work/kept" 2>&1 || true
printf '%s\n' "sizes: trials-test-sizes-test.tar.gz" "sizes: mork-bundle-sizes-test.tar.gz" | cmp -s - "$work/kept" \
    || { echo "measure-test: the shelf's commits are not one a line added:" >&2; cat "$work/kept" >&2; failed=1; }
[ -z "$(git -C "$shelf" status --porcelain)" ] \
    || { echo "measure-test: the shelf is left with changes not committed:" >&2; git -C "$shelf" status --short >&2; failed=1; }
[ "$(git -C "$shelf" check-attr merge -- sizes/sizes.jsonl)" = "sizes/sizes.jsonl: merge: union" ] \
    || { echo "measure-test: the shelf does not merge the size trend's lines by keeping both" >&2; failed=1; }
mkdir -p "$work/refused-shelf/sizes"
echo "gitdir: $work/no-repository" > "$work/refused-shelf/.git"
if MORK_SIZES_STORE=$work/refused-shelf/sizes "$here/scripts/sizes.sh" results "$made/trials-test-sizes-test.tar.gz" \
    > "$work/out" 2>&1 || ! grep -q "^sizes: .*'s repository is refused, so .* is not committed: fatal: " "$work/out"; then
    echo "measure-test: a store in a repository git refuses was not failed with git's words:" >&2
    cat "$work/out" >&2
    failed=1
fi
PATH=$saved_path
unset TEST_SHELF TEST_DERT_STATUS

# A drawing measurement with no display and no software run asked for is refused (display_needed),
# exit 2, before it stamps or starts anything: the shot, which play.sh takes, among them.
# needs_display <refused|drawn> <what> <MORK_DISPLAY> <MORK_SOFTWARE_RENDER>
needs_display() {
    case $1 in
        refused) want=2 ;;
        drawn) want=0 ;;
    esac
    status=0
    # The shell's $0 is a path in scripts/, which env.sh finds the checkout from.
    # shellcheck disable=SC2016 # that shell expands the arguments
    MORK_DISPLAY=$3 MORK_SOFTWARE_RENDER=$4 bash -euc '. "$1/scripts/env.sh"; display_needed "$2"' \
        "$here/scripts/needs-display" "$here" "$2" > "$work/out" 2>&1 || status=$?
    [ "$status" -eq "$want" ] \
        || { echo "measure-test: $2 (display '$3', software '$4') exited $status, not $want ($1)" >&2; failed=1; }
    [ "$1" = drawn ] || grep -qxF "$2 draws on a real display: set MORK_DISPLAY, or MORK_SOFTWARE_RENDER=1 for a software run" "$work/out" \
        || { echo "measure-test: $2 was refused without saying how to run it:" >&2; cat "$work/out" >&2; failed=1; }
}
needs_display refused frame "" ""
needs_display drawn frame :0 ""
needs_display drawn frame "" 1
status=0
MORK_DISPLAY="" MORK_SOFTWARE_RENDER="" MORK_OUT=$work/play-out "$here/scripts/play.sh" "$work/play-out/shot.png" \
    > "$work/out" 2>&1 || status=$?
if ! { [ "$status" -eq 2 ] && grep -q "^shot draws on a real display" "$work/out" && [ ! -e "$work/play-out" ]; }; then
    echo "measure-test: a shot with no display was not refused before it began (exit $status):" >&2
    cat "$work/out" >&2
    failed=1
fi
# So is evidence that draws and keeps no stamp, before it starts a server or makes its run folder, and
# so are the drawn scenarios and a drawn trial, before their first part or rung, the world part's wait
# for a quiet host among them (budget_run_display).
# unbundled_refused <run> <script> [<argument>...]
unbundled_refused() {
    status=0
    MORK_DISPLAY="" MORK_SOFTWARE_RENDER="" MORK_OUT=$work/$1-out MORK_RUN_DIR="" "$here/scripts/$2" "${@:3}" \
        > "$work/out" 2>&1 || status=$?
    if ! { [ "$status" -eq 2 ] && grep -q "^$1 draws on a real display" "$work/out" && [ ! -e "$work/$1-out" ]; }; then
        echo "measure-test: $1 with no display was not refused before it began (exit $status):" >&2
        cat "$work/out" >&2
        failed=1
    fi
}
for evidence in pitch walkers action first-person; do
    unbundled_refused "$evidence" "$evidence.sh"
done
unbundled_refused scenarios scenarios.sh all
unbundled_refused trial-view trial.sh view
# A bundled run that draws is refused by bundle-run.sh itself, given the lock and no display, before its
# answer is told or it waits (budget_run_display): a refusal is not a void, which a wait for a quiet host
# could mend. The bundle is a stand-in whose harness answers `runs` lookups and records every other
# call, and whose run scripts are missing, so a run that got past the refusal would record a post-check
# call (`run-tell`, `run-wait`) and make its logs folder.
refusing=$work/refusing-bundle
mkdir -p "$refusing/scripts" "$refusing/out/linux"
cp "$here/scripts/env.sh" "$here/scripts/budget.sh" "$here/scripts/bundle-run.sh" "$refusing/scripts/"
: > "$refusing/measure.env"
# shellcheck disable=SC2016 # the stand-in expands its own arguments
printf '%s\n' '#!/usr/bin/env bash' \
    'if [ "$1" = runs ]; then' \
    '    [ -z "${MORK_HARNESS:-}" ] || exec "$MORK_HARNESS" "$@"' \
    "    CARGO_TARGET_DIR='$cargo_dir' exec cargo run --quiet --manifest-path '$here/Cargo.toml' -p mork-harness -- \"\$@\"" \
    'fi' \
    "echo \"\$*\" >> '$work/refusing-harness'" > "$refusing/out/linux/mork-harness"
chmod +x "$refusing/out/linux/mork-harness"
for bundled in frame shot pitch; do
    status=0
    MORK_DISPLAY="" MORK_SOFTWARE_RENDER="" MORK_MEASURE_LOCK="$lock" "$refusing/scripts/bundle-run.sh" "$bundled" > "$work/out" 2>&1 || status=$?
    if ! { [ "$status" -eq 2 ] && grep -q "^$bundled draws on a real display" "$work/out" \
        && [ ! -e "$work/refusing-harness" ] && [ ! -e "$refusing/out/run" ]; }; then
        echo "measure-test: a bundled $bundled with a lock and no display was not refused before it waited (exit $status):" >&2
        cat "$work/out" "$work/refusing-harness" >&2 2> /dev/null || true
        failed=1
    fi
done

# A stamped run whose server, seat or window does not start reaches the gate's verdict with its stamp
# ended as drawing nothing (D-V5L3RY3OGNJDL3DT): on a quiet host it fails as its start did, on a loaded
# one it is void. Each of the three callers, a frame run (frames_run), ui-screen and the shot, runs
# whole in a build folder of stand-ins: a server that fails or listens and never ends, a headless client
# that does not join, and an xset that cannot wake the display. A stand-in harness begins each stamp as
# a judged stamp, quiet or loaded, waits for nothing and records how the run ended its stamp, as the
# harness's own tests prove the end; it judges by the harness of this checkout.
startup=$work/startup
startup_out=$startup/out
mkdir -p "$startup/bin" "$startup/cargo/release" "$startup_out/linux" "$startup_out/assets" "$startup_out/run" \
    "$startup_out/content/base" "$startup_out/content/skewed" "$startup_out/content/frame-players"
: > "$startup_out/assets/.unpacked"
# shellcheck disable=SC2016 # the stand-ins expand their own arguments
{
    printf '%s\n' '#!/bin/sh' 'case $TEST_SERVER in' \
        '    fail) echo "the address is in use"; exit 1 ;;' \
        '    listen) echo "listening 127.0.0.1:9"; exec sleep 60 ;;' 'esac' > "$startup/cargo/release/mork-server"
    printf '%s\n' '#!/bin/sh' 'echo "the server could not be reached"' 'exit 1' > "$startup_out/linux/client"
    printf '%s\n' '#!/bin/sh' 'echo "the window client ran"' 'exit 1' > "$startup_out/linux/client-window"
    printf '%s\n' '#!/bin/sh' 'echo "unable to open display" >&2' 'exit 1' > "$startup/bin/xset"
    printf '%s\n' '#!/usr/bin/env bash' 'case $1 in' \
        '    stamp) [ "$2" != begin ] || { cp "$TEST_STAMP" "$3"; exit 0; } ;;' \
        '    stamp-end)' \
        '        { echo "ended with status $4"; ! grep -qs "^gpu " "${5:-}" || echo "a GPU named"' \
        '          [ -z "${6:-}" ] || echo "render path $6"; } > "$TEST_ENDED"; exit 0 ;;' \
        '    run-wait) exit 0 ;;' 'esac' \
        '[ -z "${TEST_HARNESS:-}" ] || exec "$TEST_HARNESS" "$@"' \
        "CARGO_TARGET_DIR='$cargo_dir' exec cargo run --quiet --manifest-path '$here/Cargo.toml' -p mork-harness -- \"\$@\"" \
        > "$startup/harness"
}
chmod +x "$startup/cargo/release/mork-server" "$startup_out/linux/client" "$startup_out/linux/client-window" \
    "$startup/bin/xset" "$startup/harness"
# started <quiet|loaded> <what> <the line its start says> <server: fail|listen> <script> [<argument>...]:
# the script's run on a quiet host fails as its start did (exit 1), and on a loaded one is void, its stamp
# ended either way with no GPU or render path named, though an earlier run's client log named a GPU.
started() {
    case $1 in
        quiet) want=1 started_voids=0 started_stamp=$work/counts.stamp ;;
        loaded) want=$void started_voids=1 started_stamp=$work/busy.stamp ;;
    esac
    started_what=$2 started_said=$3 started_server=$4 started_script=$5
    shift 5
    for started_log in play ui-screen frame frame-players; do
        echo "$radeon" > "$startup_out/run/$started_log-client.log"
    done
    : > "$startup/ended"
    status=0
    env PATH="$startup/bin:$PATH" MORK_OUT="$startup_out" CARGO_TARGET_DIR="$startup/cargo" MORK_RUN_DIR="" \
        MORK_HARNESS="$startup/harness" TEST_HARNESS="${MORK_HARNESS:-}" TEST_STAMP="$started_stamp" \
        TEST_ENDED="$startup/ended" TEST_SERVER="$started_server" MORK_DISPLAY=:0 MORK_SOFTWARE_RENDER="" \
        MORK_MEASURE_LOCK="" TEST_OTHERS_PERCENT=7 "$here/scripts/$started_script" "$@" > "$work/out" 2>&1 || status=$?
    [ "$status" -eq "$want" ] \
        || { echo "measure-test: $started_what exited $status, not $want:" >&2; cat "$work/out" >&2; failed=1; }
    grep -q "^$started_said" "$work/out" \
        || { echo "measure-test: $started_what did not say '$started_said':" >&2; cat "$work/out" >&2; failed=1; }
    lines=$(grep -c " is void, neither pass nor fail: other processes used more than 7 %" "$work/out" || true)
    [ "$lines" -eq "$started_voids" ] \
        || { echo "measure-test: $started_what said it was void $lines times:" >&2; cat "$work/out" >&2; failed=1; }
    [ "$(cat "$startup/ended")" = "ended with status 1" ] \
        || { echo "measure-test: $started_what ended its stamp as: $(cat "$startup/ended")" >&2; cat "$work/out" >&2; failed=1; }
}
# Each kind of start in each caller once, and each caller both quiet and loaded: how the verdict judges
# a failure does not depend on which start failed.
unwoken="could not wake X display :0"
unstarted="the server did not start"
started quiet "a shot whose display does not wake" "$unwoken" listen play.sh "$startup_out/shot.png"
started loaded "a shot whose server does not start" "$unstarted" fail play.sh "$startup_out/shot.png"
started quiet "ui-screen whose server does not start" "$unstarted" fail ui-screen.sh 10
started loaded "ui-screen whose display does not wake" "$unwoken" listen ui-screen.sh 10
started quiet "a frame run whose seat does not join" "the player logging to .* did not join" listen frame-players.sh players
started loaded "a frame run whose server does not start" "$unstarted" fail frame.sh 10
started quiet "a frame run whose display does not wake" "$unwoken" listen frame.sh 10

# A measured run takes the lock through the harness on the script's descriptor 9, and starts holding
# it exclusively, which the harness, asked again, still sees once the call that took it has ended;
# one whose lock others hold, waited for not at all, or whose governor is not powersave, is void and
# ends the script with the harness's status.
# waited <start|void> <what> <machine folder> <why the run is void> <the caller's hold: shared|none>
waited() {
    verdict=$1 what=$2
    case $verdict in
        start) want=0 ;;
        void) want=$void ;;
    esac
    waited_sys=$3 waited_why=$4
    case $5 in
        shared) set -- flock -s "$lock" ;;
        *) set -- ;;
    esac
    status=0
    # shellcheck disable=SC2016 # that shell expands the arguments
    MORK_STAMP_SYS=$waited_sys "$@" bash -euc \
        '. "$1/scripts/env.sh"; . "$here/scripts/budget.sh"; budget_wait_quiet "the run" 1000 0 "$2"
        echo "held $(harness lock-held "$2")"' \
        "$here/scripts/waited" "$here" "$lock" > "$work/out" 2>&1 || status=$?
    [ "$status" -eq "$want" ] || { echo "measure-test: $what exited $status, not $want:" >&2; cat "$work/out" >&2; failed=1; }
    lines=$(grep -c "^the run is void, neither pass nor fail: $waited_why" "$work/out" || true)
    [ "$lines" -eq "$([ "$verdict" = void ] && echo 1 || echo 0)" ] \
        || { echo "measure-test: $what said it was void $lines times:" >&2; cat "$work/out" >&2; failed=1; }
    [ "$verdict" != start ] || grep -qx "held exclusive" "$work/out" \
        || { echo "measure-test: $what started without holding the lock exclusively:" >&2; cat "$work/out" >&2; failed=1; }
}
waited start "a run that takes the lock on a quiet host" "$work/cpus-powersave" "" none
waited void "a run that takes the lock on a governor other than powersave" "$work/cpus-performance" \
    "its CPU governor is not powersave, so it did not start: " none
waited void "a run that takes the lock others hold, for no longer than a sample" "$work/cpus-powersave" \
    "$lock was not free within its longest wait to start" shared

# A run that measures apart from the suite waits for a quiet host before its stamp begins
# (budget_run_wait), unless it holds MORK_MEASURE_LOCK exclusively: then it holds the lock as
# bundle-run.sh gave it to a deploy's measurement, after its wait, and goes on at once. On a limit every
# share exceeds, waited for not at all, one under the lock starts and one without it is void.
# run_waited <start|void> <what> <the caller's hold: exclusive|none>
run_waited() {
    case $1 in
        start) want=0 ;;
        void) want=$void ;;
    esac
    run_waited_what=$2
    case $3 in
        exclusive) set -- flock -x "$lock" ;;
        *) set -- ;;
    esac
    status=0
    # shellcheck disable=SC2016 # that shell expands the arguments
    MORK_STAMP_SYS=$work/cpus-powersave TEST_OTHERS_PERCENT=-1 TEST_QUIET_WAIT_SECONDS=0 MORK_MEASURE_LOCK=$lock \
        "$@" bash -euc '. "$1/scripts/env.sh"; . "$here/scripts/budget.sh"; budget_run_wait world' \
        "$here/scripts/run-waited" "$here" > "$work/out" 2>&1 || status=$?
    [ "$status" -eq "$want" ] \
        || { echo "measure-test: $run_waited_what exited $status, not $want:" >&2; cat "$work/out" >&2; failed=1; }
}
run_waited start "a run that measures under the lock it took" exclusive
run_waited void "a run that measures without the lock, on a limit every share exceeds" none

# gated <script> [<argument>...]: runs the script, its arguments its own, in a shell that sourced
# env.sh and budget.sh.
gated() {
    # The shell's $0 is a path in scripts/, which env.sh finds the checkout from.
    # shellcheck disable=SC2016 # that shell expands the arguments
    bash -euc '. "$1/scripts/env.sh"; . "$here/scripts/budget.sh"
        gated_script=$2
        shift 2
        eval "$gated_script"' \
        "$here/scripts/gated" "$here" "$@"
}

# A run waits for a quiet host only when it measures (budget_run_wait asks budget_run_measures): on a
# governor other than powersave and a limit every share exceeds, waited for not at all and with no
# lock held, a measurement is void, a frame run or a shot on a real display among them, while evidence
# on it, and a measurement drawn in software, start. Given the lock, as bundle-run.sh gives it, a run
# that measures nothing takes it exclusively without the wait (budget_lock_exclusive) and is never
# void, while a measurement is void.
# gated_wait <start|void> <what> <run> <MORK_DISPLAY> <MORK_SOFTWARE_RENDER> [lock|-]
gated_wait() {
    case $1 in
        start) want=0 ;;
        void) want=$void ;;
    esac
    gated_lock=""
    [ "${6-}" != lock ] || gated_lock=$lock
    status=0
    # shellcheck disable=SC2016 # that shell expands the arguments
    MORK_STAMP_SYS=$work/cpus-performance TEST_OTHERS_PERCENT=-1 TEST_QUIET_WAIT_SECONDS=0 MORK_MEASURE_LOCK='' \
        MORK_DISPLAY=$4 MORK_SOFTWARE_RENDER=$5 gated \
        'budget_run_wait "$1" ${2:+"$2"}; echo "held $(harness lock-held "$3")"' "$3" "$gated_lock" "$lock" \
        > "$work/out" 2>&1 || status=$?
    [ "$status" -eq "$want" ] || { echo "measure-test: $2 exited $status, not $want:" >&2; cat "$work/out" >&2; failed=1; }
    [ "$1:$gated_lock" != "start:$lock" ] || grep -qx "held exclusive" "$work/out" \
        || { echo "measure-test: $2 started without holding the lock exclusively:" >&2; cat "$work/out" >&2; failed=1; }
}
gated_wait start "an evidence frame run on a real display, on a limit every share exceeds" doll-grounded :0 ""
gated_wait void "a measured frame run on a real display, on a limit every share exceeds" frame :0 ""
gated_wait start "a frame run drawn in software, on a limit every share exceeds" frame "" 1
gated_wait void "the world scenario, on a limit every share exceeds" scenario-world "" ""
gated_wait void "a shot on a real display, on a limit every share exceeds" shot :0 ""
gated_wait start "a software shot, on a limit every share exceeds" shot "" 1
gated_wait start "an evidence run given the lock, off powersave and on a limit every share exceeds" doll-grounded :0 "" lock
gated_wait void "a measurement given the lock, off powersave" world "" "" lock

# The gate hands the harness its answer by the run's name, so the verdict follows it (the verdict's
# own cases are the harness's): on a stamp refused for a power line that changed, a shot on a display
# is void and a software shot, which measures nothing, is not judged.
{ without "$work/counts.stamp" '^power '; echo "power unknown: it changed during the run"; } > "$work/unknown-power.stamp"
# gated_verdict <counts|void> <what> <run> <stamp> <MORK_DISPLAY> <MORK_SOFTWARE_RENDER>
gated_verdict() {
    case $1 in
        counts) want=0 ;;
        void) want=$void ;;
    esac
    status=0
    # shellcheck disable=SC2016 # that shell expands the arguments
    TEST_OTHERS_PERCENT=7 MORK_MEASURE_LOCK='' MORK_DISPLAY=$5 MORK_SOFTWARE_RENDER=$6 gated \
        'budget_run_verdict "$1" "$2" ""' "$3" "$4" > "$work/out" 2>&1 || status=$?
    [ "$status" -eq "$want" ] || { echo "measure-test: $2 exited $status, not $want:" >&2; cat "$work/out" >&2; failed=1; }
    lines=$(grep -c "^$3 is void, neither pass nor fail: " "$work/out" || true)
    [ "$lines" -eq "$([ "$1" = void ] && echo 1 || echo 0)" ] \
        || { echo "measure-test: $2 said it was void $lines times:" >&2; cat "$work/out" >&2; failed=1; }
}
gated_verdict void "a shot on a display whose stamp does not hold" shot "$work/unknown-power.stamp" :0 ""
gated_verdict counts "a software shot whose stamp does not hold" shot "$work/unknown-power.stamp" "" 1

# Deploy holds a run's logs by the answer the target wrote into them (budget_run_tell, `harness
# logs-hold`, whose own cases are the harness's): the gate writes the answer the run's environment
# gives, so the same refused stamp fails a shot's logs on a display and not a software shot's, and
# with no stamp at all, a run that measures nothing (client-test) holds, while a measurement (a void
# at the wait) fails.
# logs_held <hold|fail> <what> <run> <stamp, or - for none> <MORK_DISPLAY> <MORK_SOFTWARE_RENDER>
logs_held=0
logs_held() {
    case $1 in
        hold) want=0 ;;
        fail) want=1 ;;
    esac
    logs_held=$((logs_held + 1))
    logs_folder=$work/logs-$logs_held
    mkdir -p "$logs_folder"
    [ "$4" = - ] || cp "$4" "$logs_folder/run.stamp"
    status=0
    # shellcheck disable=SC2016 # that shell expands the arguments
    MORK_DISPLAY=$5 MORK_SOFTWARE_RENDER=$6 gated \
        'budget_run_tell "$1" "$2"; harness logs-hold "$2" "$1"' "$3" "$logs_folder" > "$work/out" 2>&1 || status=$?
    [ "$status" -eq "$want" ] || { echo "measure-test: $2 exited $status, not $want:" >&2; cat "$work/out" >&2; failed=1; }
}
logs_held fail "a shot's logs on a display whose stamp was refused" shot "$work/unknown-power.stamp" :0 ""
logs_held hold "a software shot's logs whose stamp was refused" shot "$work/unknown-power.stamp" "" 1
logs_held hold "the logs of a run that measures nothing, with no stamp" client-test - "" ""
logs_held fail "a measurement's logs with no stamp" scenario-world - "" ""

# Deploy fails when the logs do not come back whole, even when the run passed, and keeps what
# arrived; a whole fetch passes, and a run that failed keeps its own status. deploy.sh runs from a
# stand-in checkout whose build hands over its identity and leaves identity files naming a build of
# other code, as one that ran after it would, in the test's own folder and never in a
# CARGO_TARGET_DIR of the caller's; its bundle is a stand-in's: this checkout's run scripts, whose
# client-test leaves logs in run/ and a shot after them, as a real run's are fetched. That bundle
# refuses any identity but the one the build handed over, so every deploy here shows deploy giving
# bundle.sh that identity and not what the build's folder holds when it bundles. Its target is a
# stand-in ssh that runs the command lines here, in a folder of the test's as the target's home, and
# that spoils the fetch of the logs as TEST_DEPLOY_FETCH says: cut ends the stream short with ssh's
# success, so only the extraction here sees it; lost brings it whole and fails as a dropped
# connection does. Both harnesses are this checkout's, built in its own cargo tree: bundle-run.sh
# unsets CARGO_TARGET_DIR, which would build a second harness in the checkout's target/, outside the
# build.
deploying=$work/deploy
checkout=$deploying/checkout
template=$deploying/bundle
mkdir -p "$checkout/scripts" "$template/scripts" "$template/out/linux" "$deploying/out/linux" "$deploying/target" \
    "$deploying/bin"
cp "$here/scripts/deploy.sh" "$here/scripts/bundle-archive.sh" "$here/scripts/env.sh" "$here/scripts/budget.sh" \
    "$here/scripts/bundle-run.sh" "$checkout/scripts/"
cp "$here/scripts/env.sh" "$here/scripts/budget.sh" "$here/scripts/bundle-run.sh" "$template/scripts/"
: > "$template/measure.env"
echo "name deploy-test" > "$template/provenance"
# The harness the stand-ins run, chosen as env.sh's `harness` chooses, when they run: the one the suite
# built, named in MORK_HARNESS, or else through cargo, as a deploy from a checkout runs it.
# shellcheck disable=SC2016 # the stand-ins expand their own arguments
{
    printf '%s\n' '#!/usr/bin/env bash' '[ -z "${MORK_HARNESS:-}" ] || exec "$MORK_HARNESS" "$@"' \
        "CARGO_TARGET_DIR='$cargo_dir' exec cargo run --quiet --manifest-path '$here/Cargo.toml' -p mork-harness -- \"\$@\"" \
        > "$deploying/out/linux/mork-harness"
    printf '%s\n' '#!/usr/bin/env bash' 'set -euo pipefail' \
        'if [ "${1:-}" = run ] && [ "${2:-}" = client-test ]; then' \
        '    mkdir -p "$MORK_OUT/run" "$MORK_OUT/shots"' \
        '    echo "client-test ran" > "$MORK_OUT/run/client-test.log"' \
        '    head -c 65536 /dev/urandom > "$MORK_OUT/shots/visit.png"' \
        '    exit "${TEST_DEPLOY_STATUS:-0}"' \
        'fi' \
        '[ -z "${MORK_HARNESS:-}" ] || exec "$MORK_HARNESS" "$@"' \
        "CARGO_TARGET_DIR='$cargo_dir' exec cargo run --quiet --manifest-path '$here/Cargo.toml' -p mork-harness -- \"\$@\"" \
        > "$template/out/linux/mork-harness"
    printf '%s\n' '#!/usr/bin/env bash' 'set -euo pipefail' '. "$(dirname "$0")/env.sh"' \
        'for made in "$(client_identity linux)" "$(server_identity linux)" "$(world_identity linux)"; do' \
        '    mkdir -p "$(dirname "$made")" && echo "name later" > "$made"' 'done' 'echo "name deploy-test" > "$3"' \
        > "$checkout/scripts/build.sh"
    printf '%s\n' '#!/usr/bin/env bash' 'set -euo pipefail' \
        '[ "$1" = "name deploy-test" ] || { echo "bundle: given <$1>, not the identity the build handed over" >&2; exit 1; }' \
        'bundle=$(mktemp -d "$MORK_OUT/bundle.XXXXXX")' "cp -R '$template'/. \"\$bundle/\"" 'echo "$bundle"' \
        > "$checkout/scripts/bundle.sh"
    printf '%s\n' '#!/usr/bin/env bash' 'stdin=keep' \
        'while [ "${1#-}" != "$1" ]; do case $1 in -o) shift 2 ;; -n) stdin=none; shift ;; *) shift ;; esac; done' \
        'command=$2' "cd '$deploying/target' && export HOME='$deploying/target'" \
        '[ "$stdin" = keep ] || exec < /dev/null' \
        'case "${TEST_DEPLOY_FETCH:-}:$command" in' \
        '    cut:*"tar --exclude"*) sh -c "$command" | head -c 4096; exit 0 ;;' \
        '    lost:*"tar --exclude"*) sh -c "$command"; exit 255 ;;' \
        'esac' 'exec sh -c "$command"' > "$deploying/bin/ssh"
}
chmod +x "$deploying/out/linux/mork-harness" "$template/out/linux/mork-harness" \
    "$checkout/scripts/build.sh" "$checkout/scripts/bundle.sh" "$deploying/bin/ssh"
deployed=$deploying/out/deploy/deploy-test-deploy-test/client-test
# deploy_run <run> [NAME=value...]: deploy.sh from the stand-in checkout to the stand-in target, the
# words set for it, its output in $work/out and its exit in status.
deploy_run() {
    deploy_run_run=$1
    shift
    status=0
    env -u MORK_TRIAL_PLAYERS -u CARGO_TARGET_DIR PATH="$deploying/bin:$PATH" MORK_HARNESS="${MORK_HARNESS:-}" \
        MORK_OUT="$deploying/out" MORK_MEASURE_LOCK='' \
        MORK_DEPLOY_HOST=target MORK_DEPLOY_LOCK=measure.lock MORK_DEPLOY_DIR=runs "$@" \
        "$checkout/scripts/deploy.sh" deploy-test "$deploy_run_run" > "$work/out" 2>&1 || status=$?
}
# deployed_with <exit wanted> <what> <fetch: whole|cut|lost> <the run's status> <file the logs hold>...
deployed_with() {
    want=$1 what=$2 fetch=$3 ran=$4
    shift 4
    deploy_run client-test MORK_DEPLOY_ENV="TEST_DEPLOY_STATUS=$ran" TEST_DEPLOY_FETCH="$fetch"
    [ "$status" -eq "$want" ] || { echo "measure-test: $what exited $status, not $want:" >&2; cat "$work/out" >&2; failed=1; }
    for kept in "$@"; do
        [ -e "$deployed/$kept" ] || { echo "measure-test: $what did not keep $kept:" >&2; cat "$work/out" >&2; failed=1; }
    done
    [ "$fetch" = whole ] || grep -q "^deploy: the logs did not come back whole from target" "$work/out" \
        || { echo "measure-test: $what did not say the logs came back short:" >&2; cat "$work/out" >&2; failed=1; }
    [ ! -e "$deploying/target/runs" ] \
        || { echo "measure-test: $what left its folder on the target" >&2; failed=1; }
}
deployed_with 0 "a deploy whose logs came back whole" whole 0 status console.log run/client-test.log shots/visit.png \
    provenance
deployed_with 1 "a deploy of a run that passed whose fetch was cut short" cut 0 run/client-test.log
deployed_with 1 "a deploy of a run that passed whose connection dropped in the fetch" lost 0 run/client-test.log provenance
deployed_with 5 "a deploy of a run that failed whose fetch was cut short" cut 5 run/client-test.log
deployed_with 5 "a deploy of a run that failed whose logs came back whole" whole 5 run/client-test.log provenance
# A run refused before it began (bundle-run.sh's exit 2), a shot with no display on the target, made no
# logs folder: the deploy says it was refused, keeps its console and status, and fetches nothing.
deploy_run shot MORK_DEPLOY_ENV="" MORK_DISPLAY="" MORK_SOFTWARE_RENDER=""
refused_logs=$deploying/out/deploy/deploy-test-deploy-test/shot
if ! { [ "$status" -eq 2 ] && grep -q "^shot draws on a real display" "$work/out" \
    && grep -q "^deploy: shot was refused on target before it began" "$work/out" \
    && ! grep -q "did not come back whole" "$work/out" && [ -f "$refused_logs/console.log" ] \
    && [ "$(cat "$refused_logs/status")" = 2 ]; }; then
    echo "measure-test: a deploy of a run refused before it began exited $status, or fetched or said otherwise:" >&2
    cat "$work/out" >&2
    failed=1
fi

# bundle-archive.sh, from the same stand-in checkout, archives the bundle of the build it made, which the
# stand-in bundle takes only by the identity the build handed over.
archive=$deploying/out/mork-bundle-deploy-test.tar.gz
if ! env -u CARGO_TARGET_DIR MORK_HARNESS="${MORK_HARNESS:-}" MORK_OUT="$deploying/out" MORK_MEASURE_LOCK='' \
    "$checkout/scripts/bundle-archive.sh" > "$work/out" 2>&1 || [ ! -f "$archive" ]; then
    echo "measure-test: bundle-archive.sh did not archive the bundle of its own build:" >&2
    cat "$work/out" >&2
    failed=1
fi

# A checkout's harness outside the suite, a deploy's among them, runs through cargo, which the suite's
# MORK_HARNESS skips: one deploy runs both stand-ins that way, and env.sh's `harness` is asked once
# without it. Each builds nothing outside the build folder, so nothing is written under this checkout's
# target/ (L-OWVC7D42TOTTMAQK), whether or not a stray one from before is there: a file in it newer
# than the marker made before them fails; a warm cargo run costs a fraction of a second a call.
built_since=$work/before-cargo
touch "$built_since"
MORK_HARNESS='' deployed_with 0 "a deploy whose harness runs through cargo" whole 0 status run/client-test.log provenance
named=$(MORK_HARNESS='' harness stamp part "$template/provenance" name) || named="the harness failed"
[ "$named" = deploy-test ] \
    || { echo "measure-test: env.sh's harness through cargo named the bundle '$named', not deploy-test" >&2; failed=1; }
written=$(find "$here/target" -newer "$built_since" -print -quit 2> /dev/null || true)
[ -z "$written" ] \
    || { echo "measure-test: the harness through cargo built in $here/target ($written), outside the build" >&2; failed=1; }

# suite-measure.sh, from a stand-in checkout of its own, pushes its commit to a checkout in the
# stand-in target's home and runs the suite there in a login shell, whose ~/.profile puts a stand-in
# mise first: that mise's status comes back as suite-measure's (3, a void run's, and 1), a run waits
# while another holds the checkout's lock, and a checkout there with a file of its own starts nothing.
measuring=$work/suite-measure
target_checkout=$deploying/target/suite
mkdir -p "$measuring/checkout/scripts" "$measuring/checkout/tools/harness/src" "$measuring/bin"
git -C "$measuring/checkout" init -q -b main
printf '%s\n' '[workspace]' > "$measuring/checkout/Cargo.toml"
printf '%s\n' 'fn main() {}' > "$measuring/checkout/tools/harness/src/main.rs"
git -C "$measuring/checkout" add Cargo.toml tools/harness/src/main.rs
git -C "$measuring/checkout" -c user.name=measure-test -c user.email=measure-test@invalid commit -q -m base
base_commit=$(git -C "$measuring/checkout" rev-parse HEAD)
cp "$here/scripts/suite-measure.sh" "$here/scripts/env.sh" "$here/scripts/budget.sh" "$measuring/checkout/scripts/"
git -C "$measuring/checkout" add scripts
git -C "$measuring/checkout" -c user.name=measure-test -c user.email=measure-test@invalid commit -q -m measured
measured_commit=$(git -C "$measuring/checkout" rev-parse HEAD)
git init -q -b main "$target_checkout"
git -C "$target_checkout" config receive.denyCurrentBranch updateInstead
real_harness=${MORK_HARNESS:-$cargo_dir/debug/mork-harness}
# shellcheck disable=SC2016 # the stand-in and the profile expand their own variables
{
    cat > "$measuring/bin/mise" << EOF
#!/bin/sh
if [ "\$*" = "run test --measured" ]; then
    echo "the suite at \$(git rev-parse HEAD)"
    exit "\$TEST_SUITE_STATUS"
fi
if [ "\$1" = x ] && [ "\$2" = -- ]; then
    shift 2
    export MORK_MEASURE_LOCK='$measuring/measure.lock'
    export TEST_OTHERS_PERCENT="\${TEST_HARNESS_BUILD_OTHERS:-100}"
    export TEST_QUIET_WAIT_SECONDS=60
    export MORK_STAMP_SYS='$work/cpus-powersave'
    export TEST_REAL_HARNESS='$real_harness'
    exec "\$@"
fi
exit 99
EOF
    cat > "$measuring/bin/cargo" << EOF
#!/bin/sh
set -eu
case "\$CARGO_TARGET_DIR" in
    */wait)
        mkdir -p "\$CARGO_TARGET_DIR/debug"
        cat > "\$CARGO_TARGET_DIR/debug/mork-harness" << 'HARNESS'
#!/bin/sh
set -eu
if [ "\${1:-}" = wait-quiet ]; then
    flock -x 9
    echo "wait-quiet \$*" >> '$measuring/cargo.log'
    exit 0
fi
exec "\$TEST_REAL_HARNESS" "\$@"
HARNESS
        chmod +x "\$CARGO_TARGET_DIR/debug/mork-harness"
        echo "bootstrap \$(git rev-parse HEAD)" >> '$measuring/cargo.log'
        ;;
    *)
        if [ -n "\${TEST_HARNESS_BUILD_READY:-}" ]; then
            echo ready > "\$TEST_HARNESS_BUILD_READY"
            exec sleep 60
        fi
        echo "build \$(git rev-parse HEAD) \$*" >> '$measuring/cargo.log'
        ;;
esac
EOF
    printf '%s\n' "PATH='$measuring/bin':\$PATH" > "$deploying/target/.profile"
}
chmod +x "$measuring/bin/mise" "$measuring/bin/cargo"
# suite_measure <the suite's status>: suite-measure.sh against the stand-in target.
suite_measure() {
    env PATH="$deploying/bin:$PATH" MORK_OUT="$measuring/out" MORK_SUITE_HOST=target MORK_SUITE_DIR=suite \
        TEST_SUITE_STATUS="$1" "$measuring/checkout/scripts/suite-measure.sh"
}
# measured_with <exit wanted> <what> <the suite's status> <a line its output holds>
measured_with() {
    status=0
    suite_measure "$3" > "$work/out" 2>&1 || status=$?
    [ "$status" -eq "$1" ] || { echo "measure-test: $2 exited $status, not $1:" >&2; cat "$work/out" >&2; failed=1; }
    grep -qxF -- "$4" "$work/out" || { echo "measure-test: $2 did not say '$4':" >&2; cat "$work/out" >&2; failed=1; }
}
measured_with "$void" "a void run on the measuring host" "$void" "the suite at $measured_commit"
# The lock held here, the run says it waits; let go, it runs. Its lines come through a fifo, read up to
# the wait and then to their end, so nothing here waits on time.
exec 7>> "$target_checkout/.git/suite-measure.lock"
flock 7
mkfifo "$measuring/lines"
suite_measure 1 > "$measuring/lines" 2>&1 7>&- &
measuring_pid=$!
stop_on_exit "$measuring_pid"
exec 6< "$measuring/lines"
waited=no
while IFS= read -r line <&6; do
    case $line in "suite-measure: waiting"*) waited=yes; break ;; esac
done
flock -u 7
cat <&6 > "$work/out"
exec 6<&- 7>&-
status=0
wait "$measuring_pid" || status=$?
if [ "$waited" != yes ] || [ "$status" -ne 1 ] || ! grep -qxF "the suite at $measured_commit" "$work/out"; then
    echo "measure-test: a run behind a held lock waited $waited and exited $status, not yes and 1:" >&2
    cat "$work/out" >&2
    failed=1
fi
# --harness-build measures an older commit (which predates suite-measure.sh) in a temporary worktree
# and target dir, records a stamp against that worktree, judges void conditions, and leaves the
# measuring checkout clean.
status=0
env PATH="$deploying/bin:$PATH" MORK_OUT="$measuring/out" MORK_SUITE_HOST=target MORK_SUITE_DIR=suite \
    "$measuring/checkout/scripts/suite-measure.sh" --harness-build "$base_commit" > "$work/out" 2>&1 || status=$?
[ "$status" -eq 0 ] \
    || { echo "measure-test: --harness-build on an older commit exited $status:" >&2; cat "$work/out" >&2; failed=1; }
for label in \
    "dev cold (ceiling 10 s):" \
    "dev warm (ceiling 2 s):" \
    "release cold (ceiling 15 s):" \
    "commit $base_commit" \
    "changes clean" \
    "governor powersave" \
    "the run held $measuring/measure.lock exclusively"; do
    grep -qF -- "$label" "$work/out" \
        || { echo "measure-test: --harness-build output missing '$label':" >&2; cat "$work/out" >&2; failed=1; }
done
for want in \
    "bootstrap $measured_commit" \
    "wait-quiet wait-quiet harness build 100 60 $measuring/measure.lock" \
    "build $base_commit build --quiet -p mork-harness" \
    "build $base_commit build --quiet -p mork-harness --release"; do
    grep -qxF -- "$want" "$measuring/cargo.log" \
        || { echo "measure-test: --harness-build cargo log missing '$want':" >&2; cat "$measuring/cargo.log" >&2; failed=1; }
done
if [ -n "$(git -C "$target_checkout" status --porcelain)" ] \
    || [ "$(git -C "$target_checkout" worktree list --porcelain | grep -c '^worktree ')" -ne 1 ]; then
    echo "measure-test: --harness-build left $target_checkout dirty or kept a temporary worktree" >&2
    failed=1
fi
# A busy --harness-build run is judged void (exit 3) and still prints its stamp and cleans up.
status=0
env PATH="$deploying/bin:$PATH" MORK_OUT="$measuring/out" MORK_SUITE_HOST=target MORK_SUITE_DIR=suite \
    TEST_HARNESS_BUILD_OTHERS=-1 \
    "$measuring/checkout/scripts/suite-measure.sh" --harness-build "$base_commit" > "$work/out" 2>&1 || status=$?
[ "$status" -eq "$void" ] \
    || { echo "measure-test: busy --harness-build exited $status, not $void:" >&2; cat "$work/out" >&2; failed=1; }
for label in \
    "commit $base_commit" \
    "harness build is void, neither pass nor fail: other processes used more than -1 % of the machine's CPU; run it again"; do
    grep -qF -- "$label" "$work/out" \
        || { echo "measure-test: busy --harness-build output missing '$label':" >&2; cat "$work/out" >&2; failed=1; }
done
# A signal (HUP, INT, TERM) during --harness-build cleans up the worktree and temp dir and exits 128+n unjudged.
mkdir -p "$measuring/tmp"
for sig_pair in HUP:129 INT:130 TERM:143; do
    sig_name=${sig_pair%%:*}
    sig_want=${sig_pair##*:}
    sig_ready=$measuring/sig-ready-$sig_name
    rm -f "$sig_ready"
    mkfifo "$sig_ready"
    setsid env --default-signal=HUP --default-signal=INT --default-signal=TERM \
        PATH="$measuring/bin:$PATH" TMPDIR="$measuring/tmp" MORK_MEASURE_LOCK="$measuring/measure.lock" \
        TEST_OTHERS_PERCENT=100 TEST_QUIET_WAIT_SECONDS=60 MORK_STAMP_SYS="$work/cpus-powersave" \
        TEST_REAL_HARNESS="$real_harness" TEST_HARNESS_BUILD_READY="$sig_ready" \
        "$target_checkout/scripts/suite-measure.sh" --run-harness-build "$base_commit" > "$work/out" 2>&1 &
    sig_pid=$!
    stop_on_exit "$sig_pid"
    read -r _ < "$sig_ready"
    kill -s "$sig_name" -"$sig_pid"
    status=0
    wait "$sig_pid" || status=$?
    if [ "$status" -ne "$sig_want" ]; then
        echo "measure-test: --harness-build on $sig_name exited $status, not $sig_want:" >&2
        cat "$work/out" >&2
        failed=1
    fi
    if grep -qE 'is void|the run held' "$work/out"; then
        echo "measure-test: --harness-build on $sig_name printed a verdict:" >&2
        cat "$work/out" >&2
        failed=1
    fi
    if [ "$(git -C "$target_checkout" worktree list --porcelain | grep -c '^worktree ')" -ne 1 ] \
        || [ -n "$(ls -A "$measuring/tmp")" ]; then
        echo "measure-test: --harness-build on $sig_name leaked its worktree or temp dir" >&2
        failed=1
    fi
done
: > "$target_checkout/stray"
measured_with 2 "a run in a checkout with a file of its own" 0 \
    "suite-measure: not started: $target_checkout has changes of its own, so nothing is measured"

exit "$failed"
