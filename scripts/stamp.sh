#!/bin/sh
# The stamp every measurement carries (D-RD4M4XKIL3AKTVZI): which code, which hardware and how busy
# the machine was. A result without a complete stamp is not a measurement, so reporting a result
# goes through `end`, which fails when the stamp is incomplete, and deploy through `verify-folder`.
#   stamp.sh identity                  the commit, whether the checkout was clean, and a name for the build
#   stamp.sh begin <file>              starts the stamp: identity, CPU, and the machine's load
#   stamp.sh end <file> <draws|headless> [client log]
#                                      adds the load after the run and the GPU that drew, then verifies.
#                                      A run that draws needs the client's `gpu` line in its log
#   stamp.sh verify <file>...          fails unless every part is there
#   stamp.sh verify-folder <folder>    verifies every *.stamp under it, and fails when there is none
# The identity comes from the bundle's own `provenance` when run inside one, else from git.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
# One decimal separator and one column layout, whatever the host's locale.
export LC_ALL=C

# How many of the busiest other processes the load records.
busiest=3
parts="commit changes name cpu load-before busiest-before load-after busiest-after gpu"

die() { echo "stamp: $*" >&2; exit 1; }

# The uncommitted changes, tracked and untracked, as one hash.
changes_hash() {
    {
        git -C "$here" diff HEAD
        git -C "$here" ls-files --others --exclude-standard -z | (cd "$here" && xargs -0 -r sha256sum)
    } | sha256sum | cut -d' ' -f1
}

identity() {
    if [ -f "$here/provenance" ]; then
        grep -E '^(commit|changes|name) ' "$here/provenance"
        return
    fi
    commit=$(git -C "$here" rev-parse HEAD)
    name=$(printf %s "$commit" | cut -c1-10)
    changes=clean
    if [ -n "$(git -C "$here" status --porcelain)" ]; then
        changes=$(changes_hash)
        name=$name-$(printf %s "$changes" | cut -c1-8)
    fi
    echo "commit $commit"
    echo "changes $changes"
    echo "name $name"
}

cpu() {
    awk -F': ' '/^model name/ { model = $2 } END { print model }' /proc/cpuinfo | tr -s ' '
}

# load <when>: the load average, and the busiest processes other than the ones measuring.
load() {
    echo "load-$1 $(cut -d' ' -f1-3 /proc/loadavg)"
    top -b -n 2 -d 0.5 -o %CPU | awk -v when="$1" -v count="$busiest" '
        /^top -/ { rows = 0; reading = 0; next }
        /^ *PID / { for (i = 1; i <= NF; i++) { if ($i == "%CPU") cpu = i; if ($i == "COMMAND") name = i }; reading = 1; next }
        reading && $name != "top" && rows < count { rows++; line[rows] = $cpu "% " $name }
        END { out = "busiest-" when; for (i = 1; i <= rows; i++) out = out (i > 1 ? "," : "") " " line[i]; print out }'
}

verify() {
    for file in "$@"; do
        [ -f "$file" ] || die "$file is missing: a result without a stamp is not a measurement"
        for part in $parts; do
            grep -q "^$part ." "$file" || die "$file has no '$part': a result without a complete stamp is not a measurement"
        done
    done
}

case "${1:-}" in
    identity) identity ;;
    begin)
        { identity; echo "cpu $(cpu), $(nproc) threads"; load before; } > "${2:?usage: stamp.sh begin <file>}"
        ;;
    end)
        file=${2:?usage: stamp.sh end <file> <draws|headless> [client log]}
        load after >> "$file"
        case "${3:?usage: stamp.sh end <file> <draws|headless> [client log]}" in
            headless) echo "gpu none: the headless client opens no graphics context" >> "$file" ;;
            draws)
                line=$(tr -d '\r' < "${4:?a run that draws needs the log of the client}" | grep -m1 '^gpu ') \
                    || die "the client logged no 'gpu' line, so the stamp cannot name what drew"
                echo "$line" >> "$file"
                ;;
            *) die "end: '$3' is neither draws nor headless" ;;
        esac
        verify "$file"
        ;;
    verify) shift; [ "$#" -gt 0 ] || die "usage: stamp.sh verify <file>..."; verify "$@" ;;
    verify-folder)
        folder=${2:?usage: stamp.sh verify-folder <folder>}
        [ -n "$(find "$folder" -name '*.stamp')" ] || die "no stamp under $folder: the run's results are not measurements"
        find "$folder" -name '*.stamp' | while read -r file; do verify "$file"; done
        ;;
    *) die "usage: stamp.sh identity | begin <file> | end <file> <draws|headless> [log] | verify <file>... | verify-folder <folder>" ;;
esac
