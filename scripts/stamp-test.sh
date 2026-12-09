#!/bin/sh
# Proves that the stamp's enforcement bites: each way a stamp can be wrong must make stamp.sh fail,
# and the line the client prints for its GPU must be one the stamp accepts, and each kind of
# machine's governor and power must read as the stamp says; that the identity is the checkout's own,
# that no command takes an identity that failed for one, and that a bundle refuses a checkout that
# moved since its build. Then that the suite's
# judgement of its own run (budget.sh's budget_judge) voids each measured run that does not count,
# failed or not, and leaves an unmeasured one unjudged; that a run's stamp is ended for that
# judgement as the run got (budget_stamp_end); that a run that measures is judged void by the same
# rules, the governor's on a measured run only (budget_run_verdict), and a frame run before its
# client's failure or its frames' gates (frames_judge), while evidence, which measures nothing
# (budget_run_measures), is neither waited for nor judged void, nor is a software-drawn run, which a
# drawing measurement with no display must ask for by name (display_needed), while a drawn run on a
# named display whose GL is a software renderer is refused before its verdict (renderer_needed); and
# that a run waits for a quiet host (budget_wait_quiet), and is void when none comes within its longest wait or,
# measured, its governor is not powersave, that a measured run takes the lock itself, waits without it
# and judges the load again under it, and that a run that measures does not wait again once it holds
# the lock (budget_run_wait), while one that measures nothing takes it without the wait; that the
# gate asks bundle-run.sh's lists each time, so a run taken out of its measurements changes both its
# wait for the lock and its verdict; and that deploy holds a run's logs to its stamp by the answer
# the run wrote into them (budget_run_tell, budget_logs_hold), a software shot's not.
set -eu
. "$(dirname "$0")/env.sh"
# frames.sh sources budget.sh, and gives the lines a frame run reports.
. "$(dirname "$0")/frames.sh"
stamp=$here/scripts/stamp.sh
work=$run_dir/stamp-test
rm -rf "$work"
mkdir -p "$work"

failed=0
# fails <what> <command...>: the command must exit non-zero.
fails() {
    what=$1
    shift
    if "$@" > /dev/null 2>&1; then
        echo "stamp-test: $what was accepted" >&2
        failed=1
    fi
}
# passes <what> <command...>: the command must succeed.
passes() {
    what=$1
    shift
    "$@" > "$work/out" 2>&1 || { echo "stamp-test: $what was refused:" >&2; cat "$work/out" >&2; failed=1; }
}
# without <file> <pattern>: the file's lines that do not match the pattern.
without() { grep -v -e "$2" "$1" || true; }

radeon='gpu vendor AMD | renderer VERDE (radeonsi, , ACO, DRM 2.50, 6.12.111+deb13-amd64) | version 4.5 (Core Profile) Mesa 25.0.7-2+deb13u1'

# One real headless stamp, from which every other case is made. Each begin and end samples the
# machine's load from top(1), over half a second of its frames, so only these two read the
# machine's own. The stamp is copied between them for the cases of a run that draws, which need a
# begun stamp, not a finished one.
good=$work/good.stamp
begun=$work/begun.stamp
"$stamp" begin "$good" release $$
cp "$good" "$begun"
"$stamp" end "$good" $$ headless
passes "a complete headless stamp" "$stamp" verify "$good"
# Every other end below samples the load too, for what it proves about the rest of the end, so from
# here a stand-in for top prints, at once, one frame of quiet processes in top's layout, which the
# stamp reads as it reads top's. A case that needs the machine's own load goes above this.
mkdir -p "$work/bin"
cat > "$work/bin/top" << 'EOF'
#!/bin/sh
echo "top - 00:00:00 up 1 day,  1 user,  load average: 0.00, 0.00, 0.00"
echo "    PID USER      PR  NI    VIRT    RES    SHR S  %CPU  %MEM     TIME+ COMMAND"
echo "      1 root      20   0       0      0      0 S   0.0   0.0   0:00.00 init"
EOF
chmod +x "$work/bin/top"
PATH=$work/bin:$PATH

# An incomplete stamp: every part, taken out in turn, must be missed.
parts=$(cut -d' ' -f1 "$good" | sort -u)
for part in $parts; do
    without "$good" "^$part " > "$work/broken.stamp"
    fails "a stamp without '$part'" "$stamp" verify "$work/broken.stamp"
done
{ without "$good" '^cpu-model '; echo "cpu-model "; } > "$work/empty-cpu.stamp"
fails "an empty CPU model" "$stamp" verify "$work/empty-cpu.stamp"
{ without "$good" '^gpu '; echo "gpu vendor unknown | renderer unknown | version unknown"; } > "$work/unknown-gpu.stamp"
fails "a stamp whose GPU is unknown" "$stamp" verify "$work/unknown-gpu.stamp"
{ without "$good" '^governor '; echo "governor unknown: 1 of 8 cores name none"; } > "$work/unknown-governor.stamp"
fails "a stamp whose CPU governor is unknown" "$stamp" verify "$work/unknown-governor.stamp"
{ without "$good" '^governor '; echo "governor none, the kernel scales no core's clock, not powersave"; } > "$work/no-governor.stamp"
passes "a stamp on a machine that scales no core's clock" "$stamp" verify "$work/no-governor.stamp"
fails "a missing stamp" "$stamp" verify "$work/absent.stamp"

# A run that draws must name its GPU.
printf 'visit-result OK\n' > "$work/no-gpu.log"
fails "a drawing run whose client logged no GPU" "$stamp" end "$begun" $$ draws "$work/no-gpu.log"
printf 'gpu vendor unknown | renderer unknown (adapter not queried) | version unknown\n' > "$work/unknown.log"
fails "a drawing run on an unknown renderer" "$stamp" end "$begun" $$ draws "$work/unknown.log"
printf 'gpu vendor 0x1002 | renderer unknown | version Direct3D 11 feature level 0xb100\n' > "$work/unknown-d3d.log"
fails "a drawing run on an unknown adapter" "$stamp" end "$begun" $$ draws "$work/unknown-d3d.log"
printf '%s\n' "$radeon" > "$work/radeon.log"
{ without "$good" '^gpu '; echo "$radeon"; } > "$work/radeon.stamp"
passes "a stamp that names a GPU" "$stamp" verify "$work/radeon.stamp"

# A run that draws must name how its frames reached a screen.
fails "a drawing run that names no render path" "$stamp" end "$begun" $$ draws "$work/radeon.log"

# The client prints its GPU line in the one format the stamp reads.
lines=$(grep -c '^ *printf("gpu vendor ' "$here/client/src/gpu.c")
prints=$(grep -c '^ *printf(' "$here/client/src/gpu.c")
[ "$lines" -eq "$prints" ] || { echo "stamp-test: client/src/gpu.c prints something besides its 'gpu vendor' line" >&2; failed=1; }

# A stamp ended by another script than the one that began it describes another run.
fails "a stamp ended by another script" "$stamp" end "$begun" 1 draws "$work/radeon.log" "window on X display :0"

# A run whose governor changed held it to two clocks. The begun stamp says it began on another one
# than the machine's: its end records the governor as unknown, and is refused.
{ without "$begun" '^governor '; echo "governor unlike any machine's"; } > "$work/governor-changed.stamp"
fails "a run whose CPU governor changed" "$stamp" end "$work/governor-changed.stamp" $$ draws "$work/radeon.log" \
    "window on X display :0"
case $("$stamp" part "$work/governor-changed.stamp" governor) in
    "unknown: it changed during the run"*) ;;
    *) echo "stamp-test: a governor that changed during the run is not recorded as unknown" >&2; failed=1 ;;
esac

