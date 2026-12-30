# shellcheck shell=bash disable=SC2034 # the variables are used by the scripts that source this
# Sourced by the build scripts: where things live. Everything a checkout generates for itself goes
# under MORK_OUT, the checkout's own folder inside MORK_BUILD; what every checkout on the host shares,
# the third-party store below, sits beside it. mise.toml sets it, always from the checkout's own path;
# the fallback keys it the same way (checkout_key) for scripts run outside mise, which may pass their
# own MORK_OUT, any folder but another checkout's own (below).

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
# A script of one checkout, called directly from a shell that carries another's MORK_OUT or
# CARGO_TARGET_DIR, would build its own code into that checkout's folder, where cargo, which names
# the packages alike in every checkout, takes it for that checkout's: a checkout is refused a folder
# that is another's. The folders themselves are compared, not their names: a MORK_BUILD that ends in
# a slash has mise.toml name them with two, and it may be reached through a symlink. A folder that no
# checkout's key names is anyone's to give. Where there is no
# checkout to compare with (a bundle, or env.sh sourced from `bash -c`, whose $0 is no file),
# nothing is refused.
# squeeze <path>: $squeezed is the path with single slashes and none at its end.
squeeze() {
    squeezed=$1
    while [[ $squeezed == *//* ]]; do squeezed=${squeezed//\/\//\/}; done
    squeezed=${squeezed%/}
}
refuse_another_checkouts_folder() {
    local given owner root
    [ -f "$0" ] && [ -f "$here/Cargo.toml" ] || return 0
    squeeze "$build_root"
    root=$squeezed
    for given in "$@"; do
        squeeze "$given"
        given=$squeezed
        [ "${given%/*}" = "$root" ] || [ "${given%/*}" -ef "$root" ] || continue
        is_checkout_key "${given##*/}" || continue
        [ "${given##*/}" != "$(checkout_key "$here")" ] || continue
        owner="no record names it"
        [ ! -f "$given/checkout" ] || IFS= read -r owner < "$given/checkout" || true
        echo "env.sh: $given is another checkout's build folder ($owner), not one for $here: run \`cd $here && mise x -- <script>\`" >&2
        exit 1
    done
}
squeeze "${CARGO_TARGET_DIR:-}"
cargo_given=$squeezed
refuse_another_checkouts_folder "${MORK_OUT:-}" "${cargo_given%/*}"
out=${MORK_OUT:-$build_root/$(checkout_key "$here")}
# Each checkout's folder names the checkout it belongs to in its file `checkout`, written by the first
# script that runs once the folder is there, and written again by one that finds it naming another
# path (a folder copied whole): prune-builds.sh removes a folder only when the checkout its record
# names is gone, or, in a folder that cargo run bare made with no record, the checkout its build
# names. A run whose folder is not its checkout's own (a MORK_OUT given by hand, env.sh
# sourced from `bash -c`, which finds no checkout of its own) writes none. It is written beside and renamed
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
# The pinned asset packs of skelly-assets and mork's own baked figures, unpacked for the client (assets_unpack).
assets_dir=$out/assets
figures_dir=${MORK_FIGURES:-$out/figures}
# The compiled content sets (content.sh), a folder each; a bundle carries them compiled. mork-content
# holds $content_root.lock across a run, as mork-assets holds $assets_dir.lock across an unpack.
# The shipped tree is the default. A caller that measures selects a tree of its own, named by a view
# statement in content/measured (select_content_tree, which MORK_MEASURED_VIEW does at the start): the
# statement stands in for content/local/view_distance.ts where content/local imports it, so the sets that
# inherit the view take it and one that imports the shipped statement itself keeps it. Every reader of
# compiled content follows the selection: here, in test-support's `compiled` and in the harness's
# layout (tools/harness/tests/checkout.rs holds them together), all by MORK_MEASURED_VIEW. A bundle
# carries the tree it was made from as its `out/content`, so a bundle's own scripts select none.
# select_content_tree [<view>]: selects the tree of that view's statement, the shipped tree with none.
select_content_tree() {
    content_tree=${1:-shipped}
    content_root=$out/content${1:+-$1}
    if [ -n "${1:-}" ]; then export MORK_MEASURED_VIEW=$1; else unset MORK_MEASURED_VIEW; fi
}
select_content_tree "${MORK_MEASURED_VIEW:-}"
# The view the reference machine measures at, which deploy.sh's bundle and the suite select (D-CBCY4M2MH23FPM7A).
reference_view=reference-machine

# glibc floor for the Linux build: Debian 11 / Ubuntu 20.04. The binary runs on any glibc at least
# that new, while cargo builds against the host's Rust std. The build checks the floor held.
glibc_floor=2.31
linux_target=x86_64-linux-gnu.$glibc_floor
windows_target=x86_64-windows-gnu

# Pinned third-party code and what is compiled from it, shared by every checkout on the host and
# cached on CI: its sources (deps.sh), files written as C sources (embed.sh), the plants' meshes
# (plants.sh), its objects (vendor.sh) and Luau's analyzer (ui-analyze.sh).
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
        # The first line, taken without a pipe: `head` ends after one line, and now and then bash was
        # killed for writing the next, with no word said (141).
        *) compiler_version=$("$1" --version) || return 1; echo "${compiler_version%%$'\n'*}" ;;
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
# EXIT trap among the helpers here, so a script that uses either sets no EXIT trap of its own.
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

# kill_tree <pid>: the process and everything below it, children first. A script that starts its
# work in the background (bundle-run.sh's run) ends it so on an interrupt, the harness's runs and
# the servers and clients they start included: the harness starts each in a process group of its own,
# which a signal to the run's group misses.
kill_tree() {
    local child
    for child in $(pgrep -P "$1"); do kill_tree "$child"; done
    kill "$1" 2> /dev/null || true
}

# content_dir <set>: prints the compiled folder of content/sets/<set>.content.ts, and refuses a set that
# is not there, a deleted one included, since content.sh removes its folder.
content_dir() {
    [ -d "$content_root/$1" ] || { echo "no content set $1 in $content_root: content.sh compiles it" >&2; return 1; }
    echo "$content_root/$1"
}

# content_source <set>: prints the source of the set, content/sets/<set>.content.ts, and refuses a set the
# checkout does not hold: a run that names a set asks it before a build whose compile would fail minutes later.
# A set name is a file name, never a path, so what is not one is refused whole.
content_source() {
    [[ $1 =~ ^[a-z0-9][a-z0-9-]*$ ]] && [ -f "$here/content/sets/$1.content.ts" ] \
        || { echo "no content set $1 in $here/content/sets" >&2; return 1; }
    echo "$here/content/sets/$1.content.ts"
}

# assets_unpack: the one way the pinned asset packs reach assets_dir. `mork-assets unpack` fetches what
# the pin names into the shared cache, keeps a folder already unpacked from this pin and unpacks any
# other, so a build or deploy step that needs them calls this and makes its own input. It downloads only
# what the shared cache lacks, and digests the cached packs on every call. It reads the
# compiled base set: content.sh first. The tool locks the folder (assets_dir.lock) across its check
# and its unpack, so two callers at once in one checkout do not race.
assets_unpack() {
    assets_content=$(content_dir base) || return 1
    "$here/scripts/figures.sh"
    (cd "$here" && MORK_FIGURES=$figures_dir cargo run --quiet -p mork-assets -- unpack "$assets_content" "$assets_dir")
}

# display_needed <who>: refuses a run that draws, measurement or evidence, (exit 2) that has no real
# display to draw on, MORK_DISPLAY, unless MORK_SOFTWARE_RENDER=1 asks for a software run by name
# (D-NBONQOCRU2UWE2FN): without one, the harness would draw under a virtual X server, whose software
# renderer measures nothing of the GPU. Such a run measures nothing (budget.sh's budget_run_measures)
# and a stamped one's stamp names the render path. The check bundle-run.sh, scenarios.sh and trial.sh
# make before their run waits (budget.sh's budget_run_display) or their first part starts.
display_needed() {
    [ -z "${MORK_DISPLAY:-}" ] && [ "${MORK_SOFTWARE_RENDER:-}" != 1 ] || return 0
    echo "$1 draws on a real display: set MORK_DISPLAY, or MORK_SOFTWARE_RENDER=1 for a software run" >&2
    exit 2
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
