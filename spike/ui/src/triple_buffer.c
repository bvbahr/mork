#include "triple_buffer.h"

enum { INDEX_MASK = 3u, FRESH = 4u };

void triple_buffer_init(TripleBuffer *buffer, void *slot0, void *slot1, void *slot2) {
    buffer->slots[0] = slot0;
    buffer->slots[1] = slot1;
    buffer->slots[2] = slot2;
    buffer->front = 0;
    atomic_init(&buffer->middle, 1);
    buffer->back = 2;
}

void *triple_buffer_back(TripleBuffer *buffer) {
    return buffer->slots[buffer->back];
}

void triple_buffer_publish(TripleBuffer *buffer) {
    // Release: the slot's contents become visible with it; acquire: the slot handed back was
    // finished with by the reader.
    unsigned old = atomic_exchange_explicit(&buffer->middle, buffer->back | FRESH, memory_order_acq_rel);
    buffer->back = old & INDEX_MASK;
}

void *triple_buffer_take(TripleBuffer *buffer, bool *fresh) {
    *fresh = atomic_load_explicit(&buffer->middle, memory_order_relaxed) & FRESH;
    if (*fresh) {
        unsigned old = atomic_exchange_explicit(&buffer->middle, buffer->front, memory_order_acq_rel);
        buffer->front = old & INDEX_MASK;
    }
    return buffer->slots[buffer->front];
}
