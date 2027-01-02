/* Draws a capture (README.md) with OpenGL and nothing of the client's renderer, compares its
   picture with the one the client saved, and plays the flight, printing what each frame cost. It is
   what the port's window is measured against, so it makes the client's GL calls, in its order.
   The client's cull is compiled in: its runs are checked against the captured ones.

   replay <capture folder> <output folder> [--wrong <uniform>] [--without <program>]
          [--unlit <program>] [--unpaced]
   replay --compare <a.png> <b.png>

   --wrong sets one uniform wrongly, --without leaves out a program's draw and --unlit gives a
   program no carried light: each shows whether the comparison sees that part. The frames are paced
   by the display, as the port's window is when it is timed; --unpaced does not wait for it. */

/* The thread's CPU clock and strdup. */
#define _POSIX_C_SOURCE 200809L
#define GL_GLEXT_PROTOTYPES

#include <GL/gl.h>
#include <GL/glext.h>
#include <GL/glx.h>
#include <GL/glxext.h>
#include <X11/Xlib.h>
#include <inttypes.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include "mork_core.h"
#include "png.h"
#include "terrain_cull.h"

/* Written before the first comparison: the same shaders get the same numbers. */
constexpr int MOST_APART = 2;
constexpr uint32_t SHOT_EVERY = 100;
/* The client's pipelines, in its order, and the order it draws them in (terrain.c). */
enum { PLAIN, CRACKED, LADDERS, TRIM, CRACKED_TRIM, PROGRAMS };
static const char *const PROGRAM_NAMES[PROGRAMS] = {
    "terrain_plain", "terrain_cracked", "terrain_ladders", "terrain_trim", "terrain_cracked_trim",
};
static const int DRAW_ORDER[PROGRAMS] = { CRACKED_TRIM, TRIM, CRACKED, PLAIN, LADDERS };
/* The storage buffers' bindings, which the shaders name. */
enum { QUADS_AT, HEADERS_AT, DRAWN_AT, CARRIED_AT, BEAMS_AT, GRIDS_AT };
/* sokol's transient buffers keep a slot for each frame in flight and take them in turn. */
constexpr int SLOTS_IN_FLIGHT = 2;

typedef struct Setup {
    uint32_t magic;
    uint32_t version;
    uint32_t render_width, render_height;
    uint32_t window_width, window_height;
    uint32_t page_count, page_quads, quad_words, run_quads, header_ints;
    uint32_t sector_capacity;
    uint32_t light_slots, light_bytes;
    uint32_t block_kinds, trim_colours, crack_stages;
    uint32_t crack_grids, crack_grid_words;
    uint32_t crack_side, crack_layers;
    uint32_t frames;
    float letterbox[3];
} Setup;

/* A frame of frames.bin, whose blocks are the bytes the client gives its uniforms from. */
typedef struct Frame {
    float aspect;
    Camera camera;
    float clear[4];
    const uint8_t *placement, *light, *sky, *carried, *beam;
    uint32_t counts[PROGRAMS];
    const uint32_t *runs[PROGRAMS];
} Frame;

/* A file in memory and how far it has been read. */
typedef struct Reader {
    const char *name;
    uint8_t *data;
    size_t size, at;
} Reader;

static Setup setup;

[[noreturn]] [[gnu::format(printf, 1, 2)]] static void die(const char *format, ...)
{
    va_list args;
    va_start(args, format);
    fputs("replay: ", stderr);
    vfprintf(stderr, format, args);
    fputc('\n', stderr);
    va_end(args);
    exit(1);
}

static void *room(size_t bytes)
{
    void *memory = calloc(1, bytes > 0 ? bytes : 1);
    if (memory == nullptr) {
        die("no memory for %zu bytes", bytes);
    }
    return memory;
}

static Reader read_whole(const char *path)
{
    FILE *file = fopen(path, "rb");
    if (file == nullptr || fseek(file, 0, SEEK_END) != 0) {
        die("cannot read %s", path);
    }
    long size = ftell(file);
    if (size < 0 || fseek(file, 0, SEEK_SET) != 0) {
        die("cannot read %s", path);
    }
    Reader reader = { .name = strdup(path), .data = room((size_t)size + 1), .size = (size_t)size };
    if (fread(reader.data, 1, reader.size, file) != reader.size) {
        die("cannot read %s", path);
    }
    fclose(file);
    return reader;
}

static Reader read_in(const char *dir, const char *name)
{
    char path[4096];
    snprintf(path, sizeof path, "%s/%s", dir, name);
    return read_whole(path);
}

static const uint8_t *take(Reader *reader, size_t bytes)
{
    if (bytes > reader->size - reader->at) {
        die("%s ends short", reader->name);
    }
    const uint8_t *data = reader->data + reader->at;
    reader->at += bytes;
    return data;
}

static uint32_t take_u32(Reader *reader)
{
    uint32_t value;
    memcpy(&value, take(reader, sizeof value), sizeof value);
    return value;
}

/* The bytes of a file that holds one thing of a size the setup says. */
static const uint8_t *exactly(const char *dir, const char *name, size_t bytes)
{
    Reader reader = read_in(dir, name);
    if (reader.size != bytes) {
        die("%s holds %zu bytes, not %zu", reader.name, reader.size, bytes);
    }
    return reader.data;
}

/* ---- The picture ---- */

static uint32_t be32(const uint8_t *at)
{
    return (uint32_t)at[0] << 24 | (uint32_t)at[1] << 16 | (uint32_t)at[2] << 8 | at[3];
}

/* The RGB pixels, top row first, of a PNG as the client writes one: 8 bits, no filter, stored
   blocks. */
