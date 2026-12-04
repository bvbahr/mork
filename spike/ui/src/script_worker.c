// pthread_getcpuclockid, sem_timedwait; SCHED_IDLE is Linux's.
#define _GNU_SOURCE

#include "script_worker.h"

#include <errno.h>
#include <pthread.h>
#include <sched.h>
#include <semaphore.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "clocks.h"
#include "frame_stats.h"
#include "script_host.h"
#include "spsc_ring.h"
#include "triple_buffer.h"

// Who frees the worker: both sides hold it while it runs; whichever lets go second frees it.
enum { HELD_BY_BOTH, THREAD_ENDED, ABANDONED };

// Ring sizes, powers of two: far more than a player does between two script frames.
enum { EVENT_CAPACITY = 64, INTENT_CAPACITY = 64 };

typedef struct WorkerStats {
    FrameStats load, view_model, call, build, gc, frame, input;
    size_t heap_now, heap_peak;
} WorkerStats;

struct ScriptWorker {
    ScriptWorkerConfig config;
    pthread_t thread;
    void *block;
    sem_t wake;
    sem_t ended;                 // posted when the thread ends while still held by both
    atomic_bool quit;
    atomic_int holders;

    // Render thread to script thread.
    TripleBuffer view_models;
    ViewModel view_model_slots[3];
    SpscRing events;
    UiEvent event_items[EVENT_CAPACITY];
    // Script thread to render thread.
    SpscRing intents;
    Intent intent_items[INTENT_CAPACITY];
    TripleBuffer lists;
    DrawList list_slots[3];
    TripleBuffer statuses;
    ScriptStatus status_slots[3];

    // What the supervisor samples. The thread takes the lock only to change phase, and the
    // supervisor only tries it, so neither waits on the other's work.
    pthread_mutex_t lock;
    clockid_t cpu_clock;
    ScriptInterrupt *interrupt;
    WorkerPhase phase;
    uint64_t phase_seq;
    int64_t phase_start_cpu_ns;
    int64_t window_cpu_ns;
    bool interrupted;
    struct timespec version;

    // The script thread's own.
    int64_t window[SCRIPT_WORKER_MAX_WINDOW];
    int window_next;
    uint64_t list_seq;
    char published_error[sizeof ((ScriptStatus *)0)->error];
    WorkerStats stats;
};

static bool abandoned(ScriptWorker *w) {
    return atomic_load(&w->holders) == ABANDONED;
}

static void copy_text(char *out, size_t size, const char *text) {
    size_t length = strnlen(text, size - 1);
    memcpy(out, text, length);
    out[length] = '\0';
}

// --- phases -----------------------------------------------------------------------------------

static void begin_phase(ScriptWorker *w, WorkerPhase phase, const struct timespec *version) {
    pthread_mutex_lock(&w->lock);
    w->phase = phase;
    w->phase_seq++;
    w->interrupted = false;
    script_host_phase_begins();
    if (version) w->version = *version;
    w->phase_start_cpu_ns = clock_thread_cpu_ns();
    pthread_mutex_unlock(&w->lock);
}

// Ends the phase and says whether it was interrupted; no interrupt can arrive after this.
static bool end_phase(ScriptWorker *w, double *cpu_ms) {
    pthread_mutex_lock(&w->lock);
    w->phase = WORKER_IDLE;
    bool interrupted = w->interrupted;
    *cpu_ms = clock_ns_to_ms(clock_thread_cpu_ns() - w->phase_start_cpu_ns);
    pthread_mutex_unlock(&w->lock);
    return interrupted;
}

// Adds a frame's CPU time to the window the supervisor judges the next frame by.
static void record_window(ScriptWorker *w, double cpu_ms) {
    int held = w->config.window_frames - 1;
    w->window[w->window_next] = (int64_t)(cpu_ms * 1e6);
    w->window_next = (w->window_next + 1) % held;
    int64_t sum = 0;
    for (int i = 0; i < held; i++) sum += w->window[i];
    pthread_mutex_lock(&w->lock);
    w->window_cpu_ns = sum;
    pthread_mutex_unlock(&w->lock);
}

// --- the script frame -------------------------------------------------------------------------

static void load(ScriptWorker *w, struct timespec version) {
    script_host_fresh_vm();
    begin_phase(w, WORKER_LOADING, &version);
    script_host_load(version);
    double cpu_ms;
    if (end_phase(w, &cpu_ms)) script_host_overran("loading", cpu_ms);
    script_host_settle();
    frame_stats_record(&w->stats.load, cpu_ms);
    // What waits on the client, such as a check that changes the script, waits for this.
    if (script_host_runnable()) fprintf(stderr, "%s: loaded %s\n", w->config.name, w->config.script_path);
}

// Emits what the script makes of the events queued so far. A drop runs script code, so call it
// inside a phase the supervisor watches.
static void handle_events(ScriptWorker *w) {
    UiEvent event;
    Emitted emitted;
    while (spsc_ring_pop(&w->events, &event)) {
        // An abandoned thread must not speak for the client any more.
        if (!script_host_input(&event, &emitted) || abandoned(w)) continue;
        printf("%s\n", emitted.text);
        fflush(stdout);
        if (emitted.understood && !spsc_ring_push(&w->intents, &emitted.intent)) {
            fprintf(stderr, "%s: the intent queue is full; dropped an intent\n", w->config.name);
        }
        frame_stats_record(&w->stats.input, clock_ns_to_ms(clock_wall_ns() - event.at_ns));
    }
}

