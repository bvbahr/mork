# shellcheck shell=bash disable=SC2034 # the variables are used by the scripts that source this
# Sourced by the build scripts: where things live. Everything a checkout generates for itself goes
# under MORK_OUT, the checkout's own folder inside MORK_BUILD; what every checkout on the host shares,
# the third-party store below, sits beside it. mise.toml sets it, always from the checkout's own path;
# the fallback keys it the same way (checkout_key) for scripts run outside mise, which may pass their
# own MORK_OUT.

here=$(cd "$(dirname "$0")/.." && pwd)
build_root=${MORK_BUILD:-$here/build}
# checkout_key <path>: the name of a checkout's folder in MORK_BUILD: the first 12 hex digits of the
# SHA-256 of its path, as mise.toml's `hash(len=12)` makes MORK_OUT (prune-builds-test.sh holds the
# two together). is_checkout_key <name>: whether a folder's name is one, so the folder a checkout's.
checkout_key() { printf %s "$1" | sha256sum | cut -c1-12; }
hex_digit='[0-9a-f]'
checkout_key_glob=$hex_digit$hex_digit$hex_digit$hex_digit$hex_digit$hex_digit$hex_digit$hex_digit$hex_digit$hex_digit$hex_digit$hex_digit
is_checkout_key() {
    # shellcheck disable=SC2254 # the glob is the pattern
    case $1 in $checkout_key_glob) return 0 ;; *) return 1 ;; esac
}
out=${MORK_OUT:-$build_root/$(checkout_key "$here")}
# Each checkout's folder names the checkout it belongs to in its file `checkout`, written by the first
# script that runs once the folder is there, and written again by one that finds it naming another
# path (a folder copied whole): prune-builds.sh removes a folder only when the checkout its record
# names is gone, or, in a folder that cargo run bare made with no record, the checkout its build
# names. A run whose folder is not its checkout's own (a MORK_OUT given by hand, env.sh
# sourced from `bash -c`, which finds another checkout) writes none. It is written beside and renamed
# into place, so a prune never reads half of one.
checkout_record=$out/checkout
if [ -d "$out" ]; then
    checkout_recorded=""
    [ ! -f "$checkout_record" ] || IFS= read -r checkout_recorded < "$checkout_record" || true
    if [ "$checkout_recorded" != "$here" ] && [ "$out" = "$build_root/$(checkout_key "$here")" ]; then
        printf '%s\n' "$here" > "$checkout_record.$$"
        mv -f "$checkout_record.$$" "$checkout_record"
    fi
fi
include_dir=$out/include
cargo_dir=${CARGO_TARGET_DIR:-$out/cargo}
# Where a run writes its logs and stamp; a trial's driver gives each rung run a folder of its own
# under the trial's (`harness trial run`, trial.sh).
run_dir=${MORK_RUN_DIR:-$out/run}
# The pinned asset packs of skelly-assets, unpacked for the client to load (assets_unpack).
assets_dir=$out/assets
# The compiled content sets (content.sh), a folder each; a bundle carries them compiled. mork-content
# holds $content_root.lock across a run, as mork-assets holds $assets_dir.lock across an unpack.
content_root=$out/content

# glibc floor for the Linux build: Debian 11 / Ubuntu 20.04. The binary runs on any glibc at least
# that new, while cargo builds against the host's Rust std. The build checks the floor held.
glibc_floor=2.31
linux_target=x86_64-linux-gnu.$glibc_floor
windows_target=x86_64-windows-gnu