static uint8_t *read_png(const char *path, int *width, int *height)
{
    Reader file = read_whole(path);
    take(&file, 8);
    uint8_t *stream = room(file.size);
    size_t stream_size = 0;
    for (;;) {
        uint32_t count = be32(take(&file, 4));
        const uint8_t *type = take(&file, 4);
        const uint8_t *data = take(&file, count);
        take(&file, 4);
        if (memcmp(type, "IHDR", 4) == 0) {
            *width = (int)be32(data);
            *height = (int)be32(data + 4);
            if (data[8] != 8 || data[9] != 2 || *width <= 0 || *height <= 0 || *width > 1 << 14 || *height > 1 << 14) {
                die("%s is no 8-bit RGB picture of a sane size", path);
            }
        } else if (memcmp(type, "IDAT", 4) == 0) {
            memcpy(stream + stream_size, data, count);
            stream_size += count;
        } else if (memcmp(type, "IEND", 4) == 0) {
            break;
        }
    }
    size_t row = (size_t)*width * 3 + 1;
    uint8_t *raw = room(row * (size_t)*height);
    Reader zlib = { .name = path, .data = stream, .size = stream_size };
    take(&zlib, 2);
    size_t filled = 0;
    for (bool last = false; !last;) {
        const uint8_t *head = take(&zlib, 5);
        if ((head[0] >> 1 & 3) != 0) {
            die("%s is compressed, which the client does not do", path);
        }
        last = (head[0] & 1) != 0;
        size_t count = (size_t)head[1] | (size_t)head[2] << 8;
        if (count > row * (size_t)*height - filled) {
            die("%s holds more than its picture", path);
        }
        memcpy(raw + filled, take(&zlib, count), count);
        filled += count;
    }
    if (filled != row * (size_t)*height) {
        die("%s holds less than its picture", path);
    }
    uint8_t *pixels = room((size_t)*width * (size_t)*height * 3);
    for (int y = 0; y < *height; y++) {
        if (raw[row * (size_t)y] != 0) {
            die("%s has filtered rows, which the client does not write", path);
        }
        memcpy(pixels + (size_t)y * (size_t)*width * 3, raw + row * (size_t)y + 1, (size_t)*width * 3);
    }
    free(raw);
    free(stream);
    free(file.data);
    return pixels;
}

typedef struct Apart {
    int most;
    size_t over, differing;
} Apart;

static void apart_by(Apart *apart, const uint8_t *a, const uint8_t *b)
{
    int most = 0;
    for (int channel = 0; channel < 3; channel++) {
        int d = abs((int)a[channel] - (int)b[channel]);
        most = d > most ? d : most;
    }
    apart->most = most > apart->most ? most : apart->most;
    apart->over += most > MOST_APART;
    apart->differing += most > 0;
}

static int compare_files(const char *a, const char *b)
{
    int aw, ah, bw, bh;
    uint8_t *ap = read_png(a, &aw, &ah), *bp = read_png(b, &bw, &bh);
    if (aw != bw || ah != bh) {
        die("%s is %dx%d, %s %dx%d", a, aw, ah, b, bw, bh);
    }
    Apart apart = {};
    for (size_t at = 0; at < (size_t)aw * (size_t)ah; at++) {
        apart_by(&apart, ap + at * 3, bp + at * 3);
    }
    printf("largest difference %d of 255, %zu pixels differ, %zu by more than %d\n", apart.most, apart.differing,
           apart.over, MOST_APART);
    return apart.most > MOST_APART;
}

/* ---- The GL ---- */

static void gl_check(const char *after)
{
    GLenum error = glGetError();
    if (error != GL_NO_ERROR) {
        die("GL error 0x%x after %s", (unsigned)error, after);
    }
}

static Display *display;
static Window window;

static void make_context(int width, int height)
{
    display = XOpenDisplay(nullptr);
    if (display == nullptr) {
        die("no X display: run it under xvfb-run, as replay.sh does");
    }
    const int wanted[] = { GLX_X_RENDERABLE, True, GLX_DRAWABLE_TYPE, GLX_WINDOW_BIT, GLX_RENDER_TYPE, GLX_RGBA_BIT,
                           GLX_RED_SIZE, 8, GLX_GREEN_SIZE, 8, GLX_BLUE_SIZE, 8, GLX_ALPHA_SIZE, 8,
                           GLX_DEPTH_SIZE, 24, GLX_STENCIL_SIZE, 8, GLX_DOUBLEBUFFER, True, None };
    int count = 0;
    GLXFBConfig *configs = glXChooseFBConfig(display, DefaultScreen(display), wanted, &count);
    if (configs == nullptr || count == 0) {
        die("no framebuffer configuration");
    }
    XVisualInfo *visual = glXGetVisualFromFBConfig(display, configs[0]);
    if (visual == nullptr) {
        die("no visual");
    }
    Window root = RootWindow(display, visual->screen);
    XSetWindowAttributes attributes = { .colormap = XCreateColormap(display, root, visual->visual, AllocNone) };
    window = XCreateWindow(display, root, 0, 0, (unsigned)width, (unsigned)height, 0, visual->depth, InputOutput,
                           visual->visual, CWColormap, &attributes);
    XStoreName(display, window, "mork replay");
    XMapWindow(display, window);
    XSync(display, False);
    union {
        void (*any)(void);
        PFNGLXCREATECONTEXTATTRIBSARBPROC create;
    } proc = { .any = glXGetProcAddressARB((const GLubyte *)"glXCreateContextAttribsARB") };
    if (proc.any == nullptr) {
        die("no glXCreateContextAttribsARB");
    }
    const int version[] = { GLX_CONTEXT_MAJOR_VERSION_ARB, 4, GLX_CONTEXT_MINOR_VERSION_ARB, 3,
                            GLX_CONTEXT_PROFILE_MASK_ARB, GLX_CONTEXT_CORE_PROFILE_BIT_ARB, None };
    GLXContext context = proc.create(display, configs[0], nullptr, True, version);
    if (context == nullptr || !glXMakeCurrent(display, window, context)) {
        die("no OpenGL 4.3 core context");
    }
    printf("gpu vendor %s | renderer %s | version %s\n", (const char *)glGetString(GL_VENDOR),
           (const char *)glGetString(GL_RENDERER), (const char *)glGetString(GL_VERSION));
    XFree(visual);
    XFree(configs);
}

/* Refreshes of the display a swap: as asked for, and as in force, -1 where nothing tells it. */
static unsigned swap_asked = 1;
static int swap_in_force = -1;

