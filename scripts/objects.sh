#!/usr/bin/env bash
# Compiles the client's own C sources, several at once, and leaves alone every object that is still
# what a compile would give: `objects.sh < jobs`, a job per line, `<object> <source> <compiler and
# flags...>`, all words without spaces. build.sh is the caller.
# Beside an object, <object>.key says what it was made of: on its first line the key of the recipe (the
# compiler's version, the command, the folder it ran in, this script, and the names of the headers in the
# folders the command, the source and the system search, so that a header that appears and shadows
# another is seen), and below it the checksum of the object and of every file the compiler reads for it, system
# headers included (its dependency file). An object is kept only while all of that holds: a key is
# written after its compile, so the object of an interrupted or failed one matches none, and none is
# written for an input that changed while it was compiled.
# A compiler's messages are kept whole and shown in the order of the jobs, and any failed compile
# fails the script after the others have run.
set -euo pipefail
shopt -s inherit_errexit

# compile_one <job>: one line of the jobs, run by xargs below. It has what it needs of env.sh handed
# down (store_key): sourcing that once a job cost more than all the checking.
compile_one() {
    local object source command folders=() word previous="" recipe deps started changed
    read -r object source command <<< "$1"
    # The folders searched for a header: the source's, and each the command names. The system's own are in
    # OBJECTS_SYSTEM, listed once for all jobs.
    folders=("$(dirname "$source")")
    for word in $command; do
        case $previous:$word in
            *:/usr/include | *:/usr/local/include) ;;
            -I:* | -isystem:* | -idirafter:*) folders+=("$word") ;;
        esac
        case $word in -I?*) folders+=("${word#-I}") ;; esac
        previous=$word
    done
    recipe=$(printf '%s\n' "$OBJECTS_COMPILER" "$OBJECTS_SCRIPT" "$OBJECTS_SYSTEM" "$PWD" "$source" "$command" \
        "$(find "${folders[@]}" -name '*.h' | LC_ALL=C sort)" | store_key)
    if [ -f "$object.key" ] && [ "$(head -n 1 "$object.key")" = "$recipe" ] \
        && tail -n +2 "$object.key" | sha256sum --check --status 2> /dev/null; then
        return 0
    fi
    started=$object.started
    : > "$started"
    # The files it reads are asked for apart from the compile, which stays the command as given:
    # zig cc writes an object laid out otherwise when the compile also writes them (-MD).
    # shellcheck disable=SC2086 # the command is words
    $command -c "$source" -o "$object" > "$object.log" 2>&1
    # shellcheck disable=SC2086
    $command -M -MF "$object.d" "$source" >> "$object.log" 2>&1
    # `<object>: <file> <file> \` over several lines.
    deps=$(sed -e '1s/^[^:]*://' -e 's/\\$//' "$object.d" | tr -s ' ' '\n' | sed '/^$/d')
    # The checksums first and the look for a change after them: a file changed before its checksum is
    # found here, and one changed later no longer has it. By the time of the change (ctime), which nobody
    # sets back.
    # shellcheck disable=SC2086 # the paths are words
    { echo "$recipe" && sha256sum -- "$object" $deps; } > "$object.key.new"
    # shellcheck disable=SC2086
    changed=$(find -L $deps -maxdepth 0 -cnewer "$started")
    [ -z "$changed" ] || return 0
    mv "$object.key.new" "$object.key"
}

if [ "${1:-}" = --one ]; then
    compile_one "$2"
    exit
fi
. "$(dirname "$0")/env.sh"
export -f store_key

jobs=$(cat)
[ -n "$jobs" ] || exit 0
compilers=$(printf '%s\n' "$jobs" | awk '{ print $3 }' | sort -u)
OBJECTS_COMPILER=$(for compiler in $compilers; do compiler_identity "$compiler"; done)
OBJECTS_SCRIPT=$(cksum < "$0")
# Folders the environment names are no input: a shell's own setting would change what is built, unseen.
unset CPATH C_INCLUDE_PATH
# What a compiler searches unasked: the system's folders.
system_folders=()
for folder in /usr/local/include /usr/include; do
    [ ! -d "$folder" ] || system_folders+=("$folder")
done
OBJECTS_SYSTEM=$({
    [ "${#system_folders[@]}" = 0 ] || find "${system_folders[@]}" -name '*.h' | LC_ALL=C sort
} | store_key)
export OBJECTS_COMPILER OBJECTS_SCRIPT OBJECTS_SYSTEM
# Two jobs for one object would race, and the link would get whichever came last.
doubled=$(printf '%s\n' "$jobs" | awk '{ print $1 }' | sort | uniq -d)
[ -z "$doubled" ] || { echo "objects: more than one job for $doubled" >&2; exit 1; }
while read -r object _; do
    mkdir -p "$(dirname "$object")"
    rm -f "$object.log"
done <<< "$jobs"
failed=0
printf '%s\n' "$jobs" | xargs -d '\n' -n 1 -P "$(nproc)" "$0" --one || failed=1
while read -r object source _; do
    [ ! -s "$object.log" ] || { echo "objects: $source:" && cat "$object.log"; } >&2
done <<< "$jobs"
exit "$failed"
