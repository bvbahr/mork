#ifndef MORK_CLIENT_THREADS_H
#define MORK_CLIENT_THREADS_H

#include <stdint.h>

/* The few threading primitives the client needs, the same on every platform it builds for. They
   live in memory the caller owns, so a thread and what it waits on can sit in a block of its own.
   C11's threads lack what the UI host must have: another thread's CPU time, a try-lock that never
   waits, and a priority to leave a hung thread at. */

/* What a thread runs, kept with it, as each platform's entry point has its own signature. */
typedef struct ThreadEntry {
    void (*run)(void *argument);
    void *argument;
} ThreadEntry;

#ifdef _WIN32
typedef struct Thread {
    ThreadEntry entry;
    void *handle;
} Thread;
typedef struct Lock {
    void *srw;
} Lock;
typedef struct Signal {
    void *handle;
} Signal;
#else
#include <pthread.h>
#include <semaphore.h>
typedef struct Thread {
    ThreadEntry entry;
    pthread_t thread;
    clockid_t cpu_clock;
} Thread;
typedef struct Lock {
    pthread_mutex_t mutex;
} Lock;
typedef struct Signal {
    sem_t semaphore;
} Signal;
#endif

/* Starts `run(argument)` on a new thread; `thread` must outlive it. False when the system will not. */
bool thread_start(Thread *thread, void (*run)(void *argument), void *argument);
void thread_join(Thread *thread);
/* Leaves the thread to run on, at the lowest priority, with no one to join it: for a thread that
   will not stop, whose CPU must then go to the rest of the client. */
void thread_abandon(Thread *thread);
/* Nanoseconds of CPU `thread` has used, stored in `out`; false when the system will not say. Read
   on the same clock as platform.h's thread_cpu_ns, which the thread itself reads. */
bool thread_cpu_of(const Thread *thread, uint64_t *out);

bool lock_init(Lock *lock);
void lock_destroy(Lock *lock);
void lock_acquire(Lock *lock);
/* Takes the lock only if no one holds it, without waiting. */
bool lock_try(Lock *lock);
void lock_release(Lock *lock);

/* A count of posts that a waiter takes one at a time: a wake-up that is never lost. */
bool signal_init(Signal *signal);
void signal_destroy(Signal *signal);
void signal_post(Signal *signal);
void signal_wait(Signal *signal);
/* Takes a post if there is one, without waiting. */
bool signal_try(Signal *signal);
/* Waits up to `milliseconds` for a post; false when none came. */
bool signal_wait_ms(Signal *signal, uint32_t milliseconds);

#endif