# How each kind of machine's governor is read, from made-up cores: governed <name> <line wanted>
# <core>...: each core is a governor's name, `none` for a core without frequency scaling, `blank` for
# one whose governor file is empty, `missing` for one without it, or `offline`.
governed() {
    machine=$work/cpus-$1 want=$2
    cores=$machine/devices/system/cpu
    shift 2
    mkdir -p "$cores"
    number=0
    for core in "$@"; do
        mkdir -p "$cores/cpu$number"
        case $core in
            none) ;;
            offline) echo 0 > "$cores/cpu$number/online" ;;
            missing) mkdir -p "$cores/cpu$number/cpufreq" ;;
            blank) mkdir -p "$cores/cpu$number/cpufreq"; : > "$cores/cpu$number/cpufreq/scaling_governor" ;;
            *) mkdir -p "$cores/cpu$number/cpufreq"; echo "$core" > "$cores/cpu$number/cpufreq/scaling_governor" ;;
        esac
        number=$((number + 1))
    done
    line=$(MORK_STAMP_SYS=$machine "$stamp" governor)
    case $line in
        "$want"*) ;;
        *) echo "stamp-test: cores $* read as '$line', not '$want...'" >&2; failed=1 ;;
    esac
}
flag=", not powersave: its CPU timings do not compare with the budgets (L-B4FDU6J4UGHQGRBS)"
governed powersave "governor powersave" powersave powersave
[ "$line" = "governor powersave" ] || { echo "stamp-test: plain powersave is flagged: $line" >&2; failed=1; }
governed performance "governor performance$flag" performance performance
governed mixed "governor mixed (2 performance, 1 powersave cores)$flag" powersave performance performance
governed none "governor none, the kernel scales no core's clock$flag" none none
governed offline "governor powersave" powersave offline powersave
governed partly "governor unknown: 1 of 3 cores name none" powersave none powersave
governed missing "governor unknown: 1 of 2 cores name none" powersave missing
governed blank "governor unknown: 1 of 2 cores name none" powersave blank
governed empty "governor unknown: no core is described"

# How each kind of machine's power is read, from made-up firmware and supplies: powered <name> <line
# wanted> <profile> <supply>...: the profile is the firmware's, or `-` for none; each supply is
# `ac:<online>` for a mains supply, `ac:-` for one that does not say, or `battery`.
powered() {
    machine=$work/power-$1 want=$2 profile=$3
    shift 3
    mkdir -p "$machine/firmware/acpi" "$machine/class/power_supply"
    [ "$profile" = - ] || echo "$profile" > "$machine/firmware/acpi/platform_profile"
    number=0
    for supply in "$@"; do
        folder=$machine/class/power_supply/supply$number
        mkdir -p "$folder"
        case $supply in
            battery) echo Battery > "$folder/type" ;;
            ac:-) echo Mains > "$folder/type" ;;
            ac:*) echo Mains > "$folder/type"; echo "${supply#ac:}" > "$folder/online" ;;
        esac
        number=$((number + 1))
    done
    line=$(MORK_STAMP_SYS=$machine "$stamp" power)
    [ "$line" = "$want" ] || { echo "stamp-test: power $profile $* read as '$line', not '$want'" >&2; failed=1; }
}
powered laptop "power profile balanced, on AC" balanced battery ac:1
powered unplugged "power profile performance, on battery" performance ac:0 battery
powered two-mains "power profile balanced, on AC" balanced ac:0 ac:1
powered desktop "power profile none, no mains described" -
powered unreadable "power unknown: a mains supply does not say whether it is online" balanced ac:-
{ without "$good" '^power '; echo "power unknown: a mains supply does not say whether it is online"; } > "$work/unknown-power.stamp"
fails "a stamp whose power is unknown" "$stamp" verify "$work/unknown-power.stamp"
# A run whose power line changed held it to two settings: its end records it as unknown, and is refused.
{ without "$begun" '^power '; echo "power profile unlike any machine's"; } > "$work/power-changed.stamp"
fails "a run whose power profile changed" "$stamp" end "$work/power-changed.stamp" $$ headless
case $("$stamp" part "$work/power-changed.stamp" power) in
    "unknown: it changed during the run"*) ;;
    *) echo "stamp-test: a power line that changed during the run is not recorded as unknown" >&2; failed=1 ;;
esac

# The identity: clean reads clean, and any change in content changes it, an untracked file too,
# while undoing the change brings it back. It runs as a copy of the script in a throwaway repository.
repo=$work/repo
mkdir -p "$repo/scripts"
git -C "$repo" init -q
# The file, its entry and the index share one past second, and every same-size edit below is put
# back in that second, so git's racy-entry check is what finds the edits, every run: a copy of the
# index that lost its time would read them clean. Ctime is left out, as it moves with every write.
git -C "$repo" config core.trustctime false
cp "$stamp" "$repo/scripts/stamp.sh"
echo one > "$repo/file"
touch -t 200101010000 "$repo/file"
git -C "$repo" add -A
git -C "$repo" -c user.name=test -c user.email=test@test commit -q -m first
touch -r "$repo/file" "$repo/.git/index"
rewrite() { echo "$1" > "$repo/file" && touch -r "$repo/.git/index" "$repo/file"; }
changes() { "$repo/scripts/stamp.sh" identity | awk '$1 == "changes" { print $2 }'; }
[ "$(changes)" = clean ] || { echo "stamp-test: a clean checkout does not read clean" >&2; failed=1; }
rewrite two
edited=$(changes)
[ "$edited" != clean ] || { echo "stamp-test: an edit left the checkout clean" >&2; failed=1; }
rewrite three
[ "$(changes)" != "$edited" ] || { echo "stamp-test: two different edits have one hash" >&2; failed=1; }
rewrite one
[ "$(changes)" = clean ] || { echo "stamp-test: undoing an edit does not read clean" >&2; failed=1; }
echo new > "$repo/untracked"
[ "$(changes)" != clean ] || { echo "stamp-test: an untracked file left the checkout clean" >&2; failed=1; }
# A tracked file that an ignore rule matches is part of the identity, which only the real index's list
# of tracked files tells: without an index to copy, the stamp fails rather than leave the file out.
rm "$repo/untracked"
echo ignored > "$repo/.gitignore"
echo one > "$repo/ignored"
git -C "$repo" add -f .gitignore ignored
git -C "$repo" -c user.name=test -c user.email=test@test commit -q -m ignored
echo two > "$repo/ignored"
[ "$(changes)" != clean ] || { echo "stamp-test: an edit to a tracked, ignored file left the checkout clean" >&2; failed=1; }
mv "$repo/.git/index" "$work/index"
if "$repo/scripts/stamp.sh" identity > "$work/out" 2>&1 || ! grep -q 'cannot be copied' "$work/out"; then
    echo "stamp-test: a checkout without its index was given an identity, or refused for another reason:" >&2
    cat "$work/out" >&2
    failed=1
fi
# The real checkout's identity, for the cases below.
"$stamp" identity > "$work/identity-a"
# No command that reads the identity turns its failure into success; an empty identity is what a
# swallowed failure would compare equal to.
fails "a run begun where no identity can be told" "$repo/scripts/stamp.sh" begin "$work/no-identity.stamp" test $$
fails "a run begun on a build's identity where the checkout's cannot be told" \
    "$repo/scripts/stamp.sh" begin "$work/no-identity.stamp" test $$ "$work/identity-a"