static void print_swap_interval(void)
{
    if (swap_in_force < 0) {
        printf("swap interval: NOT KNOWN, %u asked: no extension sets or tells it\n", swap_asked);
    } else if ((unsigned)swap_in_force != swap_asked) {
        printf("swap interval: %d in force, NOT the %u asked\n", swap_in_force, swap_asked);
    } else {
        printf("swap interval: %d in force, as asked\n", swap_in_force);
    }
}

/* Asks for the swap interval and reads back what is then in force, which Mesa's `vblank_mode`
   variable may hold to something else. */
static void set_swap_interval(void)
{
    const char *extensions = glXQueryExtensionsString(display, DefaultScreen(display));
    union {
        void (*any)(void);
        PFNGLXSWAPINTERVALMESAPROC set;
        PFNGLXGETSWAPINTERVALMESAPROC get;
        PFNGLXSWAPINTERVALEXTPROC set_ext;
    } proc;
    if (strstr(extensions, "GLX_MESA_swap_control") != nullptr) {
        proc.any = glXGetProcAddressARB((const GLubyte *)"glXSwapIntervalMESA");
        proc.set(swap_asked);
        proc.any = glXGetProcAddressARB((const GLubyte *)"glXGetSwapIntervalMESA");
        swap_in_force = proc.get();
    } else if (strstr(extensions, "GLX_EXT_swap_control") != nullptr) {
        proc.any = glXGetProcAddressARB((const GLubyte *)"glXSwapIntervalEXT");
        proc.set_ext(display, window, (int)swap_asked);
        unsigned in_force = 0;
        glXQueryDrawable(display, window, GLX_SWAP_INTERVAL_EXT, &in_force);
        swap_in_force = (int)in_force;
    }
    print_swap_interval();
}

/* The programs left out of the draw and given no carried light, PROGRAMS for none. */
static int without = PROGRAMS, unlit = PROGRAMS;

static int program_named(const char *name)
{
    for (int program = 0; program < PROGRAMS; program++) {
        if (strcmp(name, PROGRAM_NAMES[program]) == 0) {
            return program;
        }
    }
    die("no program is named %s", name);
}

static GLuint make_stage(const char *dir, const char *name, GLenum stage, const char *ending)
{
    char file[256];
    snprintf(file, sizeof file, "program_%s.%s.glsl", name, ending);
    Reader source = read_in(dir, file);
    GLuint shader = glCreateShader(stage);
    const GLchar *text = (const GLchar *)source.data;
    GLint length = (GLint)source.size;
    glShaderSource(shader, 1, &text, &length);
    glCompileShader(shader);
    GLint compiled = GL_FALSE;
    glGetShaderiv(shader, GL_COMPILE_STATUS, &compiled);
    if (!compiled) {
        char log[4096];
        glGetShaderInfoLog(shader, sizeof log, nullptr, log);
        die("%s: %s", file, log);
    }
    free(source.data);
    return shader;
}

static GLuint make_program(const char *dir, const char *name)
{
    GLuint program = glCreateProgram();
    GLuint vertex = make_stage(dir, name, GL_VERTEX_SHADER, "vert");
    GLuint fragment = make_stage(dir, name, GL_FRAGMENT_SHADER, "frag");
    glAttachShader(program, vertex);
    glAttachShader(program, fragment);
    glLinkProgram(program);
    GLint linked = GL_FALSE;
    glGetProgramiv(program, GL_LINK_STATUS, &linked);
    if (!linked) {
        char log[4096];
        glGetProgramInfoLog(program, sizeof log, nullptr, log);
        die("%s: %s", name, log);
    }
    glDeleteShader(vertex);
    glDeleteShader(fragment);
    return program;
}

/* A storage buffer as the client makes one, and what is written to it through. */
typedef struct Buffer {
    GLuint storage;
    GLuint staging[SLOTS_IN_FLIGHT];
    size_t bytes;
    int slot;
    uint32_t written_in;
} Buffer;

static Buffer make_buffer(size_t bytes)
{
    Buffer buffer = { .bytes = bytes, .written_in = UINT32_MAX };
    glGenBuffers(1, &buffer.storage);
    glBindBuffer(GL_SHADER_STORAGE_BUFFER, buffer.storage);
    glBufferData(GL_SHADER_STORAGE_BUFFER, (GLsizeiptr)bytes, nullptr, GL_DYNAMIC_COPY);
    glGenBuffers(SLOTS_IN_FLIGHT, buffer.staging);
    for (int slot = 0; slot < SLOTS_IN_FLIGHT; slot++) {
        glBindBuffer(GL_COPY_READ_BUFFER, buffer.staging[slot]);
        glBufferData(GL_COPY_READ_BUFFER, (GLsizeiptr)bytes, nullptr, GL_STREAM_DRAW);
    }
    gl_check("making a buffer");
    return buffer;
}

/* Writes `region`'s bytes at `offset` to the staging slot of `frame`. */
static void stage(Buffer *buffer, uint32_t frame, const void *region, size_t offset, size_t bytes)
{
    if (buffer->written_in != frame) {
        buffer->written_in = frame;
        buffer->slot = (buffer->slot + 1) % SLOTS_IN_FLIGHT;
    }
    glBindBuffer(GL_COPY_READ_BUFFER, buffer->staging[buffer->slot]);
    glBufferSubData(GL_COPY_READ_BUFFER, (GLintptr)offset, (GLsizeiptr)bytes, (const uint8_t *)region + offset);
}

static void copy(const Buffer *buffer, size_t offset, size_t bytes)
{
    glBindBuffer(GL_COPY_READ_BUFFER, buffer->staging[buffer->slot]);
    glBindBuffer(GL_COPY_WRITE_BUFFER, buffer->storage);
    glCopyBufferSubData(GL_COPY_READ_BUFFER, GL_COPY_WRITE_BUFFER, (GLintptr)offset, (GLintptr)offset,
                        (GLsizeiptr)bytes);
}

/* ---- The uniforms ---- */