# Pinned third-party code and what is compiled from it, shared by every checkout on the host and
# cached on CI: its sources (deps.sh), files written as C sources (embed.sh), its objects (vendor.sh)
# and Luau's analyzer (ui-analyze.sh).
# Each folder in it is named by a key of everything it was made from, is made whole beside its
# place and renamed into it (store_put), and is never changed after: a different input is a new
# key and a new folder, so one checkout's build never changes what another is using.
third_party=$build_root/third-party
# store_key: the key of the description of an output read from stdin.
store_key() { sha256sum | cut -c1-16; }
# store_put <made> <folder>: moves a folder made whole into its place in the store. Two builds may
# make the same one at once; the one that comes second drops its copy and uses the first.
store_put() {
    mv -T "$1" "$2" 2> /dev/null && return 0
    [ -d "$2" ] || { echo "store: could not put $1 in place as $2" >&2; return 1; }
    rm -rf -- "$1"
}
# compiler_identity <compiler>: the version that names what a compiler makes, for a store key.
compiler_identity() {
    case "$1" in
        zig) compiler_version=$(zig version) || return 1; echo "zig $compiler_version" ;;
        *) compiler_version=$("$1" --version) || return 1; printf '%s\n' "$compiler_version" | head -n 1 ;;
    esac
}
# A dependency's commit, as client/deps.pin names it, and the folder its sources are in: named by the
# commit, and by the paths the pin names when it fetches only those (deps.sh). What is built from a
# dependency's sources names them in its key by dep_identity, never by the commit alone: one commit
# with other paths is other sources.
dep_pin() {
    dep_commit=$(awk -v name="$1" '$1 == name { print $3 }' "$here/client/deps.pin")
    [ -n "$dep_commit" ] || { echo "deps: client/deps.pin names no $1" >&2; return 1; }
    echo "$dep_commit"
}
# dep_paths <name>: the paths a pin names after its commit, one space apart, or nothing for a whole
# repository; the one reading of them, for the folder's name and the sparse fetch alike.
dep_paths() { awk -v name="$1" '$1 == name { $1 = $2 = $3 = ""; sub(/^ +/, ""); print }' "$here/client/deps.pin"; }
# dep_identity <name>: the name of the dependency's folder in the store, the same in every checkout.
dep_identity() {
    dep_commit=$(dep_pin "$1") || return 1
    dep_named=$(dep_paths "$1")
    if [ -z "$dep_named" ]; then
        echo "$1-$dep_commit"
    else
        echo "$1-$dep_commit-$(printf '%s\n' "$dep_named" | store_key)"
    fi
}
dep_dir() {
    dep_folder=$(dep_identity "$1") || return 1
    echo "$third_party/deps/$dep_folder"
}

variant_dir() { echo "$out/$1"; }

# harness <command> [arguments]: the test harness (tools/harness), the one way every script reaches
# it, told the folder it runs in as MORK_ROOT. In a checkout it is a tool built in the dev profile
# (D-RUITRHNFD63Y27BG): the binary a script built and named in MORK_HARNESS, or else run through
# cargo, as the stamp it gives is what build.sh builds from; a bundle,
# which has no workspace to build it from, runs the release binary build.sh built for it (--bundle).
# A checkout here is a folder with the workspace's Cargo.toml, and the harness's own (identity.rs) is
# a git top level: a checkout has both and a bundle neither, so the two agree. The one build outside
# the builds' shared hold of MORK_MEASURE_LOCK is this one, when the first call of a script finds the
# harness stale: test.sh and deploy.sh ask how the lock is held before they take it, as a shared hold
# would wait behind a caller's exclusive one, the case they ask to refuse. The crate needs libc and
# serde_json and builds in seconds. The built binary is run as it is because cargo's look at whether
# it is current costs each call more than most calls take, and the suite's steps, the measurement
# glue above all, call it dozens of times.
harness() {
    if [ -f "$here/Cargo.toml" ] && [ -n "${MORK_HARNESS:-}" ]; then
        MORK_ROOT=$here MORK_OUT=$out CARGO_TARGET_DIR=$cargo_dir MORK_RUN_DIR=$run_dir "$MORK_HARNESS" "$@"
    elif [ -f "$here/Cargo.toml" ]; then
        MORK_ROOT=$here MORK_OUT=$out CARGO_TARGET_DIR=$cargo_dir MORK_RUN_DIR=$run_dir \
            cargo run --quiet --manifest-path "$here/Cargo.toml" -p mork-harness -- "$@"
    else
        MORK_ROOT=$here MORK_OUT=$out CARGO_TARGET_DIR=$cargo_dir MORK_RUN_DIR=$run_dir \
            "$(variant_dir linux)/mork-harness" "$@"
    fi
}

