#!/usr/bin/env bash
# The wall check (D-XZPKTZAKR3B25SHE): a test asserts no host's speed, so test code reads no clock
# and compares none of the product's wall statistics but where it says why. A clock read is a raw
# one (`Instant::now`, `.elapsed()`, `.duration_since(`, `SystemTime`, `clock::now_ns`, a sleep or a
# timeout of any kind, and in the C tests `now_ms` and `sleep_ms`); a wall statistic is a field the
# server or the network keeps in wall time (`.busy_wall`, `.lateness`, `.uptime`, `.age`,
# `.load_overruns`, `.missed_ticks`) or a rate over one (`sent_kbit_per_s…`).
#
# Test code is every tracked file under a `tests/` folder, the client's C test sources, every item
# of a source file under `#[cfg(test)]` or `#[test]`, and every module test code keeps in a file of
# its own (`mod name;`), so a test module added later is covered without a list. The files are read
# as code by wall-check.awk: a comment or a string is never taken for a read. Each hit is either
#   - on a line that ends in the marker `// wall: <use>` (`/* wall: <use> */` in C), or under a
#     comment line that is only that marker, where <use> is
#       guard      a wait's limit, or a lower bound on a timer the code owns, which load only makes safer
#       pace       a sleep that spaces frames or ticks and decides no outcome
#       synthetic  an `Instant::now()` that only anchors synthetic instants (Rust)
#       count      a count no clock decides: a wall statistic's samples, or events of a run that
#                  steps without one (Rust)
#       report     a reading that is only printed, in C, which has no `Wall` (test-support/src/wall.rs)
#   - or a window that decides an outcome, listed in .config/wall-windows.txt as `<path>: <the line,
#     trimmed>` until the step of slice/test-shape that removes it, once for each line of the file
#     that reads so. A line more than the list names fails, and so does an entry no line uses, so
#     the list only shrinks.
# Run from a checkout's top, or with the top of another git work tree to check
# (scripts/wall-check-test.sh).
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
reader=$here/scripts/wall-check.awk
cd "${1:-$here}"

windows_file=.config/wall-windows.txt
reads='Instant::now|\.elapsed\(\)|duration_since\(|SystemTime|now_ns\(|sleep(_until)?\(|timeout\(|(now|sleep)_ms\('
reads+='|\.(busy_wall|lateness|uptime|age|load_overruns|missed_ticks)([^A-Za-z0-9_]|$)|sent_kbit_per_s'
rust_marker='// wall: (guard|pace|synthetic|count)'
c_marker='/\* wall: (guard|pace|report) \*/'

failed=0
fail() { echo "wall-check: $*" >&2; failed=1; }

# The windows, an entry once for each line it lets read.
declare -A listed=() used=()
if [ -f "$windows_file" ]; then
    while IFS= read -r entry; do
        case $entry in "" | "#"*) continue ;; esac
        listed[$entry]=$((${listed[$entry]-0} + 1))
    done < "$windows_file"
fi

# module_file <path> <name>: the file of module <name> that <path> declares, as rustc finds it; a
# name `=<path>` is a `path` attribute's, beside <path>.
module_file() {
    local folder=${1%/*} candidate
    if [[ $2 == =* ]]; then
        candidate=$(realpath -m --relative-to=. -- "$folder/${2#=}")
        [ -f "$candidate" ] && printf '%s\n' "$candidate"
        return
    fi
    case ${1##*/} in
        mod.rs | lib.rs | main.rs) ;;
        *) [[ $folder == tests || $folder == */tests ]] || folder=${1%.rs} ;;
    esac
    for candidate in "$folder/$2.rs" "$folder/$2/mod.rs"; do
        [ ! -f "$candidate" ] || { printf '%s\n' "$candidate"; return; }
    done
    return 1
}

# read_files <whole> <path>...: the reader's lines for the files, each declared module that is not
# yet test code added to `whole` and `queue`, and each hit to `hits` (path and line).
read_files() {
    local whole_files=$1 kind path number name file
    shift
    [ "$#" -gt 0 ] || return 0
    while read -r kind path number name; do
        case $kind in
            hit) hits+=("$path $number") ;;
            module)
                if file=$(module_file "$path" "$name"); then
                    [ -n "${whole[$file]-}" ] || { whole[$file]=1; queue+=("$file"); }
                else
                    fail "$path:$number declares a test module the wall check cannot find"
                fi
                ;;
        esac
    done < <(awk -v whole="$whole_files" -v reads="$reads" -f "$reader" "$@")
}

declare -A whole=()
queue=()
sources=()
while IFS= read -r path; do
    case $path in
        */tests/*.rs | tests/*.rs | client/src/*_test*.c) whole[$path]=1 queue+=("$path") ;;
        src/*.rs | */src/*.rs) sources+=("$path") ;;
    esac
done < <(git ls-files -- '*.rs' '*.c')

# The test items of the sources first, as they declare the modules that are test code whole, then
# those modules, until no module is new.
hits=()
read_files 0 "${sources[@]}"
item_hits=("${hits[@]}")
hits=()
while [ "${#queue[@]}" -gt 0 ]; do
    next=("${queue[@]}")
    queue=()
    read_files 1 "${next[@]}"
done
for hit in "${item_hits[@]}"; do
    [ -n "${whole[${hit% *}]-}" ] || hits+=("$hit")
done

# Each hit is marked, or a listed window.
read_path=""
lines=()
for hit in "${hits[@]}"; do
    path=${hit% *}
    number=${hit##* }
    [ "$path" = "$read_path" ] || { mapfile -t lines < "$path"; read_path=$path; }
    case $path in *.c) marker=$c_marker ;; *) marker=$rust_marker ;; esac
    ends_marked="${marker}[[:space:]]*\$"
    only_marker="^[[:space:]]*${ends_marked}"
    text=${lines[number - 1]}
    [[ ! $text =~ $ends_marked ]] || continue
    [ "$number" -eq 1 ] || [[ ! ${lines[number - 2]} =~ $only_marker ]] || continue
    trimmed=${text#"${text%%[![:space:]]*}"}
    trimmed=${trimmed%"${trimmed##*[![:space:]]}"}
    entry="$path: $trimmed"
    used[$entry]=$((${used[$entry]-0} + 1))
    [ "${used[$entry]}" -le "${listed[$entry]-0}" ] \
        || fail "$path:$number reads the wall clock in a test, unmarked: $trimmed"
done

for entry in "${!listed[@]}"; do
    [ "${used[$entry]-0}" -ge "${listed[$entry]}" ] \
        || fail "$windows_file lists a window no test has any more: $entry (${listed[$entry]} listed, ${used[$entry]-0} read)"
done
exit "$failed"
