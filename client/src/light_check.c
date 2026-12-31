#include "light_check.h"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "gl.h"

const char *light_check_head(char *out, size_t capacity, const char *head, LightCheckShading shading)
{
    const char *defines = daylight_defines(&shading.look);
    int written = shading.on
                    ? snprintf(out, capacity, "%s%s#define CHECK_LIGHT\nconst float CHECK_DARKEN = %.9g;\n%s", head,
                               defines, (double)shading.darken, LIGHT_CHECK_GLSL)
                    : snprintf(out, capacity, "%s%s%s", head, defines, LIGHT_CHECK_GLSL);
    if (written < 0 || (size_t)written >= capacity) {
        fprintf(stderr, "light check: a shader's head is past its %zu bytes\n", capacity);
        return nullptr;
    }
    return out;
}

bool light_check_init(LightCheck *check, uint32_t pixels)
{
    memset(check, 0, sizeof *check);
    check->light = malloc((size_t)pixels * sizeof *check->light);
    check->part = malloc((size_t)pixels * sizeof *check->part);
    check->samples = malloc((size_t)pixels * sizeof *check->samples);
    if (check->light == nullptr || check->part == nullptr || check->samples == nullptr) {
        light_check_shutdown(check);
        fprintf(stderr, "light check: no memory for %u pixels\n", (unsigned)pixels);
        return false;
    }
    check->pixels = pixels;
    return true;
}

void light_check_shutdown(LightCheck *check)
{
    free(check->light);
    free(check->part);
    free(check->samples);
    memset(check, 0, sizeof *check);
}

/* Reads `image` into `out` as `format` floats, as shot.c reads a picture: sokol_gfx has no readback. */
static bool read_image(sg_image image, int width, int height, GLenum format, void *out)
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
        glReadPixels(0, 0, width, height, format, GL_FLOAT, out);
        ok = glGetError() == GL_NO_ERROR;
    }
    glBindFramebuffer(GL_READ_FRAMEBUFFER, 0);
    glDeleteFramebuffers(1, &framebuffer);
    /* sokol_gfx caches GL state, and this went behind its back. */
    sg_reset_state_cache();
    return ok;
}

/* Unpacks a non-negative integer carried as a float; any other value becomes UINT32_MAX
   so the core refuses it as BadSamples rather than turning it into undefined float-to-int conversion. */
static uint32_t read_part_id(float value)
{
    if (!isfinite(value) || value < 0.0f || value > 16777216.0f) {
        return UINT32_MAX;
    }
    uint32_t id = (uint32_t)value;
    return (float)id == value ? id : UINT32_MAX;
}

bool light_check_judge(LightCheck *check, MorkCore *core, sg_image light_image, sg_image part_image, int width,
                       int height, const MorkLightFrame *frame, const DaylightLook *look, MorkLightCheck *out)
{
    uint64_t pixels = (uint64_t)width * (uint64_t)height;
    if (pixels > check->pixels || !read_image(light_image, width, height, GL_RGBA, check->light)
        || !read_image(part_image, width, height, GL_RGBA, check->part)) {
        fprintf(stderr, "light check: the %dx%d target could not be read back\n", width, height);
        return false;
    }
    /* The sky's pixels show no surface, and are left out. */
    uint32_t count = 0;
    check->low_shades = check->low_figures = 0;
    for (uint64_t at = 0; at < pixels && !look->proof; at++) {
        float brightness = check->light[at][0];
        if (brightness != LIGHT_CHECK_NOTHING) {
            uint32_t surface = read_part_id(check->part[at][2]);
            if (surface != UINT32_MAX && (surface & LIGHT_CHECK_LOW_SHADE) != 0) {
                surface &= ~(uint32_t)LIGHT_CHECK_LOW_SHADE;
                bool held = surface != MORK_LIGHT_SAMPLE_ACTOR || look->figures;
                *(held ? &check->low_shades : &check->low_figures) += 1;
            }
            /* An actor's row and bone, or the way trim faces. */
            bool told = surface == MORK_LIGHT_SAMPLE_ACTOR || surface == MORK_LIGHT_SAMPLE_TRIM;
            check->samples[count++] = (MorkLightSample){
                .brightness = brightness,
                .seen = { check->light[at][1], check->light[at][2], check->light[at][3] },
                .actor_row = told ? read_part_id(check->part[at][0]) : 0,
                .actor_bone = told ? read_part_id(check->part[at][1]) : 0,
                .surface = surface,
                .ground = read_part_id(check->part[at][3]),
                .place = (uint32_t)at,
            };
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

bool light_check_dump(const LightCheck *check, const char *path, const LightDumpHead *head)
{
    size_t pixels = (size_t)head->width * (size_t)head->height;
    FILE *file = fopen(path, "wb");
    if (file == nullptr) {
        fprintf(stderr, "light check: %s could not be opened\n", path);
        return false;
    }
    bool written = fwrite(head, sizeof *head, 1, file) == 1
                && fwrite(check->light, sizeof *check->light, pixels, file) == pixels
                && fwrite(check->part, sizeof *check->part, pixels, file) == pixels;
    written = fclose(file) == 0 && written;
    if (!written) {
        fprintf(stderr, "light check: %s could not be written\n", path);
    }
    return written;
}
