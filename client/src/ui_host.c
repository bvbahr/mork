#include "ui_host.h"

#include <inttypes.h>
#include <stdatomic.h>
#include <stdckdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "luacode.h"
#include "luau_env.h"
#include "platform.h"
#include "threads.h"
#include "triple_buffer.h"
#include "ui_script.h"

typedef enum : uint8_t { PHASE_IDLE, PHASE_LOADING, PHASE_FRAME } Phase;

/* What the script's thread says of the script, published when it changes. */
typedef struct Status {
    char error[sizeof((UiScript *)nullptr)->error];
    bool stopped;
} Status;

/* The CPU of each finished script frame, from the script's thread to the main thread: one writer,
   one reader, and a frame's sample dropped when the main thread has not read the ones before. */
typedef struct CpuRing {
    uint64_t samples[MORK_UI_MAX_WINDOW_FRAMES];
    atomic_uint written;
    atomic_uint read;
} CpuRing;

struct UiHost {
    /* The caller's, with the name and the bytecode pointing into the block. */
    UiHostConfig config;
    char script_name[MORK_UI_SCRIPT_NAME_BYTES];
    Thread thread;
    Signal wake;
    Signal ended;
    atomic_bool quit;
    atomic_bool abandoned;

    /* Main thread to script thread. */
    TripleBuffer views;
    UiViewModel view_slots[3];
    /* Script thread to main thread. */
    TripleBuffer lists;
    UiDrawList list_slots[3];
    TripleBuffer statuses;
    Status status_slots[3];
    CpuRing frame_cpu;
    atomic_size_t script_live;

    /* What the supervisor samples. The script's thread takes the lock only to change these, and the
       supervisor only tries it, so neither waits on the other's work. */
    Lock lock;
    Phase phase;
    uint64_t phase_seq;
    uint64_t phase_start_cpu_ns;
    uint64_t window_cpu_ns;
    bool interrupted;

    /* The script thread's own. */
    UiScript script;
    uint64_t window[MORK_UI_MAX_WINDOW_FRAMES];
    uint32_t window_next;
    uint64_t list_seq;
    Status published;

    /* The main thread's own. */
    bool posted;
    uint64_t posted_revision;
    const UiDrawList *shown;
    char notice[256];
};

/* Sizing and placement must agree on both offsets and the final padding. */
typedef struct {
    size_t bytecode;
    size_t heap;
    size_t bytes;
} HostLayout;

static bool host_layout(const UiHostConfig *config, HostLayout *layout)
{
    size_t end;
    return block_round(sizeof(UiHost), UI_HOST_ALIGNMENT, &layout->bytecode)
        && !ckd_add(&end, layout->bytecode, config->bytecode_bytes)
        && block_round(end, UI_HOST_ALIGNMENT, &layout->heap)
        && !ckd_add(&end, layout->heap, config->script_heap_bytes)
        && block_round(end, UI_HOST_ALIGNMENT, &layout->bytes);
}

size_t ui_host_footprint(const UiHostConfig *config)
{
    HostLayout layout;
    return host_layout(config, &layout) ? layout.bytes : 0;
}

char *ui_host_compile(const char *source, size_t source_bytes, size_t *bytecode_bytes)
{
    /* luau_compile takes its options as mutable, and reads them only. */
    return luau_compile(source, source_bytes, (lua_CompileOptions *)luau_env_compile_options(), bytecode_bytes);
}

void ui_host_free_bytecode(char *bytecode)
{
    free(bytecode);
}

/* --- phases, on the script's thread ---------------------------------------------------------- */

static uint64_t own_cpu_ns(void)
{
    uint64_t cpu = 0;
    return thread_cpu_ns(&cpu) ? cpu : 0;
}

static void begin_phase(UiHost *host, Phase phase)
{
    lock_acquire(&host->lock);
    host->phase = phase;
    host->phase_seq++;
    host->interrupted = false;
    ui_script_phase_begins(&host->script);
    host->phase_start_cpu_ns = own_cpu_ns();
    lock_release(&host->lock);
}

