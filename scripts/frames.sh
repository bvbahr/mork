# shellcheck shell=bash disable=SC2034,SC2154 # the scripts that source this use its variables, and source env.sh first, which sets the ones it reads
# What the frame runs share (frame.sh, frame-unsynced.sh, frame-players.sh, crowd.sh, darkened.sh, dig.sh,
# doll-grounded.sh, glow.sh, sky.sh, ui-screen.sh), sourced after env.sh: one visit in the windowed client against a local server,
# judged under D-NBONQOCRU2UWE2FN's gates and reported under the run's stamp. pitch.sh and walkers.sh, which judge no
# frames, seat the players they watch with frames_seat and shoot their visit with the same frames_shoot, and
# measure-test.sh sources it to prove frames_judge. It sources budget.sh for each of them.
#
# frames_run <name> <content set> <ticks|window> <synced|unsynced> [client arguments...]
#
# The server and the client both run on the content set. A run of <ticks> listens to that many server
# ticks and reads its figures over the whole visit; a `window` run reads them over the measured window
# of a set whose last viewpoint carries `measure` (client/src/measure.h), whose close ends the visit.
#
# frames_seats, an array set before the call, has a headless player join first for each of its elements,
# in order, each taking the next seat the server spawns at and playing as that element's client arguments
# say, words split at spaces (--pitch, --hold, --pace, --hand, --break-every, --place-every; an empty one
# stands idle), so that the windowed client, joining last, draws them as other players. Those players
# have no orderly stop: they are stopped once the windowed client is done, and the server waits for their
# sessions to be counted lost after the set's idle_timeout_ms.
#
# frames_server_args, an array set before the call, passes extra arguments to `server_start` via
# `server_extra_args` (e.g. link-impairment flags for `frame-build`).
#
# Every viewpoint is shot while the session is held (frames_held): the windowed client keeps it while
# its camera flies the path and it draws actors. frames_eyes=1, set before the call, has the windowed
# client see from its player's eyes instead (--eyes), its own body drawn below them, as play sees; it
# flies no viewpoint, and shoots the world from the eyes once it has heard its ticks, its session held.
#
# frames_check=1, set before the call, makes it a check run: the client judges each viewpoint's shot
# by the never-darker check (client/src/light_check.h) and fails on a pixel darker than the sim, a frame
# that proves too little or a viewpoint never judged (window_main.c's check_failure); each shot's counts
# are reported, and a shot without them, or a set judging none of the pixels frames_check_needs names,
# fails the run (frames_checked). frames_check_darken=terrain|actors darkens that part's light on
# purpose, which darkened.sh runs to see the check fail.
#
# A synced run waits for the screen's refresh, as play does; its frames are judged against that
# refresh. An unsynced run turns the wait off, to measure a load heavier than a refresh holds; with no
# refresh to judge by, its frames are judged against the work in them and what presenting adds,
# which a throttled screen would leave far behind.
#
# A run on a real display needs MORK_DISPLAY; a run without one falls back to a software renderer,
# which measures nothing of the GPU, so it is refused unless MORK_SOFTWARE_RENDER=1 asks for it
# (env.sh's display_needed), and its stamp says so. A software renderer on a real display is refused
# too, once the client has named it (budget.sh's gate, by the harness's verdict.rs), before the verdict.
#
# A run measures when budget.sh's budget_run_measures says so, by its name: one of the measurements
# in the harness's run table (tools/harness/src/runs.rs), not drawn in software, which budget.sh's
# gate asks (budget_run_wait, budget_run_verdict). The void rule holds such a run (the harness's, D-V5L3RY3OGNJDL3DT): it waits
# for a quiet host before it starts, and is void (exit 3) when its stamp does not hold, other
# processes' share passed TEST_OTHERS_PERCENT, its window was short, never opened or closed with the
# view not whole, or, on a measured run (MORK_MEASURE_LOCK held exclusively), its governor is not
# powersave or a compositor ran. That verdict comes before anything fails the run, a server, seat or
# client that did not start, its client's failure and its frames' gates among them, so that a
# measurement that did not hold reads as void, to be run again, never as a failed workload
# (frames_judge). A run that measures nothing, evidence such as doll-grounded or a software run, is
# stamped and neither waited for nor judged: its failure is its own, and a stamp the machine left
# refused fails nothing there.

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
# What presenting an unsynced frame may add to its interval beyond that, in microseconds: a cost per
# frame that neither the GPU's timer nor the main thread's CPU counts, and that light work leaves larger
# than the gate's share of it; set from the reference machine's measured cost with margin, and far
# below the interval of a 120 fps frame limiter's cap (D-5Z5Q2DZOX7OJWKY5).
frames_present_allowance_us=2000
# An unsynced run whose work takes at most this much of a refresh, in tenths, must bring its frames
# in at most this much of one: a wait on the refresh would hold them to a whole one.
frames_unsynced_work_tenths=8
frames_unsynced_interval_tenths=9