static void handle_last_events(ScriptWorker *w) {
    begin_phase(w, WORKER_FRAME, NULL);
    handle_events(w);
    double cpu_ms;
    if (end_phase(w, &cpu_ms)) script_host_overran(":on-drop", cpu_ms);
}

static void publish_status_if_changed(ScriptWorker *w) {
    const char *error = script_host_error();
    if (strncmp(error, w->published_error, sizeof w->published_error - 1) == 0) return;
    copy_text(w->published_error, sizeof w->published_error, error);
    ScriptStatus *status = triple_buffer_back(&w->statuses);
    copy_text(status->error, sizeof status->error, error);
    triple_buffer_publish(&w->statuses);
}

static void run_frame(ScriptWorker *w) {
    struct timespec version;
    if (script_host_script_changed(&version)) load(w, version);

    bool fresh;
    const ViewModel *vm = triple_buffer_take(&w->view_models, &fresh);
    DrawList *list = triple_buffer_back(&w->lists);
    begin_phase(w, WORKER_FRAME, NULL);
    handle_events(w);
    ScriptHostTimes times;
    bool built = script_host_frame(vm, list, &times);
    int64_t called = clock_thread_cpu_ns();
    script_host_end_frame();
    int64_t collected = clock_thread_cpu_ns();
    double cpu_ms;
    if (end_phase(w, &cpu_ms)) {
        script_host_overran("`ui`", cpu_ms);
        built = false;
    }
    script_host_settle();

    record_window(w, cpu_ms);
    frame_stats_record(&w->stats.frame, cpu_ms);
    if (built) {
        frame_stats_record(&w->stats.view_model, clock_ns_to_ms(times.view_model_ns));
        frame_stats_record(&w->stats.call, clock_ns_to_ms(times.call_ns));
        frame_stats_record(&w->stats.build, clock_ns_to_ms(times.build_ns));
        frame_stats_record(&w->stats.gc, clock_ns_to_ms(collected - called));
        list->seq = ++w->list_seq;
        list->published_ns = clock_wall_ns();
        triple_buffer_publish(&w->lists);
    }
    w->stats.heap_now = script_host_heap_live();
    if (w->stats.heap_now > w->stats.heap_peak) w->stats.heap_peak = w->stats.heap_now;
    publish_status_if_changed(w);
}

// --- the thread -------------------------------------------------------------------------------

static void destroy(ScriptWorker *w) {
    sem_destroy(&w->wake);
    sem_destroy(&w->ended);
    pthread_mutex_destroy(&w->lock);
    free(w->block);
    free(w);
}

static void print_stats(const char *name, const WorkerStats *stats) {
    printf("%s script thread, CPU time:\n", name);
    frame_stats_print_header(stdout);
    frame_stats_print(&stats->load, stdout);
    frame_stats_print(&stats->view_model, stdout);
    frame_stats_print(&stats->call, stdout);
    frame_stats_print(&stats->build, stdout);
    frame_stats_print(&stats->gc, stdout);
    frame_stats_print(&stats->frame, stdout);
    printf("%s script thread, wall time:\n", name);
    frame_stats_print(&stats->input, stdout);
    printf("  heap after gc: now %zu KiB, peak %zu KiB\n", stats->heap_now >> 10, stats->heap_peak >> 10);
}

static void wait_for_wake(ScriptWorker *w) {
    while (sem_wait(&w->wake) != 0 && errno == EINTR) {
    }
    // Posts that piled up while a frame ran ask for one frame, not one each.
    while (sem_trywait(&w->wake) == 0) {
    }
}

static void *run(void *arg) {
    ScriptWorker *w = arg;
    script_host_init(&(ScriptHostConfig){
        .script_path = w->config.script_path,
        .block = w->block,
        .block_size = w->config.block_size,
        .soft_limit = w->config.soft_limit,
        .max_source_bytes = w->config.max_source_bytes,
    });
    pthread_mutex_lock(&w->lock);
    pthread_getcpuclockid(pthread_self(), &w->cpu_clock);
    w->interrupt = script_host_interrupt_handle();
    pthread_mutex_unlock(&w->lock);
    if (w->config.parked) script_host_park(w->config.parked_version, w->config.parked_why);
    publish_status_if_changed(w);

    while (!atomic_load(&w->quit) && !abandoned(w)) {
        wait_for_wake(w);
        if (atomic_load(&w->quit) || abandoned(w)) break;
        run_frame(w);
    }
    if (!abandoned(w)) {
        handle_last_events(w);
        if (w->config.stats) print_stats(w->config.name, &w->stats);
    }
    script_host_shutdown();
    if (atomic_exchange(&w->holders, THREAD_ENDED) == ABANDONED) {
        destroy(w);
    } else {
        sem_post(&w->ended);
    }
    return NULL;
}

