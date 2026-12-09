#!/bin/sh
# The stamp every measurement carries (D-RD4M4XKIL3AKTVZI): which code, which hardware and how busy
# the machine was, with the CPU governor (D-4DCUEZRCVRYPM5K4, L-B4FDU6J4UGHQGRBS) and a laptop's
# power profile and supply. A result without a complete stamp is not a measurement, so a script
# reports its numbers under the stamp `end` leaves, and a measured suite run (budget.sh's
# budget_judge) or a run that measures (budget_run_measures, through budget_run_verdict) is void when
# it does not verify; deploy fails a run whose logs hold no complete stamp unless they say it measures
# nothing (verify-folder, through budget.sh's budget_logs_hold).
# <pid> is the script that runs the measurement, normally $$: its CPU time is the run's own.
#   stamp.sh identity               the commit, the tree of the files as they are, a name, which the
#                                   core's build announces as its build id; fails outside a checkout
#   stamp.sh unmoved <identity>     fails unless the checkout's identity is still <identity>, the one a
#                                   build recorded: what a build or a bundle takes from the checkout
#                                   must be the code its identity names
#   stamp.sh built <file>...        the identity the build wrote beside what it built; fails unless
#                                   every file holds the same one, so that the client and the server agree
#   stamp.sh begin <file> <test|release|asan|suite> <pid> [identity file]...
#                                   starts the stamp. test is cargo's test build: the dev profile,
#                                   with what Cargo.toml optimises in it; suite is the whole test
#                                   suite, which runs that and the release and asan builds. The
#                                   identity files are what the build wrote beside its binaries;
#                                   without any, the checkout's own is taken
#   stamp.sh end <file> <pid> headless
#   stamp.sh end <file> <pid> draws <client log> <render path>
#                                   adds the load after the run, the GPU that drew and the way its
#                                   frames reached a screen, then verifies. A CPU governor or a power
#                                   line that changed during the run is recorded as unknown, so the
#                                   stamp is refused. A run that draws needs the client's `gpu` line in its
#                                   log, and names its render path: a window on a real display and
#                                   one under a virtual X server are not the same measurement
#   stamp.sh verify <file>...       fails unless every part is there and none is unknown
#   stamp.sh verify-folder <folder> verifies every *.stamp under it, and fails when there is none
#   stamp.sh part <file> <part>     the part's value: its line without the part's name; <file> may
#                                   be -, for an identity on stdin
#   stamp.sh share <file>           the share of the machine's CPU, in percent and unrounded, that
#                                   other processes used during the run
#   stamp.sh share-over <seconds>   the same share over the next <seconds>, with no run but this
#                                   sample: what other processes use of the machine now
#   stamp.sh governor               the line the machine's CPU governor gives a stamp now
#   stamp.sh power                  the line the machine's power profile and supply give a stamp now
set -eu
# The checkout's own repository and index, whoever runs this: run from a git hook, or under a caller's
# GIT_INDEX_FILE, git would read the caller's instead. Outside a checkout, or without git, there is
# nothing to unset.
# shellcheck disable=SC2046 # the variables' names are words
unset $(git rev-parse --local-env-vars 2> /dev/null)
# Physical, so that it compares with what git reports for a checkout's top level.
here=$(cd "$(dirname "$0")/.." && pwd -P)
# One decimal separator and one column layout, whatever the host's locale.
export LC_ALL=C

# How many of the busiest other processes the stamp names.
busiest=3
parts="commit changes name checkout profile host cpu-model threads governor power load-before busiest-before
    ticks-before load-after busiest-after ticks-after others gpu render-path"

usage() {
    awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0" >&2
    exit 2
}
die() { echo "stamp: $*" >&2; exit 1; }

# Whether this is a checkout; a bundle shipped inside some other repository is not one.
in_checkout() { [ "$(git -C "$here" rev-parse --show-toplevel 2> /dev/null)" = "$here" ]; }

