#ifndef MORK_CLIENT_TRIPLE_BUFFER_H
#define MORK_CLIENT_TRIPLE_BUFFER_H

#include <stdatomic.h>

/* Hands the latest of a stream of values from one writer thread to one reader thread, through three
   slots the caller owns: the writer fills its back slot and publishes it; the reader takes the
   newest published slot and keeps it until it takes again. Values the reader never took are
   overwritten, which suits "draw the latest UI" and "run on the latest view".

   A publish and a take are one atomic exchange each, so neither side ever waits on the other: the
   main thread must not, as the script's thread may be stuck at any point. */
typedef struct TripleBuffer {
    void *slots[3];
    /* The slot between the two sides, with FRESH set when newly published. */
    atomic_uint middle;
    unsigned back;
    unsigned front;
} TripleBuffer;

void triple_buffer_init(TripleBuffer *buffer, void *slot0, void *slot1, void *slot2);

/* The writer's slot, to fill before publishing. */
void *triple_buffer_back(TripleBuffer *buffer);
void triple_buffer_publish(TripleBuffer *buffer);

/* The newest published slot, the reader's until it takes again; `fresh` says whether it was
   published since the last take. Before any publish, the reader's first slot. */
void *triple_buffer_take(TripleBuffer *buffer, bool *fresh);

#endif
