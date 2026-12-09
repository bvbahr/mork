#!/bin/sh
# Checks that a bundle can make every run it offers: `bundle-check.sh <bundle>` fails, naming each
# run and what it lacks, when the bundle leaves out a script, binary or content set one of the runs
# its bundle-run.sh lists needs. bundle.sh refuses a bundle that fails it, so a run the bundle
# offers but cannot make stops on the build host, not on the target with a command it cannot find.
# What a run needs is read from the bundle's own scripts, which reach everything through env.sh as
# a checkout's do: the script bundle-run.sh runs for it, and every script under scripts/ that one
# sources or runs, and theirs. Then, in what of them runs (their top level and the functions it
# calls, and those call), every file env.sh's helpers name for the bundle's variant, linux (each
# `*_binary` and `*_identity`, and `$(variant_dir linux)/<file>`), and every set named by
# `content_dir <set>`.
set -eu
bundle=${1:?usage: bundle-check.sh <bundle>}
bundle=$(cd "$bundle" && pwd)
scripts=$bundle/scripts
[ -f "$scripts/bundle-run.sh" ] || { echo "bundle-check: $bundle has no scripts/bundle-run.sh" >&2; exit 1; }
# The helpers name the bundle's files, as bundle-run.sh points them there.
MORK_OUT=$bundle/out
export MORK_OUT
unset CARGO_TARGET_DIR
. "$(dirname "$0")/env.sh"

lacking=0
# lacks <run> <file>: the run needs the file, which the bundle leaves out.
lacks() {
    echo "bundle-check: run $1 needs $2, which the bundle leaves out" >&2
    lacking=1
}

# script_of <run>: the script bundle-run.sh runs for the run.
script_of() { sed -n "s/^[[:space:]]*$1).*script=\([A-Za-z0-9._-]*\).*/\1/p" "$scripts/bundle-run.sh"; }

# reached <script>: the script and every script it reaches under scripts/, sourced as
# `. "$(dirname "$0")/<script>"` or `$here/scripts/<script>`, or run as the latter; once each.
reached() {
    reached_new=$1 reached_seen=""
    while [ -n "$reached_new" ]; do
        reached_next=""
        for reached_script in $reached_new; do
            case " $reached_seen " in *" $reached_script "*) continue ;; esac
            reached_seen="$reached_seen $reached_script"
            [ -f "$scripts/$reached_script" ] || continue
            # shellcheck disable=SC2016 # the pattern matches the scripts' own words
            reached_next="$reached_next $(grep -oE '(\$\(dirname "\$0"\)|\$here/scripts)/[A-Za-z0-9_-]+\.sh' "$scripts/$reached_script" \
                | sed 's|.*/||' | sort -u | tr '\n' ' ')"
        done
        reached_new=$reached_next
    done
    echo "$reached_seen"
}

# running <file...>: the lines of the files that run when the first is run: every line outside a
# function, then the body of each function those call, and those call in turn. A function that names
# a file for a variant (`*_binary`, `*_identity`) is not followed: what its call names is read from
# the call, for linux. Comment lines are left out.
running() {
    awk '
        FNR == 1 { in_function = "" }
        /^[[:space:]]*#/ { next }
        in_function == "" && match($0, /^[A-Za-z_][A-Za-z0-9_]*\(\)/) {
            name = substr($0, 1, RLENGTH - 2)
            body[name] = body[name] "\n" $0
            if ($0 !~ /}[[:space:]]*$/) in_function = name
            next
        }
        in_function != "" {
            if ($0 ~ /^}/) in_function = ""
            else body[in_function] = body[in_function] "\n" $0
            next
        }
        { text = text "\n" $0 }
        function calls(t, f) { return t ~ ("(^|[^A-Za-z0-9_])" f "([^A-Za-z0-9_]|$)") }
        END {
            do {
                grown = 0
                for (f in body)
                    if (!(f in followed) && f !~ /_(binary|identity)$/ && calls(text, f)) {
                        followed[f] = 1
                        text = text body[f]
                        grown = 1
                    }
            } while (grown)
            print text
        }
    ' "$@"
}

runs=$("$scripts/bundle-run.sh" --list)
for run in $runs; do
    script=$(script_of "$run")
    [ -n "$script" ] || { echo "bundle-check: bundle-run.sh names no script for run $run" >&2; lacking=1; continue; }
    files=""
    for reached_script in $(reached "$script"); do
        if [ -f "$scripts/$reached_script" ]; then
            files="$files $scripts/$reached_script"
        else
            lacks "$run" "scripts/$reached_script"
        fi
    done
    # shellcheck disable=SC2086 # the list is words
    text=$(running $files)
    for helper in $(printf '%s\n' "$text" | grep -oE '[a-z_]+_(binary|identity)' | sort -u); do
        # Only env.sh's helpers name a bundle's files; a word that ends so and is none of them does not.
        [ "$(command -v "$helper")" = "$helper" ] || continue
        file=$("$helper" linux 2> /dev/null) || continue
        case "$file" in "$bundle"/out/*) ;; *) continue ;; esac
        [ -e "$file" ] || lacks "$run" "${file#"$bundle"/}"
    done
    for name in $(printf '%s\n' "$text" | grep -oE 'variant_dir linux\)/[A-Za-z0-9._-]+' | sed 's|.*/||' | sort -u); do
        [ -e "$(variant_dir linux)/$name" ] || lacks "$run" "out/linux/$name"
    done
    for set in $(printf '%s\n' "$text" | grep -oE 'content_dir [a-z0-9-]+' | sed 's|.* ||' | sort -u); do
        [ -d "$content_root/$set" ] || lacks "$run" "out/content/$set"
    done
done
exit "$lacking"