# The checkout's identity: the one place it is worked out. `changes` is the tree of the files as
# they are, tracked and untracked, made in a throwaway index so that the result depends on their
# content alone (not on what the real index has staged), and `clean` when that tree is the commit's own.
# Outside a checkout there is none: a bundle's identity is the one its build recorded.
identity() {
    in_checkout || die "$here is not a checkout of its own, so it has no identity"
    commit=$(git -C "$here" rev-parse HEAD)
    head_tree=$(git -C "$here" rev-parse 'HEAD^{tree}')
    name=$(printf %s "$commit" | cut -c1-10)
    index=$(mktemp -d)
    trap 'rm -f "$index/index"; rmdir "$index"' EXIT
    # The throwaway index starts as a copy of the real one. The real index is the list of tracked
    # files: `git add -A` keeps a tracked file that an ignore rule matches, and leaves out one the
    # index does not list, so an identity from any other start could give two contents of such a
    # file one tree. A checkout whose index is missing or cannot be copied therefore has no identity,
    # and the stamp fails. The copy also spares hashing the files git already knows: only the
    # changed ones are written to the repository. It keeps the index's modification time (-p): git
    # trusts a file whose cached stat matches its entry unless the file is no older than the index,
    # so a fresh time would hide a same-size edit made in the second git recorded for the file. An
    # entry marked assume-unchanged or skip-worktree would hide an edit too; nothing here sets one.
    real_index=$(git -C "$here" rev-parse --path-format=absolute --git-path index)
    cp -p "$real_index" "$index/index" \
        || die "the index $real_index cannot be copied: without the list of tracked files it holds, no identity can be told"
    tree=$(
        export GIT_INDEX_FILE="$index"/index
        git -C "$here" add -A && git -C "$here" write-tree
    )
    changes=clean
    if [ "$tree" != "$head_tree" ]; then
        changes=$tree
        name=$name-$(printf %s "$changes" | cut -c1-8)
    fi
    echo "commit $commit"
    echo "changes $changes"
    echo "name $name"
}

# unmoved <identity>: the checkout must still be the code the identity names.
unmoved() {
    now=$(identity)
    [ "$now" = "$1" ] && return 0
    recorded_name=$(printf '%s\n' "$1" | part - name 2> /dev/null) || recorded_name="?"
    now_name=$(printf '%s\n' "$now" | part - name)
    die "the checkout is $now_name, no longer $recorded_name, the code the build recorded; build again"
}

built() {
    [ "$#" -gt 0 ] || usage
    for file in "$@"; do
        [ -s "$file" ] || die "$file holds no identity: the build did not finish, or has not run"
        [ "$(cat "$file")" = "$(cat "$1")" ] || die "$file and $1 were built from different code; build again"
    done
    cat "$1"
}

cpu_model() {
    awk -F': ' '/^model name/ { model = $2 } END { gsub(/^ +| +$/, "", model); gsub(/ +/, " ", model); print model }' /proc/cpuinfo
}

# Where the kernel describes the machine: its cores and their clocks, its firmware's power profile
# and its power supplies. MORK_STAMP_SYS is for stamp-test alone, which points it at a made-up
# machine to prove how each kind is read.
sys=${MORK_STAMP_SYS:-/sys}
cpu_sys=$sys/devices/system/cpu

# The CPU frequency governor of the online cores. It roughly doubles CPU timings between
# powersave and performance (L-B4FDU6J4UGHQGRBS) and budgets are judged on powersave
# (D-CBCY4M2MH23FPM7A), so a line that is not plain powersave says so. When cores differ, it counts
# the cores on each. A machine whose kernel scales no core's clock, such as a virtual one, has none;
# one where some cores name no governor is unknown, and refused.
governor() {
    for core in "$cpu_sys"/cpu[0-9]*; do
        [ -d "$core" ] || continue
        # The first core often has no online switch: it cannot be taken offline.
        [ "$(cat "$core/online" 2> /dev/null || echo 1)" = 1 ] || continue
        if [ ! -d "$core/cpufreq" ]; then
            echo -
        else
            name=$(cat "$core/cpufreq/scaling_governor" 2> /dev/null) || name=""
            echo "${name:-?}"
        fi
    done | sort | uniq -c | awk '
        { cores[$2] = $1; kinds++; all += $1; only = $2; named = named (named ? ", " : "") $1 " " $2 }
        END {
            flag = ", not powersave: its CPU timings do not compare with the budgets (L-B4FDU6J4UGHQGRBS)"
            if (kinds == 1 && ("-" in cores)) print "governor none, the kernel scales no core'"'"'s clock" flag
            else if (!all) print "governor unknown: no core is described under the kernel'"'"'s cpu folder"
            else if (("-" in cores) || ("?" in cores))
                print "governor unknown: " (cores["-"] + cores["?"]) " of " all " cores name none"
            else if (kinds == 1) print "governor " only (only == "powersave" ? "" : flag)
            else print "governor mixed (" named " cores)" flag
        }'
}

