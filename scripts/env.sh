# shellcheck shell=sh disable=SC2034 # the variables are used by the scripts that source this
# Sourced by the build scripts: where things live. Everything generated goes under MORK_OUT, the
# checkout's own folder inside MORK_BUILD. mise.toml sets it, always from the checkout's own path;
# the fallback keys it the same way (the first 12 hex digits of the SHA-256 of the checkout's path,
# as mise's `hash(len=12)`) for scripts run outside mise, which may pass their own MORK_OUT.

here=$(cd "$(dirname "$0")/.." && pwd)
build_root=${MORK_BUILD:-$here/build}
out=${MORK_OUT:-$build_root/$(printf %s "$here" | sha256sum | cut -c1-12)}
include_dir=$out/include
cargo_dir=${CARGO_TARGET_DIR:-$out/cargo}
deps_dir=$out/deps
run_dir=$out/run
# The pinned skelly-assets packs, unpacked for the client to load (`mork-assets unpack`).
assets_dir=$out/assets

# glibc floor for the Linux build: Debian 11 / Ubuntu 20.04. The binary runs on any glibc at least
# that new, while cargo builds against the host's Rust std. The build checks the floor held.
glibc_floor=2.31
linux_target=x86_64-linux-gnu.$glibc_floor
windows_target=x86_64-windows-gnu

variant_dir() { echo "$out/$1"; }

# The headless client's binary for a variant.
client_binary() {
    case "$1" in
        windows) echo "$(variant_dir windows)/client.exe" ;;
        *) echo "$(variant_dir "$1")/client" ;;
    esac
}

server_binary() {
    case "$1" in
        windows) echo "$cargo_dir/x86_64-pc-windows-gnu/release/mork-server.exe" ;;
        *) echo "$cargo_dir/release/mork-server" ;;
    esac
}

# Where a build records the identity of what it built (stamp.sh): beside the client and beside the
# server, which the variants may share. A measurement needs both to name the same code.
client_identity() { echo "$(variant_dir "$1")/identity"; }
server_identity() { echo "$(dirname "$(server_binary "$1")")/identity"; }
# The optimised world scenarios are a third artefact, with an identity of their own beside them.
world_identity() { echo "$(variant_dir "$1")/world-test.identity"; }

# server_start <log> [seconds]: starts the Linux server for one session on a free local port, logging
# to <log>, and sets server_pid and address; with a time limit it is ended once that has passed, so
# a hung run cannot hold the machine. The server is stopped when the script exits.
server_start() {
    server_log_fresh "$1"
    server_start_data=$(server_data "$1")
    if [ -n "${2:-}" ]; then
        timeout "$2" "$(server_binary linux)" --listen 127.0.0.1:0 --sessions 1 --data "$server_start_data" > "$1" 2>&1 &
    else
        "$(server_binary linux)" --listen 127.0.0.1:0 --sessions 1 --data "$server_start_data" > "$1" 2>&1 &
    fi
    server_pid=$!
    trap 'kill "$server_pid" 2> /dev/null || true' EXIT
    address=$(server_log_address "$1") && return 0
    echo "the server did not start" >&2
    cat "$1" >&2
    exit 1
}

# server_data <log>: the folder the server logging to <log> keeps its key in, beside the log, so that
# a run writes nothing outside its own folder. A client folder named by player_folder likewise. Every
# folder a run keeps keys in ends in -data or -player, which deploy.sh leaves on the machine.
server_data() { echo "${1%.log}-data"; }
player_folder() { echo "${1%.log}-player"; }

# server_log_fresh <log>: empties the log a server is about to be started on. The background server
# truncates it only once it runs, so until then a log left by an earlier run would name that run's
# address, and a log removed instead would not be there to read.
server_log_fresh() {
    : > "$1"
}

# server_log_address <log>: prints the address the server logging to <log> listens on, once it says
# so, within ten seconds; fails if it does not.
server_log_address() {
    for _ in $(seq 100); do
        # A server under wine ends its lines with carriage returns.
        server_log_listening=$(tr -d '\r' < "$1" | awk '/^listening /{print $2}')
        if [ -n "$server_log_listening" ]; then
            echo "$server_log_listening"
            return 0
        fi
        sleep 0.1
    done
    return 1
}

# content_variant_derive <name> <out>: derives the shipped content as
# scripts/content-variants/<name>.json changes it into <out>/content-variants/<name>, where
# content_variant looks for it in a checkout's or a bundle's out folder. Needs node.
content_variant_derive() {
    mkdir -p "$2/content-variants"
    node "$here/scripts/content-variant.mjs" "$here/content" "$here/scripts/content-variants/$1.json" \
        "$2/content-variants/$1"
}