fails "an unmoved checkout where no identity can be told" "$repo/scripts/stamp.sh" unmoved ""
mv "$work/index" "$repo/.git/index"
# Nor outside a checkout of its own, as in a bundle shipped inside another repository, whose identity
# is not the bundle's.
mkdir -p "$repo/loose/scripts"
cp "$stamp" "$repo/loose/scripts/stamp.sh"
fails "an identity outside a checkout" "$repo/loose/scripts/stamp.sh" identity
fails "an unmoved checkout outside a checkout" "$repo/loose/scripts/stamp.sh" unmoved "$("$repo/scripts/stamp.sh" identity)"
rm -r "$repo/loose"
# The identity reads the checkout's own index, never one a caller's GIT_INDEX_FILE names: an empty
# one would leave out the tracked, ignored file, and read the clean checkout as changed.
echo one > "$repo/ignored"
[ "$(changes)" = clean ] || { echo "stamp-test: putting the tracked, ignored file back does not read clean" >&2; failed=1; }
GIT_INDEX_FILE=$work/foreign-index git -C "$repo" read-tree --empty
[ "$(export GIT_INDEX_FILE="$work/foreign-index"; changes)" = clean ] \
    || { echo "stamp-test: the identity read the index a caller's GIT_INDEX_FILE named" >&2; failed=1; }
# What a build or a bundle takes from the checkout must be the code the build recorded: an edit to a
# file, or a new one, between the two stops the bundle, and undoing it lets it go on.
recorded=$("$repo/scripts/stamp.sh" identity)
passes "an unmoved checkout" "$repo/scripts/stamp.sh" unmoved "$recorded"
rewrite two
fails "a checkout edited since the build" "$repo/scripts/stamp.sh" unmoved "$recorded"
rewrite one
passes "a checkout whose edit was undone" "$repo/scripts/stamp.sh" unmoved "$recorded"
echo new > "$repo/new-script.sh"
fails "a checkout with a file new since the build" "$repo/scripts/stamp.sh" unmoved "$recorded"
rm "$repo/new-script.sh"
# bundle.sh itself refuses before it takes anything, here on a build whose identity files name code
# the checkout is not. Its output folder is the test's own, so no build's files are read.
mkdir -p "$work/bundle-out/linux" "$work/bundle-out/cargo/release"
{ without "$work/identity-a" '^name '; echo "name moved"; } > "$work/bundle-out/linux/identity"
cp "$work/bundle-out/linux/identity" "$work/bundle-out/linux/world-test.identity"
cp "$work/bundle-out/linux/identity" "$work/bundle-out/cargo/release/identity"
if env -u CARGO_TARGET_DIR MORK_OUT="$work/bundle-out" "$here/scripts/bundle.sh" > "$work/out" 2>&1 \
    || ! grep -q 'no longer moved, the code the build recorded' "$work/out" \
    || [ -n "$(find "$work/bundle-out" -maxdepth 1 -name 'bundle.*')" ]; then
    echo "stamp-test: a bundle of a checkout that moved since its build was made, or refused for another reason:" >&2
    cat "$work/out" >&2
    failed=1
fi

# A client and a server built from different code, or by a build that did not finish, name nothing.
{ cat "$work/identity-a"; echo "name other"; } > "$work/identity-b"
passes "one build's identity" "$stamp" built "$work/identity-a" "$work/identity-a"
fails "two different builds" "$stamp" built "$work/identity-a" "$work/identity-b"
fails "a build that left no identity" "$stamp" built "$work/identity-a" "$work/absent"

# A folder of results needs a stamp, and every stamp in it must hold.
mkdir "$work/empty"
fails "an empty folder" "$stamp" verify-folder "$work/empty"
mkdir "$work/folder"
cp "$good" "$work/folder/run.stamp"
passes "a folder of good stamps" "$stamp" verify-folder "$work/folder"
cp "$work/broken.stamp" "$work/folder/broken.stamp"
fails "a folder with a broken stamp" "$stamp" verify-folder "$work/folder"

# The suite's judgement of its own run. Only one under the lock held exclusively is measured; any
# other leaves its exit to its tests, and says its time is not judged when they passed. A measured
# run counts with a stamp that holds, names powersave and shows other processes within their share,
# and otherwise is void, whatever its time and its tests. The machine's governor and share vary, so
# most stamps judged are the good one with its governor and its ticks set: 8 threads over 50 s, so
# that other processes' share in percent is their CPU-seconds over 4. One keeps the good stamp's own
# ticks.
judged_stamp() {
    without "$good" '^threads \|^governor \|^ticks-'
    echo "threads 8"
    echo "governor $1"
    awk -v others="$2" -v hz="$(getconf CLK_TCK)" 'BEGIN {
        print "ticks-before 0 0 0 1 0 1000.0"
        print "ticks-after", others * hz, 0, 0, 1, 0, "1050.0" }'
}
judged_stamp powersave 6.8 > "$work/counts.stamp"
# 7.04 %, which reads 7.0 once rounded: the share is judged before it is rounded.
judged_stamp powersave 28.16 > "$work/busy.stamp"
judged_stamp "performance$flag" 6.8 > "$work/performance.stamp"
judged_stamp "none, the kernel scales no core's clock$flag" 6.8 > "$work/no-governor-judged.stamp"
{ without "$good" '^governor '; echo "governor powersave"; } > "$work/real-ticks.stamp"
[ "$("$stamp" share "$work/counts.stamp")" = 1.7 ] \
    || { echo "stamp-test: a share of 6.8 CPU-seconds over 50 s on 8 threads is not 1.7 %" >&2; failed=1; }
# The load rule: a share at the limit keeps to it, the least above it does not, unrounded.
budget_quiet 7 7 || { echo "stamp-test: a share of 7 % is over a limit of 7 %" >&2; failed=1; }
budget_quiet 6.99 7 || { echo "stamp-test: a share of 6.99 % is over a limit of 7 %" >&2; failed=1; }
! budget_quiet 7.04 7 || { echo "stamp-test: a share of 7.04 % keeps to a limit of 7 %" >&2; failed=1; }
# The governor rule: plain powersave alone.
budget_powersave powersave || { echo "stamp-test: powersave is refused as a governor" >&2; failed=1; }
! budget_powersave "performance$flag" || { echo "stamp-test: performance is taken as powersave" >&2; failed=1; }
! budget_powersave "none, the kernel scales no core's clock$flag" \
    || { echo "stamp-test: a machine that scales no core's clock is taken as powersave" >&2; failed=1; }
