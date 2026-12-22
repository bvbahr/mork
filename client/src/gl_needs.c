#include "gl_needs.h"

#include <stdio.h>
#include <string.h>

bool gl_has_extension(const char *list, const char *name)
{
    size_t length = strlen(name);
    for (const char *at = list; at != nullptr && (at = strstr(at, name)) != nullptr; at += length) {
        if ((at == list || at[-1] == ' ') && (at[length] == ' ' || at[length] == '\0')) {
            return true;
        }
    }
    return false;
}

bool gl_lacks(const GlCaps *caps, char *why, size_t capacity)
{
    if (!caps->context) {
        snprintf(why, capacity, "an OpenGL context of any version");
    } else if (!caps->arb_pixel_format) {
        snprintf(why, capacity, "the WGL_ARB_pixel_format extension");
    } else if (!caps->arb_create_context) {
        snprintf(why, capacity, "the WGL_ARB_create_context extension");
    } else if (!caps->arb_create_context_profile) {
        snprintf(why, capacity, "the WGL_ARB_create_context_profile extension");
    } else if (!caps->pixel_format) {
        snprintf(why, capacity, "an accelerated, double-buffered RGBA pixel format for a window");
    } else if (caps->major < GL_NEEDS_MAJOR || (caps->major == GL_NEEDS_MAJOR && caps->minor < GL_NEEDS_MINOR)) {
        snprintf(why, capacity, "an OpenGL %d.%d core context", GL_NEEDS_MAJOR, GL_NEEDS_MINOR);
    } else if (caps->missing_function != nullptr) {
        snprintf(why, capacity, "the function %s", caps->missing_function);
    } else if (caps->vertex_blocks < GL_NEEDS_VERTEX_BLOCKS) {
        snprintf(why, capacity, "%d storage blocks in a vertex shader (it offers %d)", GL_NEEDS_VERTEX_BLOCKS,
                 caps->vertex_blocks);
    } else if (caps->fragment_blocks < GL_NEEDS_FRAGMENT_BLOCKS) {
        snprintf(why, capacity, "%d storage blocks in a fragment shader (it offers %d)", GL_NEEDS_FRAGMENT_BLOCKS,
                 caps->fragment_blocks);
    } else if (caps->bindings < GL_NEEDS_BINDINGS) {
        snprintf(why, capacity, "%d storage buffer bindings (it offers %d)", GL_NEEDS_BINDINGS, caps->bindings);
    } else if (caps->vertex_components < GL_NEEDS_VERTEX_COMPONENTS) {
        snprintf(why, capacity, "%d uniform components in a vertex shader (it offers %d)", GL_NEEDS_VERTEX_COMPONENTS,
                 caps->vertex_components);
    } else if (caps->fragment_components < GL_NEEDS_FRAGMENT_COMPONENTS) {
        snprintf(why, capacity, "%d uniform components in a fragment shader (it offers %d)",
                 GL_NEEDS_FRAGMENT_COMPONENTS, caps->fragment_components);
    } else {
        return false;
    }
    return true;
}
