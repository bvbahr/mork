#include "spsc_ring.h"

#include <string.h>

void spsc_ring_init(SpscRing *ring, void *items, unsigned capacity, size_t item_size) {
    atomic_init(&ring->head, 0);
    atomic_init(&ring->tail, 0);
    ring->capacity = capacity;
    ring->item_size = item_size;
    ring->items = items;
}

bool spsc_ring_push(SpscRing *ring, const void *item) {
    unsigned tail = atomic_load_explicit(&ring->tail, memory_order_relaxed);
    unsigned head = atomic_load_explicit(&ring->head, memory_order_acquire);
    if (tail - head == ring->capacity) return false;
    memcpy(ring->items + (size_t)(tail & (ring->capacity - 1)) * ring->item_size, item, ring->item_size);
    atomic_store_explicit(&ring->tail, tail + 1, memory_order_release);
    return true;
}

bool spsc_ring_pop(SpscRing *ring, void *item) {
    unsigned head = atomic_load_explicit(&ring->head, memory_order_relaxed);
    unsigned tail = atomic_load_explicit(&ring->tail, memory_order_acquire);
    if (head == tail) return false;
    memcpy(item, ring->items + (size_t)(head & (ring->capacity - 1)) * ring->item_size, ring->item_size);
    atomic_store_explicit(&ring->head, head + 1, memory_order_release);
    return true;
}