lock=$work/measure.lock
: > "$lock"
# judged <pass|fail|void|unjudged> <what> <seconds spent> <status> <stamp> <exclusive|shared|none>
# [lock named]: budget_judge, run with the lock taken as said by its parent and given the status the
# run would exit with, must exit as the verdict says: a failure with that status, or with 1 for a
# run that passed its tests but not its time; a run not judged with that status. A void one must
# say so on a line of its own, and a failed one that its failure is not judged; a failed one that
# counts must say that it counts; a run not judged that passed must say so on a line of its own.
judged() {
    verdict=$1 what=$2 spent=$3 ran=$4 file=$5 taken=$6 named=${7-$lock}
    case $verdict in
        pass) want=0 ;;
        fail) want=$ran; [ "$ran" -ne 0 ] || want=1 ;;
        void) want=$budget_void ;;
        unjudged) want=$ran ;;
    esac
    case $taken in
        exclusive) set -- flock -x "$lock" ;;
        shared) set -- flock -s "$lock" ;;
        *) set -- ;;
    esac
    status=0
    # The judge runs in a shell of its own, under the flock(1) that holds the lock, as the suite does.
    # shellcheck disable=SC2016 # that shell expands the arguments
    "$@" sh -euc 'here=$1; . "$here/scripts/budget.sh"; budget_spent=$2; budget_judge "the run" 120 "$3" 7 "$4" "$5"' \
        judged "$here" "$spent" "$file" "$named" "$ran" > "$work/out" 2>&1 || status=$?
    [ "$status" -eq "$want" ] || { echo "stamp-test: $what exited $status, not $want:" >&2; cat "$work/out" >&2; failed=1; }
    for said in "void:the run is void, neither pass nor fail: " "unjudged:time not judged: not run under " \
        "fail:the run counts, and failed "; do
        case "${said%%:*}:$verdict:$ran" in
            fail:fail:0) wanted=0 ;;
            void:void:* | unjudged:unjudged:0 | fail:fail:*) wanted=1 ;;
            *) wanted=0 ;;
        esac
        lines=$(grep -c "^${said#*:}" "$work/out" || true)
        [ "$lines" -eq "$wanted" ] \
            || { echo "stamp-test: $what said '${said#*:}' $lines times:" >&2; cat "$work/out" >&2; failed=1; }
    done
    if [ "$verdict" = void ] && [ "$ran" -ne 0 ]; then
        grep -q "^the run is void, .*, so its failure (exit $ran) is not judged; run it again$" "$work/out" \
            || { echo "stamp-test: $what did not say its failure is not judged:" >&2; cat "$work/out" >&2; failed=1; }
    fi
}
judged pass "a measured run that counts, within its time" 100 0 "$work/counts.stamp" exclusive
judged fail "a measured run that counts, over its time" 130 0 "$work/counts.stamp" exclusive
real_ticks=void
! budget_quiet "$("$stamp" share "$work/real-ticks.stamp")" 7 || real_ticks=pass
judged "$real_ticks" "a measured run on a real stamp's ticks" 100 0 "$work/real-ticks.stamp" exclusive
judged void "a measured run beside busy other processes" 100 0 "$work/busy.stamp" exclusive
judged void "a measured run beside busy other processes, over its time" 130 0 "$work/busy.stamp" exclusive
judged void "a measured run off powersave" 100 0 "$work/performance.stamp" exclusive
judged void "a measured run on a machine that scales no core's clock" 100 0 "$work/no-governor-judged.stamp" exclusive
judged void "a measured run whose stamp does not hold" 100 0 "$work/unknown-governor.stamp" exclusive
judged void "a measured run whose power is unknown" 100 0 "$work/unknown-power.stamp" exclusive
judged unjudged "a run that held the lock shared" 100 0 "$work/counts.stamp" shared
judged unjudged "a run that did not hold the lock" 130 0 "$work/busy.stamp" none
judged unjudged "a run on a host that names no lock" 100 0 "$work/counts.stamp" exclusive ""
# A measured run is judged when its tests fail too: a failure where the run counts stands, and one
# where it does not is void.
judged fail "a measured run that counts, whose tests failed" 60 100 "$work/counts.stamp" exclusive
judged void "a measured run beside busy other processes, whose tests failed" 60 100 "$work/busy.stamp" exclusive
judged void "a measured run off powersave, whose tests failed" 60 100 "$work/performance.stamp" exclusive
judged unjudged "a run that did not hold the lock, whose tests failed" 60 100 "$work/busy.stamp" none

# How a run's stamp is ended for its judgement (budget_stamp_end), from copies of the begun stamp: a
# failed run whose client named no GPU is stamped headless, and one whose client named it draws, and a
# run that names no client log is headless; one whose governor or power changed is still ended, for
# the judgement to void; a passed run whose client named no GPU is not ended, and fails, as does a
# failed one whose stamp another script began, with its own status: an instrument failure.
# ended <ends|refused> <what> <status> <begun stamp> <client log, or - for none> [gpu wanted]
ended() {
    verdict=$1 what=$2 ran=$3 log=$5 want=${6-}
    cp "$4" "$work/ended.stamp"
    if [ "$log" = - ]; then
        set -- "$work/ended.stamp" $$ "$ran"
    else
        set -- "$work/ended.stamp" $$ "$ran" "$log" "window on X display :0"
    fi
    status=0
    # It ends the run when it fails, so it runs in a subshell, where $$ is still this script.
    (budget_stamp_end "$@") > "$work/out" 2>&1 || status=$?
    if [ "$status" -eq 0 ]; then
        [ "$verdict" = ends ] || { echo "stamp-test: $what was ended:" >&2; cat "$work/out" >&2; failed=1; }
        gpu=$("$stamp" part "$work/ended.stamp" gpu)
        case $gpu in
            "$want"*) ;;
            *) echo "stamp-test: $what's gpu reads '$gpu', not '$want...'" >&2; failed=1 ;;
        esac
    else
        [ "$verdict" = refused ] || { echo "stamp-test: $what was not ended:" >&2; cat "$work/out" >&2; failed=1; }
        refused_with=$ran
        [ "$ran" -ne 0 ] || refused_with=1
        [ "$status" -eq "$refused_with" ] \
            || { echo "stamp-test: $what exited $status, not $refused_with:" >&2; cat "$work/out" >&2; failed=1; }
    fi
}
{ without "$begun" '^governor '; echo "governor unlike any machine's"; } > "$work/governor-changed-begun.stamp"
ended ends "a failed run whose client named no GPU" 100 "$begun" "$work/absent.log" "none: "
ended ends "a failed run whose client named its GPU" 100 "$begun" "$work/radeon.log" "vendor AMD "
ended ends "a failed run whose governor changed" 100 "$work/governor-changed-begun.stamp" "$work/absent.log" "none: "
{ without "$begun" '^power '; echo "power profile unlike any machine's"; } > "$work/power-changed-begun.stamp"
ended ends "a failed run whose power changed" 100 "$work/power-changed-begun.stamp" "$work/absent.log" "none: "
ended ends "a headless run whose power changed" 0 "$work/power-changed-begun.stamp" - "none: "
ended refused "a passed run whose client named no GPU" 0 "$begun" "$work/no-gpu.log"
awk '$1 == "ticks-before" { $5 = 1 } { print }' "$begun" > "$work/other-script-begun.stamp"
ended refused "a failed run whose stamp another script began" 100 "$work/other-script-begun.stamp" -