# The firmware's power profile (ACPI's platform_profile, which sets how far a laptop's CPU may boost
# and for how long) and whether the machine runs on its mains supply: on a laptop each moves CPU
# timings as the governor does. A machine whose firmware offers no profile reads `profile none`, and
# one that describes no mains supply, such as a desktop or a virtual machine, `no mains described`.
# A mains supply that does not say whether it is online, while none says it is, is unknown, and
# refused.
power() {
    power_profile=$(cat "$sys/firmware/acpi/platform_profile" 2> /dev/null) || power_profile=""
    power_supply="no mains described"
    for supply in "$sys"/class/power_supply/*; do
        [ "$(cat "$supply/type" 2> /dev/null)" = Mains ] || continue
        case $(cat "$supply/online" 2> /dev/null) in
            1) power_supply="on AC"; break ;;
            0) [ "$power_supply" != "no mains described" ] || power_supply="on battery" ;;
            *) power_supply=unknown ;;
        esac
    done
    if [ "$power_supply" = unknown ]; then
        echo "power unknown: a mains supply does not say whether it is online"
    else
        echo "power profile ${power_profile:-none}, $power_supply"
    fi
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

# cpu_ticks <pid>: the CPU time of the process and of the children it has waited for, in clock ticks.
# The fields after the command name, which may hold spaces, are utime, stime, cutime and cstime.
cpu_ticks() { awk '{ sub(/^.*\) /, ""); print $12 + $13 + $14 + $15 }' "/proc/$1/stat"; }

# ticks <when> <pid>: the machine's busy and idle CPU time (clock ticks since boot), the run's own
# CPU time, the pid it is read from, what this stamping itself has cost so far (it is part of the
# run's own once it ends, unless the run is this stamping itself, as in share-over, whose own CPU
# time already holds it), and the time now.
ticks() {
    machine=$(awk '/^cpu / { print $2 + $3 + $4 + $7 + $8 + $9, $5 + $6 }' /proc/stat)
    cost=0
    [ "$2" = $$ ] || cost=$(cpu_ticks $$)
    echo "ticks-$1 $machine $(cpu_ticks "$2") $2 $cost $(date +%s.%N)"
}

# threads: the online threads, which the governor is read from and the machine's CPU time counts.
threads() { echo "threads $(getconf _NPROCESSORS_ONLN)"; }

# others_figures <file>: the CPU the rest of the machine used while the run went on, unrounded:
# its CPU-seconds, the wall time, the stamp's threads, that CPU as a share of theirs over the wall
# time in percent, and the run's own CPU-seconds. A helper that the run starts outside its own
# process tree, or leaves unwaited, counts as the rest of the machine. The machine's busy time and
# the run's are read at different moments, so a quiet machine can read a little below none: it is
# taken as none.
others_figures() {
    awk -v hz="$(getconf CLK_TCK)" '
        /^threads / { threads = $2 }
        /^ticks-before / { busy0 = $2; own0 = $4; cost0 = $6; time0 = $7 }
        /^ticks-after / { busy1 = $2; own1 = $4; time1 = $7 }
        END {
            if (!threads || !time0 || !time1) { print "stamp: no threads or ticks to tell the others by" > "/dev/stderr"; exit 1 }
            own = own1 - own0 - cost0
            others = (busy1 - busy0 - own) / hz
            if (others < 0) others = 0
            wall = time1 - time0
            print others, wall, threads, (wall > 0 ? 100 * others / (threads * wall) : 0), own / hz
        }' "$1"
}

# share <file>: other processes' share of the machine's CPU during the run, in percent, unrounded.
share() {
    figures=$(others_figures "$1")
    echo "$figures" | awk '{ print $4 }'
}

# share_over <seconds>: the same share over the next <seconds>, from a stamp of this sample itself,
# read as share reads a run's.
share_over() {
    sample=$(mktemp)
    trap 'rm -f "$sample"' EXIT
    { threads; ticks before $$; } > "$sample"
    sleep "$1"
    ticks after $$ >> "$sample"
    share "$sample"
}

# others <file>: the line that says how much CPU the rest of the machine used.
others() {
    figures=$(others_figures "$1")
    echo "$figures" | awk '{ printf "others %.1f cpu-seconds over %.1f s on %d threads, %.1f %% of the machine'"'"'s CPU, the run itself %.1f\n", $1, $2, $3, $4, $5 }'
}

# part <file> <part>: the part's value; fails when the stamp has no such part.
part() {
    awk -v part="$2" '$1 == part { sub(/^[^ ]+ /, ""); print; found = 1; exit } END { exit !found }' "$1" \
        || die "$1 has no '$2'"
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

check_governor() {
    case "$1" in
        "governor unknown"*) die "the CPU governor is unknown: $1" ;;
        "governor "?*) ;;
        *) die "not a governor line: $1" ;;
    esac
}

check_power() {
    case "$1" in
        "power unknown"*) die "the power profile or supply is unknown: $1" ;;
        "power "?*) ;;
        *) die "not a power line: $1" ;;
    esac
}

verify() {
    for file in "$@"; do
        [ -f "$file" ] || die "$file is missing: a result without a stamp is not a measurement"
        for part in $parts; do
            grep -q "^$part ." "$file" || die "$file has no '$part': a result without a complete stamp is not a measurement"
        done
        check_gpu "$(grep '^gpu ' "$file")"
        check_governor "$(grep '^governor ' "$file")"
        check_power "$(grep '^power ' "$file")"
    done
}

begin() {
    file=$1 profile=$2 pid=$3
    shift 3
    case "$profile" in test|release|asan|suite) ;; *) die "the profile is test, release, asan or suite, not '$profile'" ;; esac
    # A bundle has no checkout to compare with: it is the build, shipped.
    now=""
    ! in_checkout || now=$(identity)
    if [ "$#" -gt 0 ]; then
        recorded=$(built "$@")
    else
        recorded=$now
    fi
    [ -n "$recorded" ] || die "no identity: name the build's identity files, or run in a checkout"
    {
        echo "$recorded"
        if [ -z "$now" ]; then
            echo "checkout none, this is a bundle"
        elif [ "$recorded" = "$now" ]; then
            echo "checkout current"
        else
            echo "checkout moved on since the build"
        fi
        echo "profile $profile"
        echo "host $(uname -n)"
        echo "cpu-model $(cpu_model)"
        threads
        governor
        power
        # The load is sampled before the start ticks, so that sampling is not part of the run.
        load before
        ticks before "$pid"
    } > "$file"
}

end() {
    file=$1 pid=$2
    [ "$(awk '/^ticks-before / { print $5 }' "$file")" = "$pid" ] \
        || die "$file was begun by another script than $pid, so its CPU figures do not describe this run"
    case "$3" in
        headless)
            gpu="gpu none: the headless client opens no graphics context"
            render_path="none: headless"
            ;;
        draws)
            gpu=$(tr -d '\r' < "${4:?a run that draws needs the log of the client}" | grep -m1 '^gpu ') \
                || die "the client logged no 'gpu' line, so the stamp cannot name what drew"
            check_gpu "$gpu"
            render_path=${5:?a run that draws names its render path}
            ;;
        *) usage ;;
    esac
    { ticks after "$pid"; load after; } >> "$file"
    summary=$(others "$file")
    {
        echo "$summary"
        echo "$gpu"
        echo "render-path $render_path"
    } >> "$file"
    began=$(grep '^governor ' "$file")
    unchanged governor "$(governor)"
    unchanged power "$(power)"
    case "$began" in "governor powersave") ;; *) echo "stamp: flagged: $began" >&2 ;; esac
    verify "$file"
}

# unchanged <part> <its line now>: a governor or a power line that changed during the run held it to
# two settings, and no one names which: end records the part as unknown, which verify refuses.
unchanged() {
    unchanged_began=$(grep "^$1 " "$file")
    [ "$2" != "$unchanged_began" ] || return 0
    awk -v part="$1" -v line="$1 unknown: it changed during the run, from '${unchanged_began#"$1" }' to '${2#"$1" }'" \
        '$1 == part { print line; next } { print }' "$file" > "$file.changed"
    mv "$file.changed" "$file"
}

command=${1:-}
[ "$#" -gt 0 ] && shift
case "$command" in
    identity) identity ;;
    unmoved) [ "$#" -eq 1 ] || usage; unmoved "$@" ;;
    built) built "$@" ;;
    begin) [ "$#" -ge 3 ] || usage; begin "$@" ;;
    end) [ "$#" -ge 3 ] || usage; end "$@" ;;
    verify) [ "$#" -gt 0 ] || usage; verify "$@" ;;
    part) [ "$#" -eq 2 ] || usage; part "$@" ;;
    share) [ "$#" -eq 1 ] || usage; share "$@" ;;
    share-over) [ "$#" -eq 1 ] || usage; share_over "$@" ;;
    governor) [ "$#" -eq 0 ] || usage; governor ;;
    power) [ "$#" -eq 0 ] || usage; power ;;
    verify-folder)
        [ "$#" -eq 1 ] || usage
        [ -n "$(find "$1" -name '*.stamp')" ] || die "no stamp under $1: the run's results are not measurements"
        find "$1" -name '*.stamp' | while read -r file; do verify "$file"; done
        ;;
    *) usage ;;
esac