# content_variant <name>: prints the folder of the shipped content as scripts/content-variants/<name>.json
# changes it. A checkout derives it afresh, so it follows the content; a bundle, which has no node
# to derive it with, holds the one derived when it was assembled (bundle.sh).
content_variant() {
    if [ -f "$here/scripts/content-variant.mjs" ]; then
        content_variant_derive "$1" "$out" || return 1
    fi
    [ -d "$out/content-variants/$1" ] || { echo "no content variant $1 in $out/content-variants" >&2; return 1; }
    echo "$out/content-variants/$1"
}

# skewed_content <out>: makes <out> the shipped content with scripts/test-content-skewed's assets laid
# over it, for a server whose packs differ from the client's, which refuses every join.
skewed_content() {
    rm -rf -- "$1"
    cp -R "$here/content" "$1"
    cp "$here/scripts/test-content-skewed/assets.json" "$1/"
}

# How the frames of a window under a virtual X server reach a screen, as a stamp names it.
xvfb_render_path="window under Xvfb"

# window_client <log> <seconds> <client arguments...>: runs the windowed client to its end, logging
# to <log>: on the X display MORK_DISPLAY names when it is set, else under a virtual X server, whose
# software renderer measures nothing of the GPU. Sets render_path, which a stamp needs to tell the
# two apart, and returns the client's status. The virtual X server is started, stopped and waited
# for here, not by xvfb-run, which leaves it to die after its own exit: unwaited, its CPU time would
# count as another process's in the stamp of the run that drew. Its own names start window_, as the scripts that
# source this file have theirs. It plays a player new to every server, who is asked whether to trust
# its key: the arguments answer with --ui-clicks.
window_client() {
    window_log=$1 window_seconds=$2
    shift 2
    window_binary=$(variant_dir linux)/client-window
    # The player is made afresh, as one who trusted a server an earlier run left on the same port
    # would not be asked.
    window_player=$(player_folder "$window_log")
    rm -rf -- "$window_player"
    # The actors it draws are loaded from the unpacked packs.
    set -- --assets "$assets_dir" --identity "$window_player" "$@"
    if [ -n "${MORK_DISPLAY:-}" ]; then
        # A screen that has gone to sleep holds presentation to about once a second, so its frames
        # would measure the sleep: it is woken, and a run on one that stays asleep fails.
        DISPLAY=$MORK_DISPLAY xset dpms force on || { echo "could not wake X display $MORK_DISPLAY" >&2; return 1; }
        DISPLAY=$MORK_DISPLAY xset s reset
        if DISPLAY=$MORK_DISPLAY xset q | grep -Eq 'Monitor is (Off|Standby|Suspend)'; then
            echo "X display $MORK_DISPLAY stays asleep" >&2
            return 1
        fi
        render_path="window on X display $MORK_DISPLAY"
        DISPLAY=$MORK_DISPLAY timeout "$window_seconds" "$window_binary" "$@" > "$window_log" 2>&1
    else
        render_path=$xvfb_render_path
        # It writes the number of the display it took once it accepts connections.
        window_display_file=${window_log%.log}-xvfb-display
        : > "$window_display_file"
        Xvfb -displayfd 3 -screen 0 3840x2160x24 -nolisten tcp 3> "$window_display_file" > "${window_log%.log}-xvfb.log" 2>&1 &
        window_xvfb_pid=$!
        window_display=""
        for _ in $(seq 100); do
            window_display=$(cat "$window_display_file")
            [ -z "$window_display" ] || break
            kill -0 "$window_xvfb_pid" 2> /dev/null || break
            sleep 0.1
        done
        if [ -z "$window_display" ]; then
            kill "$window_xvfb_pid" 2> /dev/null || true
            wait "$window_xvfb_pid" 2> /dev/null || true
            echo "the virtual X server did not start:" >&2
            cat "${window_log%.log}-xvfb.log" >&2
            return 1
        fi
        window_status=0
        DISPLAY=:$window_display timeout "$window_seconds" "$window_binary" "$@" > "$window_log" 2>&1 || window_status=$?
        kill "$window_xvfb_pid" 2> /dev/null || true
        wait "$window_xvfb_pid" 2> /dev/null || true
        return "$window_status"
    fi
}

# display_refresh_hz: the refresh rate of the mode in use on the first output of the X display
# MORK_DISPLAY names, as xrandr marks it with a star; nothing when there is none to read.
display_refresh_hz() {
    DISPLAY=$MORK_DISPLAY xrandr --current 2> /dev/null \
        | awk '{ for (i = 2; i <= NF; i++) if ($i ~ /\*/) { sub(/[*+]+$/, "", $i); print $i; exit } }'
}