# Two builds of one checkout never run at once: its variants share the cargo tree, the header and the
# server's and world-test's identities, and each build clears its variant's folder and identities as
# it starts. build.sh holds build_lock exclusively across a build, and bundle.sh across its read of
# what the build made, so a second waits for the first. A run that reads a build (the suite, play,
# the measured runs) holds nothing: a build of the same checkout under it clears what it reads. Nor
# does a caller that builds and then bundles hold it between the two (deploy.sh, bundle-archive.sh):
# its build hands it the identity it recorded while still holding the lock (build.sh's identity
# file), and bundle.sh, which waits for a build that came after, refuses that build if it is of
# other code than the identity names.
# Builds of other checkouts share only the third-party store, which needs no lock (store_put).
# build_lock_take <who>: takes it on descriptor 8, saying on stderr under <who> that it waits; it is
# let go when the script and what it started end.
build_lock=$out/build.lock
build_lock_take() {
    mkdir -p "$out"
    exec 8>> "$build_lock"
    flock -x -n 8 || { echo "$1: waiting for another build of this checkout to finish" >&2; flock -x 8; }
}

# The one way a Windows binary runs on Linux: under wine, as a command line that timeout can run.
# WINEDEBUG=-all keeps wine to the binary's own words: no diagnostics of its own ("0024:fixme:…"),
# and none of the hint that wine32 is missing which Debian's wine prints unless WINEDEBUG holds
# -all. Wine lacks the socket options quinn's default UDP layer insists on, so the core is told to
# use plain sockets (core/src/net/socket.rs).
wine_runner="env WINEDEBUG=-all MORK_PLAIN_UDP=1 wine"
# variant_runner <variant>: what a variant's binary runs under: wine_runner for windows, nothing
# for the others, which run as they are.
variant_runner() { [ "$1" != windows ] || echo "$wine_runner"; }

# The headless client's binary for a variant.
client_binary() {
    case "$1" in
        windows) echo "$(variant_dir windows)/client.exe" ;;
        *) echo "$(variant_dir "$1")/client" ;;
    esac
}

# The headless client built against a header whose digest is not its core's (build.sh).
other_digest_client_binary() {
    case "$1" in
        windows) echo "$(variant_dir windows)/client-other-digest.exe" ;;
        *) echo "$(variant_dir "$1")/client-other-digest" ;;
    esac
}

server_binary() {
    case "$1" in
        windows) echo "$cargo_dir/x86_64-pc-windows-gnu/release/mork-server.exe" ;;
        *) echo "$cargo_dir/release/mork-server" ;;
    esac
}

# Where a build records the identity of what it built (`harness stamp`): beside the client and beside the
# server, which the variants may share. A measurement needs both to name the same code.
client_identity() { echo "$(variant_dir "$1")/identity"; }
server_identity() { echo "$(dirname "$(server_binary "$1")")/identity"; }
# The optimised world tests are a third artefact, which only the bundle ships (build.sh's
# --bundle), with an identity of their own beside them.
world_identity() { echo "$(variant_dir "$1")/world-test.identity"; }

# libtest_lines: the output of a Rust test binary run one test at a time and uncaptured
# (`--test-threads 1 --nocapture`, as world.sh runs the world tests), filtered so that every line its
# tests print starts a line of its own, where the lines' readers look for it (the trial driver's
# tools/harness/src/trial/logs.rs, and anyone's grep). libtest announces a test as `test <name> ... `
# and ends that line only with the test's result, so the test's first printed line would follow the
# announcement on it: whatever follows the announcement goes to the next line, the result of a test
# that prints nothing too, so that a result always stands alone. Line by line as it comes.
libtest_lines() { sed -u 's/^\(test [^ ]* \.\.\.\) \(.\)/\1\n\2/'; }

# stop_on_exit <pid>: the process is stopped when the script exits, with every other one named so;
# remove_on_exit <path>: the folder or file is removed then, after the processes are stopped, by the shell
# that named it, not by a subshell that inherits the list. The two are the one owner of the script's
# EXIT trap among the helpers here, so a script that uses either, or a helper that does (server_start,
# player_join), sets no EXIT trap of its own.
stopped_on_exit=""
removed_on_exit=()
removing_shell=""
on_exit() {
    # shellcheck disable=SC2086 # the list is words
    kill $stopped_on_exit 2> /dev/null || true
    [ "$BASHPID" != "$removing_shell" ] || rm -rf -- "${removed_on_exit[@]}"
}
stop_on_exit() {
    stopped_on_exit="$stopped_on_exit $1"
    trap on_exit EXIT
}
remove_on_exit() {
    removed_on_exit+=("$1")
    removing_shell=$BASHPID
    trap on_exit EXIT
}

