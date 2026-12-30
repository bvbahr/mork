#!/usr/bin/env bash
# The tests of objects.sh, on a small C tree and gcc behind a compiler that notes each object it is
# asked for: what is compiled again and what is left, that what is left is what an empty folder would
# give, and what fails.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
mkdir -p "$run_dir"
work=$(mktemp -d "$run_dir/objects-test.XXXXXX")
remove_on_exit "$work"
mkdir -p "$work/src" "$work/first" "$work/later" "$work/last" "$work/obj" "$work/bin"

# The compiler: its version is a file; `interrupted` makes it kill the job it runs in with half an object
# written, and `moving` makes it change a header once it has read it, with an old time on it, both once.
cat > "$work/cc" <<EOF
#!/usr/bin/env bash
set -euo pipefail
if [ "\$1" = --version ]; then cat "$work/version"; exit; fi
case " \$* " in *" -M "*) exec gcc "\$@" ;; esac
object=\${!#}  # the compile's last word, after -o
echo "\$(basename "\$object" .o)" >> "$work/compiled"
if [ -f "$work/interrupted" ]; then rm "$work/interrupted"; echo half > "\$object"; kill -KILL "\$PPID"; exit 1; fi
gcc "\$@"
if mv "$work/moving" "$work/moved" 2> /dev/null; then sleep 0.05; echo '#define DEEP 9' > "$work/src/deep.h"; touch -d '1 hour ago' "$work/src/deep.h"; fi
EOF
# The checksums: `summing` makes those of the files read (`sha256sum -- ...`) change a header just before
# they are taken, once.
cat > "$work/bin/sha256sum" <<EOF
#!/usr/bin/env bash
set -euo pipefail
if [ "\${1:-}" = -- ] && mv "$work/summing" "$work/summed" 2> /dev/null; then
    sleep 0.05
    echo '#define DEEP 10' > "$work/src/deep.h"
fi
exec $(command -v sha256sum) "\$@"
EOF
chmod +x "$work/cc" "$work/bin/sha256sum"
PATH=$work/bin:$PATH
# A version of many lines, of which the first names the compiler: more than a pipe holds.
{ echo "compiler 1" && seq 20000; } > "$work/version"

echo '#define DEEP 1' > "$work/src/deep.h"
printf '#include "deep.h"\n' > "$work/src/a.h"
printf '#include "a.h"\n#ifndef EXTRA\n#define EXTRA 0\n#endif\nint a(void) { return DEEP + EXTRA; }\n' > "$work/src/a.c"
echo '#define SHADOWED 1' > "$work/later/shadowed.h"
printf '%s\n' '#include <shadowed.h>' '#if __has_include(<named.h>)' '#include <named.h>' '#endif' \
    'int b(void) { return SHADOWED; }' > "$work/src/b.c"
cp "$work/src/a.c" "$work/a.c" && cp "$work/src/b.c" "$work/b.c" && cp "$work/src/deep.h" "$work/deep.h"

b_flags=-O1
# jobs <folder>: a.c twice, with two sets of flags, and b.c.
jobs() {
    local cc="$work/cc -std=c23 -Wall -Werror -g -I$work/first -isystem $work/later -idirafter $work/last"
    printf '%s\n' "$1/a.o $work/src/a.c $cc -O1" "$1/extra/a-extra.o $work/src/a.c $cc -O1 -DEXTRA=2" \
        "$1/b.o $work/src/b.c $cc $b_flags"
}
failures=0
fail() { echo "objects-test: $1" >&2; failures=$((failures + 1)); }
# build: a run over the tree; $said holds what it said and $status how it ended.
build() {
    : > "$work/compiled"
    status=0
    said=$(jobs "$work/obj" | "$here/scripts/objects.sh" 2>&1) || status=$?
}
# compiled <case> <objects...>: the last run compiled exactly these.
compiled() {
    local case=$1 got want
    shift
    got=$(sort "$work/compiled" | tr '\n' ' ')
    want=$([ "$#" = 0 ] || printf '%s\n' "$@" | sort | tr '\n' ' ')
    [ "$got" = "$want" ] || fail "$case: compiled [$got], not [$want]: $said"
}
# good <case> <objects...>: it succeeded, compiled exactly these, and every object is what an empty
# folder gives.
good() {
    local object
    [ "$status" = 0 ] || fail "$1: status $status: $said"
    compiled "$@"
    rm -rf -- "$work/fresh"
    cp "$work/compiled" "$work/compiled.kept"
    jobs "$work/fresh" | "$here/scripts/objects.sh" || fail "$1: the empty folder's build failed"
    cp "$work/compiled.kept" "$work/compiled"
    for object in a.o extra/a-extra.o b.o; do
        cmp -s "$work/obj/$object" "$work/fresh/$object" || fail "$1: $object is not what an empty folder gives"
    done
}

build && good "an empty folder" a a-extra b
build && good "nothing changed"
touch "$work/src/a.c" "$work/src/deep.h"
build && good "new times, the same contents"
echo 'int a_more(void) { return 0; }' >> "$work/src/a.c"
build && good "a changed source" a a-extra
echo '#define DEEP 2' > "$work/src/deep.h"
build && good "a header a header includes" a a-extra
b_flags=-O2
build && good "a changed flag" b
echo "compiler 2" > "$work/version"
build && good "another compiler" a a-extra b
echo '#define SHADOWED 2' > "$work/first/shadowed.h"
build && good "a header that shadows one" a a-extra b
rm "$work/first/shadowed.h"
build && good "a removed header" a a-extra b
echo '#define LAST 1' > "$work/last/shadowed.h"
build && good "a header in a folder searched last" a a-extra b
rm "$work/last/shadowed.h"
build && good "a header gone from there" a a-extra b
# named.h is only in a folder that the environment names, which no compile here reads.
mkdir "$work/named"
printf '#undef SHADOWED\n#define SHADOWED 7\n' > "$work/named/named.h"
cp "$work/obj/b.o" "$work/b.o"
for name in CPATH C_INCLUDE_PATH; do
    export "$name=$work/named"
    build && good "a folder $name names"
    rm "$work/obj/b.o"
    build && good "a compile under $name" b
    cmp -s "$work/obj/b.o" "$work/b.o" || fail "a compile under $name: the environment changed the object"
    unset "$name"
done
rm "$work/obj/b.o"
build && good "a missing object" b
echo half > "$work/obj/b.o"
build && good "an object cut short" b

echo 'broken(' >> "$work/src/a.c"
echo 'int b_unused(void) { int unused; return 0; }' >> "$work/src/b.c"
build
[ "$status" != 0 ] || fail "a failed compile: the build did not fail"
compiled "a failed compile" a a-extra b
# Each message whole, under its source and apart from the others.
for source in a b; do
    grep -q "^objects: $work/src/$source.c:$" <<< "$said" || fail "a failed compile: $source.c is not named: $said"
done
grep -q "b.c:.*unused variable" <<< "$said" || fail "a failed compile: a warning is not an error: $said"
awk -v work="$work" '/^objects: /{ source = $2; sub(/:$/, "", source) }
    index($0, work "/src/") == 1 && index($0, source ":") != 1 { mixed = 1 } END { exit mixed }' <<< "$said" \
    || fail "a failed compile: one source's messages are under another: $said"
cp "$work/a.c" "$work/src/a.c" && cp "$work/b.c" "$work/src/b.c"
# b.o is the object of this source still, as a failed compile left it.
build && good "a failed compile put right" a a-extra

echo 'int b_more(void) { return 0; }' >> "$work/src/b.c"
touch "$work/interrupted"
build
[ "$status" != 0 ] || fail "an interrupted compile: the build did not fail"
# The source as it was before: the key of that object must not have stayed.
cp "$work/b.c" "$work/src/b.c"
build && good "after an interrupted compile" b

echo 'int a_again(void) { return 0; }' >> "$work/src/a.c"
touch "$work/moving"
build
[ "$status" = 0 ] || fail "a header changed during a compile: status $status: $said"
build
[ "$status" = 0 ] && [ -s "$work/compiled" ] || fail "a header changed during a compile: its object was kept"
build && good "after a header changed during a compile"

echo 'int a_third(void) { return 0; }' >> "$work/src/a.c"
touch "$work/summing"
build
[ "$status" = 0 ] || fail "a header changed before its checksum: status $status: $said"
build
[ "$status" = 0 ] && [ -s "$work/compiled" ] || fail "a header changed before its checksum: its object was kept"
build && good "after a header changed before its checksum"

: > "$work/compiled"
status=0
said=$({ jobs "$work/obj" && jobs "$work/obj"; } | "$here/scripts/objects.sh" 2>&1) || status=$?
[ "$status" != 0 ] || fail "two jobs for one object were taken"
compiled "two jobs for one object"

[ "$failures" = 0 ] || exit 1
echo "objects-test: passed"