ScriptWorker *script_worker_start(const ScriptWorkerConfig *config) {
    if (config->window_frames < 2 || config->window_frames > SCRIPT_WORKER_MAX_WINDOW) return NULL;
    ScriptWorker *w = calloc(1, sizeof *w);
    if (!w) return NULL;
    w->config = *config;
    w->block = malloc(config->block_size);
    if (!w->block) {
        free(w);
        return NULL;
    }
    triple_buffer_init(&w->view_models, &w->view_model_slots[0], &w->view_model_slots[1], &w->view_model_slots[2]);
    triple_buffer_init(&w->lists, &w->list_slots[0], &w->list_slots[1], &w->list_slots[2]);
    triple_buffer_init(&w->statuses, &w->status_slots[0], &w->status_slots[1], &w->status_slots[2]);
    spsc_ring_init(&w->events, w->event_items, EVENT_CAPACITY, sizeof w->event_items[0]);
    spsc_ring_init(&w->intents, w->intent_items, INTENT_CAPACITY, sizeof w->intent_items[0]);
    atomic_init(&w->quit, false);
    atomic_init(&w->holders, HELD_BY_BOTH);
    sem_init(&w->wake, 0, 0);
    sem_init(&w->ended, 0, 0);
    pthread_mutex_init(&w->lock, NULL);
    frame_stats_init(&w->stats.load, "load", 0);
    frame_stats_init(&w->stats.view_model, "view model", 0);
    frame_stats_init(&w->stats.call, "ui call", 0);
    frame_stats_init(&w->stats.build, "tree build", 0);
    frame_stats_init(&w->stats.gc, "gc", 0);
    frame_stats_init(&w->stats.frame, "frame", config->frame_budget_ms);
    frame_stats_init(&w->stats.input, "event to intent", 0);
    if (pthread_create(&w->thread, NULL, run, w) != 0) {
        destroy(w);
        return NULL;
    }
    return w;
}

// --- the render thread's side -----------------------------------------------------------------

void script_worker_post(ScriptWorker *w, const ViewModel *vm) {
    *(ViewModel *)triple_buffer_back(&w->view_models) = *vm;
    triple_buffer_publish(&w->view_models);
    sem_post(&w->wake);
}

bool script_worker_event(ScriptWorker *w, const UiEvent *event) {
    return spsc_ring_push(&w->events, event);
}

bool script_worker_intent(ScriptWorker *w, Intent *intent) {
    return spsc_ring_pop(&w->intents, intent);
}

const DrawList *script_worker_list(ScriptWorker *w, bool *fresh) {
    return triple_buffer_take(&w->lists, fresh);
}

const ScriptStatus *script_worker_status(ScriptWorker *w) {
    bool fresh;
    return triple_buffer_take(&w->statuses, &fresh);
}

bool script_worker_sample(ScriptWorker *w, WorkerSample *sample) {
    if (pthread_mutex_trylock(&w->lock) != 0) return false;
    *sample = (WorkerSample){
        .phase = w->phase,
        .phase_seq = w->phase_seq,
        .window_cpu_ms = clock_ns_to_ms(w->window_cpu_ns),
        .interrupted = w->interrupted,
        .version = w->version,
    };
    if (w->phase != WORKER_IDLE) sample->phase_cpu_ms = clock_ns_to_ms(clock_read_ns(w->cpu_clock) - w->phase_start_cpu_ns);
    pthread_mutex_unlock(&w->lock);
    return true;
}

void script_worker_interrupt(ScriptWorker *w, uint64_t phase_seq) {
    if (pthread_mutex_trylock(&w->lock) != 0) return;
    if (w->phase != WORKER_IDLE && w->phase_seq == phase_seq && !w->interrupted) {
        script_host_interrupt(w->interrupt);
        w->interrupted = true;
    }
    pthread_mutex_unlock(&w->lock);
}

bool script_worker_stop(ScriptWorker *w, int wait_ms) {
    atomic_store(&w->quit, true);
    sem_post(&w->wake);
    struct timespec deadline;
    clock_gettime(CLOCK_REALTIME, &deadline);
    long long ns = deadline.tv_nsec + (long long)wait_ms * 1000000;
    deadline.tv_sec += (time_t)(ns / 1000000000);
    deadline.tv_nsec = (long)(ns % 1000000000);
    int waited;
    while ((waited = sem_timedwait(&w->ended, &deadline)) != 0 && errno == EINTR) {
    }
    if (waited != 0) {
        script_worker_abandon(w);
        return false;
    }
    pthread_join(w->thread, NULL);
    destroy(w);
    return true;
}

void script_worker_abandon(ScriptWorker *w) {
    // From now on it runs only on CPU nothing else wants. Lowering a thread's priority needs no
    // privilege.
    pthread_setschedparam(w->thread, SCHED_IDLE, &(struct sched_param){0});
    if (atomic_exchange(&w->holders, ABANDONED) == THREAD_ENDED) {
        pthread_join(w->thread, NULL);
        destroy(w);
        return;
    }
    pthread_detach(w->thread);
}
