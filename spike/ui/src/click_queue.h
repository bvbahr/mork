#ifndef CLICK_QUEUE_H
#define CLICK_QUEUE_H

#include <stdatomic.h>
#include <stdbool.h>
#include <stdint.h>

// Clicks from the render thread to the script thread, in order: a single-producer,
// single-consumer ring, lock-free for the same reason as the triple buffer. A click that finds
// the ring full is refused rather than waited for.

enum { CLICK_QUEUE_CAPACITY = 64 };  // a power of two

typedef struct Click {
    uint64_t id;      // the button's node id
    int64_t at_ns;    // when the render thread saw it, on clock_wall_ns
} Click;

typedef struct ClickQueue {
    atomic_uint head;  // next to pop; the consumer's
    atomic_uint tail;  // next to push; the producer's
    Click items[CLICK_QUEUE_CAPACITY];
} ClickQueue;

void click_queue_init(ClickQueue *queue);
bool click_queue_push(ClickQueue *queue, Click click);
bool click_queue_pop(ClickQueue *queue, Click *click);

#endif