/* Ends the phase, and says whether it was interrupted; no interrupt can land after this. */
static bool end_phase(UiHost *host, uint64_t *cpu_ns)
{
    lock_acquire(&host->lock);
    host->phase = PHASE_IDLE;
    bool interrupted = host->interrupted;
    *cpu_ns = own_cpu_ns() - host->phase_start_cpu_ns;
    lock_release(&host->lock);
    return interrupted;
}

static double ns_to_ms(uint64_t ns)
{
    return (double)ns / (double)NANOS_PER_MILLI;
}

/* Adds a frame's CPU to the window the supervisor judges the next frame by: the frames before it,
   one fewer than the window, as the frame being judged is the last. */
static void record_window(UiHost *host, uint64_t cpu_ns)
{
    uint32_t held = host->config.window_frames - 1;
    host->window[host->window_next] = cpu_ns;
    host->window_next = (host->window_next + 1) % held;
    uint64_t sum = 0;
    for (uint32_t i = 0; i < held; i++) {
        sum += host->window[i];
    }
    lock_acquire(&host->lock);
    host->window_cpu_ns = sum;
    lock_release(&host->lock);
}

static void record_frame_cpu(UiHost *host, uint64_t cpu_ns)
{
    unsigned written = atomic_load_explicit(&host->frame_cpu.written, memory_order_relaxed);
    if (written - atomic_load_explicit(&host->frame_cpu.read, memory_order_acquire) == MORK_UI_MAX_WINDOW_FRAMES) {
        return;
    }
    host->frame_cpu.samples[written % MORK_UI_MAX_WINDOW_FRAMES] = cpu_ns;
    atomic_store_explicit(&host->frame_cpu.written, written + 1, memory_order_release);
}

static void publish_status_if_changed(UiHost *host)
{
    const char *error = ui_script_error(&host->script);
    bool stopped = !ui_script_runnable(&host->script);
    if (stopped == host->published.stopped && strcmp(error, host->published.error) == 0) {
        return;
    }
    host->published.stopped = stopped;
    snprintf(host->published.error, sizeof host->published.error, "%s", error);
    *(Status *)triple_buffer_back(&host->statuses) = host->published;
    triple_buffer_publish(&host->statuses);
}

static void load(UiHost *host)
{
    begin_phase(host, PHASE_LOADING);
    ui_script_load(&host->script);
    uint64_t cpu_ns;
    if (end_phase(host, &cpu_ns)) {
        ui_script_overran(&host->script, "loading", ns_to_ms(cpu_ns));
    }
}

static void run_frame(UiHost *host)
{
    bool fresh;
    const UiViewModel *view = triple_buffer_take(&host->views, &fresh);
    UiDrawList *list = triple_buffer_back(&host->lists);
    begin_phase(host, PHASE_FRAME);
    bool built = ui_script_frame(&host->script, view, list);
    ui_script_end_frame(&host->script);
    uint64_t cpu_ns;
    if (end_phase(host, &cpu_ns)) {
        ui_script_overran(&host->script, "`ui`", ns_to_ms(cpu_ns));
        built = false;
    }
    record_window(host, cpu_ns);
    record_frame_cpu(host, cpu_ns);
    if (built) {
        list->seq = ++host->list_seq;
        list->revision = view->revision;
        triple_buffer_publish(&host->lists);
    }
    atomic_store_explicit(&host->script_live, ui_pool_live(&host->script.pool), memory_order_relaxed);
}

static bool leaving(UiHost *host)
{
    return atomic_load(&host->quit) || atomic_load(&host->abandoned);
}

static void run(void *argument)
{
    UiHost *host = argument;
    load(host);
    publish_status_if_changed(host);
    while (!leaving(host)) {
        signal_wait(&host->wake);
        /* Posts that piled up while a frame ran ask for one frame, not one each. */
        while (signal_try(&host->wake)) {
        }
        if (leaving(host)) {
            break;
        }
        run_frame(host);
        publish_status_if_changed(host);
    }
    signal_post(&host->ended);
}

/* --- start and stop -------------------------------------------------------------------------- */

static void say(char *why, size_t why_bytes, const char *text)
{
    snprintf(why, why_bytes, "%s", text);
}

