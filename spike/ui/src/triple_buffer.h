#ifndef TRIPLE_BUFFER_H
#define TRIPLE_BUFFER_H

#include <stdatomic.h>
#include <stdbool.h>

// Hands the latest of a stream of values from one writer thread to one reader thread, through
// three slots the caller owns: the writer fills its back slot and publishes it; the reader takes
// the newest published slot and keeps it until it takes again. Values the reader never took are
// overwritten, which suits "draw the latest UI" and "use the latest view model".
//
// Lock-free and wait-free on both sides: a publish and a take are one atomic exchange each. The
// render thread must never wait on the script thread, which may be stuck or descheduled at any
// point, so a mutex here would let a script stall the client.
typedef struct TripleBuffer {
    void *slots[3];
    atomic_uint middle;  // the slot between the two sides, with FRESH set when newly published
    unsigned back;       // the writer's
    unsigned front;      // the reader's
} TripleBuffer;

void triple_buffer_init(TripleBuffer *buffer, void *slot0, void *slot1, void *slot2);

// The writer's slot, to fill before publishing.
void *triple_buffer_back(TripleBuffer *buffer);
void triple_buffer_publish(TripleBuffer *buffer);

// The newest published slot, which the reader owns until it takes again; `fresh` says whether it
// was published since the last take. Before any publish, the reader's initial slot.
void *triple_buffer_take(TripleBuffer *buffer, bool *fresh);

#endif
