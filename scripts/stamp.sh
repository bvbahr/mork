#!/bin/sh
# The stamp every measurement carries (D-RD4M4XKIL3AKTVZI): which code, which hardware and how busy
# the machine was. A result without a complete stamp is not a measurement, so a script reports its
# numbers only after `end` succeeds, and deploy fails a run whose logs hold no complete stamp.
#   stamp.sh identity                       the commit, whether the checkout is clean (else a hash of the changes), a name
#   stamp.sh begin <file> <debug|release|asan> [identity file]
#                                           starts the stamp. The identity file is what the build wrote beside
#                                           its binaries; without one the checkout's own identity is taken
#   stamp.sh end <file> <draws|headless> [client log]
#                                           adds the load after the run and the GPU that drew, then verifies.
#                                           A run that draws needs the client's `gpu` line in its log
#   stamp.sh verify <file>...               fails unless every part is there and none is unknown
#   stamp.sh verify-folder <folder>         verifies every *.stamp under it, and fails when there is none
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
# One decimal separator and one column layout, whatever the host's locale.
export LC_ALL=C

# How many of the busiest other processes the stamp names.
busiest=3
parts="commit changes name checkout profile host cpu-model threads load-before busiest-before ticks-before
    load-after busiest-after ticks-after others gpu"

usage() {
    awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0" >&2
    exit 2
}
die() { echo "stamp: $*" >&2; exit 1; }

# The checkout's identity: the one place it is worked out. The hash covers what a commit would
# change, tracked or untracked, so two dirty trees differ when their changes do.
identity() {
    commit=$(git -C "$here" rev-parse HEAD)
    name=$(printf %s "$commit" | cut -c1-10)
    changes=clean
    if [ -n "$(git -C "$here" status --porcelain)" ]; then
        changes=$({
            git -C "$here" diff --binary --no-ext-diff --no-textconv --no-color HEAD
            git -C "$here" ls-files --others --exclude-standard -z | (cd "$here" && xargs -0 -r sha256sum)
        } | sha256sum | cut -d' ' -f1)
        name=$name-$(printf %s "$changes" | cut -c1-8)
    fi
    echo "commit $commit"
    echo "changes $changes"
    echo "name $name"
}

cpu_model() {
    awk -F': ' '/^model name/ { model = $2 } END { gsub(/^ +| +$/, "", model); gsub(/ +/, " ", model); print model }' /proc/cpuinfo
}

# load <when>: the load average, and the busiest processes other than the one measuring.
load() {
    echo "load-$1 $(cut -d' ' -f1-3 /proc/loadavg)"
    top -b -w 512 -n 2 -d 0.5 -o %CPU | awk -v when="$1" -v count="$busiest" '
        /^top -/ { rows = 0; reading = 0; next }
        /^ *PID / { for (i = 1; i <= NF; i++) { if ($i == "%CPU") cpu = i; if ($i == "COMMAND") name = i }; reading = 1; next }
        reading && $name != "top" && rows < count { rows++; line[rows] = $cpu "% " $name }
        END {
            if (!cpu || !name) { print "stamp: top printed no %CPU and COMMAND columns" > "/dev/stderr"; exit 1 }
            out = "busiest-" when
            for (i = 1; i <= rows; i++) out = out (i > 1 ? "," : "") " " line[i]
            print out
        }'
}

# ticks <when>: the machine's busy and idle CPU time (clock ticks, since boot), the CPU time of the
# script that called us and of the children it has waited for, and the time now.
ticks() {
    machine=$(awk '/^cpu / { print $2 + $3 + $4 + $7 + $8 + $9, $5 + $6 }' /proc/stat)
    # The fields after the command name, which may hold spaces: utime, stime, cutime, cstime.
    own=$(awk '{ sub(/^.*\) /, ""); print $12 + $13 + $14 + $15 }' "/proc/$PPID/stat")
    echo "ticks-$1 $machine $own $(date +%s.%N)"
}

# others: the CPU seconds the rest of the machine used while the run went on.
others() {
    awk -v hz="$(getconf CLK_TCK)" -v threads="$(nproc --all)" '
        /^ticks-before / { busy0 = $2; own0 = $4; time0 = $5 }
        /^ticks-after / { busy1 = $2; own1 = $4; time1 = $5 }
        END { printf "others %.1f cpu-seconds over %.1f s on %d threads, the run itself %.1f\n",
                  (busy1 - busy0 - (own1 - own0)) / hz, time1 - time0, threads, (own1 - own0) / hz }' "$1"
}

# A run that draws must name its GPU; the headless clients say there is none, and it is never guessed.
check_gpu() {
    case "$1" in
        "gpu none"*) ;;
        "gpu vendor unknown "*|*"| renderer unknown "*) die "the GPU that drew is unknown: $1" ;;
        "gpu vendor "*) ;;
        *) die "not a gpu line: $1" ;;
    esac
}

verify() {
    for file in "$@"; do
        [ -f "$file" ] || die "$file is missing: a result without a stamp is not a measurement"
        for part in $parts; do
            grep -q "^$part ." "$file" || die "$file has no '$part': a result without a complete stamp is not a measurement"
        done
        check_gpu "$(grep '^gpu ' "$file")"
    done
}

begin() {
    file=$1 profile=$2
    case "$profile" in debug|release|asan) ;; *) die "the profile is debug, release or asan, not '$profile'" ;; esac
    # A bundle has no checkout to compare with: it is the build, shipped.
    now=""
    git -C "$here" rev-parse HEAD > /dev/null 2>&1 && now=$(identity)
    built=${3:+$(cat "$3")}
    built=${built:-$now}
    [ -n "$built" ] || die "no identity: name the build's identity file, or run in a checkout"
    {
        echo "$built"
        if [ -z "$now" ]; then
            echo "checkout none, this is a bundle"
        elif [ "$built" = "$now" ]; then
            echo "checkout current"
        else
            echo "checkout moved on since the build"
        fi
        echo "profile $profile"
        echo "host $(uname -n)"
        echo "cpu-model $(cpu_model)"
        echo "threads $(nproc --all)"
        load before
        ticks before
    } > "$file"
}

end() {
    file=$1
    case "$2" in
        headless) gpu="gpu none: the headless client opens no graphics context" ;;
        draws)
            gpu=$(tr -d '\r' < "${3:?a run that draws needs the log of the client}" | grep -m1 '^gpu ') \
                || die "the client logged no 'gpu' line, so the stamp cannot name what drew"
            check_gpu "$gpu"
            ;;
        *) usage ;;
    esac
    { ticks after; load after; } >> "$file"
    summary=$(others "$file")
    {
        echo "$summary"
        echo "$gpu"
    } >> "$file"
    verify "$file"
}

command=${1:-}
[ "$#" -gt 0 ] && shift
case "$command" in
    identity) identity ;;
    begin) [ "$#" -ge 2 ] || usage; begin "$@" ;;
    end) [ "$#" -ge 2 ] || usage; end "$@" ;;
    verify) [ "$#" -gt 0 ] || usage; verify "$@" ;;
    verify-folder)
        [ "$#" -eq 1 ] || usage
        [ -n "$(find "$1" -name '*.stamp')" ] || die "no stamp under $1: the run's results are not measurements"
        find "$1" -name '*.stamp' | while read -r file; do verify "$file"; done
        ;;
    *) usage ;;
esac