# The starts of the lines a run reports, one a line. Each must be there: a missing one is an
# instrument that went quiet. The timings among them are taken on every frame, or, as pump and
# terrain-pages, on every frame a session is held, which every visit's frames are.
frames_reported='mark launch-to-main:
mark settings-load:
mark launch-to-main-end:
mark launch-to-init:
mark content-seed:
mark content-footprint:
mark content-load:
mark scene-build:
mark launch-to-init-end:
mark launch-to-first-frame:
mark connect-to-joined:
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
timing terrain-pages [
timing terrain-cull [
timing frame [
timing frame-interval [
timing draw [
timing visit [
timing pump [
timing actors-pump [
timing actors-script [
timing ui [
untimed gpu frames:'
frames_exposure='beam-exposure all
beam-exposure gpu-terrain
beam-exposure gpu p99'
# The timings taken only when there is work for them: a visit always has some, as the world is
# meshed and the UI's script runs as it loads, but a measured window held on a still view may not.
frames_reported_on_work='timing mesh-job [
timing worker-job [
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
# into <name>-viewpoints there, emptied first, or, given frames_eyes=1, the world from its player's eyes to
# <name>-eyes.png there, logging to <name>-client.log (frames_client_log). The client draws the actors from
# the unpacked asset packs, which must be there. Returns the client's status.
frames_shoot() {
    assets_needed "$1"
    frames_named "$1"
    frames_shoot_seconds=$2
    shift 2
    rm -rf -- "$frames_viewpoints"
    if [ "${frames_eyes:-0}" = 1 ]; then
        frames_shots_arguments=(--eyes "$frames_shoot_eyes")
    else
        mkdir -p "$frames_viewpoints"
        frames_shots_arguments=(--viewpoint-shots "$frames_viewpoints")
    fi
    window_client "$frames_client_log" "$frames_shoot_seconds" --ui-clicks trust --shot "$frames_shoot_last" \
        "${frames_shots_arguments[@]}" "$@"
}

# frames_named <name>: the paths frames_shoot's visit of that name writes to, in the run folder.
frames_named() {
    frames_client_log=$run_dir/$1-client.log
    frames_viewpoints=$run_dir/$1-viewpoints
    frames_shoot_last=$run_dir/$1.png
    frames_shoot_eyes=$run_dir/$1-eyes.png
}

# Ticks a seated player asks for: more than any run lasts, as it is stopped, not ended.
frames_seat_ticks=1000000

# frames_seat <log> <guard seconds> <content> [client arguments...]: a headless player for frames_shoot's client
# to watch, playing as the arguments say (--pitch, --hold, --pace), who has joined once this returns, so that
# the next takes the next seat. It asks for frames_seat_ticks, and is stopped when the script exits. A player
# that does not join fails it, as player_join does.
frames_seated=""
frames_seat() {
    player_join "$@" --ticks "$frames_seat_ticks" || return
    frames_seated="$frames_seated $player_pid"
}

# frames_seats_playing: whether every player frames_seat seated is still playing: one who left before the last
# shot is missing from it, and from the frames measured after it left.
frames_seats_playing() {
    for frames_seated_pid in $frames_seated; do
        kill -0 "$frames_seated_pid" 2> /dev/null || return 1
    done
}

frames_seats_left_why="a seated player left before the shots were taken, so the frames after it left lack it"

# frames_seats_held: fails, saying why, unless every player frames_seat seated is still playing.
frames_seats_held() {
    frames_seats_playing || frames_fail "$frames_seats_left_why"
}

# frames_held: fails, saying why, unless the client of the last frames_shoot shot a viewpoint and shot
# each while its session was held, or, given frames_eyes=1, shot from its eyes while it was held: the
# actors are placed by the session's pump, which a shot after the session ended would not show.
frames_held() {
    if [ "${frames_eyes:-0}" = 1 ]; then
        grep -q '^shot: eyes, .*, session held$' "$frames_client_log" \
            || frames_fail "the client did not shoot from its eyes while its session held"
        return 0
    fi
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
    case "$frames_sync" in
        synced) unset vblank_mode ;;
        # Mesa's switch for the wait on the screen's refresh.
        unsynced) vblank_mode=0; export vblank_mode ;;
        *) echo "frames_run: '$frames_sync' is neither synced nor unsynced" >&2; exit 2 ;;
    esac
    if [ "${frames_check:-0}" = 1 ]; then
        set -- --check-light ${frames_check_darken:+--check-darken "$frames_check_darken"} "$@"
    fi
    # Whatever can end the run is settled before its stamp begins, which only its verdict follows
    # (frames_judge): the visit's assets too, which frames_shoot would refuse once the stamp had begun.
    assets_needed "$frames_name"
    mkdir -p "$run_dir"
    cd "$here" || exit 1
    budget_run_wait "$frames_name"
    frames_stamp=$run_dir/$frames_name.stamp
    harness stamp begin "$frames_stamp" release $$ "$(client_identity linux)" "$(server_identity linux)"
    frames_named "$frames_name"
    window_fresh "$frames_client_log"

    # A server, seat or client that does not start is the run's failure, judged after its verdict.
    frames_status=0
    frames_seat_count=0
    [ -z "${frames_seats+set}" ] || frames_seat_count=${#frames_seats[@]}
    server_extra_args=()
    [ -z "${frames_server_args+set}" ] || server_extra_args=("${frames_server_args[@]}")
    server_start "$run_dir/$frames_name-server.log" "$frames_guard" "$frames_set" "$((frames_seat_count + 1))" \
        || frames_status=$?
    for ((frames_at = 0; frames_status == 0 && frames_at < frames_seat_count; frames_at++)); do
        # shellcheck disable=SC2086 # a seat's arguments are words
        frames_seat "$run_dir/$frames_name-seat-$((frames_at + 1)).log" "$frames_guard" "$frames_content" \
            ${frames_seats[frames_at]} || frames_status=$?
    done
    # The visit ends in a shot, which is what makes the windowed client quit on its own, once its
    # camera has flown content's viewpoints and shot each of them.
    if [ "$frames_status" -eq 0 ]; then
        frames_shoot "$frames_name" "$frames_guard" --content "$frames_content" "$@" "$address" || frames_status=$?
    fi
    if [ "$frames_status" -eq 124 ] && [ "$frames_ticks" = window ]; then
        echo "the client outlived its guard of $frames_guard s; does content's measure outlast MAX_MEASURE_MS, or its visit.timeout_ms $frames_guard_base_seconds s?" >&2
    elif [ "$frames_status" -eq 124 ]; then
        echo "the client outlived its guard of $frames_guard s; is content's visit.timeout_ms longer than $frames_guard_base_seconds s?" >&2
    fi
    # A seat that left fails the run as its client would, so that the verdict on the measurement still
    # comes first (frames_judge).
    if ! frames_seats_playing; then
        echo "$frames_seats_left_why" >&2
        [ "$frames_status" -ne 0 ] || frames_status=1
    fi
    for frames_seated_pid in $frames_seated; do
        process_stop "$frames_seated_pid"
    done
    server_end "$frames_status"
    if [ "$server_status" -ne 0 ]; then
        echo "the server ended with status $server_status" >&2
        frames_status=$server_status
    fi
    frames_judge "$frames_name" "$frames_stamp" "$frames_status"
}

# frames_judge <name> <stamp> <status>: frames_run's verdict, once its client and server have ended,
# <status> being the one the run would exit with. Its stamp is ended (`harness stamp-end`) and its
# numbers reported under it, and the run is judged void (budget_run_verdict) before anything fails it:
# a run whose measurement did not hold is void whatever its client or its frames did. A run that
# counts then fails as its client or server did, or by the gates on its frames (frames_gates); so
# does a run that is not judged. A stamp the run itself left unable to end, an instrument failure,
# fails it at once.
frames_judge() {
    harness stamp-end "$2" $$ "$3" "$frames_client_log" "$render_path" || exit $?
    # A window run's own reasons to be void: a window that never opened, or one whose view did not
    # stay whole, or that closed short of the frames a p99 needs, whatever the client did after. A
    # window not reported at all is a gate's to fail. The view trial reads the first two, alone, as its
    # cap (tools/harness/src/trial/logs.rs `unwhole`), so a reason added here is weighed there too.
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
    grep -E '^(display|window|actors|check|walk moving|walk stationary|builds predicted): ' "$frames_client_log" || true
    grep -F -- "$frames_reported
$frames_reported_on_work
$frames_exposure" "$frames_client_log" || true
    echo "server:"
    grep -v '^listening ' "$run_dir/$1-server.log" || true
    budget_run_verdict "$1" "$2" "$frames_void_why" "$render_path"
    [ "$3" -eq 0 ] || { cat "$frames_client_log" >&2; exit "$3"; }
    frames_gates "$1"
}

# frames_gates <name>: the gates frames_run's frames must pass once its verdict has not voided it; each that
# does not fails the run (frames_fail): every line the run reports is there, its memory at exit as the
# harness reads it, the GPU timed its frames, on a real display the frames came as their sync says, and
# every viewpoint was shot while the session was held (frames_held); then those of the run's own script,
# its function `frames_run_gates <name>` when it defines one.
frames_gates() {
    [ "$frames_ticks" != window ] || [ -n "$frames_window" ] || frames_fail "the client reported no window"
    frames_wanted_all=$frames_reported
    [ "$frames_ticks" = window ] || frames_wanted_all="$frames_reported
$frames_reported_on_work"
    case "$1" in
        frame-beam*) frames_wanted_all="$frames_wanted_all
$frames_exposure" ;;
    esac
    frames_old_ifs=$IFS
    IFS='
'
    set -f
    for frames_wanted in $frames_wanted_all; do
        grep -qF -- "$frames_wanted" "$frames_client_log" || frames_fail "the client did not report '$frames_wanted'"
    done
    set +f
    IFS=$frames_old_ifs
    # The line the harness reads resident and GPU memory from (trial/logs.rs `memory`), which every
    # visit prints as it ends, whether it opened a window or not; the system always says resident.
    grep -qE '^memory at exit: resident [0-9]+ bytes; gpu memory ([0-9]+ bytes|unknown)$' "$frames_client_log" \
        || frames_fail "the client did not report its memory at exit as the harness reads it"

    # `timing gpu [gpu timer]: ... <counted> counted` and `untimed gpu frames: <untimed> of <frames>`.
    frames_gpu_counted=$(awk '/^timing gpu \[/ { print $(NF - 1) }' "$frames_client_log")
    frames_untimed=$(awk '/^untimed gpu frames: / { print $4 }' "$frames_client_log")
    frames_count=$(awk '/^untimed gpu frames: / { print $6 }' "$frames_client_log")
    [ "$((frames_gpu_counted + frames_untimed))" -le "$frames_count" ] \
        || frames_fail "the GPU timed $frames_gpu_counted frames and left $frames_untimed untimed, of only $frames_count"
    [ "$((frames_untimed * 100))" -le "$((frames_count * frames_untimed_percent_limit))" ] \
        || frames_fail "the GPU left $frames_untimed of $frames_count frames untimed, past $frames_untimed_percent_limit%"

    if [ -n "${MORK_DISPLAY:-}" ]; then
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
            frames_unsynced_gates "$frames_interval_us" "$frames_work_us" "$frames_refresh_hz"
        fi
    fi
    frames_held
    [ "${frames_check:-0}" != 1 ] || frames_checked
    # The gates of the run itself, when its script defines them.
    ! declare -F frames_run_gates > /dev/null || frames_run_gates "$1"
}

# frames_checked: fails, saying why, unless the light check judged every viewpoint the client of the last
# frames_shoot shot, a shot without its counts having gone unjudged, and its viewpoints between them judged
# some pixels of each kind frames_check_needs names (lit, carried, beamed, coarse-beamed, actors): a set made to show a carried
# light or an actor proves nothing of it when none of its judged pixels is one.
frames_checked() {
    frames_shots=$(grep -c '^shot: viewpoint ' "$frames_client_log" || true)
    frames_judged=$(grep -c '^check: viewpoint .* samples, ' "$frames_client_log" || true)
    [ "$frames_judged" -eq "$frames_shots" ] \
        || frames_fail "the light check judged $frames_judged of the $frames_shots viewpoints shot"
    for frames_need in ${frames_check_needs:-}; do
        frames_count=$(grep '^check: viewpoint .* samples, ' "$frames_client_log" \
            | grep -oE "[0-9]+ $frames_need," | awk '{ sum += $1 } END { print sum + 0 }')
        [ "$frames_count" -gt 0 ] || frames_fail "the light check judged no $frames_need pixel in any viewpoint"
    done
}

# frames_unsynced_gates <interval us> <work us> <refresh Hz>: the gates an unsynced run's frames pass on
# a real display, given the median frame interval and the work in a frame; each that does not fails the
# run (frames_fail). The frames come within frames_interval_tenths_limit of their work plus what
# presenting a frame may add (frames_present_allowance_us), so that a throttle, a frame limiter among
# them, is caught however light the work; and work that leaves a refresh room for the wait must bring
# them in faster than the refresh, which shows the wait was off.
frames_unsynced_gates() {
    awk -v us="$1" -v work="$2" -v tenths="$frames_interval_tenths_limit" -v present="$frames_present_allowance_us" \
        'BEGIN { exit !(us * 10 <= work * tenths + present * 10) }' \
        || frames_fail "frames came every $1 us at their median, slower than $frames_interval_tenths_limit tenths of the $2 us of work in them and $frames_present_allowance_us us of presenting"
    # Heavier work hides the wait, and the run says so.
    if awk -v work="$2" -v hz="$3" -v tenths="$frames_unsynced_work_tenths" 'BEGIN { exit !(work * hz * 10 <= 1e6 * tenths) }'; then
        awk -v us="$1" -v hz="$3" -v tenths="$frames_unsynced_interval_tenths" 'BEGIN { exit !(us * hz * 10 <= 1e6 * tenths) }' \
            || frames_fail "frames came every $1 us at their median, not faster than a $3 Hz refresh: the wait on it was not turned off"
        echo "unsynced: frames beat the $3 Hz refresh"
    else
        echo "unsynced: the $2 us of work fills most of a $3 Hz refresh, so the frames cannot show the wait was off"
    fi
}
