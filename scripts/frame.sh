#!/bin/sh
# The standing frame scenario: one long visit in the windowed client, which reports what the frame
# budgets (D-CBCY4M2MH23FPM7A) are judged on. `frame.sh [ticks]`. It reports, under the run's stamp,
# the GPU and CPU time of the frames, the client's memory at each block's freeze and its wall-time
# marks. It draws what the client draws today, so it measures the instruments as much as the frames.
#
# It runs on the X display MORK_DISPLAY names. A software renderer measures nothing of the GPU, so a
# run without one is refused unless MORK_SOFTWARE_RENDER=1 asks for it, and its stamp says so.
# A run fails, rather than report numbers that mean nothing, when the GPU timed too few frames, or
# when on a real display the frames came slower than the screen refreshes.
set -eu
. "$(dirname "$0")/env.sh"
# Enough frames at any refresh rate for the 99th percentile to rest on more than a handful.
ticks=${1:-600}
# A run is ended past this, plus a second a tick: the server ticks at least once a second, and the
# client gives up on its own once its content's visit.timeout_ms has passed beyond its ticks.
guard_base_seconds=120
# Frames the GPU may leave untimed, in percent: the first, and those whose results were still out
# when the client shut down, are a handful of a run's hundreds.
untimed_percent_limit=5
# How much slower than the screen's refresh the frames may come at their median, in tenths.
interval_tenths_limit=15

if [ -z "${MORK_DISPLAY:-}" ] && [ "${MORK_SOFTWARE_RENDER:-}" != 1 ]; then
    echo "frame.sh measures the GPU: set MORK_DISPLAY, or MORK_SOFTWARE_RENDER=1 for a software run" >&2
    exit 2
fi
mkdir -p "$run_dir"
cd "$here"
stamp=$run_dir/frame.stamp
"$here/scripts/stamp.sh" begin "$stamp" release $$ "$(client_identity linux)" "$(server_identity linux)"

guard_seconds=$((guard_base_seconds + ticks))
server_start "$run_dir/frame-server.log" "$guard_seconds"

client_log=$run_dir/frame-client.log
# The visit ends in a shot, which is what makes the windowed client quit on its own.
status=0
window_client "$client_log" "$guard_seconds" --ticks "$ticks" --shot "$run_dir/frame.png" "$address" || status=$?
if [ "$status" -eq 124 ]; then
    echo "the client outlived its guard of $guard_seconds s; is content's visit.timeout_ms longer than $guard_base_seconds s?" >&2
fi
[ "$status" -eq 0 ] || { cat "$client_log" >&2; exit "$status"; }
wait "$server_pid"

fail() {
    echo "$1" >&2
    cat "$client_log" >&2
    exit 1
}

# The starts of the lines a run reports, one a line. Each must be there: a missing one is an
# instrument that went quiet.
reported='mark launch-to-init:
mark launch-to-first-frame:
mark connect-to-first-chunk:
mark connect-to-playable:
memory process frozen:
memory session frozen:
timing gpu [
timing frame [
timing frame-interval [
timing draw [
timing visit [
timing pump [
untimed gpu frames:'
newline='
'
old_ifs=$IFS
IFS=$newline
set -f
for wanted in $reported; do
    grep -qF -- "$wanted" "$client_log" || fail "the client did not report '$wanted'"
done
set +f
IFS=$old_ifs

# `timing gpu [gpu timer]: ... <counted> counted` and `untimed gpu frames: <untimed> of <frames>`.
gpu_counted=$(awk '/^timing gpu \[/ { print $(NF - 1) }' "$client_log")
untimed=$(awk '/^untimed gpu frames: / { print $4 }' "$client_log")
frames=$(awk '/^untimed gpu frames: / { print $6 }' "$client_log")
[ "$((gpu_counted + untimed))" -le "$frames" ] \
    || fail "the GPU timed $gpu_counted frames and left $untimed untimed, of only $frames"
[ "$((untimed * 100))" -le "$((frames * untimed_percent_limit))" ] \
    || fail "the GPU left $untimed of $frames frames untimed, past $untimed_percent_limit%"

if [ -n "${MORK_DISPLAY:-}" ]; then
    refresh_hz=$(display_refresh_hz)
    [ -n "$refresh_hz" ] || fail "xrandr does not say the refresh rate of X display $MORK_DISPLAY"
    # `timing frame-interval [wall]: p50 <low>..<high> ...`, in microseconds.
    interval_us=$(awk '/^timing frame-interval \[/ { split($5, p50, /\.\./); print p50[1] }' "$client_log")
    awk -v us="$interval_us" -v hz="$refresh_hz" -v tenths="$interval_tenths_limit" \
        'BEGIN { exit !(us * hz <= 1e6 * tenths / 10) }' \
        || fail "frames came every $interval_us us at their median, slower than $interval_tenths_limit tenths of a $refresh_hz Hz refresh"
fi

# The numbers are reported only under a complete stamp.
"$here/scripts/stamp.sh" end "$stamp" $$ draws "$client_log" "$render_path"
cat "$stamp"
grep -F -- "$reported" "$client_log"
echo "server:"
grep -v '^listening ' "$run_dir/frame-server.log"
