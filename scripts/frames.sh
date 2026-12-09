# shellcheck shell=bash disable=SC2034,SC2154 # the scripts that source this use its variables, and source env.sh first, which sets the ones it reads
# What the frame runs share (frame.sh, frame-unsynced.sh, crowd.sh, dig.sh, doll-close.sh, doll-grounded.sh,
# ui-screen.sh), sourced after env.sh: one visit in the windowed client against a local server, judged under
# D-NBONQOCRU2UWE2FN's gates and reported under the run's stamp. pitch.sh, which judges no frames, shoots its
# visit with the same frames_shoot, and measure-test.sh sources it to prove frames_judge. It sources budget.sh for
# each of them.
#
# frames_run <name> <content set> <ticks|window> <synced|unsynced> [client arguments...]
#
# The server and the client both run on the content set. A run of <ticks> listens to that many server
# ticks and reads its figures over the whole visit; a `window` run reads them over the measured window
# of a set whose last viewpoint carries `measure` (client/src/measure.h), whose close ends the visit.
#
# frames_watched=1, set before the call, has a headless player join first, idle where the server spawns
# it, so that the windowed client draws it as another player. That player has no orderly stop: it is
# stopped once the windowed client is done, and the server waits for its session to be counted lost
# after the set's idle_timeout_ms.
#
# Every viewpoint is shot while the session is held (frames_held): the windowed client keeps it while
# its camera flies the path and it draws actors.
#
# A synced run waits for the screen's refresh, as play does; its frames are judged against that
# refresh. An unsynced run turns the wait off, to measure a load heavier than a refresh holds; with no
# refresh to judge by, its frames are judged against the work in them, which a throttled screen
# would leave far behind.
#
# A run on a real display needs MORK_DISPLAY; a run without one falls back to a software renderer,
# which measures nothing of the GPU, so it is refused unless MORK_SOFTWARE_RENDER=1 asks for it
# (env.sh's display_needed), and its stamp says so. A software renderer on a real display is refused
# too.
#
# A run measures when budget.sh's budget_run_measures says so, by its name: one of the measurements
# bundle-run.sh names, not drawn in software. The void rule holds such a run (the harness's,
# B-AHDLGENGYCIIONZC): it waits for a quiet host before it starts, and is void (exit 3) when its stamp
# does not hold, other processes' share passed TEST_OTHERS_PERCENT, its window was short or never
# opened, or, on a measured run (MORK_MEASURE_LOCK held exclusively), its governor is not powersave or
# a compositor ran. That verdict comes before anything fails the run, its client's failure and its
# frames' gates among them, so that a measurement that did not hold reads as void, to be run again,
# never as a failed workload (frames_judge). A run that measures nothing, evidence such as doll-close
# or a software run, is stamped and neither waited for nor judged: its failure is its own, and a stamp
# the machine left refused fails nothing there.

. "$here/scripts/budget.sh"

