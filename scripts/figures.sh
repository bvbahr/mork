#!/usr/bin/env bash
# Bakes mork's own glTF figures from art/ and the pinned UAL sources into $out/figures,
# skipping the bake when inputs and pinned outputs already match assets/figures.json.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"

force=0
write_pin=0
margins=0
for arg in "$@"; do
    case "$arg" in
        --force) force=1 ;;
        --write-pin) write_pin=1 ;;
        --margins) margins=1 ;;
        *) echo "usage: figures.sh [--force] [--write-pin] [--margins]" >&2; exit 2 ;;
    esac
done

figures_out=$figures_dir
pin_file=$here/assets/figures.json
mkdir -p "$(dirname "$figures_out")"
exec 9>> "$figures_out.lock"
flock -x 9

node_version=$(node --version)
sources_stamp() {
    (
        cd "$here"
        printf 'node %s\n' "$node_version"
        find art tools/figures -type f \( -name '*.ts' -o -name '*.mjs' -o -name '*.json' \) -print0 \
            | LC_ALL=C sort -z \
            | xargs -0 sha256sum
        sha256sum assets/ual.json
    ) | sha256sum | cut -d' ' -f1
}

pin_stamp() {
    if [ -f "$pin_file" ]; then
        sha256sum "$pin_file" | cut -d' ' -f1
    else
        printf 'missing\n'
    fi
}

combine_stamp() {
    printf 'sources %s\npin %s\n' "$1" "$2" | sha256sum | cut -d' ' -f1
}

sources_digest=$(sources_stamp)
pin_digest=$(pin_stamp)
stamp=$(combine_stamp "$sources_digest" "$pin_digest")
stamp_file=$figures_out/.baked
outputs_file=$figures_out/.outputs

if [ "$force" -eq 0 ] && [ "$write_pin" -eq 0 ] && [ "$margins" -eq 0 ] \
    && [ -f "$pin_file" ] && [ -f "$stamp_file" ] && [ -f "$outputs_file" ]; then
    recorded=""
    IFS= read -r recorded < "$stamp_file" || true
    if [ "$recorded" = "$stamp" ] && (cd "$figures_out" && sha256sum -c --status "$outputs_file" 2> /dev/null); then
        echo "figures: keeping $figures_out"
        exit 0
    fi
fi

ual1=""
ual2=""
while IFS=' ' read -r name path; do
    case "$name" in
        ual1) ual1=$path ;;
        ual2) ual2=$path ;;
        *) echo "figures: unexpected mork-assets ual output: $name" >&2; exit 1 ;;
    esac
done < <(cd "$here" && cargo run --quiet -p mork-assets -- ual)

[ -n "$ual1" ] && [ -n "$ual2" ] || { echo "figures: mork-assets ual did not return ual1 and ual2" >&2; exit 1; }

bake_args=(--ual1 "$ual1" --ual2 "$ual2" --out "$figures_out" --pin "$pin_file")
[ "$write_pin" -eq 0 ] || bake_args+=(--write-pin)
[ "$margins" -eq 0 ] || bake_args+=(--margins)

node "$here/tools/figures/bake.mjs" "${bake_args[@]}"

# Keep the pre-bake sources digest so mid-bake edits trigger a rebuild; only refresh the pin part
# when --write-pin updates assets/figures.json.
if [ "$write_pin" -ne 0 ]; then
    pin_digest=$(pin_stamp)
    stamp=$(combine_stamp "$sources_digest" "$pin_digest")
fi
(
    cd "$figures_out"
    find mork.figures -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum
) > "$outputs_file.$$"
mv -f "$outputs_file.$$" "$outputs_file"
printf '%s\n' "$stamp" > "$stamp_file.$$"
mv -f "$stamp_file.$$" "$stamp_file"