typedef enum Block { PLACEMENT, LIGHT, SKY, CARRIED, BEAM, CRACKS, PAINT, TRIMS, BLOCKS } Block;
typedef enum Kind { FLOAT4, INT4, MAT4 } Kind;
typedef struct Uniform {
    const char *name;
    Block block;
    size_t offset;
    Kind kind;
    GLsizei count;
} Uniform;

constexpr size_t UNIFORMS = 24;
static Uniform uniforms[UNIFORMS];

/* Every uniform of the blocks, at its place in its block's bytes. */
static void lay_out_uniforms(void)
{
    size_t lights = setup.light_slots, kinds = setup.block_kinds;
    GLsizei n = (GLsizei)lights;
    const Uniform all[UNIFORMS] = {
        { "view_proj", PLACEMENT, 0, MAT4, 1 },
        { "eye_chunk", PLACEMENT, 64, INT4, 1 },
        { "eye_offset", PLACEMENT, 80, FLOAT4, 1 },
        { "fog", LIGHT, 0, FLOAT4, 1 },
        { "curve", LIGHT, 16, FLOAT4, 1 },
        { "faces", LIGHT, 32, FLOAT4, 2 },
        { "sky", SKY, 0, FLOAT4, 1 },
        { "sky_light", SKY, 16, FLOAT4, 1 },
        { "carried_eye", CARRIED, 0, FLOAT4, 1 },
        { "carried_count", CARRIED, 16, INT4, 1 },
        { "carried_at", CARRIED, 32, INT4, n },
        { "carried_colour", CARRIED, 32 + 16 * lights, FLOAT4, n },
        { "carried_reach", CARRIED, 32 + 32 * lights, FLOAT4, n },
        { "beam_count", BEAM, 0, INT4, 1 },
        { "beam_eye", BEAM, 16, FLOAT4, n },
        { "beam_look", BEAM, 16 + 16 * lights, FLOAT4, n },
        { "beam_frame", BEAM, 16 + 32 * lights, INT4, n },
        { "beam_origin", BEAM, 16 + 48 * lights, INT4, n },
        { "beam_colour", BEAM, 16 + 64 * lights, FLOAT4, n },
        { "crack_colour", CRACKS, 0, FLOAT4, 1 },
        { "crack_stages", CRACKS, 16, FLOAT4, (GLsizei)setup.crack_stages },
        { "colours", PAINT, 0, FLOAT4, (GLsizei)kinds },
        { "dirts", PAINT, 16 * kinds, FLOAT4, (GLsizei)kinds },
        { "trim_colours", TRIMS, 0, FLOAT4, (GLsizei)setup.trim_colours },
    };
    memcpy(uniforms, all, sizeof uniforms);
}

/* The uniform named `wrong` gets the first three numbers of each of its vectors times 0.9, or less
   one for integers: one channel alone can go unseen under a light that has little of it. */
static const char *wrong;

static void set_uniform(GLint location, const Uniform *uniform, const uint8_t *block)
{
    const void *data = block + uniform->offset;
    static uint32_t bent[4096];
    if (wrong != nullptr && strcmp(wrong, uniform->name) == 0) {
        size_t words = (size_t)uniform->count * (uniform->kind == MAT4 ? 16 : 4);
        memcpy(bent, data, words * 4);
        for (size_t at = 0; at < words; at++) {
            if (at % 4 == 3) {
                continue;
            }
            if (uniform->kind == INT4) {
                bent[at] -= 1;
            } else {
                float value;
                memcpy(&value, &bent[at], sizeof value);
                value *= 0.9f;
                memcpy(&bent[at], &value, sizeof value);
            }
        }
        data = bent;
    }
    switch (uniform->kind) {
    case FLOAT4:
        glUniform4fv(location, uniform->count, data);
        break;
    case INT4:
        glUniform4iv(location, uniform->count, data);
        break;
    case MAT4:
        glUniformMatrix4fv(location, uniform->count, GL_FALSE, data);
        break;
    }
}

/* ---- Timing ---- */

static uint64_t cpu_ns(void)
{
    struct timespec now;
    clock_gettime(CLOCK_THREAD_CPUTIME_ID, &now);
    return (uint64_t)now.tv_sec * 1000000000u + (uint64_t)now.tv_nsec;
}

enum { CULL, UPLOAD, DRAWS, GPU_TERRAIN, GPU_WINDOW, TIMES };
static const char *const TIME_NAMES[TIMES] = { "cull", "upload", "draw calls", "gpu terrain", "gpu window pass" };

static int by_value(const void *a, const void *b)
{
    uint64_t x = *(const uint64_t *)a, y = *(const uint64_t *)b;
    return (x > y) - (x < y);
}

static void summarise(uint64_t *const times[TIMES], uint32_t from, uint32_t frames)
{
    uint32_t count = frames - from;
    printf("frames %" PRIu32 " to %" PRIu32 ", microseconds: median, 99th of 100, least, most\n", from, frames - 1);
    uint64_t *sorted = room(count * sizeof *sorted);
    for (int what = 0; what < TIMES; what++) {
        memcpy(sorted, times[what] + from, count * sizeof *sorted);
        qsort(sorted, count, sizeof *sorted, by_value);
        printf("  %-16s %10.1f %10.1f %10.1f %10.1f\n", TIME_NAMES[what], (double)sorted[(count - 1) / 2] / 1000,
               (double)sorted[(count * 99 + 99) / 100 - 1] / 1000, (double)sorted[0] / 1000,
               (double)sorted[count - 1] / 1000);
    }
    free(sorted);
}

/* ---- The frame ---- */

static int by_page(const void *a, const void *b)
{
    uint32_t x = *(const uint32_t *)a, y = *(const uint32_t *)b;
    return (x > y) - (x < y);
}

