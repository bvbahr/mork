# shellcheck shell=bash disable=SC2034,SC2154 # the scripts that source this use its variables, and source env.sh first, which sets the ones it reads
# What the shell scripts that shoot a visit share (pitch.sh, walkers.sh, action.sh and ui-screen.sh),
# sourced after env.sh: one visit in the windowed client against a local server, shot with
# frames_shoot, the players it watches seated with frames_seat. The frame runs, which judge a visit's
# frames under D-NBONQOCRU2UWE2FN's gates and report them under the run's stamp, are the harness's
# (`harness run <name>`, tools/harness/src/run/frame_run.rs). It sources budget.sh for each script.
#
# Every viewpoint is shot while the session is held (`harness frames held` / `frames::check_held`):
# the windowed client keeps it while its camera flies the path and it draws actors.

. "$here/scripts/budget.sh"

# Enough frames at any refresh rate for the 99th percentile to rest on more than a handful.
frames_standing_ticks=600
# A run is ended past this, plus a second a tick: the server ticks at least once a second, and the
# client gives up on its own once its content's visit.timeout_ms has passed beyond its ticks.
frames_guard_base_seconds=120

frames_fail() {
    echo "$1" >&2
    cat "$frames_client_log" >&2
    exit 1
}

# frames_shoot <name> <seconds> [client arguments...]: one visit in the windowed client, ended within
# <seconds>, which shoots its last frame to <name>.png in the run folder and every viewpoint of its content
# into <name>-viewpoints there, emptied first, logging to <name>-client.log (frames_client_log). The client
# draws the actors from the unpacked asset packs, which must be there. Returns the client's status.
frames_shoot() {
    assets_needed "$1"
    frames_named "$1"
    frames_shoot_seconds=$2
    shift 2
    rm -rf -- "$frames_viewpoints"
    mkdir -p "$frames_viewpoints"
    window_client "$frames_client_log" "$frames_shoot_seconds" --ui-clicks trust --shot "$frames_shoot_last" \
        --viewpoint-shots "$frames_viewpoints" "$@"
}

# frames_named <name>: the paths frames_shoot's visit of that name writes to, in the run folder.
frames_named() {
    frames_client_log=$run_dir/$1-client.log
    frames_viewpoints=$run_dir/$1-viewpoints
    frames_shoot_last=$run_dir/$1.png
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
