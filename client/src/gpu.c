#include "gpu.h"

#include <stdio.h>

#include "platform.h"

/* Frames a timer query has to come back before its query is used again. A frame's result is
   usually in one or two frames later; four leaves room for a driver that queues more. */
constexpr int GPU_TIMER_RING = 4;

/* Each backend below provides these over its own queries, one set per slot of the ring:
     queries_create  makes them, false when it cannot
     queries_destroy releases them
     query_begin     starts timing the slot's frame
     query_end       ends it
     query_result    stores the slot's GPU time, false when it is not in or cannot be told */
static bool queries_create(void);
static void queries_destroy(void);
static void query_begin(int slot);
static void query_end(int slot);
static bool query_result(int slot, uint64_t *elapsed_ns);

#if defined(SOKOL_GLCORE)

/* The timer queries are core GL past what sokol_gfx wraps, so their prototypes are asked for. */
#define GL_GLEXT_PROTOTYPES
#include <GL/gl.h>

static const char *gl_text(GLenum name)
{
    const char *text = (const char *)glGetString(name);
    return text != nullptr ? text : "unknown";
}

void gpu_report(void)
{
    printf("gpu vendor %s | renderer %s | version %s\n", gl_text(GL_VENDOR), gl_text(GL_RENDERER), gl_text(GL_VERSION));
    fflush(stdout);
}

static GLuint queries[GPU_TIMER_RING];

/* sokol_gfx's GL backend needs a context newer than timer queries, so making them cannot fail. */
static bool queries_create(void)
{
    glGenQueries(GPU_TIMER_RING, queries);
    return true;
}

static void queries_destroy(void)
{
    glDeleteQueries(GPU_TIMER_RING, queries);
}

static void query_begin(int slot)
{
    glBeginQuery(GL_TIME_ELAPSED, queries[slot]);
}

static void query_end(int slot)
{
    (void)slot;
    glEndQuery(GL_TIME_ELAPSED);
}

static bool query_result(int slot, uint64_t *elapsed_ns)
{
    GLint available = 0;
    glGetQueryObjectiv(queries[slot], GL_QUERY_RESULT_AVAILABLE, &available);
    if (!available) {
        return false;
    }
    GLuint64 elapsed = 0;
    glGetQueryObjectui64v(queries[slot], GL_QUERY_RESULT, &elapsed);
    *elapsed_ns = elapsed;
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
void gpu_report(void)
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
    printf("gpu vendor 0x%04x | renderer %s | version Direct3D 11 feature level 0x%x\n", vendor_id, renderer,
           feature_level);
    fflush(stdout);
}

/* A frame is timed by two timestamps, inside a disjoint query that gives their clock's frequency
   and says whether that clock held steady between them. sokol_gfx owns the device and its context;
   they are borrowed, not referenced. */
static ID3D11DeviceContext *context;
static ID3D11Query *disjoint[GPU_TIMER_RING];
static ID3D11Query *began[GPU_TIMER_RING];
static ID3D11Query *ended[GPU_TIMER_RING];

static void queries_destroy(void)
{
    for (int slot = 0; slot < GPU_TIMER_RING; slot++) {
        ID3D11Query **sets[] = { &disjoint[slot], &began[slot], &ended[slot] };
        for (size_t i = 0; i < sizeof sets / sizeof sets[0]; i++) {
            if (*sets[i] != nullptr) {
                ID3D11Query_Release(*sets[i]);
                *sets[i] = nullptr;
            }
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
    D3D11_QUERY_DESC stamp = { .Query = D3D11_QUERY_TIMESTAMP };
    for (int slot = 0; slot < GPU_TIMER_RING; slot++) {
        if (FAILED(ID3D11Device_CreateQuery(device, &clock, &disjoint[slot]))
            || FAILED(ID3D11Device_CreateQuery(device, &stamp, &began[slot]))
            || FAILED(ID3D11Device_CreateQuery(device, &stamp, &ended[slot]))) {
            queries_destroy();
            return false;
        }
    }
    return true;
}

static void query_begin(int slot)
{
    ID3D11DeviceContext_Begin(context, (ID3D11Asynchronous *)disjoint[slot]);
    ID3D11DeviceContext_End(context, (ID3D11Asynchronous *)began[slot]);
}

static void query_end(int slot)
{
    ID3D11DeviceContext_End(context, (ID3D11Asynchronous *)ended[slot]);
    ID3D11DeviceContext_End(context, (ID3D11Asynchronous *)disjoint[slot]);
}

/* S_OK once the query's data is in; S_FALSE while it is not, which asking must not flush. */
static bool query_data(ID3D11Query *query, void *data, UINT size)
{
    return ID3D11DeviceContext_GetData(context, (ID3D11Asynchronous *)query, data, size,
                                       D3D11_ASYNC_GETDATA_DONOTFLUSH)
           == S_OK;
}

static bool query_result(int slot, uint64_t *elapsed_ns)
{
    D3D11_QUERY_DATA_TIMESTAMP_DISJOINT clock;
    UINT64 start = 0;
    UINT64 stop = 0;
    if (!query_data(disjoint[slot], &clock, sizeof clock) || !query_data(began[slot], &start, sizeof start)
        || !query_data(ended[slot], &stop, sizeof stop) || clock.Disjoint || clock.Frequency == 0 || stop < start) {
        return false;
    }
    *elapsed_ns = ticks_to_ns(stop - start, clock.Frequency);
    return true;
}

#else
#error "gpu.c has no way to ask this graphics backend for its adapter or its timings"
#endif

static struct {
    bool live;
    /* Whether the first frame has gone by. It goes untimed: it carries the one-time setup of the
       context, and llvmpipe answers a context's first query with a timestamp, not a span. */
    bool started;
    /* Whether a query was begun this frame and not yet ended. */
    bool timing;
    int slot;
    /* Whether the slot's query was begun and its result not yet read. */
    bool pending[GPU_TIMER_RING];
    uint64_t dropped;
} timer;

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

bool gpu_timer_begin(uint64_t *elapsed_ns)
{
    if (!timer.live) {
        return false;
    }
    if (!timer.started) {
        timer.started = true;
        return false;
    }
    timer.slot = (timer.slot + 1) % GPU_TIMER_RING;
    bool got = false;
    if (timer.pending[timer.slot]) {
        got = query_result(timer.slot, elapsed_ns);
        timer.dropped += got ? 0 : 1;
    }
    query_begin(timer.slot);
    timer.pending[timer.slot] = true;
    timer.timing = true;
    return got;
}

void gpu_timer_end(void)
{
    if (timer.timing) {
        query_end(timer.slot);
        timer.timing = false;
    }
}

uint64_t gpu_timer_dropped(void)
{
    return timer.dropped;
}