static void read_frame(Reader *frames, uint32_t at, Frame *frame)
{
    if (take_u32(frames) != at) {
        die("%s: frame %" PRIu32 " is not where it should be", frames->name, at);
    }
    memcpy(&frame->aspect, take(frames, 4), 4);
    memcpy(&frame->camera, take(frames, sizeof frame->camera), sizeof frame->camera);
    memcpy(frame->clear, take(frames, sizeof frame->clear), sizeof frame->clear);
    frame->placement = take(frames, 96);
    frame->light = take(frames, 64);
    frame->sky = take(frames, 32);
    frame->carried = take(frames, 32 + 48 * (size_t)setup.light_slots);
    frame->beam = take(frames, 16 + 80 * (size_t)setup.light_slots);
    memcpy(frame->counts, take(frames, sizeof frame->counts), sizeof frame->counts);
    for (int list = 0; list < PROGRAMS; list++) {
        frame->runs[list] = (const uint32_t *)(const void *)take(frames, (size_t)frame->counts[list] * 4);
    }
}

/* The RGBA pixels, bottom row first, of the bound framebuffer. */
static void read_back(uint8_t *pixels, int width, int height)
{
    glPixelStorei(GL_PACK_ALIGNMENT, 1);
    glReadPixels(0, 0, width, height, GL_RGBA, GL_UNSIGNED_BYTE, pixels);
}

