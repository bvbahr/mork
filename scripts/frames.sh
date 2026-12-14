# shellcheck shell=bash disable=SC2034,SC2154 # the scripts that source this use its variables, and source env.sh first, which sets the ones it reads
# What the frame runs share (frame.sh, frame-unsynced.sh, frame-players.sh, crowd.sh, darkened.sh, dig.sh,
# doll-grounded.sh, glow.sh, sky.sh, ui-screen.sh), sourced after env.sh: one visit in the windowed client against a local server,
# judged under D-NBONQOCRU2UWE2FN's gates by `harness frames judge` (tools/harness/src/frames.rs) and reported under
# the run's stamp. pitch.sh, walkers.sh and action.sh, which judge no frames, seat the players they watch with
# frames_seat and shoot their visit with frames_shoot. It sources budget.sh for each of them.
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
# Every viewpoint is shot while the session is held (`harness frames held` / `frames::check_held`): the windowed client keeps it while
# its camera flies the path and it draws actors. frames_eyes=1, set before the call, has the windowed
# client see from its player's eyes instead (--eyes), its own body drawn below them, as play sees; it
# flies no viewpoint, and shoots the world from the eyes once it has heard its ticks, its session held.
#
# frames_check=1, set before the call, makes it a check run: the client judges each viewpoint's shot
# by the never-darker check (client/src/light_check.h) and fails on a pixel darker than the sim, a frame
# that proves too little or a viewpoint never judged (window_main.c's check_failure); each shot's counts
# are reported, and a shot without them, or a set judging none of the pixels frames_check_needs names,
# fails the run (`frames::check_light`). frames_check_darken=terrain|actors darkens that part's light on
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

frames_fail() {
    echo "$1" >&2
    cat "$frames_client_log" >&2
    exit 1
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
# <status> being the one the run would exit with. Its stamp is ended (`harness stamp-end`) and
# `harness frames judge` (tools/harness/src/frames.rs) reports its numbers, runs the void verdict
# and checks the frame gates; then the run's own script gates (`frames_run_gates`) run when defined.
frames_judge() {
    harness stamp-end "$2" $$ "$3" "$frames_client_log" "$render_path" || exit $?
    local mode=ticks
    [ "$frames_ticks" != window ] || mode=window
    local args=()
    [ "${frames_eyes:-0}" != 1 ] || args+=(--eyes)
    if [ "${frames_check:-0}" = 1 ]; then
        args+=(--check)
        local need
        for need in ${frames_check_needs:-}; do
            args+=(--need "$need")
        done
    fi
    local timing
    for timing in ${frames_reported_on_work:-}; do
        args+=(--on-work "$timing")
    done
    harness frames judge "$1" "$2" "$3" "$frames_client_log" "$run_dir/$1-server.log" \
        "$mode" "$frames_sync" "$render_path" "${args[@]}" || exit $?
    # The gates of the run itself, when its script defines them.
    ! declare -F frames_run_gates > /dev/null || frames_run_gates "$1"
}
