#include "gpu.h"

#include <stdio.h>

#include "platform.h"

/* A span is timed by a timestamp at its start and one at its end, so spans may nest. */
constexpr int GPU_STAMPS = 2 * GPU_SPANS;

static int stamp_of(GpuSpan span, bool end)
{
    return 2 * (int)span + (end ? 1 : 0);
}

/* Each backend below provides these over its own queries, one set per slot of the ring:
     queries_create  makes them, false when it cannot
     queries_destroy releases them
     query_open      starts the slot's frame, before its first stamp
     query_stamp     takes a timestamp
     query_close     ends the slot's frame, after its last stamp
     query_hertz     stores the rate of the slot's timestamps, false when it is not in or the
                     clock did not hold steady over the frame
     query_read      stores a stamp's ticks, false when it is not in */
static bool queries_create(void);
static void queries_destroy(void);
static void query_open(int slot);
static void query_stamp(int slot, int stamp);
static void query_close(int slot);
static bool query_hertz(int slot, uint64_t *hertz);
static bool query_read(int slot, int stamp, uint64_t *ticks);

#if defined(SOKOL_GLCORE)

/* The timer queries are core GL past what sokol_gfx wraps, so their prototypes are asked for. */
#define GL_GLEXT_PROTOTYPES
#include <GL/gl.h>

static const char *gl_text(GLenum name)
{
    const char *text = (const char *)glGetString(name);
    return text != nullptr ? text : "unknown";
}

void gpu_describe(char *out, size_t capacity)
{
    snprintf(out, capacity, "vendor %s | renderer %s | version %s", gl_text(GL_VENDOR), gl_text(GL_RENDERER),
             gl_text(GL_VERSION));
}

static GLuint queries[GPU_TIMER_RING][GPU_STAMPS];

/* sokol_gfx's GL backend needs a context newer than timer queries, so making them cannot fail. */
static bool queries_create(void)
{
    glGenQueries(GPU_TIMER_RING * GPU_STAMPS, &queries[0][0]);
    return true;
}

static void queries_destroy(void)
{
    glDeleteQueries(GPU_TIMER_RING * GPU_STAMPS, &queries[0][0]);
}

/* GL's timestamps need no frame around them. */
static void query_open(int slot)
{
    (void)slot;
}

static void query_close(int slot)
{
    (void)slot;
}

static void query_stamp(int slot, int stamp)
{
    glQueryCounter(queries[slot][stamp], GL_TIMESTAMP);
}

/* GL's timestamps are in nanoseconds. */
static bool query_hertz(int slot, uint64_t *hertz)
{
    (void)slot;
    *hertz = NANOS_PER_SECOND;
    return true;
}

static bool query_read(int slot, int stamp, uint64_t *ticks)
{
    GLint available = 0;
    glGetQueryObjectiv(queries[slot][stamp], GL_QUERY_RESULT_AVAILABLE, &available);
    if (!available) {
        return false;
    }
    GLuint64 at = 0;
    glGetQueryObjectui64v(queries[slot][stamp], GL_QUERY_RESULT, &at);
    *ticks = at;
    return true;
}

#elif defined(SOKOL_D3D11)

#define COBJMACROS
#include <d3d11.h>
#include <dxgi.h>
#include <windows.h>

#include "sokol_app.h"
#include "sokol_gfx.h"

/* The adapter that the swap chain's device draws on, by its description; "unknown" when any step of
   asking fails. sokol_app hands out the swap chain, and the device is reached through it. */