int main(int argc, char *argv[])
{
    if (argc == 4 && strcmp(argv[1], "--compare") == 0) {
        return compare_files(argv[2], argv[3]);
    }
    bool usage = argc < 3;
    for (int i = 3; i < argc; i++) {
        if (strcmp(argv[i], "--unpaced") == 0) {
            swap_asked = 0;
        } else if (strcmp(argv[i], "--wrong") == 0 && i + 1 < argc) {
            wrong = argv[++i];
        } else if (strcmp(argv[i], "--without") == 0 && i + 1 < argc) {
            without = program_named(argv[++i]);
            printf("without %s\n", PROGRAM_NAMES[without]);
        } else if (strcmp(argv[i], "--unlit") == 0 && i + 1 < argc) {
            unlit = program_named(argv[++i]);
            printf("with no carried light for %s\n", PROGRAM_NAMES[unlit]);
        } else {
            usage = true;
        }
    }
    if (usage) {
        die("usage: replay <capture folder> <output folder> [--wrong <uniform>] [--without <program>] "
            "[--unlit <program>] [--unpaced] | replay --compare <a.png> <b.png>");
    }
    const char *dir = argv[1], *out = argv[2];

    memcpy(&setup, exactly(dir, "setup.bin", sizeof setup), sizeof setup);
    if (setup.magic != 0x50434b4d || setup.version != 1) {
        die("%s is no capture of this layout", dir);
    }
    /* The cull compiled in was built for these. */
    if (setup.page_quads != MORK_PAGE_QUADS || setup.quad_words != MORK_QUAD_WORDS || setup.run_quads != MORK_RUN_QUADS
        || setup.header_ints != TERRAIN_HEADER_INTS) {
        die("the capture's pages are not the ones this cull lists");
    }
    lay_out_uniforms();
    if (wrong != nullptr) {
        bool known = false;
        for (size_t at = 0; at < UNIFORMS; at++) {
            known = known || strcmp(wrong, uniforms[at].name) == 0;
        }
        if (!known) {
            die("no uniform is named %s", wrong);
        }
        printf("with %s set wrongly\n", wrong);
    }

    int width = (int)setup.render_width, height = (int)setup.render_height;
    int window_width = (int)setup.window_width, window_height = (int)setup.window_height;
    make_context(window_width, window_height);
    set_swap_interval();

    /* One vertex array with no attribute, as every draw reads storage buffers alone. */
    GLuint vertex_array;
    glGenVertexArrays(1, &vertex_array);
    glBindVertexArray(vertex_array);
    glPixelStorei(GL_UNPACK_ALIGNMENT, 1);

    GLuint programs[PROGRAMS], blit = make_program(dir, "window");
    static GLint locations[PROGRAMS][UNIFORMS];
    for (int program = 0; program < PROGRAMS; program++) {
        programs[program] = make_program(dir, PROGRAM_NAMES[program]);
        glUseProgram(programs[program]);
        for (size_t at = 0; at < UNIFORMS; at++) {
            locations[program][at] = glGetUniformLocation(programs[program], uniforms[at].name);
        }
        /* The cracks' lines are read from unit 0, which the programs that have none ignore. */
        glUniform1i(glGetUniformLocation(programs[program], "crack_faces"), 0);
    }
    glUseProgram(blit);
    glUniform1i(glGetUniformLocation(blit, "world"), 0);
    gl_check("the programs");

    size_t pages = setup.page_count;
    size_t page_bytes = (size_t)setup.page_quads * setup.quad_words * 4;
    size_t header_bytes = (size_t)setup.header_ints * 4;
    size_t listed_bytes = pages * (setup.page_quads / setup.run_quads) * 4;
    size_t grids_bytes = (size_t)setup.crack_grids * setup.crack_grid_words * 4;
    size_t light_bytes = setup.light_bytes;
    Buffer quads = make_buffer(pages * page_bytes);
    Buffer headers = make_buffer(pages * header_bytes);
    Buffer drawn[PROGRAMS];
    for (int list = 0; list < PROGRAMS; list++) {
        drawn[list] = make_buffer(listed_bytes);
    }
    Buffer carried = make_buffer(setup.light_slots * light_bytes);
    Buffer grids = make_buffer(grids_bytes);
    /* No beam is listed, so what stands at the beams' binding is not read. */
    Buffer boxes = make_buffer(16);

    GLuint crack_faces, crack_sampler;
    glGenTextures(1, &crack_faces);
    glBindTexture(GL_TEXTURE_2D_ARRAY, crack_faces);
    GLsizei side = (GLsizei)setup.crack_side, layers = (GLsizei)setup.crack_layers;
    glTexStorage3D(GL_TEXTURE_2D_ARRAY, 1, GL_RGBA8, side, side, layers);
    glTexParameteri(GL_TEXTURE_2D_ARRAY, GL_TEXTURE_MAX_LEVEL, 0);
    glTexSubImage3D(GL_TEXTURE_2D_ARRAY, 0, 0, 0, 0, side, side, layers, GL_RGBA, GL_UNSIGNED_BYTE,
                    exactly(dir, "crack_faces.bin", (size_t)side * (size_t)side * (size_t)layers * 4));
    glGenSamplers(1, &crack_sampler);
    glSamplerParameteri(crack_sampler, GL_TEXTURE_MIN_FILTER, GL_LINEAR_MIPMAP_NEAREST);
    glSamplerParameteri(crack_sampler, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
    glSamplerParameteri(crack_sampler, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    glSamplerParameteri(crack_sampler, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);

    GLuint world, colour, depth, sampler;
    glGenTextures(1, &colour);
    glBindTexture(GL_TEXTURE_2D, colour);
    glTexStorage2D(GL_TEXTURE_2D, 1, GL_RGBA8, width, height);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAX_LEVEL, 0);
    glGenTextures(1, &depth);
    glBindTexture(GL_TEXTURE_2D, depth);
    glTexStorage2D(GL_TEXTURE_2D, 1, GL_DEPTH_COMPONENT32F, width, height);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAX_LEVEL, 0);
    glGenFramebuffers(1, &world);
    glBindFramebuffer(GL_FRAMEBUFFER, world);
    glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, colour, 0);
    glFramebufferTexture2D(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_TEXTURE_2D, depth, 0);
    if (glCheckFramebufferStatus(GL_FRAMEBUFFER) != GL_FRAMEBUFFER_COMPLETE) {
        die("the world's target is not complete");
    }
    glGenSamplers(1, &sampler);
    glSamplerParameteri(sampler, GL_TEXTURE_MIN_FILTER, GL_LINEAR_MIPMAP_NEAREST);
    glSamplerParameteri(sampler, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
    glSamplerParameteri(sampler, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    glSamplerParameteri(sampler, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
    gl_check("the textures");

    const uint8_t *fixed[BLOCKS] = {};
    fixed[CRACKS] = exactly(dir, "cracks.bin", 16 + 16 * (size_t)setup.crack_stages);
    fixed[PAINT] = exactly(dir, "paint.bin", 32 * (size_t)setup.block_kinds);
    fixed[TRIMS] = exactly(dir, "trim.bin", 16 * (size_t)setup.trim_colours);
    const uint8_t *grid_words = exactly(dir, "crack_grids.bin", grids_bytes);
    Reader terrain_file = read_in(dir, "terrain.bin");
    Reader lights_file = read_in(dir, "lights.bin");
    Reader frames_file = read_in(dir, "frames.bin");

    /* The terrain as the core holds it for the client, kept up frame by frame. */
    int32_t *page_headers = room(pages * header_bytes);
    uint32_t *page_words = room(pages * page_bytes);
    uint32_t *next_live = room(pages * sizeof *next_live);
    MorkTerrainSector *sectors = room((size_t)setup.sector_capacity * sizeof *sectors);
    uint32_t *dirty = room(pages * sizeof *dirty);
    uint32_t *sorted = room(pages * sizeof *sorted);
    uint8_t *light_grids = room(setup.light_slots * light_bytes);
    static TerrainCull cull;
    if (!terrain_cull_init(&cull, setup.page_count, setup.sector_capacity)) {
        die("the cull has no memory");
    }

    uint32_t frames = setup.frames;
    uint64_t *times[TIMES];
    for (int what = 0; what < TIMES; what++) {
        times[what] = room(frames * sizeof **times);
    }
    GLuint (*queries)[4] = room(frames * sizeof *queries);
    glGenQueries((GLsizei)(frames * 4), &queries[0][0]);
    uint8_t *shown = room((size_t)width * (size_t)height * 4);
    uint8_t *windowed = room((size_t)window_width * (size_t)window_height * 4);
    int red = 0;
    /* What the capture exercises: a program that draws no run, or a light never listed, is not
       compared by its picture. */
    uint64_t runs_drawn[PROGRAMS] = {};
    int32_t most_lights = 0;

    for (uint32_t at = 0; at < frames; at++) {
        /* What changed in the terrain. */
        if (take_u32(&terrain_file) != at) {
            die("%s: frame %" PRIu32 " is not where it should be", terrain_file.name, at);
        }
        uint32_t changed = take_u32(&terrain_file);
        uint32_t sector_count = take_u32(&terrain_file);
        uint32_t live_count = take_u32(&terrain_file);
        bool next_written = take_u32(&terrain_file) != 0;
        if (changed > pages || sector_count > setup.sector_capacity) {
            die("%s: frame %" PRIu32 " holds more than was made room for", terrain_file.name, at);
        }
        memcpy(dirty, take(&terrain_file, (size_t)changed * 4), (size_t)changed * 4);
        const uint8_t *new_headers = take(&terrain_file, changed * header_bytes);
        const uint8_t *new_pages = take(&terrain_file, changed * page_bytes);
        for (uint32_t i = 0; i < changed; i++) {
            if (dirty[i] >= pages) {
                die("%s: page %" PRIu32 " is past the last", terrain_file.name, dirty[i]);
            }
            memcpy((uint8_t *)page_headers + dirty[i] * header_bytes, new_headers + i * header_bytes, header_bytes);
            memcpy((uint8_t *)page_words + dirty[i] * page_bytes, new_pages + i * page_bytes, page_bytes);
        }
        memcpy(sectors, take(&terrain_file, sector_count * sizeof *sectors), sector_count * sizeof *sectors);
        if (next_written) {
            memcpy(next_live, take(&terrain_file, pages * 4), pages * 4);
        }

        /* The carried lights' grids that changed. */
        if (take_u32(&lights_file) != at) {
            die("%s: frame %" PRIu32 " is not where it should be", lights_file.name, at);
        }
        uint64_t lit = 0;
        for (uint32_t left = take_u32(&lights_file); left > 0; left--) {
            uint32_t slot = take_u32(&lights_file);
            if (slot >= setup.light_slots) {
                die("%s: slot %" PRIu32 " is past the last", lights_file.name, slot);
            }
            memcpy(light_grids + slot * light_bytes, take(&lights_file, light_bytes), light_bytes);
            lit |= UINT64_C(1) << slot;
        }

        Frame frame;
        read_frame(&frames_file, at, &frame);

        MorkTerrain terrain = {
            .page_count = setup.page_count,
            .page_headers = page_headers,
            .pages = page_words,
            .dirty = dirty,
            .dirty_count = changed,
            .sectors = sectors,
            .sector_count = sector_count,
            .next_live = next_live,
            .live_count = live_count,
        };
        /* The client's first pass of a frame only clears the window, and comes ahead of its uploads,
           so that the wait for the screen can't land inside them (client/src/gpu.h). */
        uint64_t began = cpu_ns();
        glBindFramebuffer(GL_FRAMEBUFFER, 0);
        glDisable(GL_FRAMEBUFFER_SRGB);
        glEnable(GL_SCISSOR_TEST);
        glViewport(0, 0, window_width, window_height);
        glScissor(0, 0, window_width, window_height);
        const float letterbox[4] = { setup.letterbox[0], setup.letterbox[1], setup.letterbox[2], 1.0f };
        glClearBufferfv(GL_COLOR, 0, letterbox);
        uint64_t cleared = cpu_ns() - began;

        began = cpu_ns();
        if (!terrain_cull_take(&cull, &terrain)) {
            die("the cull refused frame %" PRIu32, at);
        }
        uint64_t taken = cpu_ns() - began;

        /* Every write to a staging buffer comes before its first copy in the frame. */
        began = cpu_ns();
        memcpy(sorted, dirty, (size_t)changed * sizeof *sorted);
        qsort(sorted, changed, sizeof *sorted, by_page);
        for (uint32_t first = 0, end = 0; first < changed; first = end) {
            for (end = first + 1; end < changed && sorted[end] == sorted[end - 1] + 1;) {
                end++;
            }
            size_t page = sorted[first], count = end - first;
            stage(&quads, at, page_words, page * page_bytes, count * page_bytes);
            stage(&headers, at, page_headers, page * header_bytes, count * header_bytes);
        }
        for (uint32_t first = 0, end = 0; first < changed; first = end) {
            for (end = first + 1; end < changed && sorted[end] == sorted[end - 1] + 1;) {
                end++;
            }
            size_t page = sorted[first], count = end - first;
            copy(&quads, page * page_bytes, count * page_bytes);
            copy(&headers, page * header_bytes, count * header_bytes);
        }
        /* The empty grid of cracks, once: there are no cracks. */
        if (at == 0) {
            stage(&grids, at, grid_words, 0, grids_bytes);
            copy(&grids, 0, grids_bytes);
        }
        for (uint32_t slot = 0; slot < setup.light_slots; slot++) {
            if ((lit >> slot & 1) != 0) {
                stage(&carried, at, light_grids, slot * light_bytes, light_bytes);
            }
        }
        for (uint32_t slot = 0; slot < setup.light_slots; slot++) {
            if ((lit >> slot & 1) != 0) {
                copy(&carried, slot * light_bytes, light_bytes);
            }
        }
        uint64_t uploaded = cpu_ns() - began;

        began = cpu_ns();
        terrain_cull_list(&cull, &frame.camera, frame.aspect);
        times[CULL][at] = taken + cpu_ns() - began;

        const uint32_t *lists[PROGRAMS] = { cull.drawn_runs, cull.cracked_runs, cull.ladder_runs, cull.trim_runs,
                                            cull.cracked_trim_runs };
        const uint32_t counts[PROGRAMS] = { cull.drawn_count, cull.cracked_count, cull.ladder_count, cull.trim_count,
                                            cull.cracked_trim_count };
        for (int list = 0; list < PROGRAMS; list++) {
            if (counts[list] != frame.counts[list]
                || memcmp(lists[list], frame.runs[list], (size_t)counts[list] * 4) != 0) {
                die("frame %" PRIu32 ": the cull lists other runs for %s than the client's did", at,
                    PROGRAM_NAMES[list]);
            }
            runs_drawn[list] += counts[list];
        }
        /* carried_count, at its place in the block. */
        int32_t lights;
        memcpy(&lights, frame.carried + 16, sizeof lights);
        most_lights = lights > most_lights ? lights : most_lights;

        began = cpu_ns();
        for (int list = 0; list < PROGRAMS; list++) {
            if (counts[list] > 0) {
                stage(&drawn[list], at, lists[list], 0, (size_t)counts[list] * 4);
                copy(&drawn[list], 0, (size_t)counts[list] * 4);
            }
        }
        times[UPLOAD][at] = uploaded + cpu_ns() - began;

        began = cpu_ns();
        /* The world's pass. */
        glEnable(GL_FRAMEBUFFER_SRGB);
        glBindFramebuffer(GL_FRAMEBUFFER, world);
        glViewport(0, 0, width, height);
        glScissor(0, 0, width, height);
        glColorMask(GL_TRUE, GL_TRUE, GL_TRUE, GL_TRUE);
        glDepthMask(GL_TRUE);
        glDepthFunc(GL_ALWAYS);
        glClearBufferfv(GL_COLOR, 0, frame.clear);
        const float farthest = 1.0f;
        glClearBufferfv(GL_DEPTH, 0, &farthest);
        glQueryCounter(queries[at][0], GL_TIMESTAMP);
        glEnable(GL_DEPTH_TEST);
        glDepthFunc(GL_LESS);
        glEnable(GL_CULL_FACE);
        glCullFace(GL_BACK);
        glFrontFace(GL_CCW);
        glDisable(GL_BLEND);
        glActiveTexture(GL_TEXTURE0);
        const uint8_t *blocks[BLOCKS] = {
            [PLACEMENT] = frame.placement, [LIGHT] = frame.light, [SKY] = frame.sky,  [CARRIED] = frame.carried,
            [BEAM] = frame.beam,           [CRACKS] = fixed[CRACKS], [PAINT] = fixed[PAINT], [TRIMS] = fixed[TRIMS],
        };
        for (int pass = 0; pass < PROGRAMS; pass++) {
            int program = DRAW_ORDER[pass];
            if (counts[program] == 0 || program == without) {
                continue;
            }
            glUseProgram(programs[program]);
            const Buffer *bound[] = { &quads, &headers, &drawn[program], &carried, &boxes, &grids };
            /* The crack grids and lines are bound for the programs that draw cracks. */
            bool cracked = program == CRACKED || program == CRACKED_TRIM || program == LADDERS;
            for (GLuint binding = 0; binding <= (cracked ? GRIDS_AT : BEAMS_AT); binding++) {
                glBindBufferRange(GL_SHADER_STORAGE_BUFFER, binding, bound[binding]->storage, 0,
                                  (GLsizeiptr)bound[binding]->bytes);
            }
            if (cracked) {
                glBindTexture(GL_TEXTURE_2D_ARRAY, crack_faces);
                glBindSampler(0, crack_sampler);
            }
            for (size_t i = 0; i < UNIFORMS; i++) {
                /* A uniform never set holds 0, and so no light is listed. */
                if (locations[program][i] >= 0 && !(program == unlit && uniforms[i].block == CARRIED)) {
                    set_uniform(locations[program][i], &uniforms[i], blocks[uniforms[i].block]);
                }
            }
            bool trim = program == TRIM || program == CRACKED_TRIM;
            glDrawArraysInstanced(trim ? GL_TRIANGLES : GL_TRIANGLE_STRIP, 0, trim ? 3 : 4,
                                  (GLsizei)(counts[program] * setup.run_quads));
        }
        glQueryCounter(queries[at][1], GL_TIMESTAMP);

        /* The window's pass: the world as large as it fits with its shape kept, centred. */
        glQueryCounter(queries[at][2], GL_TIMESTAMP);
        glDisable(GL_FRAMEBUFFER_SRGB);
        glBindFramebuffer(GL_FRAMEBUFFER, 0);
        glViewport(0, 0, window_width, window_height);
        glScissor(0, 0, window_width, window_height);
        float scale_x = (float)window_width / (float)width, scale_y = (float)window_height / (float)height;
        float scale = scale_x < scale_y ? scale_x : scale_y;
        float fit_width = (float)width * scale, fit_height = (float)height * scale;
        int left = (int)(((float)window_width - fit_width) / 2), top = (int)(((float)window_height - fit_height) / 2);
        glViewport(left, window_height - (top + (int)fit_height), (int)fit_width, (int)fit_height);
        glUseProgram(blit);
        glDepthFunc(GL_ALWAYS);
        glDepthMask(GL_FALSE);
        glDisable(GL_CULL_FACE);
        glBindTexture(GL_TEXTURE_2D, colour);
        glBindSampler(0, sampler);
        glDrawArrays(GL_TRIANGLES, 0, 3);
        glViewport(0, 0, window_width, window_height);
        glQueryCounter(queries[at][3], GL_TIMESTAMP);
        times[DRAWS][at] = cleared + cpu_ns() - began;
        gl_check("a frame");

        if (at % SHOT_EVERY == 0) {
            read_back(windowed, window_width, window_height);
            glBindFramebuffer(GL_FRAMEBUFFER, world);
            read_back(shown, width, height);
            char path[4096];
            snprintf(path, sizeof path, "%s/replay_%04" PRIu32 ".png", out, at);
            if (!png_write_rgba_bottom_up(path, shown, width, height)) {
                die("cannot write %s", path);
            }
            snprintf(path, sizeof path, "%s/client_%04" PRIu32 ".png", dir, at);
            int client_width, client_height;
            uint8_t *client = read_png(path, &client_width, &client_height);
            if (client_width != width || client_height != height) {
                die("%s is %dx%d, the world %dx%d", path, client_width, client_height, width, height);
            }
            Apart apart = {}, window_apart = {};
            for (int y = 0; y < height; y++) {
                for (int x = 0; x < width; x++) {
                    const uint8_t *mine = shown + ((size_t)(height - 1 - y) * (size_t)width + (size_t)x) * 4;
                    apart_by(&apart, mine, client + ((size_t)y * (size_t)width + (size_t)x) * 3);
                }
            }
            printf("frame %" PRIu32 ": against the client's picture, largest difference %d of 255, %zu pixels "
                   "differ, %zu by more than %d",
                   at, apart.most, apart.differing, apart.over, MOST_APART);
            /* A window of the render's size shows the world pixel for pixel. */
            if (window_width == width && window_height == height) {
                for (size_t pixel = 0; pixel < (size_t)width * (size_t)height; pixel++) {
                    apart_by(&window_apart, shown + pixel * 4, windowed + pixel * 4);
                }
                printf("; the window against the world, %d", window_apart.most);
            }
            printf("\n");
            red |= apart.most > MOST_APART || window_apart.most > MOST_APART;
            free(client);
        }
        glXSwapBuffers(display, window);
    }

    printf("frame, microseconds of this thread: cull, upload, draw calls; of the GPU: terrain, window pass\n");
    for (uint32_t at = 0; at < frames; at++) {
        GLuint64 stamp[4];
        for (int i = 0; i < 4; i++) {
            glGetQueryObjectui64v(queries[at][i], GL_QUERY_RESULT, &stamp[i]);
        }
        times[GPU_TERRAIN][at] = stamp[1] - stamp[0];
        times[GPU_WINDOW][at] = stamp[3] - stamp[2];
        printf("%4" PRIu32, at);
        for (int what = 0; what < TIMES; what++) {
            printf(" %10.1f", (double)times[what][at] / 1000);
        }
        printf("\n");
    }
    /* Frame 0 uploads every page and compiles what is drawn first, which no later frame does. */
    if (frames > 1) {
        summarise(times, 1, frames);
    }
    /* Again, beside the figures it bears on. */
    print_swap_interval();
    printf("runs drawn over all frames:");
    for (int list = 0; list < PROGRAMS; list++) {
        printf(" %s %" PRIu64 "%s", PROGRAM_NAMES[list], runs_drawn[list], list + 1 < PROGRAMS ? "," : "");
    }
    printf("; most carried lights in a frame %" PRId32 "\n", most_lights);
    printf("%s\n", red ? "RED: the picture is not the client's" : "the picture is the client's");
    return red;
}
