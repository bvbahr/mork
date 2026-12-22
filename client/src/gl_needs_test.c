#include <string.h>

#include "gl_needs.h"
#include "test_check.h"
#include "unit_test.h"

/* A capability set that just meets every need. */
static GlCaps enough(void)
{
    return (GlCaps){ .context = true,
                     .arb_pixel_format = true,
                     .arb_create_context = true,
                     .arb_create_context_profile = true,
                     .pixel_format = true,
                     .major = GL_NEEDS_MAJOR,
                     .minor = GL_NEEDS_MINOR,
                     .vertex_blocks = GL_NEEDS_VERTEX_BLOCKS,
                     .fragment_blocks = GL_NEEDS_FRAGMENT_BLOCKS,
                     .bindings = GL_NEEDS_BINDINGS,
                     .vertex_components = GL_NEEDS_VERTEX_COMPONENTS,
                     .fragment_components = GL_NEEDS_FRAGMENT_COMPONENTS };
}

/* Whether `caps` is refused for a reason that names `what`. */
static bool refused_for(GlCaps caps, const char *what)
{
    char why[GL_LACK_BYTES] = "";
    return gl_lacks(&caps, why, sizeof why) && strstr(why, what) != nullptr;
}

/* What sokol_app asks of the window: its extensions and a pixel format. */
static void window_checks(void)
{
    GlCaps caps = enough();
    caps.context = false;
    check(refused_for(caps, "context of any version"), "a GL that makes no context at all is refused");
    caps = enough();
    caps.arb_pixel_format = false;
    check(refused_for(caps, "WGL_ARB_pixel_format"), "no WGL_ARB_pixel_format is refused");
    caps = enough();
    caps.arb_create_context = false;
    check(refused_for(caps, "WGL_ARB_create_context extension"), "no WGL_ARB_create_context is refused");
    caps = enough();
    caps.arb_create_context_profile = false;
    check(refused_for(caps, "WGL_ARB_create_context_profile"), "no WGL_ARB_create_context_profile is refused");
    caps = enough();
    caps.pixel_format = false;
    check(refused_for(caps, "pixel format"), "no usable pixel format is refused");
    caps = enough();
    caps.missing_function = "glBindVertexArray";
    check(refused_for(caps, "glBindVertexArray"), "a function the driver does not give is refused by name");

    check(gl_has_extension("WGL_A WGL_ARB_create_context_profile", "WGL_ARB_create_context_profile"),
          "an extension at the end of the list is found");
    check(!gl_has_extension("WGL_A WGL_ARB_create_context_profile", "WGL_ARB_create_context"),
          "a longer extension's name is not the shorter one");
    check(gl_has_extension("WGL_ARB_create_context_profile WGL_ARB_create_context", "WGL_ARB_create_context"),
          "an extension after a longer one of its name is found");
    check(!gl_has_extension(nullptr, "WGL_ARB_create_context"), "no list has no extension");
}

void gl_needs_checks(void)
{
    window_checks();
    char why[GL_LACK_BYTES] = "";
    GlCaps caps = enough();
    check(!gl_lacks(&caps, why, sizeof why), "a GL that just meets every need draws the world");
    caps.major = 5;
    caps.minor = 0;
    check(!gl_lacks(&caps, why, sizeof why), "a newer major version draws the world");

    caps = enough();
    caps.minor = GL_NEEDS_MINOR - 1;
    check(refused_for(caps, "OpenGL 4.3"), "an older version is refused");
    caps = enough();
    caps.major = 0;
    caps.minor = 0;
    check(refused_for(caps, "OpenGL 4.3"), "no context at all is refused");
    caps = enough();
    caps.vertex_blocks--;
    check(refused_for(caps, "vertex shader"), "too few vertex storage blocks are refused");
    caps = enough();
    caps.fragment_blocks--;
    check(refused_for(caps, "fragment shader"), "too few fragment storage blocks are refused");
    caps = enough();
    caps.bindings--;
    check(refused_for(caps, "bindings"), "too few storage bindings are refused");
    caps = enough();
    caps.vertex_components--;
    check(refused_for(caps, "uniform components in a vertex"), "too few vertex uniform components are refused");
    caps = enough();
    caps.fragment_components--;
    check(refused_for(caps, "uniform components in a fragment"), "too few fragment uniform components are refused");
}
