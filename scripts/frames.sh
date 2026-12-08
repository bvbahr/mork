# What the frame runs share (frame.sh, frame-unsynced.sh, crowd.sh, dig.sh, doll-close.sh, doll-grounded.sh,
# ui-screen.sh), sourced after env.sh: one visit in the windowed client against a local server, judged under
# D-NBONQOCRU2UWE2FN's gates and reported under the run's stamp.
#
# frames_run <name> <ticks> <synced|unsynced> [client arguments...]
#
# A synced run waits for the screen's refresh, as play does; its frames are judged against that
# refresh. An unsynced run turns the wait off, to measure a load heavier than a refresh holds; with no
# refresh to judge by, its frames are judged against the work in them, which a throttled screen
# would leave far behind.
#
# A run on a real display needs MORK_DISPLAY; a run without one falls back to a software renderer,
# which measures nothing of the GPU, so it is refused unless MORK_SOFTWARE_RENDER=1 asks for it, and
# its stamp says so. A software renderer on a real display is refused too.
#
# Two settings, set before the call, change the run's world: frames_set names the content set the server
# and every client of the run take (base by default), and frames_watched=1 has a headless player join first,
# idle where the server spawns it, so that the windowed client draws it as another player. The headless
# client has no orderly stop: it is stopped once the windowed client is done, and the server waits for its
# session to be counted lost after the set's idle_timeout_ms.
#
# Every viewpoint is shot while the session is held: the actors are placed about the camera's eye by the
# session's pump, which a shot after the session ended would not show.

# Enough frames at any refresh rate for the 99th percentile to rest on more than a handful.
frames_standing_ticks=600
# A run is ended past this, plus a second a tick: the server ticks at least once a second, and the
# client gives up on its own once its content's visit.timeout_ms has passed beyond its ticks.
frames_guard_base_seconds=120
# Frames the GPU may leave untimed, in percent: the first, and those whose results were still out
# when the client shut down, are a handful of a run's hundreds.
frames_untimed_percent_limit=5
# How much slower than the refresh, or than the work in them, the frames may come at their median,
# in tenths.
frames_interval_tenths_limit=15
# An unsynced run whose work takes at most this much of a refresh, in tenths, must bring its frames
# in at most this much of one: a wait on the refresh would hold them to a whole one.
frames_unsynced_work_tenths=8
frames_unsynced_interval_tenths=9
# The renderers that draw on the CPU, as Mesa names them in the `gpu ` line.
frames_software_renderers='llvmpipe|softpipe|swrast'