UiHost *ui_host_start(void *block, size_t bytes, const UiHostConfig *config, char *why, size_t why_bytes)
{
    HostLayout layout;
    if (!host_layout(config, &layout)) {
        say(why, why_bytes, "the UI's footprint overflows");
        return nullptr;
    }
    if (bytes < layout.bytes || (uintptr_t)block % UI_HOST_ALIGNMENT != 0) {
        say(why, why_bytes, "the UI's block is smaller than its footprint");
        return nullptr;
    }
    if (config->window_frames < 2 || config->window_frames > MORK_UI_MAX_WINDOW_FRAMES) {
        say(why, why_bytes, "the UI's window of frames is out of range");
        return nullptr;
    }
    unsigned char *base = block;
    UiHost *host = block;
    /* Zeroed in place: the host is too large for a temporary on the stack. */
    memset(host, 0, sizeof *host);
    host->config = *config;
    host->config.translations = nullptr;
    char *bytecode = (char *)base + layout.bytecode;
    memcpy(bytecode, config->bytecode, config->bytecode_bytes);
    host->config.bytecode = bytecode;
    snprintf(host->script_name, sizeof host->script_name, "%s", config->script_name);
    host->config.script_name = host->script_name;
    atomic_init(&host->quit, false);
    atomic_init(&host->abandoned, false);
    atomic_init(&host->script_live, 0);
    atomic_init(&host->frame_cpu.written, 0);
    atomic_init(&host->frame_cpu.read, 0);
    triple_buffer_init(&host->views, &host->view_slots[0], &host->view_slots[1], &host->view_slots[2]);
    triple_buffer_init(&host->lists, &host->list_slots[0], &host->list_slots[1], &host->list_slots[2]);
    triple_buffer_init(&host->statuses, &host->status_slots[0], &host->status_slots[1], &host->status_slots[2]);
    host->shown = triple_buffer_take(&host->lists, &(bool){});

    UiScriptConfig script = {
        .name = host->script_name,
        .bytecode = bytecode,
        .bytecode_bytes = config->bytecode_bytes,
        .translations = config->translations,
        .keeps_bytes = config->script_keeps_bytes,
        .extra_globals = config->extra_globals,
    };
    if (!ui_script_init(&host->script, base + layout.heap, config->script_heap_bytes, &script)) {
        say(why, why_bytes, ui_script_error(&host->script));
        return nullptr;
    }
    if (!lock_init(&host->lock)) {
        say(why, why_bytes, "the UI's lock could not be made");
        return nullptr;
    }
    if (!signal_init(&host->wake) || !signal_init(&host->ended)) {
        say(why, why_bytes, "the UI's signals could not be made");
        return nullptr;
    }
    if (!thread_start(&host->thread, run, host)) {
        say(why, why_bytes, "the UI script's thread could not start");
        return nullptr;
    }
    return host;
}

static void destroy(UiHost *host)
{
    signal_destroy(&host->wake);
    signal_destroy(&host->ended);
    lock_destroy(&host->lock);
}

/* Leaves the script's thread to itself, its block with it, after writing why into the notice. */
static void abandon(UiHost *host)
{
    atomic_store(&host->abandoned, true);
    thread_abandon(&host->thread);
    fprintf(stderr, "ui: %s\n", host->notice);
}

bool ui_host_stop(UiHost *host, uint32_t wait_ms)
{
    if (atomic_load(&host->abandoned)) {
        return false;
    }
    atomic_store(&host->quit, true);
    /* A script mid-call would otherwise take the wait before it sees the quit. */
    ui_script_interrupt(&host->script);
    signal_post(&host->wake);
    if (!signal_wait_ms(&host->ended, wait_ms)) {
        snprintf(host->notice, sizeof host->notice,
                 "the UI script's thread did not end within %" PRIu32 " ms of being asked; it was abandoned", wait_ms);
        abandon(host);
        return false;
    }
    thread_join(&host->thread);
    destroy(host);
    return true;
}

/* --- the main thread's side ------------------------------------------------------------------ */