# A run that measures is judged once its stamp ends by the suite's rules, but the governor's only when
# it is measured; its own reason, when it gives one, voids it too (budget_run_verdict). A run that
# measures nothing is not judged on the same stamp: a software shot whose power changed passes, where
# a shot on a display is void. A compositor its render path names voids a measured run that measures,
# saying so, but not an unmeasured one, and a run that measures nothing only says it. A run that drew
# on a named display whose GL is a software renderer is refused (exit 2) before any of that, saying so
# (renderer_needed).
# run_judged <counts|void|refused> <what> <run> <stamp> <exclusive|none> <the run's own reason>
# [<MORK_DISPLAY> <MORK_SOFTWARE_RENDER> [<render path>]]
run_judged() {
    verdict=$1 what=$2 run_judged_run=$3
    case $verdict in
        counts) want=0 ;;
        void) want=$budget_void ;;
        refused) want=2 ;;
    esac
    run_stamp=$4 run_why=$6 run_display=${7-} run_software=${8-} run_render=${9-}
    case $5 in
        exclusive) set -- flock -x "$lock" ;;
        *) set -- ;;
    esac
    status=0
    # shellcheck disable=SC2016 # that shell expands the arguments
    "$@" env TEST_OTHERS_PERCENT=7 MORK_MEASURE_LOCK="$lock" MORK_DISPLAY="$run_display" MORK_SOFTWARE_RENDER="$run_software" \
        sh -euc '. "$1/scripts/env.sh"; . "$here/scripts/budget.sh"; budget_run_verdict "$2" "$3" "$4" "$5"' \
        "$here/scripts/run-judged" "$here" "$run_judged_run" "$run_stamp" "$run_why" "$run_render" > "$work/out" 2>&1 \
        || status=$?
    [ "$status" -eq "$want" ] || { echo "stamp-test: $what exited $status, not $want:" >&2; cat "$work/out" >&2; failed=1; }
    lines=$(grep -c "^$run_judged_run is void, neither pass nor fail: " "$work/out" || true)
    [ "$lines" -eq "$([ "$verdict" = void ] && echo 1 || echo 0)" ] \
        || { echo "stamp-test: $what said it was void $lines times:" >&2; cat "$work/out" >&2; failed=1; }
    lines=$(grep -c "^$run_judged_run drew with a software renderer on X display " "$work/out" || true)
    [ "$lines" -eq "$([ "$verdict" = refused ] && echo 1 || echo 0)" ] \
        || { echo "stamp-test: $what said it drew in software $lines times:" >&2; cat "$work/out" >&2; failed=1; }
}
run_judged counts "a measured run that measures and counts" world "$work/counts.stamp" exclusive ""
run_judged void "a measured run that measures off powersave" world "$work/performance.stamp" exclusive ""
run_judged counts "an unmeasured run that measures off powersave" world "$work/performance.stamp" none ""
run_judged void "an unmeasured run that measures beside busy other processes" world "$work/busy.stamp" none ""
run_judged void "an unmeasured run that measures whose stamp does not hold" world "$work/unknown-power.stamp" none ""
run_judged void "a run that measures and gives its own reason" world "$work/counts.stamp" none "its window was short"
run_judged void "a bench beside busy other processes" bench "$work/busy.stamp" none ""
run_judged void "a shot on a display whose stamp does not hold" shot "$work/unknown-power.stamp" none "" :0 ""
run_judged counts "a software shot whose stamp does not hold" shot "$work/unknown-power.stamp" none "" "" 1
run_judged counts "a measured software shot beside busy other processes" shot "$work/busy.stamp" exclusive "" "" 1
composited="window on X display :0, mode 1920x1080 60.00; display: x11, compositor on, window manager kwin, window 1280x720"
uncomposited="window on X display :0, mode 1920x1080 60.00; display: x11, compositor off, window manager kwin, window 1280x720"
run_judged void "a measured shot on a composited display" shot "$work/counts.stamp" exclusive "" :0 "" "$composited"
grep -q "^shot is void, neither pass nor fail: a compositor ran on the measured display; run it again" "$work/out" \
    || { echo "stamp-test: a measured shot on a composited display did not say why it is void:" >&2; cat "$work/out" >&2; failed=1; }
run_judged counts "an unmeasured shot on a composited display" shot "$work/counts.stamp" none "" :0 "" "$composited"
run_judged counts "a measured shot on an uncomposited display" shot "$work/counts.stamp" exclusive "" :0 "" "$uncomposited"
run_judged counts "a measured software shot that names a compositor" shot "$work/counts.stamp" exclusive "" "" 1 "$composited"
grep -q "^shot is not judged, as it measures nothing: a compositor ran on the measured display" "$work/out" \
    || { echo "stamp-test: a measured software shot that names a compositor did not say it is not judged:" >&2; cat "$work/out" >&2; failed=1; }
# What drew, as the stamp of a run that drew keeps the client's gpu line: the shot and ui-screen on a
# named display whose GL is llvmpipe are refused, a measured one on a loaded host too, before its
# verdict; the same runs on the Radeon pass that check (the control); a software run asked for by
# name, which llvmpipe draws under a virtual X server, stays as it is, not judged.
llvmpipe='gpu vendor Mesa | renderer llvmpipe (LLVM 19.1.7, 256 bits) | version 4.5 (Core Profile) Mesa 25.0.7-2+deb13u1'
{ without "$work/counts.stamp" '^gpu '; echo "$llvmpipe"; } > "$work/llvmpipe.stamp"
{ without "$work/busy.stamp" '^gpu '; echo "$llvmpipe"; } > "$work/llvmpipe-busy.stamp"
{ without "$work/counts.stamp" '^gpu '; echo "$radeon"; } > "$work/radeon-counts.stamp"
software="$xvfb_render_path; display: x11, compositor off, window manager none, window 1280x720"
for drawn in shot ui-screen; do
    run_judged refused "a $drawn on a named display whose GL is llvmpipe" "$drawn" "$work/llvmpipe.stamp" none "" :0 "" \
        "$uncomposited"
    run_judged refused "a measured $drawn on a named display whose GL is llvmpipe, beside busy other processes" "$drawn" \
        "$work/llvmpipe-busy.stamp" exclusive "" :0 "" "$uncomposited"
    run_judged counts "a $drawn on a named display whose GL is the Radeon's" "$drawn" "$work/radeon-counts.stamp" none "" \
        :0 "" "$uncomposited"
    run_judged counts "a software $drawn asked for by name, drawn by llvmpipe" "$drawn" "$work/llvmpipe.stamp" none "" "" 1 \
        "$software"
    [ ! -s "$work/out" ] || { echo "stamp-test: a software $drawn asked for by name was judged:" >&2; cat "$work/out" >&2; failed=1; }
done
# Every software renderer of the list is refused, not llvmpipe alone.
{ without "$work/counts.stamp" '^gpu '; echo 'gpu vendor Mesa | renderer softpipe | version 3.3 (Core Profile) Mesa 25.0.7-2+deb13u1'; } \
    > "$work/softpipe.stamp"
run_judged refused "a shot on a named display whose GL is softpipe" shot "$work/softpipe.stamp" none "" :0 "" "$uncomposited"
# Each drawn run hands the gate its render path, by which the gate checks what drew: the frame runs,
# ui-screen and the shot.
for script in frames.sh ui-screen.sh play.sh; do
    grep -Eq '^ *budget_run_verdict .* "\$\{?render_path' "$here/scripts/$script" \
        || { echo "stamp-test: $script does not hand budget_run_verdict its render path" >&2; failed=1; }
done

# A frame run that measures is judged void before anything fails it (frames_judge): a power line
# that changed during it, or a window that closed short, voids it even when its client failed or its
# frames fail a gate, while one that holds fails by that gate. Each case is a window run whose GPU
# left half its frames untimed. How a stamp ends is proven above, so here a stand-in for stamp.sh
# ends a stamp that has ended already: it verifies it, as the real end does last, refusing one whose
# power is unknown, as it refuses one whose power changed.
frames_fake=$work/frames-fake
mkdir -p "$frames_fake/scripts"
cat > "$frames_fake/scripts/stamp.sh" << EOF
#!/bin/sh
set -eu
case \$1 in
    end) exec '$here/scripts/stamp.sh' verify "\$2" ;;
    *) exec '$here/scripts/stamp.sh' "\$@" ;;
esac
EOF
chmod +x "$frames_fake/scripts/stamp.sh"
{ without "$work/counts.stamp" '^power '; echo "power unknown: it changed during the run, from 'profile balanced, on AC' to 'profile performance, on battery'"; } \
    > "$work/frames-power-changed.stamp"
