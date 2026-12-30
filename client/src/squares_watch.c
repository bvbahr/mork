#include "squares_watch.h"

#include <inttypes.h>
#include <stdio.h>

static void file(FrameSpread *spread, uint64_t interval_ns)
{
    uint64_t step = interval_ns / (SPREAD_STEP_US * 1000);
    spread->steps[step < SPREAD_STEPS ? step : SPREAD_STEPS - 1]++;
    spread->frames++;
    spread->worst_ns = interval_ns > spread->worst_ns ? interval_ns : spread->worst_ns;
}

uint64_t spread_at(const FrameSpread *spread, uint32_t per_mille, bool *past)
{
    *past = false;
    uint64_t rank = ((uint64_t)spread->frames * per_mille + 999) / 1000;
    uint64_t counted = 0;
    for (size_t step = 0; step < SPREAD_STEPS && rank > 0; step++) {
        counted += spread->steps[step];
        if (counted >= rank) {
            /* The last step holds all longer, of which only where it begins is known. */
            *past = step == SPREAD_STEPS - 1;
            return (*past ? step : step + 1) * SPREAD_STEP_US;
        }
    }
    return 0;
}

void squares_watch_interval(SquaresWatch *watch, uint64_t interval_ns)
{
    if (watch->making) {
        file(&watch->made, interval_ns);
    }
    if (watch->letting) {
        file(&watch->let, interval_ns);
    }
    if (!watch->making && !watch->letting) {
        file(&watch->other, interval_ns);
    }
    watch->both += watch->making && watch->letting ? 1 : 0;
}

/* The square along one axis of a chunk, rounded down. */
static int32_t square_along(int32_t chunk)
{
    constexpr int32_t SIDE = (int32_t)MORK_SQUARE_CHUNKS;
    return chunk / SIDE - (chunk % SIDE < 0 ? 1 : 0);
}

bool squares_watch_frame(SquaresWatch *watch, const MorkSquareStats *stats, const MorkPosition *player)
{
    /* A making that ended in this frame's pump is of this frame. */
    watch->making = stats->making != 0 || watch->seen.making != 0;
    watch->let_go = stats->let_go - watch->seen.let_go;
    watch->letting = watch->let_go > 0;
    for (size_t slot = 0; slot < sizeof stats->wakes / sizeof stats->wakes[0]; slot++) {
        if (stats->wakes[slot] != watch->seen.wakes[slot]) {
            printf("square: slot %zu woke what waited for it in %.3f ms\n", slot, (double)stats->wake_ns[slot] / 1e6);
        }
        if (stats->drawn[slot] != watch->seen.drawn[slot]) {
            printf("square: slot %zu drew its first chunk %.1f ms after the view distance reached it, and was whole "
                   "%.1f ms after the view touched it\n",
                   slot, (double)stats->drawn_us[slot] / 1e3, (double)stats->whole_us[slot] / 1e3);
        }
    }
    watch->seen = *stats;
    if (player == nullptr) {
        return false;
    }
    int32_t square[2] = { square_along(player->chunk[0]), square_along(player->chunk[2]) };
    if (watch->placed && square[0] == watch->square[0] && square[1] == watch->square[1]) {
        return false;
    }
    watch->placed = true;
    watch->square[0] = square[0];
    watch->square[1] = square[1];
    return true;
}

static void print_spread(const char *name, const FrameSpread *spread)
{
    bool p50_past = false;
    bool p99_past = false;
    uint64_t p50 = spread_at(spread, 500, &p50_past);
    uint64_t p99 = spread_at(spread, 990, &p99_past);
    printf("square frames: %s: %" PRIu32 " frames, p50 %s%" PRIu64 " us, p99 %s%" PRIu64 " us, worst %" PRIu64 " us\n",
           name, spread->frames, p50_past ? "at least " : "", p50, p99_past ? "at least " : "", p99,
           spread->worst_ns / 1000);
}

void squares_watch_end(const SquaresWatch *watch)
{
    print_spread("while a square was being made", &watch->made);
    print_spread("while a left square's chunks were let go", &watch->let);
    print_spread("all others", &watch->other);
    printf("square frames: %" PRIu32 " are in both of the first two\n", watch->both);
}
