#ifndef SPSC_RING_H
#define SPSC_RING_H

#include <stdatomic.h>
#include <stdbool.h>
#include <stddef.h>

// Items between two threads, in order: a single-producer, single-consumer ring over storage the
// owner provides. It is lock-free so that the render thread never waits on a script thread that
// may be stuck; an item that finds the ring full is refused rather than waited for.
typedef struct SpscRing {
    atomic_uint head;      // next to pop; the consumer's
    atomic_uint tail;      // next to push; the producer's
    unsigned capacity;     // a power of two
    size_t item_size;
    unsigned char *items;  // capacity * item_size bytes
} SpscRing;

void spsc_ring_init(SpscRing *ring, void *items, unsigned capacity, size_t item_size);
bool spsc_ring_push(SpscRing *ring, const void *item);
bool spsc_ring_pop(SpscRing *ring, void *item);

#endif
