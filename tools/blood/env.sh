# shellcheck shell=bash
# Sourced by the blood:* tasks, scripts/check.sh and a worker's own shell: where Blood keeps what it makes, and `rust`.
# It stands beside MORK_BUILD, so that no repo file names a host's path. Each checkout has its own store there, as two
# compilers that write one wait for each other; the cache of compiled objects is shared, as it goes by content.
blood_checkout=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
blood_root=${MORK_BUILD:-$blood_checkout/build}
blood_root=${blood_root%/}-blood
blood_out=$blood_root/${blood_checkout##*/}
mkdir -p "$blood_out"
export BLOOD_DB=$blood_out/store
export BLOOD_CACHE_DIR=$blood_root/cache
export BLOOD_CC=$blood_checkout/tools/blood/cc
export BLOOD_JOBS=${BLOOD_JOBS:-4}
# What ships has to run on any 64-bit x86, as the Rust does. Blood's own default needs AVX2, and would trap on a player's
# older machine without a word at build time.
export BLOOD_CPU=${BLOOD_CPU:-generic}

# rust <command...>: runs it in this checkout, inside mise, one at a time over all the port's workers. The wait for the
# others isn't counted against the command's own time.
rust() {
    (cd "$blood_checkout" && flock -w 7200 "$blood_root/rust-build.lock" timeout 20m mise x -- nice -n 19 "$@")
}