void gpu_describe(char *out, size_t capacity)
{
    /* The description is 128 wide characters, each at most three bytes of UTF-8, and a terminator. */
    char renderer[3 * 128 + 1] = "unknown";
    unsigned vendor_id = 0;
    unsigned feature_level = 0;
    IDXGISwapChain *chain = (IDXGISwapChain *)sapp_d3d11_get_swap_chain();
    ID3D11Device *device = nullptr;
    IDXGIDevice *dxgi_device = nullptr;
    IDXGIAdapter *adapter = nullptr;
    if (chain != nullptr && SUCCEEDED(IDXGISwapChain_GetDevice(chain, &IID_ID3D11Device, (void **)&device))) {
        feature_level = (unsigned)ID3D11Device_GetFeatureLevel(device);
        if (SUCCEEDED(ID3D11Device_QueryInterface(device, &IID_IDXGIDevice, (void **)&dxgi_device))
            && SUCCEEDED(IDXGIDevice_GetAdapter(dxgi_device, &adapter))) {
            DXGI_ADAPTER_DESC desc;
            if (SUCCEEDED(IDXGIAdapter_GetDesc(adapter, &desc))) {
                vendor_id = desc.VendorId;
                if (WideCharToMultiByte(CP_UTF8, 0, desc.Description, -1, renderer, (int)sizeof renderer, nullptr,
                                        nullptr) == 0) {
                    snprintf(renderer, sizeof renderer, "unknown");
                }
            }
            IDXGIAdapter_Release(adapter);
        }
        if (dxgi_device != nullptr) {
            IDXGIDevice_Release(dxgi_device);
        }
        ID3D11Device_Release(device);
    }
    snprintf(out, capacity, "vendor 0x%04x | renderer %s | version Direct3D 11 feature level 0x%x", vendor_id,
             renderer, feature_level);
}

/* A frame's timestamps sit inside a disjoint query that gives their clock's frequency and says
   whether that clock held steady among them. sokol_gfx owns the device and its context; they are
   borrowed, not referenced. */
static ID3D11DeviceContext *context;
static ID3D11Query *disjoint[GPU_TIMER_RING];
static ID3D11Query *stamps[GPU_TIMER_RING][GPU_STAMPS];

static void query_release(ID3D11Query **query)
{
    if (*query != nullptr) {
        ID3D11Query_Release(*query);
        *query = nullptr;
    }
}

static void queries_destroy(void)
{
    for (int slot = 0; slot < GPU_TIMER_RING; slot++) {
        query_release(&disjoint[slot]);
        for (int stamp = 0; stamp < GPU_STAMPS; stamp++) {
            query_release(&stamps[slot][stamp]);
        }
    }
}

static bool queries_create(void)
{
    ID3D11Device *device = (ID3D11Device *)sg_d3d11_device();
    context = (ID3D11DeviceContext *)sg_d3d11_device_context();
    if (device == nullptr || context == nullptr) {
        return false;
    }
    D3D11_QUERY_DESC clock = { .Query = D3D11_QUERY_TIMESTAMP_DISJOINT };
    D3D11_QUERY_DESC timestamp = { .Query = D3D11_QUERY_TIMESTAMP };
    for (int slot = 0; slot < GPU_TIMER_RING; slot++) {
        bool made = SUCCEEDED(ID3D11Device_CreateQuery(device, &clock, &disjoint[slot]));
        for (int stamp = 0; made && stamp < GPU_STAMPS; stamp++) {
            made = SUCCEEDED(ID3D11Device_CreateQuery(device, &timestamp, &stamps[slot][stamp]));
        }
        if (!made) {
            queries_destroy();
            return false;
        }
    }
    return true;
}

static void query_open(int slot)
{
    ID3D11DeviceContext_Begin(context, (ID3D11Asynchronous *)disjoint[slot]);
}

static void query_close(int slot)
{
    ID3D11DeviceContext_End(context, (ID3D11Asynchronous *)disjoint[slot]);
}

static void query_stamp(int slot, int stamp)
{
    ID3D11DeviceContext_End(context, (ID3D11Asynchronous *)stamps[slot][stamp]);
}

/* S_OK once the query's data is in; S_FALSE while it is not, which asking must not flush. */
static bool query_data(ID3D11Query *query, void *data, UINT size)
{
    return ID3D11DeviceContext_GetData(context, (ID3D11Asynchronous *)query, data, size,
                                       D3D11_ASYNC_GETDATA_DONOTFLUSH)
           == S_OK;
}

static bool query_hertz(int slot, uint64_t *hertz)
{
    D3D11_QUERY_DATA_TIMESTAMP_DISJOINT clock;
    if (!query_data(disjoint[slot], &clock, sizeof clock) || clock.Disjoint || clock.Frequency == 0) {
        return false;
    }
    *hertz = clock.Frequency;
    return true;
}

static bool query_read(int slot, int stamp, uint64_t *ticks)
{
    UINT64 at = 0;
    if (!query_data(stamps[slot][stamp], &at, sizeof at)) {
        return false;
    }
    *ticks = at;
    return true;
}

