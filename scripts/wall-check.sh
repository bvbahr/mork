#!/usr/bin/env bash
# The wall check (D-XZPKTZAKR3B25SHE): a test asserts no host's speed, so test code reads no clock
# and compares none of the product's wall statistics but where it says why. A clock read is a raw
# one (`Instant::now`, `.elapsed()`, `.duration_since(`, `SystemTime`, `clock::now_ns`, a sleep or a
# timeout of any kind, and in the C tests `now_ms` and `sleep_ms`); a wall statistic is a field the
# server or the network keeps in wall time (`.busy_wall`, `.lateness`, `.uptime`, `.age`,
# `.load_overruns`, `.square_overruns`, `.square_overrun_longest`, `.missed_ticks`) or a rate over one
# (`sent_kbit_per_s…`).
#
# Test code is every tracked file under a `tests/` folder, the client's C test sources, every item
# of a source file under `#[cfg(test)]` or `#[test]`, and every module test code keeps in a file of
# its own (`mod name;`), so a test module added later is covered without a list. The files are read
# as code by the reader below: a comment or a string is never taken for a read. Each hit is either
#   - on a line that ends in the marker `// wall: <use>` (`/* wall: <use> */` in C), or under a
#     comment line that is only that marker, where <use> is
#       guard      a wait's limit, or a lower bound on a timer the code owns, which load only makes safer
#                  or whose margin its comment names
#       pace       a sleep that spaces frames or ticks and decides no outcome
#       synthetic  an `Instant::now()` that only anchors synthetic instants (Rust)
#       count      a count no clock decides: a wall statistic's samples, or events of a run that
#                  steps without one (Rust)
#       measure    a reading of an ignored measure, run by hand or by a trial, which prints its
#                  figures and fails a suite on none of them (Rust)
#       report     a reading that is only printed, in C, which has no `Wall`
#                  (test-support/src/wall.rs)
#   - or a window that decides an outcome, listed in .config/wall-windows.txt as `<path>: <the line,
#     trimmed>`, once for each line of the file that reads so. The list is empty: a window is a
#     wall bound the suite has not yet moved to a measured figure, and a new one is not added. A
#     line more than the list names fails, and so does an entry no line uses, so the list only
#     shrinks.
# Run from a checkout's top, or with the top of another git work tree to check
# (scripts/wall-check-test.sh).
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
cd "${1:-$here}"

# The reader, an awk program: reads Rust or C files as code. Comments, and what strings and
# character literals hold, are not code, so a clock read named in either is not one. Prints, for
# each file it is given,
#   hit <path> <line>              a line of test code whose code matches `reads`, given in the
#                                  environment, as `-v` would take its backslashes for escapes
#   module <path> <line> <name>    a module test code declares and keeps in a file of its own (`mod
#                                  name;`), which is test code too; `=<path>` for its name when a
#                                  `path` attribute places it
# With whole=1 every line is test code. Otherwise only an item under `#[cfg(test)]` or `#[test]` is,
# from its attribute to the end of the item: the `}` that closes its body, or the `;` or `,` that
# ends an item without one. POSIX awk, as the build hosts' is mawk.
read -r -d '' reader << 'AWK' || true
FNR == 1 {
    rust = FILENAME ~ /\.rs$/
    nested = 0      # how many block comments the reading is in (Rust's nest, C's do not)
    closing = ""    # what ends the string the reading is in, if any
    escapes = 0     # whether a backslash escapes in that string (not in a raw one)
    depth = 0       # brackets open: (, [ and {
    region = 0      # whether the reading is in a test item
    placed = ""     # where a `path` attribute places the next module declared
}

{
    code = strip($0)
    tested = region || whole
    if (!whole) scan(code)
    if (tested) {
        if (code ~ ENVIRON["WALL_READS"]) print "hit", FILENAME, FNR
        declared(code)
    }
}

