/* The implementations of the sokol headers the client uses, compiled with third-party flags. */
#define SOKOL_IMPL
/* With assertions on sokol holds glGetError() to be clear after each buffer it creates, so a GPU out of memory
   would abort the client there, before the renderer that made it reads the error and fails (gpu_errors.h). The
   optimised builds define NDEBUG, which turns that off, but by the compiler's own choice of flags, which a
   build of another kind would not share. */
#define _SG_GL_CHECK_ERROR()
#include "sokol_log.h"
#include "sokol_app.h"
#include "sokol_gfx.h"
#if defined(_SOKOL_USE_WIN32_GL_LOADER)
#include "../src/sokol_windows.h"
#define _SG_XMACRO(name, ret, args) #name,
const char *const sokol_gl_names[] = { _SG_GL_FUNCS };
#undef _SG_XMACRO
const size_t sokol_gl_names_count = sizeof sokol_gl_names / sizeof sokol_gl_names[0];

#if defined(SOKOL_DEBUG)
const int sokol_context_flags = WGL_CONTEXT_FORWARD_COMPATIBLE_BIT_ARB | WGL_CONTEXT_DEBUG_BIT_ARB;
#else
const int sokol_context_flags = WGL_CONTEXT_FORWARD_COMPATIBLE_BIT_ARB;
#endif

/* The driver's call that asked_attributes stands before, and whether it has failed once. */
static PFNWGLGETPIXELFORMATATTRIBIVARBPROC driver_attributes;
static bool attributes_failed;

/* In the driver's place during sokol's search, which panics at a failed call: the failure is kept and the
   format told as one that fits nothing. */
static BOOL WINAPI asked_attributes(HDC dc, int format, int plane, UINT count, const int *tags, int *values)
{
    if (!driver_attributes(dc, format, plane, count, tags, values)) {
        attributes_failed = true;
        memset(values, 0, count * sizeof *values);
    }
    return TRUE;
}

int sokol_pixel_format(const SokolWgl *wgl, HDC dc, const struct sapp_desc *window, bool *failed)
{
    driver_attributes = wgl->format_attributes;
    attributes_failed = false;
    _sapp.desc = _sapp_desc_defaults(window);
    _sapp.win32.dc = dc;
    _sapp.wgl.GetCurrentDC = wglGetCurrentDC;
    _sapp.wgl.GetExtensionsStringEXT = wgl->extensions_ext;
    _sapp.wgl.GetExtensionsStringARB = wgl->extensions_arb;
    _sapp.wgl.GetPixelFormatAttribivARB = asked_attributes;
    /* As _sapp_wgl_load_extensions reads them; the caller has seen to it that arb_pixel_format holds. */
    _sapp.wgl.arb_pixel_format = true;
    _sapp.wgl.arb_multisample = _sapp_wgl_ext_supported("WGL_ARB_multisample");
    _sapp.wgl.arb_framebuffer_srgb = _sapp_wgl_ext_supported("WGL_ARB_framebuffer_sRGB")
                                  || _sapp_wgl_ext_supported("WGL_EXT_framebuffer_sRGB");
    int format = _sapp_wgl_find_pixel_format();
    _sapp_clear(&_sapp, sizeof _sapp);
    *failed = attributes_failed;
    return attributes_failed ? 0 : format;
}
#endif
#include "sokol_glue.h"
/* sokol_imgui's C implementation calls Dear ImGui through dcimgui's bindings. */
#include "cimgui.h"
#include "sokol_imgui.h"
