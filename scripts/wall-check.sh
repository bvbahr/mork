#!/usr/bin/env bash
# The wall check (D-XZPKTZAKR3B25SHE): a test asserts no host's speed, so test code reads no clock
# and compares none of the product's wall statistics but where it says why. A clock read is a raw
# one (`Instant::now`, `.elapsed()`, `SystemTime`, a sleep or a timeout, and in the C tests `now_ms`
# and `sleep_ms`); a wall statistic is a field the server or the network keeps in wall time
# (`.busy_wall`, `.lateness`, `.uptime`, `.age`) or a rate over one (`sent_kbit_per_s…`). Test code
# is every tracked file under a `tests/` folder, every `tests.rs`, the client's C test sources, and every Rust file under a
# `src/` folder from its first `#[cfg(test)]` line on, so a test module added later is covered
# without a list. Each hit is either
#   - in the scenarios' support (server/tests/support/), whose helpers measure into `Wall`, which
#     nothing can compare (test-support/src/wall.rs);
#   - on a line marked `// wall: <use>` (`/* wall: <use> */` in C), or under a comment line that is
#     only that marker, where <use> is
#       guard      a wait's limit, or a lower bound on a timer the code owns, which load only makes safer
#       pace       a sleep that spaces frames or ticks and decides no outcome
#       synthetic  an `Instant::now()` that only anchors synthetic instants
#       count      a count of a wall statistic's samples, no time in it read
#       report     in C, which has no `Wall`, a reading that is only printed
#   - or a window that decides an outcome, listed in .config/wall-windows.txt as `<path>: <the line,
#     trimmed>` until the step of slice/test-shape that removes it. An entry no hit uses fails too,
#     so the list only shrinks.
# Comment lines are not code and are not read. Run from a checkout's top, or with the top of another
# git work tree to check (scripts/wall-check-test.sh).
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
cd "${1:-$here}"

windows_file=.config/wall-windows.txt
rust_reads='Instant::now|\.elapsed\(\)|SystemTime|\bsleep(_until)?\(|\btimeout\(|\.(busy_wall|lateness|uptime|age)\b|\bsent_kbit_per_s'
c_reads='\b(now_ms|sleep_ms)\b'
marker='(//|/\*) wall: (guard|pace|synthetic|count|report)\b'
comment_line='^[[:space:]]*(//|/\*|\*)'

failed=0
fail() { echo "wall-check: $*" >&2; failed=1; }

declare -A windows=() used=()
if [ -f "$windows_file" ]; then
    while IFS= read -r entry; do
        case $entry in "" | "#"*) continue ;; esac
        windows[$entry]=1
    done < "$windows_file"
fi

# check_file <path> <pattern> <first line>: every hit of <pattern> in <path> from <first line> on.
check_file() {
    local path=$1 pattern=$2 from=$3 hits number text trimmed previous lines=()
    hits=$(grep -nE -- "$pattern" "$path") || return 0
    mapfile -t lines < "$path"
    while IFS= read -r hit; do
        number=${hit%%:*}
        text=${hit#*:}
        [ "$number" -ge "$from" ] || continue
        [[ ! $text =~ $comment_line ]] || continue
        [[ ! $text =~ $marker ]] || continue
        if [ "$number" -gt 1 ]; then
            previous=${lines[number - 2]}
            [[ ! $previous =~ ^[[:space:]]*$marker ]] || continue
        fi
        trimmed=${text#"${text%%[![:space:]]*}"}
        trimmed=${trimmed%"${trimmed##*[![:space:]]}"}
        if [ -n "${windows[$path: $trimmed]-}" ]; then
            used[$path: $trimmed]=1
        else
            fail "$path:$number reads the wall clock in a test, unmarked: $trimmed"
        fi
    done <<< "$hits"
}

# check_source <path>: a source file's test code, from its first `#[cfg(test)]` that test code
# follows. A test module kept in a file of its own is declared there (`mod tests;`) and read as that
# file, which is a `tests.rs` only by that name.
check_source() {
    local attributes attribute number declared
    attributes=$(grep -nF '#[cfg(test)]' "$1") || return 0
    while IFS= read -r attribute; do
        number=${attribute%%:*}
        declared=$(sed -n "$((number + 1))p" "$1")
        if [[ $declared =~ ^[[:space:]]*mod[[:space:]]+([a-z_]+)\;$ ]]; then
            [ "${BASH_REMATCH[1]}" = tests ] \
                || fail "$1:$((number + 1)) declares a test module the wall check cannot find; name it tests"
            continue
        fi
        check_file "$1" "$rust_reads" "$number"
        return
    done <<< "$attributes"
}

while IFS= read -r path; do
    case $path in
        server/tests/support/*) continue ;;
        */tests/*.rs | tests/*.rs | */tests.rs) check_file "$path" "$rust_reads" 1 ;;
        client/src/*_test*.c) check_file "$path" "$c_reads" 1 ;;
        src/*.rs | */src/*.rs) check_source "$path" ;;
    esac
done < <(git ls-files -- '*.rs' '*.c')

for entry in "${!windows[@]}"; do
    [ -n "${used[$entry]-}" ] || fail "$windows_file lists a window no test has any more: $entry"
done
exit "$failed"
