#ifndef _WIN32
/* pthread_getcpuclockid and SCHED_IDLE are Linux's, beyond POSIX. */
#define _GNU_SOURCE
#endif

#include "threads.h"

#include <errno.h>

#include "platform.h"

#ifdef _WIN32
#include <windows.h>

static_assert(sizeof(SRWLOCK) == sizeof(void *), "an SRWLOCK is kept as a pointer");

/* The most a semaphore counts to: far more posts than a waiter ever lags behind. */
constexpr LONG SIGNAL_MAX = 1 << 20;

static DWORD WINAPI thread_main(LPVOID parameter)
{
    const ThreadEntry *entry = parameter;
    entry->run(entry->argument);
    return 0;
}

bool thread_start(Thread *thread, void (*run)(void *argument), void *argument)
{
    thread->entry = (ThreadEntry){ .run = run, .argument = argument };
    thread->handle = CreateThread(nullptr, 0, thread_main, &thread->entry, 0, nullptr);
    return thread->handle != nullptr;
}

void thread_join(Thread *thread)
{
    WaitForSingleObject(thread->handle, INFINITE);
    CloseHandle(thread->handle);
}

void thread_abandon(Thread *thread)
{
    SetThreadPriority(thread->handle, THREAD_PRIORITY_IDLE);
    CloseHandle(thread->handle);
}

bool thread_cpu_of(const Thread *thread, uint64_t *out)
{
    /* FILETIME counts in units of 100 ns. */
    constexpr uint64_t FILETIME_HZ = 10000000u;
    FILETIME created;
    FILETIME exited;
    FILETIME kernel;
    FILETIME user;
    if (!GetThreadTimes(thread->handle, &created, &exited, &kernel, &user)) {
        return false;
    }
    uint64_t units = ((uint64_t)kernel.dwHighDateTime << 32 | kernel.dwLowDateTime)
                   + ((uint64_t)user.dwHighDateTime << 32 | user.dwLowDateTime);
    *out = ticks_to_ns(units, FILETIME_HZ);
    return true;
}

static SRWLOCK *srw(Lock *lock)
{
    return (SRWLOCK *)&lock->srw;
}

bool lock_init(Lock *lock)
{
    InitializeSRWLock(srw(lock));
    return true;
}

void lock_destroy(Lock *lock)
{
    (void)lock;
}

void lock_acquire(Lock *lock)
{
    AcquireSRWLockExclusive(srw(lock));
}

bool lock_try(Lock *lock)
{
    return TryAcquireSRWLockExclusive(srw(lock)) != 0;
}

void lock_release(Lock *lock)
{
    ReleaseSRWLockExclusive(srw(lock));
}

bool signal_init(Signal *signal)
{
    signal->handle = CreateSemaphoreW(nullptr, 0, SIGNAL_MAX, nullptr);
    return signal->handle != nullptr;
}

void signal_destroy(Signal *signal)
{
    CloseHandle(signal->handle);
}

void signal_post(Signal *signal)
{
    ReleaseSemaphore(signal->handle, 1, nullptr);
}

void signal_wait(Signal *signal)
{
    WaitForSingleObject(signal->handle, INFINITE);
}

bool signal_try(Signal *signal)
{
    return WaitForSingleObject(signal->handle, 0) == WAIT_OBJECT_0;
}

bool signal_wait_ms(Signal *signal, uint32_t milliseconds)
{
    return WaitForSingleObject(signal->handle, milliseconds) == WAIT_OBJECT_0;
}

#else
#include <sched.h>
#include <time.h>

static void *thread_main(void *parameter)
{
    const ThreadEntry *entry = parameter;
    entry->run(entry->argument);
    return nullptr;
}

bool thread_start(Thread *thread, void (*run)(void *argument), void *argument)
{
    thread->entry = (ThreadEntry){ .run = run, .argument = argument };
    if (pthread_create(&thread->thread, nullptr, thread_main, &thread->entry) != 0) {
        return false;
    }
    /* A thread's clock is known for as long as the thread is: read here, it is never asked of one
       that has ended and been joined. */
    if (pthread_getcpuclockid(thread->thread, &thread->cpu_clock) != 0) {
        thread->cpu_clock = (clockid_t)-1;
    }
    return true;
}

void thread_join(Thread *thread)
{
    pthread_join(thread->thread, nullptr);
}

void thread_abandon(Thread *thread)
{
    /* Lowering a thread's priority needs no privilege. */
    pthread_setschedparam(thread->thread, SCHED_IDLE, &(struct sched_param){});
    pthread_detach(thread->thread);
}

bool thread_cpu_of(const Thread *thread, uint64_t *out)
{
    struct timespec used;
    if (thread->cpu_clock == (clockid_t)-1 || clock_gettime(thread->cpu_clock, &used) != 0) {
        return false;
    }
    *out = (uint64_t)used.tv_sec * NANOS_PER_SECOND + (uint64_t)used.tv_nsec;
    return true;
}

bool lock_init(Lock *lock)
{
    return pthread_mutex_init(&lock->mutex, nullptr) == 0;
}

void lock_destroy(Lock *lock)
{
    pthread_mutex_destroy(&lock->mutex);
}

void lock_acquire(Lock *lock)
{
    pthread_mutex_lock(&lock->mutex);
}

bool lock_try(Lock *lock)
{
    return pthread_mutex_trylock(&lock->mutex) == 0;
}

void lock_release(Lock *lock)
{
    pthread_mutex_unlock(&lock->mutex);
}

bool signal_init(Signal *signal)
{
    return sem_init(&signal->semaphore, 0, 0) == 0;
}

void signal_destroy(Signal *signal)
{
    sem_destroy(&signal->semaphore);
}

void signal_post(Signal *signal)
{
    sem_post(&signal->semaphore);
}

void signal_wait(Signal *signal)
{
    while (sem_wait(&signal->semaphore) != 0 && errno == EINTR) {
    }
}

bool signal_try(Signal *signal)
{
    return sem_trywait(&signal->semaphore) == 0;
}

bool signal_wait_ms(Signal *signal, uint32_t milliseconds)
{
    struct timespec deadline;
    clock_gettime(CLOCK_REALTIME, &deadline);
    uint64_t nanos = (uint64_t)deadline.tv_nsec + (uint64_t)milliseconds * NANOS_PER_MILLI;
    deadline.tv_sec += (time_t)(nanos / NANOS_PER_SECOND);
    deadline.tv_nsec = (long)(nanos % NANOS_PER_SECOND);
    int waited;
    while ((waited = sem_timedwait(&signal->semaphore, &deadline)) != 0 && errno == EINTR) {
    }
    return waited == 0;
}
#endif