# frames_log <window line> [<untimed>]: a window run's client log, every line it reports there, the GPU
# leaving <untimed> of its 100 frames untimed, 50 unless given.
frames_log() {
    printf '%s\n' "$radeon" "$1"
    printf '%s\n' "$frames_reported" | without - '^timing gpu \[\|^untimed gpu frames:'
    echo "timing gpu [gpu timer]: p50 1..2 us, 10 counted"
    echo "untimed gpu frames: ${2:-50} of 100"
}
frames_log "window: 1200 frames over 20000 ms, 60 fps" > "$work/frames-whole.log"
frames_log "window: 900 frames over 60000 ms, 15 fps; short of 300 frames" > "$work/frames-short.log"
# Which runs measure is bundle-run.sh's to say, which the stand-in asks the real one.
cat > "$frames_fake/scripts/bundle-run.sh" << EOF
#!/bin/sh
exec '$here/scripts/bundle-run.sh' "\$@"
EOF
chmod +x "$frames_fake/scripts/bundle-run.sh"
: > "$work/frame-server.log"
: > "$work/doll-close-server.log"
# frames_judged <exit wanted> <what> <ended stamp> <client log> <client status> <line wanted> [<run> [<display>]]:
# the run is frame, a measurement, unless named, on X display :0 unless one is given, empty for none;
# others' limit is 7 %, which counts.stamp keeps to and busy.stamp passes.
frames_judged() {
    want=$1 what=$2 log=$4 ran=$5 said=$6 frames_judged_run=${7:-frame} frames_judged_display=${8-:0}
    cp "$3" "$work/frames.stamp"
    status=0
    # It exits with its verdict, so it runs in a shell of its own, unmeasured, on the stand-in.
    # shellcheck disable=SC2016 # that shell expands the arguments
    MORK_DISPLAY=$frames_judged_display TEST_OTHERS_PERCENT=7 MORK_MEASURE_LOCK='' sh -euc \
        '. "$1/scripts/env.sh"; . "$here/scripts/frames.sh"; here=$2 run_dir=$3 frames_client_log=$4 frames_ticks=window
        frames_sync=unsynced render_path="window on X display :0"; frames_judge "$7" "$5" "$6"' \
        "$here/scripts/frames-judged" "$here" "$frames_fake" "$work" "$log" "$work/frames.stamp" "$ran" "$frames_judged_run" \
        > "$work/out" 2>&1 || status=$?
    [ "$status" -eq "$want" ] || { echo "stamp-test: $what exited $status, not $want:" >&2; cat "$work/out" >&2; failed=1; }
    grep -q "^$said" "$work/out" || { echo "stamp-test: $what did not say '$said':" >&2; cat "$work/out" >&2; failed=1; }
    ! grep -q " is void, " "$work/out" || [ "$want" -eq "$budget_void" ] \
        || { echo "stamp-test: $what said it was void:" >&2; cat "$work/out" >&2; failed=1; }
}
frames_judged 1 "a frame run that holds, whose frames fail a gate" "$work/counts.stamp" "$work/frames-whole.log" 0 \
    "the GPU left 50 of 100 frames untimed"
frames_judged "$budget_void" "a frame run whose power changed, whose frames fail a gate" \
    "$work/frames-power-changed.stamp" "$work/frames-whole.log" 0 \
    "frame is void, neither pass nor fail: its stamp does not hold; run it again"
frames_judged "$budget_void" "a frame run whose window closed short, whose frames fail a gate" "$work/counts.stamp" \
    "$work/frames-short.log" 0 \
    "frame is void, neither pass nor fail: its measured window closed short of 300 frames; run it again"
frames_judged "$budget_void" "a frame run whose power changed, whose client failed" \
    "$work/frames-power-changed.stamp" "$work/frames-whole.log" 124 \
    "frame is void, neither pass nor fail: its stamp does not hold; run it again"
frames_judged "$budget_void" "a frame run whose window closed short, whose client failed" "$work/counts.stamp" \
    "$work/frames-short.log" 124 \
    "frame is void, neither pass nor fail: its measured window closed short of 300 frames; run it again"
frames_judged 124 "a frame run that holds, whose client failed" "$work/counts.stamp" "$work/frames-whole.log" 124 \
    "other processes used "
# A frame run on a named display whose GL is llvmpipe is refused before its verdict and its client's
# failure: on a loaded host, its client failed, it is neither void nor failed as its client did.
frames_judged 2 "a frame run drawn by llvmpipe on a named display, loaded, whose client failed" \
    "$work/llvmpipe-busy.stamp" "$work/frames-whole.log" 124 "frame drew with a software renderer on X display :0"
# On a host past the load limit, a measurement is void, while evidence (doll-close), which measures
# nothing, is not judged: it fails as its frames or its client did, and is never void.
frames_judged "$budget_void" "a measured frame run on a loaded host, whose frames fail a gate" "$work/busy.stamp" \
    "$work/frames-whole.log" 0 \
    "frame is void, neither pass nor fail: other processes used more than 7 % of the machine's CPU; run it again"
frames_judged 1 "an evidence frame run on a loaded host, whose frames fail a gate" "$work/busy.stamp" \
    "$work/frames-whole.log" 0 "the GPU left 50 of 100 frames untimed" doll-close
frames_judged 124 "an evidence frame run on a loaded host, whose client failed" "$work/busy.stamp" \
    "$work/frames-whole.log" 124 "window: 1200 frames" doll-close
frames_judged 1 "an evidence frame run whose window closed short, whose frames fail a gate" "$work/counts.stamp" \
    "$work/frames-short.log" 0 "doll-close is not judged, as it measures nothing: its measured window closed short" \
    doll-close

# A frame run fails, as its last gate, unless it shot a viewpoint and shot each with its session held
# (frames_held). Each case is an evidence run off any display whose GPU timed all but 2 of its frames,
# so that every gate before passes; the run whose shots were held is the control: the same log passes.
frames_log "window: 1200 frames over 20000 ms, 60 fps" 2 > "$work/frames-unshot.log"
{ cat "$work/frames-unshot.log"; echo "shot: viewpoint near, 10 runs of 64 quads drawn, session held"; } \
    > "$work/frames-held.log"
{ cat "$work/frames-held.log"; echo "shot: viewpoint far, 10 runs of 64 quads drawn, session ended"; } \
    > "$work/frames-ended.log"
frames_judged 0 "a frame run whose every viewpoint was shot with its session held" "$work/counts.stamp" \
    "$work/frames-held.log" 0 "window: 1200 frames" doll-close ""
frames_judged 1 "a frame run that shot no viewpoint" "$work/counts.stamp" \
    "$work/frames-unshot.log" 0 "the client shot no viewpoint" doll-close ""
frames_judged 1 "a frame run that shot a viewpoint after its session ended" "$work/counts.stamp" \
    "$work/frames-ended.log" 0 "a viewpoint was shot after the session ended" doll-close ""
# Evidence drawn by llvmpipe is refused on a named display as a measurement is, and is not off one,
# where a software renderer is what was asked for.
frames_judged 2 "an evidence frame run drawn by llvmpipe on a named display" "$work/llvmpipe.stamp" \
    "$work/frames-held.log" 0 "doll-close drew with a software renderer on X display :0" doll-close
frames_judged 0 "an evidence frame run drawn by llvmpipe off any display" "$work/llvmpipe.stamp" \
    "$work/frames-held.log" 0 "window: 1200 frames" doll-close ""

# Whether a run measures (budget_run_measures): a measurement does, unless it draws and is drawn in
# software; evidence does not; a measurement that draws nothing measures even with software asked
# for, and a name bundle-run.sh does not know ends the run (exit 2).
# measures <yes|no|unknown> <run> <MORK_DISPLAY> <MORK_SOFTWARE_RENDER>
measures() {
    case $1 in
        yes) want=0 ;;
        no) want=1 ;;
        unknown) want=2 ;;
    esac
    status=0
    # shellcheck disable=SC2016 # that shell expands the arguments
    MORK_DISPLAY=$3 MORK_SOFTWARE_RENDER=$4 sh -euc 'here=$1; . "$here/scripts/budget.sh"; budget_run_measures "$2"' \
        measures "$here" "$2" > "$work/out" 2>&1 || status=$?
    [ "$status" -eq "$want" ] \
        || { echo "stamp-test: $2 (display '$3', software '$4') measures: exit $status, not $want ($1)" >&2; failed=1; }
}
measures yes frame :0 ""
measures yes crowd :0 1
measures no doll-close :0 ""
measures no pitch :0 ""
measures no frame "" 1
measures no doll-close "" 1
measures yes bench "" ""
measures yes bench "" 1
measures yes world "" 1
measures yes shot :0 ""
measures no shot "" 1
measures no client-test "" ""
measures unknown frames :0 ""

