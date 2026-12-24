#!/bin/sh
# 27d for some seeds, four at a time: run-cover.sh <binary> <folder> <seeds>
bin=$1; out=$2; shift 2
printf '%s\n' "$@" | xargs -P 6 -I{} sh -c 'nice "$0" bores {} new 8 > "$1/{}.txt" 2>&1' "$bin" "$out"
