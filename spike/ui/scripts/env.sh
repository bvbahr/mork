# Shared by the spike's scripts: where its dependencies and builds go. Everything is under
# MORK_BUILD, which the root mise.toml sets; run outside mise, that is the checkout's build/ folder.

here=$(cd "$(dirname "$0")/.." && pwd)
build_root=${MORK_BUILD:-$(cd "$here/../.." && pwd)/build}
deps=$build_root/deps

# The script language the client is built for, `janet` or `luau`: every script and task follows it,
# each host's build kept apart, its scripts told by their extension.
ui_host=${MORK_UI_HOST:-janet}
case "$ui_host" in
    janet) spike_out=$build_root/ui-spike ;;
    luau) spike_out=$build_root/ui-spike-luau ;;
    *) echo "unknown MORK_UI_HOST: $ui_host (janet|luau)" >&2; exit 2 ;;
esac
script_ext=$ui_host
# What a script of this language that does not parse is, and the error the host reports for it.
case "$ui_host" in
    # hang_case: the script that hangs inside one C call, which an interrupt cannot stop; hang_env:
    # what the client needs in its environment for it to. Luau's library has no such call, as its
    # patterns and sort poll the interrupt and find is linear, so the test build leaves its find
    # as Luau writes it, whose search is quadratic.
    janet) broken_script='(defn ui [vm]' broken_error='unexpected end of source' comment='#'
           hang_case=eq_dag_hang hang_env="" ;;
    luau) broken_script='local function ui(vm' broken_error="Expected ')' (to close '(' at line 1)" comment='--'
          hang_case=find_long hang_env=MORK_UI_TEST_UNGUARDED_LIBRARY=1 ;;
esac

# The Khronos EGL headers, pinned as chunk-light pins them; setup fetches them into the deps dir.
# The client loads libEGL itself, so hosts need no EGL development package.
egl_registry_url=https://raw.githubusercontent.com/KhronosGroup/EGL-Registry
egl_registry_commit=aa39a34729e6d20b0b982e279c351976a5c91075
egl_include=$deps/egl/include

# The client binary of a build variant.
client_of() { echo "$spike_out/$1/ui-spike"; }

# Starts `command` in the background, its output to `log`, which is emptied first: the background
# shell opens the log only when it gets to run, and a log_wait started before that would read the
# last run's. `$!` is then the command's pid. `start_logged <log> <command...>`
start_logged() {
    start_logged_log=$1
    shift
    : > "$start_logged_log"
    "$@" > "$start_logged_log" 2>&1 &
}

# Waits until `log`, as start_logged's command writes it, holds `text` `count` times: true then,
# false once `seconds` pass first. `log_wait <log> <text> <count> <seconds>`
# A client that ends without the text costs the whole wait: until the caller reaps it, it stays a
# zombie, which `tail --pid` takes for alive. tail feeds grep through a fifo rather than a pipe, so
# it can be ended the moment grep is done: in a pipe it would linger until its next write.
log_wait() {
    log_wait_fifo="$1.wait"
    rm -f "$log_wait_fifo"
    mkfifo "$log_wait_fifo"
    tail -n +1 -f "$1" > "$log_wait_fifo" &
    log_wait_tail=$!
    # Counted, not printed to /dev/null: grep stops at the first match when its output is
    # /dev/null, and then never sees the rest.
    log_wait_found=$(timeout "$4" grep -c -m "$3" -F -- "$2" < "$log_wait_fifo" || true)
    kill "$log_wait_tail" 2> /dev/null || true
    wait "$log_wait_tail" 2> /dev/null || true
    rm -f "$log_wait_fifo"
    [ "${log_wait_found:-0}" -ge "$3" ]
}

# Asks the client `pid` for its shot now, rather than when its --seconds pass; one already gone is
# left to the caller's checks.
ask_for_shot() { kill -USR1 "$1" 2> /dev/null || true; }

# The status the client exits with when a headless run finds no hardware GPU.
client_no_gpu=3

# Settles how the shots under the calling script render, once for all of them: headless on a
# hardware GPU, unpaced by any display, or, with none, in a window under one virtual X server, as
# which it runs the caller again. `render_shots <variant> "$0" "$@"`, before the caller's first shot.
render_shots() {
    variant_probed=$1
    shift
    if [ -z "${SHOT_RENDER:-}" ]; then
        probe_status=0
        SHOT_RENDER=headless "$here/scripts/shot.sh" "$variant_probed" "$spike_out/$variant_probed/probe.png" \
            --frames 3 > /dev/null 2>&1 || probe_status=$?
        case $probe_status in
            0) SHOT_RENDER=headless ;;
            "$client_no_gpu") SHOT_RENDER=window ;;
            *) echo "shots: a headless shot failed with status $probe_status" >&2; exit 1 ;;
        esac
        export SHOT_RENDER
    fi
    if [ "$SHOT_RENDER" = window ] && [ -z "${SHOT_DISPLAY:-}" ]; then exec "$here/scripts/xvfb.sh" "$@"; fi
}