# process_stop <pid>: stops a process the script started and waits for it, whether or not it still
# runs, so that it has ended before whatever follows: a run's stamp counts its CPU time only then.
process_stop() {
    kill "$1" 2> /dev/null || true
    wait "$1" 2> /dev/null || true
}

# kill_tree <pid>: the process and everything below it, children first. A script that starts its
# work in the background (bundle-run.sh's run) ends it so on an interrupt; the run scripts start
# their servers under timeout, which moves them to a process group of their own that a hangup
# misses.
kill_tree() {
    local child
    for child in $(pgrep -P "$1"); do kill_tree "$child"; done
    kill "$1" 2> /dev/null || true
}

# server_start <log> [seconds [set [sessions [persistent data]]]]: starts the Linux server on a free local port, logging
# to <log>, and sets server_pid and address; with a time limit (empty for none) it is ended once that
# has passed, so a hung run cannot hold the machine. It runs on content set <set>, base unless named,
# and stops once <sessions> sessions have ended, one unless named. When set, the `server_extra_args` array
# appends extra arguments to the server command line. It is stopped when the script exits.
# A server that does not start is stopped, server_pid left empty, and server_start fails, saying why:
# unguarded, the script ends; a stamped run carries the failure to its verdict (budget.sh's gate), so
# its stamp still ends. Its caller may handle the failure, which turns errexit off in here, so the
# steps whose failure must stop the start are guarded.
server_start() {
    server_pid=""
    log_fresh "$1"
    if [ -n "${5:-}" ]; then
        server_start_data=$5
    else
        server_start_data=$(server_data "$1") || return 1
        remove_on_exit "$server_start_data"
    fi
    server_start_content=$(content_dir "${3:-base}") || return 1
    server_start_sessions=${4:-1}
    server_start_extra=()
    [ -z "${server_extra_args+set}" ] || server_start_extra=("${server_extra_args[@]}")
    if [ -n "${2:-}" ]; then
        timeout "$2" "$(server_binary linux)" --listen 127.0.0.1:0 --sessions "$server_start_sessions" \
            --content "$server_start_content" --data "$server_start_data" "${server_start_extra[@]}" > "$1" 2>&1 &
    else
        "$(server_binary linux)" --listen 127.0.0.1:0 --sessions "$server_start_sessions" \
            --content "$server_start_content" --data "$server_start_data" "${server_start_extra[@]}" > "$1" 2>&1 &
    fi
    server_pid=$!
    stop_on_exit "$server_pid"
    address=$(server_log_address "$1" "$server_pid") && return 0
    echo "the server did not start" >&2
    cat "$1" >&2
    process_stop "$server_pid"
    server_pid=""
    return 1
}

# server_end <run status>: ends the server server_start started (server_pid) before the run's stamp
# ends, as its CPU time counts in the run's own only once it has ended, and sets server_status. After
# a run that passed, it waits for the server, and server_status is the server's; a run that failed
# leaves it waiting on its session, so it is stopped, and server_status is 0, as the run has failed
# already. A server that did not start has nothing to end.
server_end() {
    server_status=0
    [ -n "$server_pid" ] || return 0
    if [ "$1" -eq 0 ]; then
        wait "$server_pid" || server_status=$?
    else
        process_stop "$server_pid"
    fi
}

# A trial must not inherit saved play when a log name is reused. The caller removes the temporary
# folder on exit; the suffix also excludes it from deploy.sh's returned bundle.
server_data() { mktemp -d "${1%.log}-XXXXXX-data"; }
player_folder() { echo "${1%.log}-player"; }

# How long a headless player has to join, in seconds.
player_join_seconds=30

