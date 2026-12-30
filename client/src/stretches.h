#ifndef MORK_CLIENT_STRETCHES_H
#define MORK_CLIENT_STRETCHES_H

#include <stdint.h>

#include "walk.h"

/* A shuttling walk's frames by where the player was: one line for each stretch of each leg (walk_shuttle),
   so that two runs of one walk, of two builds too, are held side by side by place. */

/* Metres along the walk's way that one line covers: two chunks, a few seconds on foot. */
constexpr float STRETCH_M = 16.0f;

typedef struct Stretches {
    /* A frame whose interval is above this is counted over; 0 for no lines at all. */
    uint64_t over_ns;
    /* Whether a stretch is under way, and which: its leg and its place in the way, from 0. */
    bool open;
    uint32_t leg;
    int32_t at;
    /* When the first stretch was entered, and this one. */
    uint64_t began_ns;
    uint64_t entered_ns;
    /* The player's z, in metres, as this one was entered. */
    float z_m;
    uint32_t frames;
    uint32_t over;
    uint64_t worst_ns;
    /* Frames a square was being made in, and chunks of a left square let go (stretches_mark). */
    bool marked;
    uint32_t made;
    uint64_t let_go;
} Stretches;

/* Counts a frame of `interval_ns` that ends at `now_ns` in the stretch `walk`'s shuttle stands in, and prints
   the line of the stretch it has left. Nothing while the walk shuttles not. */
void stretches_frame(Stretches *stretches, const Walk *walk, uint64_t interval_ns, uint64_t now_ns);

/* Adds what the client's squares did in the frame just counted to its stretch; a walk whose lines were never
   marked says nothing of them. */
void stretches_mark(Stretches *stretches, bool making, uint64_t let_go);

/* Prints the line of the stretch under way, if any. */
void stretches_end(Stretches *stretches);

#endif