# A drawing measurement with no display and no software run asked for is refused (display_needed),
# exit 2, before it stamps or starts anything: the shot, which play.sh takes, among them.
# needs_display <refused|drawn> <what> <MORK_DISPLAY> <MORK_SOFTWARE_RENDER>
needs_display() {
    case $1 in
        refused) want=2 ;;
        drawn) want=0 ;;
    esac
    status=0
    # The shell's $0 is a path in scripts/, which env.sh finds the checkout from.
    # shellcheck disable=SC2016 # that shell expands the arguments
    MORK_DISPLAY=$3 MORK_SOFTWARE_RENDER=$4 sh -euc '. "$1/scripts/env.sh"; display_needed "$2"' \
        "$here/scripts/needs-display" "$here" "$2" > "$work/out" 2>&1 || status=$?
    [ "$status" -eq "$want" ] \
        || { echo "stamp-test: $2 (display '$3', software '$4') exited $status, not $want ($1)" >&2; failed=1; }
    [ "$1" = drawn ] || grep -qxF "$2 draws on a real display: set MORK_DISPLAY, or MORK_SOFTWARE_RENDER=1 for a software run" "$work/out" \
        || { echo "stamp-test: $2 was refused without saying how to run it:" >&2; cat "$work/out" >&2; failed=1; }
}
needs_display refused frame "" ""
needs_display drawn frame :0 ""
needs_display drawn frame "" 1
status=0
MORK_DISPLAY="" MORK_SOFTWARE_RENDER="" MORK_OUT=$work/play-out "$here/scripts/play.sh" "$work/play-out/shot.png" \
    > "$work/out" 2>&1 || status=$?
if ! { [ "$status" -eq 2 ] && grep -q "^shot draws on a real display" "$work/out" && [ ! -e "$work/play-out" ]; }; then
    echo "stamp-test: a shot with no display was not refused before it began (exit $status):" >&2
    cat "$work/out" >&2
    failed=1
fi

# A run waits for a quiet host before it starts, for at most its longest wait, on made-up cores for
# its governor. Over samples of a twentieth of a second, a few of the kernel's clock ticks on each
# core, which no limit below comes near: a limit no share exceeds lets it start at once, and one every
# share exceeds, waited for not at all, leaves it void; a governor other than powersave leaves a
# measured run void at once, and an unmeasured one starts, under a lock its caller holds too. A run
# given the lock takes it, measured, and starts holding it exclusively on a descriptor of its own,
# which budget_lock_held sees; one whose lock others hold, waited for not at all, is void.
# waited <start|void> <what> <others' limit in percent> <machine folder> <why the run is void>
# <the caller's hold: exclusive|shared|none> [lock]
waited() {
    verdict=$1 what=$2
    case $verdict in
        start) want=0 ;;
        void) want=$budget_void ;;
    esac
    waited_limit=$3 waited_sys=$4 waited_why=$5 waited_hold=$6 waited_lock_word=${7-}
    case $waited_hold in
        exclusive) set -- flock -x "$lock" ;;
        shared) set -- flock -s "$lock" ;;
        *) set -- ;;
    esac
    status=0
    waited_lock=""
    [ "$waited_lock_word" != lock ] || waited_lock=$lock
    # shellcheck disable=SC2016 # that shell expands the arguments
    MORK_STAMP_SYS=$waited_sys "$@" sh -euc \
        'here=$1; . "$here/scripts/budget.sh"; budget_quiet_sample=0.05; budget_wait_quiet "the run" "$2" 0 ${4:+"$4"}
        echo "held $(budget_lock_held "$3")"' \
        waited "$here" "$waited_limit" "$lock" "$waited_lock" > "$work/out" 2>&1 || status=$?
    [ "$status" -eq "$want" ] || { echo "stamp-test: $what exited $status, not $want:" >&2; cat "$work/out" >&2; failed=1; }
    lines=$(grep -c "^the run is void, neither pass nor fail: $waited_why" "$work/out" || true)
    [ "$lines" -eq "$([ "$verdict" = void ] && echo 1 || echo 0)" ] \
        || { echo "stamp-test: $what said it was void $lines times:" >&2; cat "$work/out" >&2; failed=1; }
    [ "$verdict:$waited_lock_word" != start:lock ] || grep -qx "held exclusive" "$work/out" \
        || { echo "stamp-test: $what started without holding the lock exclusively:" >&2; cat "$work/out" >&2; failed=1; }
}
waited start "a run waiting on a limit no share exceeds" 1000 "$work/cpus-powersave" "" none
waited void "a run waiting on a limit every share exceeds, for no longer than a sample" -1 "$work/cpus-powersave" \
    "other processes used more than " none
waited start "an unmeasured run waiting on a governor other than powersave" 1000 "$work/cpus-performance" "" none
waited start "an unmeasured run under its caller's exclusive hold waiting on a governor other than powersave" \
    1000 "$work/cpus-performance" "" exclusive
waited start "a run that takes the lock on a limit no share exceeds" 1000 "$work/cpus-powersave" "" none lock
waited void "a run that takes the lock on a governor other than powersave" 1000 "$work/cpus-performance" \
    "its CPU governor is not powersave, so it did not start: " none lock
waited void "a run that takes the lock others hold, for no longer than a sample" 1000 "$work/cpus-powersave" \
    "$lock was not free within its longest wait to start" shared lock

# A run that measures apart from the suite waits for a quiet host before its stamp begins
# (budget_run_wait), unless it holds MORK_MEASURE_LOCK exclusively: then it holds the lock as
# bundle-run.sh gave it to a deploy's measurement, after its wait, and goes on at once. On a limit every
# share exceeds, waited for not at all, one under the lock starts and one without it is void.
# run_waited <start|void> <what> <the caller's hold: exclusive|none>
run_waited() {
    case $1 in
        start) want=0 ;;
        void) want=$budget_void ;;
    esac
    run_waited_what=$2
    case $3 in
        exclusive) set -- flock -x "$lock" ;;
        *) set -- ;;
    esac
    status=0
    # shellcheck disable=SC2016 # that shell expands the arguments
    MORK_STAMP_SYS=$work/cpus-powersave TEST_OTHERS_PERCENT=-1 TEST_QUIET_WAIT_SECONDS=0 MORK_MEASURE_LOCK=$lock \
        "$@" sh -euc 'here=$1; . "$here/scripts/budget.sh"; budget_quiet_sample=0.05; budget_run_wait world' \
        run_waited "$here" > "$work/out" 2>&1 || status=$?
    [ "$status" -eq "$want" ] \
        || { echo "stamp-test: $run_waited_what exited $status, not $want:" >&2; cat "$work/out" >&2; failed=1; }
}
run_waited start "a run that measures under the lock it took" exclusive
run_waited void "a run that measures without the lock, on a limit every share exceeds" none