# player_join <log> <guard seconds> <content> [client arguments...]: starts a headless player on content folder
# <content> against the server at $address, logging to <log>, its folder emptied first, ended within
# <guard seconds>; returns once it has joined, so that it takes the next seat, and sets player_pid. It is stopped
# when the script exits. A player that does not join within player_join_seconds is stopped, and player_join fails,
# saying why, as server_start does.
player_join() {
    player_join_log=$1
    player_join_folder=$(player_folder "$1")
    player_join_guard=$2
    player_join_content=$3
    shift 3
    rm -rf -- "$player_join_folder"
    log_fresh "$player_join_log"
    timeout "$player_join_guard" "$(client_binary linux)" --content "$player_join_content" \
        --player "$player_join_folder" "$@" "$address" > "$player_join_log" 2>&1 &
    player_pid=$!
    stop_on_exit "$player_pid"
    for _ in $(seq "$((player_join_seconds * 10))"); do
        ! grep -q '^joined: ' "$player_join_log" || return 0
        kill -0 "$player_pid" 2> /dev/null || break
        sleep 0.1
    done
    echo "the player logging to $player_join_log did not join within $player_join_seconds s:" >&2
    cat "$player_join_log" >&2
    process_stop "$player_pid"
    return 1
}

# log_fresh <log>: empties the log a server or a client is about to be started on, before it starts.
# The background process truncates it only once it runs, so until then a log left by an earlier run
# would name that run's address or say that run's player joined, and a log removed instead would not
# be there to read.
log_fresh() {
    : > "$1"
}

# server_log_address <log> [<pid>]: prints the address the server logging to <log> listens on, once
# it says so, within ten seconds; fails if it does not, and at once once the server's process <pid>,
# when given, has ended without saying so.
server_log_address() {
    for _ in $(seq 100); do
        # Asked before the log is read, so that a server that said so as it ended is not missed.
        server_log_ended=no
        [ -z "${2:-}" ] || kill -0 "$2" 2> /dev/null || server_log_ended=yes
        # A server under wine ends its lines with carriage returns.
        server_log_listening=$(tr -d '\r' < "$1" | awk '/^listening /{print $2}')
        if [ -n "$server_log_listening" ]; then
            echo "$server_log_listening"
            return 0
        fi
        [ "$server_log_ended" = no ] || return 1
        sleep 0.1
    done
    return 1
}

# content_dir <set>: prints the compiled folder of content/sets/<set>.content.ts, and refuses a set that
# is not there, a deleted one included, since content.sh removes its folder.
content_dir() {
    [ -d "$content_root/$1" ] || { echo "no content set $1 in $content_root: content.sh compiles it" >&2; return 1; }
    echo "$content_root/$1"
}

# assets_unpack: the one way the pinned asset packs reach assets_dir. `mork-assets unpack` fetches what
# the pin names into the shared cache, keeps a folder already unpacked from this pin and unpacks any
# other, so a build or deploy step that needs them calls this and makes its own input. It downloads only
# what the shared cache lacks, and digests the cached packs on every call. It reads the
# compiled base set: content.sh first. The tool locks the folder (assets_dir.lock) across its check
# and its unpack, so two callers at once in one checkout do not race.
assets_unpack() {
    assets_content=$(content_dir base) || return 1
    (cd "$here" && cargo run --quiet -p mork-assets -- unpack "$assets_content" "$assets_dir")
}

# assets_needed <who>: refuses a run that must not unpack, as a bundle's run, which has no toolchain,
# or a measured one, which builds nothing, when assets_dir holds no unpacked packs, naming the one
# command that unpacks them.
assets_needed() {
    [ -f "$assets_dir/.unpacked" ] || { echo "$1: no unpacked assets in $assets_dir; mise run assets unpacks them" >&2; exit 1; }
}

# How the frames of a window under a virtual X server reach a screen, as a stamp names it.
xvfb_render_path="window under Xvfb"

# display_needed <who>: refuses a run that draws, measurement or evidence, (exit 2) that has no real
# display to draw on, MORK_DISPLAY, unless MORK_SOFTWARE_RENDER=1 asks for a software run by name
# (D-NBONQOCRU2UWE2FN): without one, window_client draws under a virtual X server, whose software
# renderer measures nothing of the GPU. Such a run measures nothing (budget.sh's budget_run_measures)
# and a stamped one's stamp names the render path. The one check every run that draws makes before it
# stamps or starts anything, and bundle-run.sh before the run waits (budget.sh's budget_run_display).
display_needed() {
    [ -z "${MORK_DISPLAY:-}" ] && [ "${MORK_SOFTWARE_RENDER:-}" != 1 ] || return 0
    echo "$1 draws on a real display: set MORK_DISPLAY, or MORK_SOFTWARE_RENDER=1 for a software run" >&2
    exit 2
}

