#!/usr/bin/env bash
# The named suite: tests the ordinary suite ignores that must still be run (EXEMPTIONS.md: those under
# ope_0401, and the dig-together scenario, which takes too long for the suite), run unchanged by name,
# one at a time, each reporting pass or fail with its time. `mise run suite-named`; the triggers that
# call for it are EXEMPTIONS.md's. Not part of `mise run test`, so the ordinary suite's time and test set
# stay as they are.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
# On the suite's view (test.sh), whose workload their times are held to.
select_content_tree "$reference_view"
cd "$here"

# The tests, as nextest names them. A rename that left one out would pass the others in silence, so
# the run is first held to listing exactly these.
named=(
    'binary_id(mork-server::world) & test(=crowd)'
    'binary_id(mork-server::night) & test(=every_client_sees_the_glowstick_wielded_and_night_hunt)'
    'binary_id(mork-server::night) & test(=a_watchers_frames_allocate_nothing_while_a_carrier_walks_across_a_load_and_a_release)'
    'binary_id(mork-server::scenarios) & test(=dig_together::three_players_dig_and_build_where_chunks_meet_and_it_lasts)'
)
filter=
for each in "${named[@]}"; do filter=${filter:+$filter | }"($each)"; done

# The tests read the compiled content and the unpacked release, as the suite's do.
scripts/fixtures.sh
assets_unpack
cargo nextest run --workspace --cargo-quiet --no-run

listed=$(cargo nextest list --workspace --cargo-quiet -E "$filter" --run-ignored only --message-format oneline | wc -l)
[ "$listed" -eq "${#named[@]}" ] || {
    echo "suite-named: $listed ignored tests match its ${#named[@]} names; the names are stale" >&2
    exit 1
}

cargo nextest run --workspace --cargo-quiet --profile named -E "$filter" --run-ignored only
