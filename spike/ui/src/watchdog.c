#include "watchdog.h"

#include <stdio.h>
#include <stdlib.h>
#include <threads.h>
#include <time.h>

static struct {
    thrd_t thread;
    mtx_t lock;
    cnd_t changed;
    struct timespec deadline;  // TIME_UTC, as cnd_timedwait wants
    bool armed, fired, quit;
    void (*fire)(void *context);
    void *context;
} dog;

static int watch(void *unused) {
    (void)unused;
    mtx_lock(&dog.lock);
    while (!dog.quit) {
        if (!dog.armed || dog.fired) {
            cnd_wait(&dog.changed, &dog.lock);
        } else if (cnd_timedwait(&dog.changed, &dog.lock, &dog.deadline) == thrd_timedout && dog.armed) {
            dog.fire(dog.context);
            dog.fired = true;
        }
    }
    mtx_unlock(&dog.lock);
    return 0;
}

void watchdog_start(void (*fire)(void *context), void *context) {
    dog.fire = fire;
    dog.context = context;
    if (mtx_init(&dog.lock, mtx_plain) != thrd_success || cnd_init(&dog.changed) != thrd_success ||
        thrd_create(&dog.thread, watch, NULL) != thrd_success) {
        fprintf(stderr, "watchdog: cannot start its thread\n");
        abort();
    }
}

void watchdog_stop(void) {
    mtx_lock(&dog.lock);
    dog.quit = true;
    cnd_signal(&dog.changed);
    mtx_unlock(&dog.lock);
    thrd_join(dog.thread, NULL);
    cnd_destroy(&dog.changed);
    mtx_destroy(&dog.lock);
}

void watchdog_arm(double budget_ms) {
    mtx_lock(&dog.lock);
    timespec_get(&dog.deadline, TIME_UTC);
    long long ns = dog.deadline.tv_nsec + (long long)(budget_ms * 1e6);
    dog.deadline.tv_sec += (time_t)(ns / 1000000000LL);
    dog.deadline.tv_nsec = (long)(ns % 1000000000LL);
    dog.armed = true;
    dog.fired = false;
    cnd_signal(&dog.changed);
    mtx_unlock(&dog.lock);
}

bool watchdog_disarm(void) {
    mtx_lock(&dog.lock);
    bool fired = dog.fired;
    dog.armed = false;
    dog.fired = false;
    mtx_unlock(&dog.lock);
    return fired;
}
