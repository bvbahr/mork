#include "light_check.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

const char *light_check_head(char *out, size_t capacity, const char *head, LightCheckShading shading)
{
    int written = shading.on
                    ? snprintf(out, capacity, "%s#define CHECK_LIGHT\nconst float CHECK_DARKEN = %.9g;\n%s", head,
                               (double)shading.darken, LIGHT_CHECK_GLSL)
                    : snprintf(out, capacity, "%s%s", head, LIGHT_CHECK_GLSL);
    if (written < 0 || (size_t)written >= capacity) {
        fprintf(stderr, "light check: a shader's head is past its %zu bytes\n", capacity);
        return nullptr;
    }
    return out;
}

bool light_check_init(LightCheck *check, uint32_t pixels)
{
    memset(check, 0, sizeof *check);
    check->samples = malloc((size_t)pixels * sizeof *check->samples);
    if (check->samples == nullptr) {
        fprintf(stderr, "light check: no memory for %u pixels\n", (unsigned)pixels);
        return false;
    }
    check->pixels = pixels;
    return true;
}

void light_check_shutdown(LightCheck *check)
{
    free(check->samples);
    memset(check, 0, sizeof *check);
}

#ifdef SOKOL_GLCORE

/* Framebuffer objects are core GL past what GL/gl.h declares, so their prototypes are asked for. */
#define GL_GLEXT_PROTOTYPES
#include <GL/gl.h>

/* Reads `image` into `out`, a pixel a sample, as shot.c reads a picture: sokol_gfx has no readback. */
static bool read_rgba(sg_image image, int width, int height, GLenum type, void *out)
{
    sg_gl_image_info info = sg_gl_query_image_info(image);
    GLuint framebuffer = 0;
    glGenFramebuffers(1, &framebuffer);
    glBindFramebuffer(GL_READ_FRAMEBUFFER, framebuffer);
    glFramebufferTexture2D(GL_READ_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, info.tex_target, info.tex[info.active_slot], 0);
    bool ok = glCheckFramebufferStatus(GL_READ_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE;
    if (ok) {
        /* Errors left over from earlier calls are not this read's. */
        while (glGetError() != GL_NO_ERROR) {
        }
        glPixelStorei(GL_PACK_ALIGNMENT, 4);
        glReadPixels(0, 0, width, height, GL_RGBA, type, out);
        ok = glGetError() == GL_NO_ERROR;
    }
    glBindFramebuffer(GL_READ_FRAMEBUFFER, 0);
    glDeleteFramebuffers(1, &framebuffer);
    /* sokol_gfx caches GL state, and this went behind its back. */
    sg_reset_state_cache();
    return ok;
}

static bool read_image(sg_image image, int width, int height, MorkLightSample *out)
{
    return read_rgba(image, width, height, GL_FLOAT, out);
}

#ifdef MORK_BEAM_IDENTITY
/* After judging, the check's four floats per pixel hold two RGBA8 pictures side by side. */
bool light_check_picture(LightCheck *check, sg_image image, int width, int height, bool compare)
{
    static_assert(sizeof(MorkLightSample) >= 8);
    size_t bytes = (size_t)width * (size_t)height * 4;
    unsigned char *first = (unsigned char *)check->samples;
    unsigned char *second = first + bytes;
    return bytes <= (size_t)check->pixels * 4 && read_rgba(image, width, height, GL_UNSIGNED_BYTE, compare ? second : first)
        && (!compare || memcmp(first, second, bytes) == 0);
}
#endif

#else

static bool read_image(sg_image image, int width, int height, MorkLightSample *out)
{
    (void)image;
    (void)width;
    (void)height;
    (void)out;
    return false;
}

#endif

bool light_check_judge(LightCheck *check, MorkCore *core, sg_image image, int width, int height,
                       const MorkLightFrame *frame, MorkLightCheck *out)
{
    uint64_t pixels = (uint64_t)width * (uint64_t)height;
    if (pixels > check->pixels || !read_image(image, width, height, check->samples)) {
        fprintf(stderr, "light check: the %dx%d target could not be read back\n", width, height);
        return false;
    }
    /* The sky's pixels show no surface, and are left out. */
    uint32_t count = 0;
    for (uint64_t at = 0; at < pixels; at++) {
        if (check->samples[at].brightness != LIGHT_CHECK_NOTHING) {
            check->samples[count++] = check->samples[at];
        }
    }
    MorkResult judged = mork_core_check_light(core, frame, check->samples, count, out);
    if (judged != MorkResult_Ok) {
        fprintf(stderr, "light check: the core gave an error for %u pixels (result %u)\n", (unsigned)count,
                (unsigned)judged);
        return false;
    }
    return true;
}