# strip(line): the line's code, with its comments left out and its strings and characters emptied.
# Keeps the state a string or block comment carries into the next line.
function strip(line,    out, at, length_of, two, rest, hashes) {
    if (nested == 0 && closing == "") {
        if (line ~ /^[ \t]*\/\//) return ""
        if (line !~ /\/[\/\*]|["']/) return line
        if (line !~ /\/\*|["']/) { sub(/\/\/.*/, "", line); return line }
    }
    out = ""
    at = 1
    length_of = length(line)
    while (at <= length_of) {
        two = substr(line, at, 2)
        if (nested > 0) {
            if (two == "*/") { nested--; at += 2; if (nested == 0) out = out " "; continue }
            if (rust && two == "/*") { nested++; at += 2; continue }
            at++
            continue
        }
        if (closing != "") {
            if (escapes && substr(line, at, 1) == "\\") { at += 2; continue }
            if (substr(line, at, length(closing)) == closing) { out = out "\""; at += length(closing); closing = ""; continue }
            at++
            continue
        }
        if (two == "//") break
        if (two == "/*") { nested = 1; at += 2; continue }
        rest = substr(line, at)
        if (rust && match(rest, /^b?r#*"/) && (at == 1 || substr(line, at - 1, 1) !~ /[A-Za-z0-9_]/)) {
            hashes = substr(rest, 1, RLENGTH)
            sub(/^b?r/, "", hashes)
            sub(/"$/, "", hashes)
            closing = "\"" hashes
            escapes = 0
            out = out "\""
            at += RLENGTH
            continue
        }
        if (substr(rest, 1, 1) == "\"") { closing = "\""; escapes = 1; out = out "\""; at++; continue }
        # A character, or in Rust a lifetime or a label, whose quote opens nothing.
        if (match(rest, /^'(\\.[^']*|[^\\'])'/)) { out = out "''"; at += RLENGTH; continue }
        out = out substr(rest, 1, 1)
        at++
    }
    return out
}

# scan(code): follows the brackets of a line's code, and a test item's start and end in it; a line a
# test item starts on is test code (`tested`).
function scan(code,    at, length_of, c) {
    if (!region && code !~ /#|[{}()\[\]]/) return
    length_of = length(code)
    for (at = 1; at <= length_of; at++) {
        c = substr(code, at, 1)
        if (!region && c == "#" && match(substr(code, at), /^#\[(cfg\(test\)|test)\]/)) {
            region = 1
            tested = 1
            base = depth
            opened = 0
            at += RLENGTH - 1
            continue
        }
        if (c == "{" || c == "(" || c == "[") {
            depth++
            if (region && c == "{" && depth == base + 1) opened = 1
        } else if (c == "}" || c == ")" || c == "]") {
            depth--
            if (region && (depth < base || (c == "}" && depth == base && opened))) region = 0
        } else if (region && depth == base && !opened && (c == ";" || c == ",")) {
            region = 0
        }
    }
}

# declared(code): each module the line declares and keeps in a file of its own, by its name, or as
# `=<path>` when a `path` attribute (on this line, from the raw text, or the one before) places it.
function declared(code,    rest, name) {
    if (match($0, /#\[path[ \t]*=[ \t]*"[^"]*"\]/)) {
        placed = substr($0, RSTART, RLENGTH)
        sub(/^[^"]*"/, "=", placed)
        sub(/"\]$/, "", placed)
    }
    rest = code
    while (match(rest, /(^|[^A-Za-z0-9_])mod[ \t]+[A-Za-z0-9_]+[ \t]*;/)) {
        name = substr(rest, RSTART, RLENGTH)
        sub(/^[^m]*mod[ \t]+/, "", name)
        sub(/[ \t]*;$/, "", name)
        if (placed != "") name = placed
        placed = ""
        print "module", FILENAME, FNR, name
        rest = substr(rest, RSTART + RLENGTH)
    }
}
AWK

windows_file=.config/wall-windows.txt
reads='Instant::now|\.elapsed\(\)|duration_since\(|SystemTime|now_ns\(|sleep(_until)?\(|timeout\(|(now|sleep)_ms\('
reads+='|\.(busy_wall|lateness|uptime|age|load_overruns|square_overruns|square_overrun_longest|missed_ticks)([^A-Za-z0-9_]|$)|sent_kbit_per_s'
rust_marker='// wall: (guard|pace|synthetic|count|measure)'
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
        # A file right in a package's `tests` is a crate of its own, one in a source folder of that name a module.
        *) [[ $folder != */src/* && ($folder == tests || $folder == */tests) ]] || folder=${1%.rs} ;;
    esac
    for candidate in "$folder/$2.rs" "$folder/$2/mod.rs"; do
        [ ! -f "$candidate" ] || { printf '%s\n' "$candidate"; return; }
    done
    return 1
}

# read_files <whole> <path>...: the reader's lines for the files, each declared module that is not
# yet test code added to `whole` and `queue`, and each hit to `hits` (path and line).
read_files() {
    local whole_files=$1 said kind path number name file
    shift
    [ "$#" -gt 0 ] || return 0
    said=$(WALL_READS=$reads awk -v whole="$whole_files" "$reader" "$@")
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
    done <<< "$said"
}

declare -A whole=()
queue=()
sources=()
while IFS= read -r path; do
    case $path in
        # Records and what units keep beside them are no code of the build, a probe's source included.
        .work/*) ;;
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
