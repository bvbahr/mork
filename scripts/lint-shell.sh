#!/usr/bin/env bash
# The shell's gate (PILLARS.md, "Static analysis"). Every file under scripts/, mise-tasks/ and
# .githooks/ is exactly one of these, by the mode git records for it, not the working tree's:
#   a script   100755; `#!/usr/bin/env bash` first, and `set -euo pipefail` then
#              `shopt -s inherit_errexit` before any other command, so that a failing pipeline head
#              and a failure inside a command substitution fail the script, as a failing command does
#   a library  100644, sourced by scripts, never run; `# shellcheck shell=bash` first
#   data       mise-tasks/prerequisites.tsv, the one data file
# A script whose mode git lost would neither run nor be linted, and fails here instead of silently.
#   rules     the mode gate and one-shell lines (per-commit check)
#   analysis  weighted shellcheck -x over every script and library (CI analysis)
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"

mode=${1:-}
if [ "$#" -ne 1 ] || { [ "$mode" != rules ] && [ "$mode" != analysis ]; }; then
    echo "usage: lint-shell.sh <rules|analysis>" >&2
    exit 2
fi

cd "$here"

data=mise-tasks/prerequisites.tsv
failed=0
fail() { echo "lint-shell: $*" >&2; failed=1; }

# script_opens <file>: whether the first two lines that are neither blank nor comments are the
# shell options every script sets.
script_opens() {
    local line commands=()
    while IFS= read -r line; do
        case $line in "" | "#"*) continue ;; esac
        commands+=("$line")
        [ "${#commands[@]}" -lt 2 ] || break
    done < "$1"
    [ "${#commands[@]}" -eq 2 ] && [ "${commands[0]}" = "set -euo pipefail" ] \
        && [ "${commands[1]}" = "shopt -s inherit_errexit" ]
}

listed=$(git ls-files -s scripts mise-tasks .githooks)
linted=()
libs=()
while read -r mode_bits _ _ path; do
    [ "$path" != "$data" ] || continue
    if [ "$mode" = rules ]; then
        first=$(head -n 1 "$path")
        case $mode_bits in
            100755)
                [ "$first" = "#!/usr/bin/env bash" ] || fail "$path is a script (100755) whose first line is not #!/usr/bin/env bash"
                script_opens "$path" || fail "$path is a script whose first commands are not set -euo pipefail and shopt -s inherit_errexit"
                ;;
            100644)
                case $first in
                    "# shellcheck shell=bash"*) ;;
                    *) fail "$path is a library (100644) whose first line is not # shellcheck shell=bash; a script is 100755" ;;
                esac
                ;;
            *) fail "$path has mode $mode_bits: a script is 100755, a library 100644" ;;
        esac
    else
        [ "$mode_bits" != 100644 ] || libs+=("$path")
        linted+=("$path")
    fi
done <<< "$listed"

if [ "$mode" = rules ]; then
    exit "$failed"
fi

# Under -x, shellcheck re-parses every library a file sources, which dominates its cost; weighting
# by own bytes alone would treat leaf libraries as heavy and skew batches. Splitting into batches
# run nproc at a time cuts shellcheck startup cost while keeping work-stealing across contended
# cores. Each batch's report is held in a file and printed in batch order once all are done, so
# reports never interleave and a failing file fails the step.
reports=$(mktemp -d)
remove_on_exit "$reports"
[ "${#linted[@]}" -gt 0 ] || exit "$failed"

declare -A file_bytes direct_libs
while IFS=' ' read -r size path; do
    file_bytes["$path"]=$size
done < <(stat -c '%s %n' "${linted[@]}")
wait "$!"

if [ "${#libs[@]}" -gt 0 ]; then
    while IFS=$'\t' read -r src lib; do
        direct_libs["$src"]+=" $lib"
    done < <(
        awk -v libs_str="${libs[*]}" '
            BEGIN {
                n = split(libs_str, arr, " ")
                for (i = 1; i <= n; i++) {
                    p = arr[i]
                    b = p
                    sub(/^.*\//, "", b)
                    lib_path[b] = p
                    pat = b
                    gsub(/[][^$.*+?(){}|\\]/, "\\\\&", pat)
                    lib_pat[b] = "(^|[[:space:]/\"'\''])" pat "($|[[:space:];&|\"'\''])"
                }
            }
            /^[[:space:]]*#/ { next }
            /(^|[[:space:];&|])(\.|source)[[:space:]]+/ {
                for (b in lib_path) {
                    if (index($0, b) && $0 ~ lib_pat[b]) {
                        key = FILENAME SUBSEP lib_path[b]
                        if (!(key in seen)) {
                            seen[key] = 1
                            print FILENAME "\t" lib_path[b]
                        }
                    }
                }
            }
        ' "${linted[@]}"
    )
    wait "$!"
fi

file_weight() {
    local path=$1 cur next
    local -A seen=(["$path"]=1)
    local -a queue=("$path") nexts=()
    weight=${file_bytes["$path"]}
    while [ "${#queue[@]}" -gt 0 ]; do
        cur=${queue[0]}
        queue=("${queue[@]:1}")
        IFS=' ' read -r -a nexts <<< "${direct_libs["$cur"]:-}"
        for next in "${nexts[@]}"; do
            [ -n "$next" ] && [ -z "${seen["$next"]:-}" ] || continue
            seen["$next"]=1
            weight=$((weight + ${file_bytes["$next"]}))
            queue+=("$next")
        done
    done
}

weights=()
for i in "${!linted[@]}"; do
    file_weight "${linted[i]}"
    weights[i]=$weight
done
mapfile -t order < <(
    for i in "${!linted[@]}"; do
        printf '%s %s\n' "${weights[i]}" "$i"
    done | sort -rn | cut -d' ' -f2
)
wait "$!"
[ "${#order[@]}" -eq "${#linted[@]}" ]

cores=$(nproc)
batch_count=$((cores * 2))
if [ "${#linted[@]}" -lt "$batch_count" ]; then
    batch_count=${#linted[@]}
fi
batch_load=()
for ((b = 0; b < batch_count; b++)); do
    batch_load[b]=0
    : > "$reports/batch.$b.files"
done
for i in "${order[@]}"; do
    lightest=0
    for ((b = 1; b < batch_count; b++)); do
        if [ "${batch_load[b]}" -lt "${batch_load[lightest]}" ]; then
            lightest=$b
        fi
    done
    printf '%s\n' "${linted[i]}" >> "$reports/batch.$lightest.files"
    batch_load[lightest]=$((batch_load[lightest] + weights[i]))
done

for ((b = 0; b < batch_count; b++)); do
    [ -s "$reports/batch.$b.files" ]
done
diff -u <(printf '%s\n' "${linted[@]}" | sort) <(cat "$reports"/batch.*.files | sort)

for ((b = 0; b < batch_count; b++)); do
    while [ "$(jobs -rp | wc -l)" -ge "$cores" ]; do wait -n || true; done
    mapfile -t batch_files < "$reports/batch.$b.files"
    [ "${#batch_files[@]}" -gt 0 ]
    {
        shellcheck -x --source-path=SCRIPTDIR "${batch_files[@]}" > "$reports/$b.out" 2>&1 \
            && echo 0 > "$reports/$b.status" || echo 1 > "$reports/$b.status"
    } &
done
wait
for ((b = 0; b < batch_count; b++)); do
    cat "$reports/$b.out"
    [ "$(< "$reports/$b.status")" = 0 ] || failed=1
done
exit "$failed"
