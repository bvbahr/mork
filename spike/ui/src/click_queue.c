#include "click_queue.h"

void click_queue_init(ClickQueue *queue) {
    atomic_init(&queue->head, 0);
    atomic_init(&queue->tail, 0);
}

bool click_queue_push(ClickQueue *queue, Click click) {
    unsigned tail = atomic_load_explicit(&queue->tail, memory_order_relaxed);
    unsigned head = atomic_load_explicit(&queue->head, memory_order_acquire);
    if (tail - head == CLICK_QUEUE_CAPACITY) return false;
    queue->items[tail % CLICK_QUEUE_CAPACITY] = click;
    atomic_store_explicit(&queue->tail, tail + 1, memory_order_release);
    return true;
}

bool click_queue_pop(ClickQueue *queue, Click *click) {
    unsigned head = atomic_load_explicit(&queue->head, memory_order_relaxed);
    unsigned tail = atomic_load_explicit(&queue->tail, memory_order_acquire);
    if (head == tail) return false;
    *click = queue->items[head % CLICK_QUEUE_CAPACITY];
    atomic_store_explicit(&queue->head, head + 1, memory_order_release);
    return true;
}