# gpu_power: the line saying whether each GPU slept as a client launched, by its render node, its
# vendor and its runtime power state, as the kernel gives them: a first frame's whole span from launch
# holds the GPU's wake, which the part's order alone does not prove it met (scenarios.sh).
gpu_power() {
    gpu_power_nodes=""
    for gpu_power_node in /sys/class/drm/renderD*; do
        [ -r "$gpu_power_node/device/power/runtime_status" ] || continue
        gpu_power_vendor=unknown
        [ -r "$gpu_power_node/device/vendor" ] && gpu_power_vendor=$(cat "$gpu_power_node/device/vendor")
        gpu_power_nodes+="${gpu_power_nodes:+, }${gpu_power_node##*/} $gpu_power_vendor"
        gpu_power_nodes+=" $(cat "$gpu_power_node/device/power/runtime_status")"
    done
    # Not `gpu ...`, the start of the client's own line that the stamp names the GPU by.
    echo "gpus at launch: ${gpu_power_nodes:-unknown}"
}

# window_fresh <log>: a windowed client about to run logging to <log> has drawn nothing yet: its log is
# emptied and render_path names no render path. A stamped run whose client never ran, or failed before
# it named its GPU, then ends its stamp as one that drew nothing (`harness stamp-end`), not with the
# GPU an earlier run's log named. window_client starts so, and a stamped run that starts a server or
# players first calls it as its stamp begins.
window_fresh() {
    render_path=""
    log_fresh "$1"
}

# window_client <log> <seconds> <client arguments...>: runs the windowed client to its end, logging
# to <log>: on the X display MORK_DISPLAY names when it is set, else under a virtual X server, whose
# software renderer measures nothing of the GPU. Sets render_path, which a stamp needs to tell the
# two apart: the display, its mode as xrandr gives it, and what the client found of it, its
# `display:` line (client/src/display.c): whether a compositor runs, the window manager and the
# window's size. Returns the client's status. The virtual X server is started, stopped and waited
# for here, not by xvfb-run, which leaves it to die after its own exit: unwaited, its CPU time would
# count as another process's in the stamp of the run that drew. Its own names start window_, as the scripts that
# source this file have theirs. It plays a player new to every server, who is asked whether to trust
# its key: the arguments answer with --ui-clicks. One that fails before its client runs, its content
# missing or its display asleep, says why and fails with render_path empty and its log empty
# (window_fresh). Its caller handles its failure, which turns errexit off in here, so the steps whose
# failure must stop the start are guarded.
window_client() {
    window_log=$1 window_seconds=$2
    shift 2
    window_fresh "$window_log"
    window_binary=$(variant_dir linux)/client-window
    # The player is made afresh, as one who trusted a server an earlier run left on the same port
    # would not be asked.
    window_player=$(player_folder "$window_log")
    rm -rf -- "$window_player"
    # The actors it draws are loaded from the unpacked asset packs. With window_no_assets=yes it is
    # given no --assets and runs in a working directory of its own, empty, so that it finds no
    # default folder there either and plays without actors. A later --content or --assets in the
    # arguments is the one the client takes.
    window_content=$(content_dir base) || return 1
    window_cwd=$PWD
    if [ "${window_no_assets:-no}" = yes ]; then
        window_cwd=${window_log%.log}-no-assets
        rm -rf -- "$window_cwd"
        mkdir -p "$window_cwd"
        set -- --content "$window_content" --player "$window_player" "$@"
    else
        set -- --content "$window_content" --assets "$assets_dir" --player "$window_player" "$@"
    fi
    if [ -n "${MORK_DISPLAY:-}" ]; then
        # A screen that has gone to sleep holds presentation to about once a second, so its frames
        # would measure the sleep: it is woken, and a run on one that stays asleep fails.
        DISPLAY=$MORK_DISPLAY xset dpms force on || { echo "could not wake X display $MORK_DISPLAY" >&2; return 1; }
        DISPLAY=$MORK_DISPLAY xset s reset
        if grep -Eq 'Monitor is (Off|Standby|Suspend)' <<< "$(DISPLAY=$MORK_DISPLAY xset q)"; then
            echo "X display $MORK_DISPLAY stays asleep" >&2
            return 1
        fi
        render_path="window on X display $MORK_DISPLAY, mode $(display_mode)"
        window_status=0
        gpu_power > "$window_log"
        (cd "$window_cwd" && DISPLAY=$MORK_DISPLAY exec timeout "$window_seconds" "$window_binary" "$@") >> "$window_log" 2>&1 \
            || window_status=$?
    else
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
            process_stop "$window_xvfb_pid"
            echo "the virtual X server did not start:" >&2
            cat "${window_log%.log}-xvfb.log" >&2
            return 1
        fi
        render_path=$xvfb_render_path
        window_status=0
        (cd "$window_cwd" && DISPLAY=:$window_display exec timeout "$window_seconds" "$window_binary" "$@") > "$window_log" 2>&1 \
            || window_status=$?
        process_stop "$window_xvfb_pid"
    fi
    window_found=$(sed -n '/^display: /{s///p;q}' "$window_log")
    render_path="$render_path; ${window_found:-the client said nothing of the display}"
    return "$window_status"
}