# Enough frames at any refresh rate for the 99th percentile to rest on more than a handful.
frames_standing_ticks=600
# A run is ended past this, plus a second a tick: the server ticks at least once a second, and the
# client gives up on its own once its content's visit.timeout_ms has passed beyond its ticks.
frames_guard_base_seconds=120
# What a window run is given in place of its ticks: the longest a measured viewpoint may hold the
# camera, waiting for the view, warming up and measuring (core/src/content/view.rs, MAX_MEASURE_MS).
frames_window_guard_seconds=240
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
# instrument that went quiet. The timings among them are taken on every frame.
frames_reported='mark launch-to-init:
mark content-footprint:
mark content-load:
mark launch-to-first-frame:
mark connect-to-first-chunk:
mark connect-to-near-meshed:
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
timing frame [
timing frame-interval [
timing draw [
timing visit [
timing pump [
timing actors-pump [
timing actors-script [
timing ui [
untimed gpu frames:'
# The timings taken only when there is work for them: a visit always has some, as the world is
# meshed and the UI's script runs as it loads, but a measured window held on a still view may not.
frames_reported_on_work='timing mesh-job [
timing ui-script ['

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

# frames_shoot <name> <seconds> [client arguments...]: one visit in the windowed client, ended within
# <seconds>, which shoots its last frame to <name>.png in the run folder and every viewpoint of its content
# into <name>-viewpoints there, emptied first, logging to <name>-client.log (frames_client_log). The client
# draws the actors from the unpacked asset packs, which must be there. Returns the client's status.
frames_shoot() {
    assets_needed "$1"
    frames_client_log=$run_dir/$1-client.log
    frames_viewpoints=$run_dir/$1-viewpoints
    frames_shoot_seconds=$2
    frames_shoot_last=$run_dir/$1.png
    shift 2
    rm -rf -- "$frames_viewpoints"
    mkdir -p "$frames_viewpoints"
    window_client "$frames_client_log" "$frames_shoot_seconds" --ui-clicks trust --shot "$frames_shoot_last" \
        --viewpoint-shots "$frames_viewpoints" "$@"
}

# Ticks the watched player asks for: more than any run lasts, as it is stopped, not ended.
frames_watched_ticks=1000000

# frames_held: fails, saying why, unless the client of the last frames_shoot shot a viewpoint and shot
# each while its session was held: the actors are placed by the session's pump, which a shot after the
# session ended would not show.
frames_held() {
    grep -q '^shot: viewpoint ' "$frames_client_log" || frames_fail "the client shot no viewpoint"
    ! grep -q '^shot: viewpoint .*, session ended$' "$frames_client_log" \
        || frames_fail "a viewpoint was shot after the session ended, its actors placed about an earlier eye"
}

frames_run() {
    frames_name=$1 frames_set=$2 frames_ticks=$3 frames_sync=$4
    shift 4
    display_needed "$frames_name"
    frames_content=$(content_dir "$frames_set") || exit 1
    case "$frames_ticks" in
        window) frames_guard=$((frames_guard_base_seconds + frames_window_guard_seconds)) ;;
        *[!0-9]* | "") echo "frames_run: '$frames_ticks' is neither a count of ticks nor window" >&2; exit 2 ;;
        *)
            frames_guard=$((frames_guard_base_seconds + frames_ticks))
            set -- --ticks "$frames_ticks" "$@"
            ;;
    esac
    mkdir -p "$run_dir"
    cd "$here" || exit 1
    frames_wait "$frames_name"
    frames_stamp=$run_dir/$frames_name.stamp
    harness stamp begin "$frames_stamp" release $$ "$(client_identity linux)" "$(server_identity linux)"

    frames_sessions=1
    [ "${frames_watched:-0}" != 1 ] || frames_sessions=2
    server_start "$run_dir/$frames_name-server.log" "$frames_guard" "$frames_set" "$frames_sessions"
    if [ "${frames_watched:-0}" = 1 ]; then
        player_join "$run_dir/$frames_name-watched.log" "$frames_guard" "$frames_content" --ticks "$frames_watched_ticks"
        frames_watched_pid=$player_pid
    fi

    case "$frames_sync" in
        synced) unset vblank_mode ;;
        # Mesa's switch for the wait on the screen's refresh.
        unsynced) vblank_mode=0; export vblank_mode ;;
        *) echo "frames_run: '$frames_sync' is neither synced nor unsynced" >&2; exit 2 ;;
    esac
    # The visit ends in a shot, which is what makes the windowed client quit on its own, once its
    # camera has flown content's viewpoints and shot each of them.
    frames_status=0
    frames_shoot "$frames_name" "$frames_guard" --content "$frames_content" "$@" "$address" || frames_status=$?
    if [ "$frames_status" -eq 124 ] && [ "$frames_ticks" = window ]; then
        echo "the client outlived its guard of $frames_guard s; does content's measure outlast MAX_MEASURE_MS, or its visit.timeout_ms $frames_guard_base_seconds s?" >&2
    elif [ "$frames_status" -eq 124 ]; then
        echo "the client outlived its guard of $frames_guard s; is content's visit.timeout_ms longer than $frames_guard_base_seconds s?" >&2
    fi
    if [ "${frames_watched:-0}" = 1 ]; then
        kill "$frames_watched_pid" 2> /dev/null || true
        wait "$frames_watched_pid" 2> /dev/null || true
    fi
    frames_server_end "$frames_status"
    if [ "$frames_server_status" -ne 0 ]; then
        echo "the server ended with status $frames_server_status" >&2
        frames_status=$frames_server_status
    fi
    frames_judge "$frames_name" "$frames_stamp" "$frames_status"
}

# frames_server_end <client status>: ends the run's server (server_pid) before its stamp does, as its
# CPU time counts in the run's own only once it has ended, and sets frames_server_status. After a
# client that passed, it waits for the server, and frames_server_status is the server's; a client
# that failed leaves it waiting on its session, so it is stopped, and frames_server_status is 0, the
# client's failure being the run's.
frames_server_end() {
    frames_server_status=0
    if [ "$1" -eq 0 ]; then
        wait "$server_pid" || frames_server_status=$?
    else
        kill "$server_pid" 2> /dev/null || true
        wait "$server_pid" || true
    fi
}

# frames_judge <name> <stamp> <status>: frames_run's verdict, once its client and server have ended,
# <status> being the one the run would exit with. Its stamp is ended (`harness stamp-end`) and its
# numbers reported under it, and the run is judged void (frames_verdict) before anything fails it:
# a run whose measurement did not hold is void whatever its client or its frames did. A run that
# counts then fails as its client or server did, or by the gates on its frames (frames_gates); so
# does a run that is not judged. A stamp the run itself left unable to end, an instrument failure,
# fails it at once.
frames_judge() {
    harness stamp-end "$2" $$ "$3" "$frames_client_log" "$render_path" || exit $?
    # A window run's own reasons to be void: a window that never opened, or one whose view did not
    # stay whole, or that closed short of the frames a p99 needs, whatever the client did after. A
    # window not reported at all is a gate's to fail.
    frames_void_why=""
    frames_window=""
    if [ "$frames_ticks" = window ]; then
        frames_window=$(grep -m1 '^window: ' "$frames_client_log" || true)
        case "$frames_window" in
            "") ;;
            "window: none"*) frames_void_why="its measured window never opened: ${frames_window#window: none, }" ;;
            *)
                case "$frames_window" in
                    *"; not whole at close"*) frames_void_why="the view was not whole as its measured window closed" ;;
                esac
                case "$frames_window" in
                    *"; short of "*)
                        frames_void_why="${frames_void_why:+$frames_void_why, and }its measured window closed short of ${frames_window##*; short of }"
                        ;;
                esac
                ;;
        esac
    fi

    cat "$2"
    grep -E '^(display|window|actors): ' "$frames_client_log" || true
    grep -F -- "$frames_reported