typedef struct Sample {
    Phase phase;
    uint64_t phase_seq;
    uint64_t phase_cpu_ns;
    uint64_t window_cpu_ns;
    bool interrupted;
} Sample;

/* The script thread's state now; false when it holds the lock, or its CPU cannot be read. */
static bool sample(UiHost *host, Sample *out)
{
    if (!lock_try(&host->lock)) {
        return false;
    }
    uint64_t cpu = 0;
    bool read = thread_cpu_of(&host->thread, &cpu);
    *out = (Sample){
        .phase = host->phase,
        .phase_seq = host->phase_seq,
        .phase_cpu_ns = cpu - host->phase_start_cpu_ns,
        .window_cpu_ns = host->window_cpu_ns,
        .interrupted = host->interrupted,
    };
    lock_release(&host->lock);
    return read;
}

static void interrupt(UiHost *host, uint64_t phase_seq)
{
    if (!lock_try(&host->lock)) {
        return;
    }
    if (host->phase != PHASE_IDLE && host->phase_seq == phase_seq && !host->interrupted) {
        ui_script_interrupt(&host->script);
        host->interrupted = true;
    }
    lock_release(&host->lock);
}

/* What a phase may take: the load's own budget, or a frame's budget plus what the frames of the
   window before it left unused. */
static uint64_t allowance_ns(const UiHost *host, const Sample *sample)
{
    if (sample->phase == PHASE_LOADING) {
        return host->config.load_budget_ns;
    }
    uint64_t window = host->config.window_frames * host->config.frame_budget_ns;
    uint64_t left = window > sample->window_cpu_ns ? window - sample->window_cpu_ns : 0;
    return left > host->config.frame_budget_ns ? left : host->config.frame_budget_ns;
}

static void judge(UiHost *host)
{
    Sample now;
    if (!sample(host, &now) || now.phase == PHASE_IDLE) {
        return;
    }
    uint64_t allowance = allowance_ns(host, &now);
    if (now.phase_cpu_ns <= allowance) {
        return;
    }
    if (!now.interrupted) {
        interrupt(host, now.phase_seq);
    } else if (now.phase_cpu_ns > allowance + host->config.grace_ns) {
        snprintf(host->notice, sizeof host->notice,
                 "%s ignored its interrupt for %.0f ms of CPU; the UI script's thread was abandoned",
                 now.phase == PHASE_LOADING ? "loading" : "`ui`", ns_to_ms(now.phase_cpu_ns - allowance));
        abandon(host);
    }
}

void ui_host_post(UiHost *host, const UiViewModel *view)
{
    if (atomic_load(&host->abandoned)) {
        return;
    }
    judge(host);
    if (atomic_load(&host->abandoned) || (host->posted && host->posted_revision == view->revision)) {
        return;
    }
    *(UiViewModel *)triple_buffer_back(&host->views) = *view;
    triple_buffer_publish(&host->views);
    host->posted = true;
    host->posted_revision = view->revision;
    signal_post(&host->wake);
}

UiHostView ui_host_view(UiHost *host)
{
    UiHostView view = { .list = host->shown, .error = host->notice, .disabled = true };
    if (atomic_load(&host->abandoned)) {
        /* The list taken last stays the main thread's: the thread only ever writes the others. */
        return view;
    }
    bool fresh;
    host->shown = triple_buffer_take(&host->lists, &fresh);
    const Status *status = triple_buffer_take(&host->statuses, &fresh);
    unsigned written = atomic_load_explicit(&host->frame_cpu.written, memory_order_acquire);
    unsigned read = atomic_load_explicit(&host->frame_cpu.read, memory_order_relaxed);
    for (; read != written; read++) {
        view.frame_cpu_ns[view.frames++] = host->frame_cpu.samples[read % MORK_UI_MAX_WINDOW_FRAMES];
    }
    atomic_store_explicit(&host->frame_cpu.read, read, memory_order_release);
    view.list = host->shown;
    view.error = status->error;
    view.disabled = status->stopped || status->error[0] != '\0';
    return view;
}

size_t ui_host_script_live(const UiHost *host)
{
    return atomic_load_explicit(&host->script_live, memory_order_relaxed);
}
