#!/bin/sh
# Checks that every built-in the Luau environment leaves out is refused. The compiler turns calls of
# some built-ins into fast calls that skip the environment, so a script could reach `setmetatable`
# and the like though they are not in it; luau_disabled_builtins.inc lists them, and a script that
# calls each must fail with the name missing, not run. `builtins.sh <out dir> [variant]`
set -eu
. "$(dirname "$0")/env.sh"
out=$1 variant=${2:-normal}
[ "$ui_host" = luau ] || { echo "builtins: not applicable, $ui_host has no fast calls"; exit 0; }
render_shots "$variant" "$0" "$@"
cases=$out/builtins
rm -rf "$cases"
mkdir -p "$cases"
grep -o '^"[A-Za-z0-9_.]*"' "$here/src/luau_disabled_builtins.inc" | tr -d '"' | while read -r name; do
    # A library's member is refused where the library is looked up; a function, where it is called.
    case "$name" in
        *.*) expect="with '${name#*.}'" ;;
        *) expect="attempt to call a nil value" ;;
    esac
    cat > "$cases/$(echo "$name" | tr . _).luau" << EOF
-- $name is not in the environment, though the compiler has a fast call for it.
-- expect: $expect
local function ui(vm)
    local reached = $name(1, 2, 3)
    return {tag = "window", title = "reached " .. tostring(reached)}
end
return {ui = ui}
EOF
done
status=0
ls "$cases"/*.luau | xargs -P "$(nproc)" -n 1 "$here/scripts/adversarial_one.sh" "$out" "$variant" \
    > "$out/builtins-cases.txt" || status=1
if [ "$status" -eq 0 ]; then
    echo "builtins: $(wc -l < "$out/builtins-cases.txt") refused"
else
    echo "builtins: FAILED"
    grep -v ': client ok:' "$out/builtins-cases.txt"
fi
exit $status