#else
#error "gpu.c has no way to ask this graphics backend for its adapter or its timings"
#endif

void gpu_report(void)
{
    char description[GPU_DESCRIPTION_BYTES];
    gpu_describe(description, sizeof description);
    printf("gpu %s\n", description);
    fflush(stdout);
}

static struct {
    bool live;
    /* Whether the first frame has gone by. It goes untimed: it carries the one-time setup of the
       context. */
    bool started;
    /* Whether a frame was begun and not yet ended. */
    bool timing;
    int slot;
    /* Whether the slot's frame was begun and its results not yet read. */
    bool pending[GPU_TIMER_RING];
    /* The number of the frame each slot holds, and of the frame last begun. */
    uint64_t frame_of[GPU_TIMER_RING];
    uint64_t frames;
    /* The stamps the slot's frame took. */
    bool taken[GPU_TIMER_RING][GPU_STAMPS];
    uint64_t dropped;
} timer;

/* Reads the slot's frame into `times`; false when any of its results is not in. */
static bool read_slot(int slot, GpuTimes *times)
{
    uint64_t hertz = 0;
    if (!query_hertz(slot, &hertz)) {
        return false;
    }
    *times = (GpuTimes){};
    for (int span = 0; span < GPU_SPANS; span++) {
        int start = stamp_of((GpuSpan)span, false);
        int stop = stamp_of((GpuSpan)span, true);
        if (!timer.taken[slot][start] || !timer.taken[slot][stop]) {
            continue;
        }
        uint64_t began = 0;
        uint64_t ended = 0;
        if (!query_read(slot, start, &began) || !query_read(slot, stop, &ended)) {
            return false;
        }
        if (ended >= began) {
            times->ns[span] = ticks_to_ns(ended - began, hertz);
            times->timed[span] = true;
        }
    }
    times->frame = timer.frame_of[slot];
    return times->timed[GPU_SPAN_FRAME];
}

static void stamp(GpuSpan span, bool end)
{
    int which = stamp_of(span, end);
    if (timer.timing && !timer.taken[timer.slot][which]) {
        query_stamp(timer.slot, which);
        timer.taken[timer.slot][which] = true;
    }
}

bool gpu_timer_init(void)
{
    timer = (typeof(timer)){};
    timer.live = queries_create();
    if (!timer.live) {
        fprintf(stderr, "the GPU's timer queries could not be made; frames go untimed\n");
    }
    return timer.live;
}

void gpu_timer_shutdown(void)
{
    if (timer.live) {
        /* Frames whose results were never read went untimed, as any other dropped one. */
        for (int slot = 0; slot < GPU_TIMER_RING; slot++) {
            timer.dropped += timer.pending[slot] ? 1 : 0;
        }
        queries_destroy();
    }
    timer.live = false;
}

void gpu_timer_restart(void)
{
    for (int slot = 0; slot < GPU_TIMER_RING; slot++) {
        timer.pending[slot] = false;
    }
    timer.dropped = 0;
}

bool gpu_timer_begin(GpuTimes *times)
{
    if (!timer.live) {
        return false;
    }
    timer.frames++;
    if (!timer.started) {
        timer.started = true;
        return false;
    }
    timer.slot = (timer.slot + 1) % GPU_TIMER_RING;
    bool got = false;
    if (timer.pending[timer.slot]) {
        got = read_slot(timer.slot, times);
        timer.dropped += got ? 0 : 1;
    }
    timer.frame_of[timer.slot] = timer.frames;
    for (int which = 0; which < GPU_STAMPS; which++) {
        timer.taken[timer.slot][which] = false;
    }
    query_open(timer.slot);
    timer.pending[timer.slot] = true;
    timer.timing = true;
    return got;
}

void gpu_timer_end(void)
{
    if (timer.timing) {
        query_close(timer.slot);
        timer.timing = false;
    }
}

void gpu_span_begin(GpuSpan span)
{
    stamp(span, false);
}

void gpu_span_end(GpuSpan span)
{
    stamp(span, true);
}

uint64_t gpu_timer_frame(void)
{
    return timer.live ? timer.frames : 0;
}

uint64_t gpu_timer_dropped(void)
{
    return timer.dropped;
}