# The starts of the lines a run reports, one a line. Each must be there: a missing one is an
# instrument that went quiet.
frames_reported='mark launch-to-init:
mark content-footprint:
mark content-load:
mark launch-to-first-frame:
mark connect-to-first-chunk:
mark connect-to-near-view:
mark connect-to-playable:
memory process frozen:
memory ui frozen:
memory content frozen:
memory session frozen:
timing gpu [
timing gpu-upload [
timing gpu-actors [
timing gpu-terrain [
timing terrain-upload [
timing mesh-job [
timing frame [
timing frame-interval [
timing draw [
timing visit [
timing pump [
timing actors-pump [
timing actors-script [
timing ui [
timing ui-script [
untimed gpu frames:'

frames_fail() {
    echo "$1" >&2
    cat "$frames_client_log" >&2
    exit 1
}

# frames_p50 <timing>: the bounds of the timing's median in the client's log, in microseconds, as
# `<low> <high>`. `timing <name> [<clock>]: p50 <low>..<high> ...`.
frames_p50() {
    awk -v name="$1" '$1 == "timing" && $2 == name { split($0, p, /p50 /); split(p[2], b, /[. ]+/); print b[1], b[2] }' \
        "$frames_client_log"
}

# How long the watched player has to join, in seconds.
frames_watched_join_seconds=30
# Ticks the watched player asks for: more than any run lasts, as it is stopped, not ended.
frames_watched_ticks=1000000

# frames_watched_join: starts the watched headless player against the server at $address, and returns
# once it has joined, so that it takes the first seat. Sets frames_watched_pid; it is stopped when the
# script exits.
frames_watched_join() {
    frames_watched_log=$run_dir/$frames_name-watched.log
    frames_watched_player=$(player_folder "$frames_watched_log")
    rm -rf -- "$frames_watched_player"
    timeout "$frames_guard" "$(client_binary linux)" --content "$frames_content" --player "$frames_watched_player" \
        --ticks "$frames_watched_ticks" "$address" > "$frames_watched_log" 2>&1 &
    frames_watched_pid=$!
    stop_on_exit "$frames_watched_pid"
    for _ in $(seq "$((frames_watched_join_seconds * 10))"); do
        grep -q '^joined: ' "$frames_watched_log" && return 0
        kill -0 "$frames_watched_pid" 2> /dev/null || break
        sleep 0.1
    done
    echo "the watched player did not join within $frames_watched_join_seconds s:" >&2
    cat "$frames_watched_log" >&2
    exit 1
}

frames_run() {
    frames_name=$1 frames_ticks=$2 frames_sync=$3
    shift 3
    if [ -z "${MORK_DISPLAY:-}" ] && [ "${MORK_SOFTWARE_RENDER:-}" != 1 ]; then
        echo "$frames_name measures the GPU: set MORK_DISPLAY, or MORK_SOFTWARE_RENDER=1 for a software run" >&2
        exit 2
    fi
    [ -f "$assets_dir/.unpacked" ] \
        || { echo "$frames_name: no unpacked assets in $assets_dir; mise run test unpacks them" >&2; exit 1; }
    mkdir -p "$run_dir"
    cd "$here"
    frames_stamp=$run_dir/$frames_name.stamp
    "$here/scripts/stamp.sh" begin "$frames_stamp" release $$ "$(client_identity linux)" "$(server_identity linux)"

    frames_guard=$((frames_guard_base_seconds + frames_ticks))
    frames_content=$(content_dir "${frames_set:-base}")
    frames_sessions=1
    [ "${frames_watched:-0}" != 1 ] || frames_sessions=2
    server_start "$run_dir/$frames_name-server.log" "$frames_guard" "${frames_set:-base}" "$frames_sessions"
    [ "${frames_watched:-0}" != 1 ] || frames_watched_join

    frames_client_log=$run_dir/$frames_name-client.log
    case "$frames_sync" in
        synced) unset vblank_mode ;;
        # Mesa's switch for the wait on the screen's refresh.
        unsynced) vblank_mode=0; export vblank_mode ;;
        *) echo "frames_run: '$frames_sync' is neither synced nor unsynced" >&2; exit 2 ;;
    esac
    # The visit ends in a shot, which is what makes the windowed client quit on its own, once its
    # camera has flown content's viewpoints and shot each of them.
    frames_viewpoints=$run_dir/$frames_name-viewpoints
    rm -rf -- "$frames_viewpoints"
    mkdir -p "$frames_viewpoints"
    frames_status=0
    window_client "$frames_client_log" "$frames_guard" --ui-clicks trust --ticks "$frames_ticks" --shot "$run_dir/$frames_name.png" \
        --viewpoint-shots "$frames_viewpoints" --content "$frames_content" "$@" "$address" || frames_status=$?
    if [ "$frames_status" -eq 124 ]; then
        echo "the client outlived its guard of $frames_guard s; is content's visit.timeout_ms longer than $frames_guard_base_seconds s?" >&2
    fi
    [ "$frames_status" -eq 0 ] || { cat "$frames_client_log" >&2; exit "$frames_status"; }
    if [ "${frames_watched:-0}" = 1 ]; then
        kill "$frames_watched_pid" 2> /dev/null || true
        wait "$frames_watched_pid" 2> /dev/null || true
    fi
    wait "$server_pid"

    frames_old_ifs=$IFS
    IFS='
'
    set -f
    for frames_wanted in $frames_reported; do
        grep -qF -- "$frames_wanted" "$frames_client_log" || frames_fail "the client did not report '$frames_wanted'"
    done
    set +f
    IFS=$frames_old_ifs
    grep -q '^shot: viewpoint ' "$frames_client_log" || frames_fail "the client shot no viewpoint"
    ! grep -q '^shot: viewpoint .*, session ended$' "$frames_client_log" \
        || frames_fail "a viewpoint was shot after the session ended, its actors placed about an earlier eye"

    # `timing gpu [gpu timer]: ... <counted> counted` and `untimed gpu frames: <untimed> of <frames>`.
    frames_gpu_counted=$(awk '/^timing gpu \[/ { print $(NF - 1) }' "$frames_client_log")
    frames_untimed=$(awk '/^untimed gpu frames: / { print $4 }' "$frames_client_log")
    frames_count=$(awk '/^untimed gpu frames: / { print $6 }' "$frames_client_log")
    [ "$((frames_gpu_counted + frames_untimed))" -le "$frames_count" ] \
        || frames_fail "the GPU timed $frames_gpu_counted frames and left $frames_untimed untimed, of only $frames_count"
    [ "$((frames_untimed * 100))" -le "$((frames_count * frames_untimed_percent_limit))" ] \
        || frames_fail "the GPU left $frames_untimed of $frames_count frames untimed, past $frames_untimed_percent_limit%"

    if [ -n "${MORK_DISPLAY:-}" ]; then
        ! grep -m1 '^gpu ' "$frames_client_log" | grep -Eq "$frames_software_renderers" \
            || frames_fail "X display $MORK_DISPLAY draws with a software renderer"
        frames_refresh_hz=$(display_refresh_hz)
        [ -n "$frames_refresh_hz" ] || frames_fail "xrandr does not say the refresh rate of X display $MORK_DISPLAY"
        if [ "$frames_sync" = synced ]; then
            frames_interval_us=$(frames_p50 frame-interval | awk '{ print $1 }')
            awk -v us="$frames_interval_us" -v hz="$frames_refresh_hz" -v tenths="$frames_interval_tenths_limit" \
                'BEGIN { exit !(us * hz <= 1e6 * tenths / 10) }' \
                || frames_fail "frames came every $frames_interval_us us at their median, slower than $frames_interval_tenths_limit tenths of a $frames_refresh_hz Hz refresh"
        else
            # Upper bounds throughout, so that neither side of a comparison is given its bucket's slack.
            frames_interval_us=$(frames_p50 frame-interval | awk '{ print $2 }')
            # The slower of the GPU's frame, its uploads included, and the main thread's.
            frames_work_us=$({ frames_p50 gpu; frames_p50 frame; } | awk '$2 > most { most = $2 } END { print most }')
            awk -v us="$frames_interval_us" -v work="$frames_work_us" -v tenths="$frames_interval_tenths_limit" \
                'BEGIN { exit !(us * 10 <= work * tenths) }' \
                || frames_fail "frames came every $frames_interval_us us at their median, slower than $frames_interval_tenths_limit tenths of the $frames_work_us us of work in them"
            # Work that leaves a refresh room for the wait shows whether the wait was off: the frames
            # must then beat the refresh. Heavier work hides it, and the run says so.
            if awk -v work="$frames_work_us" -v hz="$frames_refresh_hz" -v tenths="$frames_unsynced_work_tenths" \
                'BEGIN { exit !(work * hz * 10 <= 1e6 * tenths) }'; then
                awk -v us="$frames_interval_us" -v hz="$frames_refresh_hz" -v tenths="$frames_unsynced_interval_tenths" \
                    'BEGIN { exit !(us * hz * 10 <= 1e6 * tenths) }' \
                    || frames_fail "frames came every $frames_interval_us us at their median, not faster than a $frames_refresh_hz Hz refresh: the wait on it was not turned off"
                echo "unsynced: frames beat the $frames_refresh_hz Hz refresh"
            else
                echo "unsynced: the $frames_work_us us of work fills most of a $frames_refresh_hz Hz refresh, so the frames cannot show the wait was off"
            fi
        fi
    fi

    # The numbers are reported only under a complete stamp.
    "$here/scripts/stamp.sh" end "$frames_stamp" $$ draws "$frames_client_log" "$render_path"
    cat "$frames_stamp"
    grep -E '^actors: ' "$frames_client_log" || true
    grep -F -- "$frames_reported" "$frames_client_log"
    echo "server:"
    grep -v '^listening ' "$run_dir/$frames_name-server.log"
}