# A run waits for a quiet host only when it measures (budget_run_wait asks budget_run_measures): on a
# governor other than powersave and a limit every share exceeds, waited for not at all and with no
# lock held, a measurement is void, a frame run or a shot on a real display among them, while evidence
# on it, and a measurement drawn in software, start. Given the lock, as bundle-run.sh gives it, a run
# that measures nothing takes it exclusively without the wait and is never void, while a measurement
# is void.
# gated_wait <start|void> <what> <run> <MORK_DISPLAY> <MORK_SOFTWARE_RENDER> [lock|-] [<checkout>]: the
# checkout is the one whose scripts the gate asks, this one unless named.
gated_wait() {
    case $1 in
        start) want=0 ;;
        void) want=$budget_void ;;
    esac
    gated_lock=""
    [ "${6-}" != lock ] || gated_lock=$lock
    status=0
    # shellcheck disable=SC2016 # that shell expands the arguments
    MORK_STAMP_SYS=$work/cpus-performance TEST_OTHERS_PERCENT=-1 TEST_QUIET_WAIT_SECONDS=0 MORK_MEASURE_LOCK='' \
        MORK_DISPLAY=$4 MORK_SOFTWARE_RENDER=$5 \
        sh -euc 'here=$1; . "$here/scripts/budget.sh"; here=$4; budget_quiet_sample=0.05; budget_run_wait "$2" ${3:+"$3"}
        echo "held $(budget_lock_held "$5")"' \
        gated_wait "$here" "$3" "$gated_lock" "${7:-$here}" "$lock" > "$work/out" 2>&1 || status=$?
    [ "$status" -eq "$want" ] || { echo "stamp-test: $2 exited $status, not $want:" >&2; cat "$work/out" >&2; failed=1; }
    [ "$1:$gated_lock" != "start:$lock" ] || grep -qx "held exclusive" "$work/out" \
        || { echo "stamp-test: $2 started without holding the lock exclusively:" >&2; cat "$work/out" >&2; failed=1; }
}
gated_wait start "an evidence frame run on a real display, on a limit every share exceeds" doll-close :0 ""
gated_wait void "a measured frame run on a real display, on a limit every share exceeds" frame :0 ""
gated_wait start "a frame run drawn in software, on a limit every share exceeds" frame "" 1
gated_wait void "a bench, on a limit every share exceeds" bench "" ""
gated_wait void "a shot on a real display, on a limit every share exceeds" shot :0 ""
gated_wait start "a software shot, on a limit every share exceeds" shot "" 1
gated_wait start "an evidence run given the lock, off powersave and on a limit every share exceeds" doll-close :0 "" lock
gated_wait void "a measurement given the lock, off powersave" world "" "" lock

# Which runs measure is bundle-run.sh's lists' to say, and the gate asks them each time: with world
# taken out of a stand-in's measurements, the same wait given the lock takes it at once rather than
# void the run, and the same loaded stamp is not judged rather than void.
reclassed=$work/reclassed
mkdir -p "$reclassed/scripts"
cat > "$reclassed/scripts/bundle-run.sh" << EOF
#!/bin/sh
set -eu
case \$1 in
    --measurements) '$here/scripts/bundle-run.sh' --measurements | grep -vx world ;;
    *) exec '$here/scripts/bundle-run.sh' "\$@" ;;
esac
EOF
cat > "$reclassed/scripts/stamp.sh" << EOF
#!/bin/sh
exec '$here/scripts/stamp.sh' "\$@"
EOF
chmod +x "$reclassed/scripts/bundle-run.sh" "$reclassed/scripts/stamp.sh"
gated_wait start "world taken out of the measurements, given the lock, off powersave" world "" "" lock "$reclassed"
status=0
# shellcheck disable=SC2016 # that shell expands the arguments
TEST_OTHERS_PERCENT=7 MORK_MEASURE_LOCK='' sh -euc \
    'here=$1; . "$here/scripts/budget.sh"; here=$2; budget_run_verdict world "$3" ""' \
    reclassed "$here" "$reclassed" "$work/busy.stamp" > "$work/out" 2>&1 || status=$?
if ! { [ "$status" -eq 0 ] && ! grep -q " is void, " "$work/out"; }; then
    echo "stamp-test: world taken out of the measurements was judged on a loaded stamp (exit $status):" >&2
    cat "$work/out" >&2
    failed=1
fi

# Deploy holds a run's logs by the answer the target wrote into them (budget_run_tell,
# budget_logs_hold): the same stamp, refused for a power line that changed, fails a measurement's logs
# and not a software shot's, which measures nothing; a measurement's whose stamp holds pass; logs that
# do not say whether the run measures, or hold another run's answer, are held as a measurement's; and
# with no stamp at all, a run that measures nothing (client-test) holds, while a measurement (a void
# at the wait) fails.
# logs_held <hold|fail> <what> <run> <the run whose answer the logs hold, or - for none> <stamp, or -
# for none> <MORK_DISPLAY> <MORK_SOFTWARE_RENDER>
logs_held=0
logs_held() {
    case $1 in
        hold) want=0 ;;
        fail) want=1 ;;
    esac
    logs_held=$((logs_held + 1))
    logs_folder=$work/logs-$logs_held
    mkdir -p "$logs_folder"
    [ "$5" = - ] || cp "$5" "$logs_folder/run.stamp"
    status=0
    # shellcheck disable=SC2016 # that shell expands the arguments
    MORK_DISPLAY=$6 MORK_SOFTWARE_RENDER=$7 sh -euc \
        'here=$1; . "$here/scripts/budget.sh"; [ "$3" = - ] || budget_run_tell "$3" "$4"; budget_logs_hold "$4" "$2"' \
        logs_held "$here" "$3" "$4" "$logs_folder" > "$work/out" 2>&1 || status=$?
    [ "$status" -eq "$want" ] || { echo "stamp-test: $2 exited $status, not $want:" >&2; cat "$work/out" >&2; failed=1; }
}
logs_held fail "a measurement's logs whose stamp was refused" bench bench "$work/unknown-power.stamp" "" ""
logs_held fail "a shot's logs on a display whose stamp was refused" shot shot "$work/unknown-power.stamp" :0 ""
logs_held hold "a software shot's logs whose stamp was refused" shot shot "$work/unknown-power.stamp" "" 1
logs_held hold "a measurement's logs whose stamp holds" bench bench "$work/counts.stamp" "" ""
logs_held fail "logs that do not say whether the run measures, whose stamp was refused" bench - "$work/unknown-power.stamp" "" ""
logs_held fail "a measurement's logs that hold another run's answer, whose stamp was refused" bench client-test \
    "$work/unknown-power.stamp" "" ""
logs_held hold "the logs of a run that measures nothing, with no stamp" client-test client-test - "" ""
logs_held fail "a measurement's logs with no stamp" bench bench - "" ""

# A run that takes the lock waits for quiet without it, and judges the load again under it: load
# that came back by then has it let go of the lock and wait again. A stand-in for stamp.sh gives the
# shares in turn, quiet, loaded, quiet, quiet, and notes whether the lock was free at each sample.
fake=$work/fake
mkdir -p "$fake/scripts"
printf '%s\n' 0 50 0 0 > "$work/shares"
: > "$work/samples"
cat > "$fake/scripts/stamp.sh" << EOF
#!/bin/sh
set -eu
case \$1 in
    share-over)
        if flock -x -n '$lock' true; then echo free; else echo held; fi >> '$work/samples'
        head -n 1 '$work/shares'
        sed -i 1d '$work/shares'
        ;;
    *) exec '$here/scripts/stamp.sh' "\$@" ;;
esac
EOF
chmod +x "$fake/scripts/stamp.sh"
status=0
# shellcheck disable=SC2016 # that shell expands the arguments
MORK_STAMP_SYS=$work/cpus-powersave sh -euc \
    '. "$1/scripts/budget.sh"; here=$2; budget_quiet_sample=0; budget_wait_quiet "the run" 7 60 "$3"
    echo "held $(budget_lock_held "$3")"' \
    rewaited "$here" "$fake" "$lock" > "$work/out" 2>&1 || status=$?
if ! { [ "$status" -eq 0 ] && grep -qx "held exclusive" "$work/out" \
    && grep -q "the run let go of it and waits again" "$work/out" \
    && [ "$(tr '\n' ' ' < "$work/samples")" = "free held free held " ]; }; then
    echo "stamp-test: a run loaded again under the lock did not let go of it, wait again and start under it (exit $status, samples $(tr '\n' ' ' < "$work/samples")):" >&2
    cat "$work/out" >&2
    failed=1
fi

exit "$failed"