$frames_reported_on_work" "$frames_client_log" || true
    echo "server:"
    grep -v '^listening ' "$run_dir/$1-server.log" || true
    frames_verdict "$1" "$2" "$frames_void_why"
    [ "$3" -eq 0 ] || { cat "$frames_client_log" >&2; exit "$3"; }
    frames_gates
}

# frames_gates: the gates frames_run's frames must pass once its verdict has not voided it; each that
# does not fails the run (frames_fail): every line the run reports is there, the GPU timed its frames,
# on a real display the frames came as their sync says, and every viewpoint was shot while the session
# was held (frames_held).
frames_gates() {
    [ "$frames_ticks" != window ] || [ -n "$frames_window" ] || frames_fail "the client reported no window"
    frames_wanted_all=$frames_reported
    [ "$frames_ticks" = window ] || frames_wanted_all="$frames_reported
$frames_reported_on_work"
    frames_old_ifs=$IFS
    IFS='
'
    set -f
    for frames_wanted in $frames_wanted_all; do
        grep -qF -- "$frames_wanted" "$frames_client_log" || frames_fail "the client did not report '$frames_wanted'"
    done
    set +f
    IFS=$frames_old_ifs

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
    frames_held
}

# frames_wait <name>: before a drawing run's stamp begins. A run that measures (budget_run_measures)
# waits for a quiet host (budget_run_wait); one that measures nothing does not.
frames_wait() {
    ! budget_run_measures "$1" || budget_run_wait "$1"
}

# frames_verdict <name> <stamp> <why>: once a drawing run's stamp has ended and its numbers are out.
# A run that measures (budget_run_measures) is void (exit 3) by `harness run-verdict`'s rules, or for
# <why>, the run's own reason, empty for none, or, on a measured run, for a compositor between its
# frames and the screen (C2); otherwise it counts. A run that measures nothing is not judged, and
# says any such reason it has.
frames_verdict() {
    frames_why=$3
    if harness measured "${MORK_MEASURE_LOCK:-}"; then
        case "$render_path" in
            *"compositor on"*) frames_why="${frames_why:+$frames_why; }a compositor ran on the measured display" ;;
        esac
    fi
    if budget_run_measures "$1"; then
        harness run-verdict "$1" "$2" "$frames_why" || exit $?
    elif [ -n "$frames_why" ]; then
        echo "$1 is not judged, as it measures nothing: $frames_why"
    fi
}
