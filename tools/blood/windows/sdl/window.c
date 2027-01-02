#include <SDL3/SDL.h>
#include <stdint.h>
#include <stdio.h>

typedef const unsigned char *(SDLCALL *get_string)(unsigned int);

/* Makes a context and writes what came of it. Where WGL cannot ask for a version, SDL hands back whatever
   the machine has and reports success, so what came is held against `major`.`minor`; 0.0 asks for none. */
static void context(SDL_Window *window, const char *asked, int major, int minor, char *out, size_t cap)
{
    const size_t used = SDL_strlen(out);
    SDL_GLContext made = SDL_GL_CreateContext(window);
    if (made == nullptr) {
        snprintf(out + used, cap - used, "context %s: refused: %s\n", asked, SDL_GetError());
        return;
    }
    const get_string name = (get_string)SDL_GL_GetProcAddress("glGetString");
    constexpr unsigned int gl_renderer = 0x1F01, gl_version = 0x1F02;
    const char *version = (const char *)name(gl_version);
    int got_major = 0, got_minor = 0;
    SDL_sscanf(version, "%d.%d", &got_major, &got_minor);
    const bool less = got_major < major || (got_major == major && got_minor < minor);
    snprintf(out + used, cap - used, "context %s: %sOpenGL %s on %s\n", asked, less ? "the machine gave less: " : "",
             version, (const char *)name(gl_renderer));
    SDL_GL_DestroyContext(made);
}

/* Opens a hidden window and asks for the OpenGL context mork needs, then for whatever there is.
   Writes what happened into `out` and returns its length; `*opened` says whether the window did. */
size_t probe_window(uint8_t *bytes, size_t cap, bool *opened)
{
    char *out = (char *)bytes;
    out[0] = '\0';
    *opened = false;
    if (!SDL_Init(SDL_INIT_VIDEO)) {
        snprintf(out, cap, "SDL_Init refused: %s\n", SDL_GetError());
        return SDL_strlen(out);
    }
    SDL_GL_SetAttribute(SDL_GL_CONTEXT_MAJOR_VERSION, 4);
    SDL_GL_SetAttribute(SDL_GL_CONTEXT_MINOR_VERSION, 3);
    SDL_GL_SetAttribute(SDL_GL_CONTEXT_PROFILE_MASK, SDL_GL_CONTEXT_PROFILE_CORE);
    SDL_Window *window = SDL_CreateWindow("probe", 320, 200, SDL_WINDOW_HIDDEN | SDL_WINDOW_OPENGL);
    if (window == nullptr) {
        snprintf(out, cap, "window refused: %s\n", SDL_GetError());
    } else {
        const int version = SDL_GetVersion();
        snprintf(out, cap, "SDL %d.%d.%d, video driver %s, hidden window opened\n", SDL_VERSIONNUM_MAJOR(version),
                 SDL_VERSIONNUM_MINOR(version), SDL_VERSIONNUM_MICRO(version), SDL_GetCurrentVideoDriver());
        *opened = true;
        context(window, "4.3 core", 4, 3, out, cap);
        SDL_GL_ResetAttributes();
        context(window, "of any kind", 0, 0, out, cap);
        SDL_DestroyWindow(window);
    }
    SDL_Quit();
    return SDL_strlen(out);
}
