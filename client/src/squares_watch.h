#ifndef MORK_CLIENT_SQUARES_WATCH_H
#define MORK_CLIENT_SQUARES_WATCH_H

#include <stddef.h>
#include <stdint.h>

#include "mork_core.h"

/* What a shuttling walk's frames show of the client's own map squares (MorkSquareStats): the frames a square
   was being made in, and those a square left behind had its chunks let go in, each apart from all the others,
   and a line for each pass that woke what waited, for each square's first chunk drawn, and for each border of
   squares crossed. */

/* Frame intervals are spread in steps of this many microseconds, up to a last step that holds all longer. */
constexpr uint64_t SPREAD_STEP_US = 100;
constexpr size_t SPREAD_STEPS = 1000;

typedef struct FrameSpread {
    uint32_t steps[SPREAD_STEPS];
    uint32_t frames;
    uint64_t worst_ns;
} FrameSpread;

typedef struct SquaresWatch {
    /* The core's figures as the last frame left them. */
    MorkSquareStats seen;
    /* What the frame under way is: a square was being made in it, chunks of a left square were let go. */
    bool making;
    bool letting;
    uint64_t let_go;
    /* The square the player stands in, once it is placed. */
    bool placed;
    int32_t square[2];
    FrameSpread made;
    FrameSpread let;
    FrameSpread other;
    /* Frames that are both of the first two. */
    uint32_t both;
} SquaresWatch;

/* Files the interval of the frame that just ended under what that frame was. */
void squares_watch_interval(SquaresWatch *watch, uint64_t interval_ns);

/* Takes the core's figures after a frame's pump, and prints a line for each wake and first chunk drawn since
   the last. True when the player at `player` stands in another square than it did, or in its first. */
bool squares_watch_frame(SquaresWatch *watch, const MorkSquareStats *stats, const MorkPosition *player);

/* The share `per_mille` of the frames were no longer than what this returns, in microseconds, to a step; 0
   of no frames. Past the last step, `past` is set and what the last step begins at returned, which the share
   is at least. */
uint64_t spread_at(const FrameSpread *spread, uint32_t per_mille, bool *past);

/* The three spreads' lines. */
void squares_watch_end(const SquaresWatch *watch);

#endif