# window_close <log>: closes the window of the client window_client runs logging to <log> as its
# player would, by the close a window manager sends (window-close) to the window the client titles
# mork (window_main.c), on the display window_client gave it: call it under the same MORK_DISPLAY as
# that window_client. Fails when the window cannot be closed so.
window_close() {
    if [ -n "${MORK_DISPLAY:-}" ]; then
        window_close_display=$MORK_DISPLAY
    else
        window_close_display=:$(cat "${1%.log}-xvfb-display")
    fi
    DISPLAY=$window_close_display "$(variant_dir linux)/window-close" mork
}

# display_in_use: the mode in use on the first output of the X display MORK_DISPLAY names, as xrandr
# marks it with a star, as `<width>x<height> <hz>`; nothing when there is none to read, xrandr's
# failure among them.
display_in_use() {
    display_xrandr=$(DISPLAY=$MORK_DISPLAY xrandr --current 2> /dev/null) || display_xrandr=""
    awk '{ for (i = 2; i <= NF; i++) if ($i ~ /\*/) { sub(/[*+]+$/, "", $i); print $1, $i; exit } }' <<< "$display_xrandr"
}

# display_mode: that mode and its refresh as `<width>x<height> at <hz> Hz`; `unknown` when xrandr
# does not say.
display_mode() {
    window_mode=$(display_in_use | awk '{ print $1 " at " $2 " Hz" }')
    echo "${window_mode:-unknown}"
}

# display_refresh_hz: that mode's refresh rate; nothing when there is none to read.
display_refresh_hz() {
    display_in_use | awk '{ print $2 }'
}

# quote <word>...: the words as one shell-safe string, for a command line another host's shell reads
# (deploy.sh, suite-measure.sh).
quote() {
    quote_separator=""
    for quote_word in "$@"; do
        printf "%s'%s'" "$quote_separator" "$(printf %s "$quote_word" | sed "s/'/'\\\\''/g")"
        quote_separator=" "
    done
}

# remote <host> <command>: runs a command line, built and quoted here, in the shell there. It never
# asks for a password and reads nothing from here, and a link that stays dead for a few minutes ends
# it; its status is the command's, or ssh's 255. Its output passes as it is, a stream of files too.
# shellcheck disable=SC2029 # the command is built and quoted here, so it expands here
remote() { ssh -o BatchMode=yes -o ServerAliveInterval=60 -n "$1" "$2"; }
# remote_run <host> <command>: the same on a terminal there, so that an interrupt here, or the dead
# link, hangs up the run there. The terminal ends its lines with carriage returns, which strip_cr
# takes off, and would garble a stream of files.
# shellcheck disable=SC2029
remote_run() { ssh -q -o BatchMode=yes -o ServerAliveInterval=60 -n -tt "$1" "$2"; }
# strip_cr: its input with each line's carriage return taken off, line by line as the lines come; a
# carriage return inside a line, a progress bar's redraw, stays, as the log then shows what was drawn.
strip_cr() { sed -u 's/\r$//'; }
