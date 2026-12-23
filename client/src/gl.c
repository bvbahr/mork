#include "gl.h"
#include "gpu_errors.h"

#ifdef _WIN32

#include <stdio.h>

#include <GL/wglext.h>

#include "gpu.h"
#include "sokol_windows.h"

/* A hybrid laptop gives an OpenGL program its integrated GPU unless the program's file exports these names,
   which the two vendors' drivers look for. The player may still choose in the driver's or Windows's settings. */
__declspec(dllexport) DWORD NvOptimusEnablement = 1;
__declspec(dllexport) int AmdPowerXpressRequestHighPerformance = 1;

#define GL_DEFINE(type, name) type name;
GL_LOADED(GL_DEFINE)
#undef GL_DEFINE

/* The driver's `name`, or nullptr: some drivers answer an unknown name with a small number instead. */
static void (*driver_function(const char *name))(void)
{
    PROC found = wglGetProcAddress(name);
    intptr_t value = (intptr_t)found;
    return value >= -1 && value <= 3 ? nullptr : (void (*)(void))found;
}

bool gl_load(void)
{
    bool ok = true;
#define GL_FIND(type, name) \
    name = (type)driver_function(#name); \
    if (name == nullptr) { \
        fprintf(stderr, "gpu: the OpenGL driver gives no %s\n", #name); \
        ok = false; \
    }
    GL_LOADED(GL_FIND)
#undef GL_FIND
    return ok;
}

/* What the current context of `caps`'s version offers. */
static void read_limits(GlCaps *caps)
{
    glGetIntegerv(GL_MAJOR_VERSION, &caps->major);
    glGetIntegerv(GL_MINOR_VERSION, &caps->minor);
    glGetIntegerv(GL_MAX_VERTEX_SHADER_STORAGE_BLOCKS, &caps->vertex_blocks);
    glGetIntegerv(GL_MAX_FRAGMENT_SHADER_STORAGE_BLOCKS, &caps->fragment_blocks);
    glGetIntegerv(GL_MAX_SHADER_STORAGE_BUFFER_BINDINGS, &caps->bindings);
    glGetIntegerv(GL_MAX_VERTEX_UNIFORM_COMPONENTS, &caps->vertex_components);
    glGetIntegerv(GL_MAX_FRAGMENT_UNIFORM_COMPONENTS, &caps->fragment_components);
}

/* Keeps in `caps` the first function the driver lacks, and says each. */
static void lacks_function(GlCaps *caps, const char *name)
{
    fprintf(stderr, "gpu: the OpenGL driver gives no %s\n", name);
    if (caps->missing_function == nullptr) {
        caps->missing_function = name;
    }
}

/* Whether sokol would call `name` at an address that is none: it takes any answer of the driver's but 0 for
   the function. */
static bool sokol_misled(const char *name)
{
    return wglGetProcAddress(name) != nullptr && driver_function(name) == nullptr;
}

/* Looks up, with the context current, what gl_load and sg_setup will: sg_setup takes OpenGL 1.1's from
   opengl32 where the driver answers 0, and stops the process, or calls nothing, where neither has it. */
static void find_functions(GlCaps *caps)
{
#define GL_PROBE(type, name) \
    if (driver_function(#name) == nullptr) { \
        lacks_function(caps, #name); \
    }
    GL_LOADED(GL_PROBE)
#undef GL_PROBE
    HMODULE opengl = GetModuleHandleW(L"opengl32.dll");
    for (size_t i = 0; i < sokol_gl_names_count; i++) {
        const char *name = sokol_gl_names[i];
        if (sokol_misled(name) || (driver_function(name) == nullptr && GetProcAddress(opengl, name) == nullptr)) {
            lacks_function(caps, name);
        }
    }
}

/* A hidden window of the probe's class and its device context, or nullptr after saying why. A pixel format
   is set once in a window's life, so each format asked about takes a window. */
static HWND probe_window(const WNDCLASSW *kind, HDC *dc)
{
    HWND window = CreateWindowExW(0, kind->lpszClassName, L"", WS_OVERLAPPEDWINDOW, 0, 0, 1, 1, nullptr, nullptr,
                                  kind->hInstance, nullptr);
    *dc = window != nullptr ? GetDC(window) : nullptr;
    if (*dc == nullptr) {
        fprintf(stderr, "gpu: no window to ask OpenGL through (error %lu)\n", GetLastError());
    }
    return window;
}

/* What the first context, current on `dc`, says of the WGL extensions sokol_app needs, and in `wgl` the calls
   its search for a pixel format makes. */
static void read_extensions(GlCaps *caps, HDC dc, SokolWgl *wgl)
{
    const char *const called[] = { "wglGetExtensionsStringEXT", "wglGetExtensionsStringARB" };
    for (size_t i = 0; i < sizeof called / sizeof called[0]; i++) {
        if (sokol_misled(called[i])) {
            lacks_function(caps, called[i]);
        }
    }
    wgl->extensions_ext = (PFNWGLGETEXTENSIONSSTRINGEXTPROC)driver_function(called[0]);
    wgl->extensions_arb = (PFNWGLGETEXTENSIONSSTRINGARBPROC)driver_function(called[1]);
    wgl->format_attributes = (PFNWGLGETPIXELFORMATATTRIBIVARBPROC)driver_function("wglGetPixelFormatAttribivARB");
    /* sokol_app looks in both lists. */
    const char *lists[] = { wgl->extensions_ext != nullptr ? wgl->extensions_ext() : nullptr,
                            wgl->extensions_arb != nullptr ? wgl->extensions_arb(dc) : nullptr };
    struct {
        const char *name;
        bool *has;
    } needed[] = { { "WGL_ARB_pixel_format", &caps->arb_pixel_format },
                   { "WGL_ARB_create_context", &caps->arb_create_context },
                   { "WGL_ARB_create_context_profile", &caps->arb_create_context_profile } };
    for (size_t i = 0; i < sizeof needed / sizeof needed[0]; i++) {
        *needed[i].has = gl_has_extension(lists[0], needed[i].name) || gl_has_extension(lists[1], needed[i].name);
        if (!*needed[i].has) {
            fprintf(stderr, "gpu: the OpenGL driver offers no %s\n", needed[i].name);
        }
    }
    /* sokol_app calls it wherever the extension is offered. */
    const char *swap = "WGL_EXT_swap_control";
    if ((gl_has_extension(lists[0], swap) || gl_has_extension(lists[1], swap)) &&
        driver_function("wglSwapIntervalEXT") == nullptr) {
        lacks_function(caps, "wglSwapIntervalEXT");
    }
}

/* The number of the pixel format on `dc` sokol_app will take for `window`, or 0, said, when it would find
   none. */
static int find_format(const SokolWgl *wgl, HDC dc, const struct sapp_desc *window)
{
    bool failed = wgl->format_attributes == nullptr;
    int format = failed ? 0 : sokol_pixel_format(wgl, dc, window, &failed);
    if (failed) {
        fprintf(stderr, "gpu: the OpenGL driver does not tell its pixel formats\n");
    } else if (format == 0) {
        fprintf(stderr, "gpu: no pixel format is an accelerated, double-buffered RGBA one for a window\n");
    }
    return format;
}

/* The core context sokol_app will ask for, on a window of pixel format `number`, and what it offers. */
static void probe_core(GlCaps *caps, const WNDCLASSW *kind, int number, PFNWGLCREATECONTEXTATTRIBSARBPROC create,
                       char *adapter, size_t capacity)
{
    HDC dc = nullptr;
    HWND window = probe_window(kind, &dc);
    PIXELFORMATDESCRIPTOR format = {};
    if (dc != nullptr && DescribePixelFormat(dc, number, sizeof format, &format) &&
        SetPixelFormat(dc, number, &format)) {
        const int attributes[] = { WGL_CONTEXT_MAJOR_VERSION_ARB,   GL_NEEDS_MAJOR,
                                   WGL_CONTEXT_MINOR_VERSION_ARB,   GL_NEEDS_MINOR,
                                   WGL_CONTEXT_FLAGS_ARB,           sokol_context_flags,
                                   WGL_CONTEXT_PROFILE_MASK_ARB,    WGL_CONTEXT_CORE_PROFILE_BIT_ARB,
                                   0 };
        HGLRC core = create(dc, nullptr, attributes);
        if (core != nullptr && wglMakeCurrent(dc, core)) {
            gpu_describe(adapter, capacity);
            read_limits(caps);
            find_functions(caps);
        } else {
            fprintf(stderr, "gpu: no OpenGL %d.%d core context could be made\n", GL_NEEDS_MAJOR, GL_NEEDS_MINOR);
        }
        wglMakeCurrent(dc, nullptr);
        if (core != nullptr) {
            wglDeleteContext(core);
        }
    } else {
        fprintf(stderr, "gpu: pixel format %d could not be set (error %lu)\n", number, GetLastError());
    }
    if (window != nullptr) {
        DestroyWindow(window);
    }
}

/* Asks, the way sokol_app does: through a first, old context on a window of an ordinary pixel format, which
   gives the calls that find a better format and make the core context on it. */
static void probe(GlCaps *caps, const WNDCLASSW *kind, HDC dc, const struct sapp_desc *window, char *adapter,
                  size_t capacity)
{
    PIXELFORMATDESCRIPTOR format = { .nSize = sizeof format, .nVersion = 1,
                                     .dwFlags = PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER,
                                     .iPixelType = PFD_TYPE_RGBA, .cColorBits = 24 };
    HGLRC old = nullptr;
    if (SetPixelFormat(dc, ChoosePixelFormat(dc, &format), &format)) {
        old = wglCreateContext(dc);
    }
    if (old == nullptr || !wglMakeCurrent(dc, old)) {
        fprintf(stderr, "gpu: no OpenGL context could be made (error %lu)\n", GetLastError());
    } else {
        caps->context = true;
        /* The old context names the adapter where no better one is made, which the player's report needs. */
        gpu_describe(adapter, capacity);
        SokolWgl wgl = {};
        read_extensions(caps, dc, &wgl);
        PFNWGLCREATECONTEXTATTRIBSARBPROC create =
            (PFNWGLCREATECONTEXTATTRIBSARBPROC)driver_function("wglCreateContextAttribsARB");
        int number = caps->arb_pixel_format ? find_format(&wgl, dc, window) : 0;
        caps->pixel_format = number != 0;
        if (number != 0 && caps->arb_create_context && caps->arb_create_context_profile && create != nullptr) {
            /* The old context stays current: `create` is the driver's, asked through it. */
            probe_core(caps, kind, number, create, adapter, capacity);
        }
        wglMakeCurrent(dc, nullptr);
    }
    if (old != nullptr) {
        wglDeleteContext(old);
    }
}

GlCaps gl_probe(const struct sapp_desc *wanted, char *adapter, size_t capacity)
{
    GlCaps caps = {};
    /* A class of sokol's own kind: a device context of its own, so the pixel format stays the window's. */
    WNDCLASSW kind = { .style = CS_OWNDC, .lpfnWndProc = DefWindowProcW, .hInstance = GetModuleHandleW(nullptr),
                       .lpszClassName = L"mork-gl-probe" };
    if (RegisterClassW(&kind) == 0) {
        fprintf(stderr, "gpu: no window to ask OpenGL through (error %lu)\n", GetLastError());
        return caps;
    }
    HDC dc = nullptr;
    HWND window = probe_window(&kind, &dc);
    if (dc != nullptr) {
        probe(&caps, &kind, dc, wanted, adapter, capacity);
    }
    if (window != nullptr) {
        DestroyWindow(window);
    }
    UnregisterClassW(kind.lpszClassName, kind.hInstance);
    return caps;
}

#else

bool gl_load(void)
{
    return true;
}

#endif

static_assert(GPU_NO_ERROR == GL_NO_ERROR && GPU_OUT_OF_MEMORY == GL_OUT_OF_MEMORY
                  && GPU_CONTEXT_LOST == GL_CONTEXT_LOST,
              "gpu_errors.h states GL's codes");

unsigned gpu_next_error(void)
{
    return glGetError();
}
