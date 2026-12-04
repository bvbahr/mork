#include "surface.h"

#include <stdio.h>

#include "egl.h"
#include "gl_direct.h"
#include "sokol_app.h"
#include "sokol_glue.h"
#include "sokol_log.h"

// sokol_gfx's GL core backend needs 4.3 for storage buffers, and sokol_app asks a window for it.
enum { GL_MAJOR = 4, GL_MINOR = 3 };

// The headless target: a framebuffer of the formats a window's has, which sokol_gfx draws into as
// it would into a window's.
static struct {
    bool on;
    bool quitting;
    int width, height;
    GLuint framebuffer, color, depth;
} headless;

static void event(const sapp_event *e) {
    if (e->type == SAPP_EVENTTYPE_KEY_DOWN && e->key_code == SAPP_KEYCODE_ESCAPE) sapp_quit();
}

void surface_run_window(const SurfaceDesc *desc) {
    sapp_run(&(sapp_desc){
        .init_cb = desc->init,
        .frame_cb = desc->frame,
        .cleanup_cb = desc->cleanup,
        .event_cb = event,
        .width = desc->width,
        .height = desc->height,
        .window_title = desc->title,
        .swap_interval = desc->vsync ? 1 : 0,
        .logger.func = slog_func,
    });
}

static GLuint make_renderbuffer(GLenum format, GLenum attachment) {
    GLuint renderbuffer;
    glGenRenderbuffers(1, &renderbuffer);
    glBindRenderbuffer(GL_RENDERBUFFER, renderbuffer);
    glRenderbufferStorage(GL_RENDERBUFFER, format, headless.width, headless.height);
    glFramebufferRenderbuffer(GL_FRAMEBUFFER, attachment, GL_RENDERBUFFER, renderbuffer);
    return renderbuffer;
}

static bool make_target(void) {
    glGenFramebuffers(1, &headless.framebuffer);
    glBindFramebuffer(GL_FRAMEBUFFER, headless.framebuffer);
    headless.color = make_renderbuffer(GL_RGBA8, GL_COLOR_ATTACHMENT0);
    headless.depth = make_renderbuffer(GL_DEPTH24_STENCIL8, GL_DEPTH_STENCIL_ATTACHMENT);
    GLenum status = glCheckFramebufferStatus(GL_FRAMEBUFFER);
    if (status == GL_FRAMEBUFFER_COMPLETE) return true;
    fprintf(stderr, "surface: the headless framebuffer is incomplete (0x%04x)\n", status);
    return false;
}

static void free_target(void) {
    glDeleteFramebuffers(1, &headless.framebuffer);
    glDeleteRenderbuffers(1, &headless.color);
    glDeleteRenderbuffers(1, &headless.depth);
}

SurfaceRun surface_run_headless(const SurfaceDesc *desc) {
    switch (egl_open(GL_MAJOR, GL_MINOR)) {
    case EGL_OPENED_CONTEXT:
        break;
    case EGL_OPENED_NO_GPU:
        return SURFACE_NO_GPU;
    case EGL_OPENED_FAILED:
        return SURFACE_GPU_FAILED;
    }
    headless.on = true;
    headless.width = desc->width;
    headless.height = desc->height;
    if (!make_target()) {
        free_target();
        egl_close();
        return SURFACE_GPU_FAILED;
    }
    desc->init();
    while (!headless.quitting) {
        desc->frame();
        // Hands the frame to the GPU, where a window would present it.
        glFlush();
    }
    desc->cleanup();
    free_target();
    egl_close();
    return SURFACE_RAN;
}

sg_environment surface_environment(void) {
    if (!headless.on) return sglue_environment();
    return (sg_environment){.defaults = {
        .color_format = SG_PIXELFORMAT_RGBA8, .depth_format = SG_PIXELFORMAT_DEPTH_STENCIL, .sample_count = 1,
    }};
}

sg_swapchain surface_swapchain(void) {
    if (!headless.on) return sglue_swapchain();
    return (sg_swapchain){
        .width = headless.width,
        .height = headless.height,
        .sample_count = 1,
        .color_format = SG_PIXELFORMAT_RGBA8,
        .depth_format = SG_PIXELFORMAT_DEPTH_STENCIL,
        .gl.framebuffer = headless.framebuffer,
    };
}

int surface_width(void) {
    return headless.on ? headless.width : sapp_width();
}

int surface_height(void) {
    return headless.on ? headless.height : sapp_height();
}

void surface_quit(void) {
    if (headless.on) {
        headless.quitting = true;
    } else {
        sapp_quit();
    }
}
