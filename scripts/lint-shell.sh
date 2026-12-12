#!/usr/bin/env bash
# The shell's gate (PILLARS.md, "Static analysis"). Every file under scripts/, mise-tasks/ and
# .githooks/ is exactly one of these, by the mode git records for it, not the working tree's:
#   a script   100755; `#!/usr/bin/env bash` first, and `set -euo pipefail` then
#              `shopt -s inherit_errexit` before any other command, so that a failing pipeline head
#              and a failure inside a command substitution fail the script, as a failing command does
#   a library  100644, sourced by scripts, never run; `# shellcheck shell=bash` first
#   data       mise-tasks/prerequisites.tsv, the one data file
# A script whose mode git lost would neither run nor be linted, and fails here instead of silently.
# Then every script and every library is linted on its own by shellcheck.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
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
while read -r mode _ _ path; do
    [ "$path" != "$data" ] || continue
    first=$(head -n 1 "$path")
    case $mode in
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
        *) fail "$path has mode $mode: a script is 100755, a library 100644" ;;
    esac
    linted+=("$path")
done <<< "$listed"

# Each file is linted on its own, as -x makes every one parse the libraries it sources again, which is
# most of the time. They run side by side, one per core; each report is held in a file and printed
# in file order once all are done, so that reports never interleave and a failing file fails the step.
reports=$(mktemp -d)
remove_on_exit "$reports"
cores=$(nproc)
for i in "${!linted[@]}"; do
    while [ "$(jobs -rp | wc -l)" -ge "$cores" ]; do wait -n || true; done
    {
        shellcheck -x --source-path=SCRIPTDIR "${linted[i]}" > "$reports/$i.out" 2>&1 \
            && echo 0 > "$reports/$i.status" || echo 1 > "$reports/$i.status"
    } &
done
wait
for i in "${!linted[@]}"; do
    cat "$reports/$i.out"
    [ "$(< "$reports/$i.status")" = 0 ] || failed=1
done
exit "$failed"
