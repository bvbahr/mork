#include "look_tour.h"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "look.h"
#include "measure.h"
#include "platform.h"

enum { MOST_SAMPLES = 96, MOST_FRAMES = 2048 };

typedef struct Sample {
    char label[64];
    char figures[1024];
    int drawn, torch;
    float eye[3], target[3];
    /* In degrees, or 0 for the client's own. */
    float fov;
} Sample;

/* The spans a sample reports, of each timed frame. */
enum { TIMED_FRAME, TIMED_TERRAIN, TIMED_FIGURES, TIMED };
static const GpuSpan SPAN_OF[TIMED] = { GPU_SPAN_FRAME, GPU_SPAN_TERRAIN, GPU_SPAN_FIGURES };

static struct {
    bool read;
    bool on;
    bool done;
    Sample samples[MOST_SAMPLES];
    int count, at;
    int frames, warm;
    /* The sample at hand: whether it is set up, since when, since when the view has been ready, how many
       chunks were held then, the frames warmed, and the first frame timed, 0 before it. */
    bool placed;
    uint64_t placed_ms, ready_ms, held_ms;
    uint32_t held;
    int warmed;
    uint64_t first;
    float us[TIMED][MOST_FRAMES];
    int taken;
    LookDrawn last;
    char shot[1280];
} tour;

static void give_up(const char *why, const char *what)
{
    printf("look-tour: failed %s: %s\n", what, why);
    fflush(stdout);
    tour.done = true;
}

static void read_tour(const char *path)
{
    FILE *file = fopen(path, "r");
    if (file == nullptr) {
        give_up("cannot read it", path);
        return;
    }
    char line[2048];
    while (fgets(line, sizeof line, file) != nullptr) {
        Sample sample = {};
        float *e = sample.eye, *t = sample.target;
        if (sscanf(line, "frames %d %d", &tour.frames, &tour.warm) == 2) {
            continue;
        }
        if (sscanf(line, "sample %63s %1023s %d %d %f %f %f %f %f %f %f", sample.label, sample.figures, &sample.drawn,
                   &sample.torch, &e[0], &e[1], &e[2], &t[0], &t[1], &t[2], &sample.fov)
                != 11
            || tour.count == MOST_SAMPLES) {
            give_up("a line it cannot take", line);
            break;
        }
        tour.samples[tour.count++] = sample;
    }
    fclose(file);
    if (tour.count == 0 || tour.frames < 1 || tour.frames > MOST_FRAMES) {
        give_up("no samples, or no count of frames", path);
    }
}

bool look_tour_on(void)
{
    if (!tour.read) {
        tour.read = true;
        const char *path = getenv("MORK_LOOK_TOUR");
        tour.on = path != nullptr;
        if (tour.on) {
            read_tour(path);
        }
    }
    return tour.on;
}

bool look_tour_done(void)
{
    return tour.done;
}

bool look_tour_torch(void)
{
    return !tour.done && tour.samples[tour.at].torch != 0;
}

void look_tour_place(Camera *camera)
{
    if (tour.done) {
        return;
    }
    const Sample *sample = &tour.samples[tour.at];
    float length = 0;
    static float own_fov_y;
    own_fov_y = own_fov_y == 0 ? camera->fov_y : own_fov_y;
    camera->fov_y = sample->fov > 0 ? sample->fov * 3.14159265f / 180 : own_fov_y;
    for (int i = 0; i < 3; i++) {
        float chunk = floorf(sample->eye[i] / MORK_CHUNK_EDGE_METRES);
        camera->eye.chunk[i] = (int32_t)chunk;
        camera->eye.offset[i] = sample->eye[i] - chunk * MORK_CHUNK_EDGE_METRES;
        camera->forward[i] = sample->target[i] - sample->eye[i];
        length += camera->forward[i] * camera->forward[i];
    }
    for (int i = 0; i < 3; i++) {
        camera->forward[i] /= sqrtf(length);
    }
    if (!tour.placed) {
        tour.placed = true;
        tour.placed_ms = now_ms();
        tour.ready_ms = 0;
        tour.warmed = 0;
        tour.first = 0;
        tour.taken = 0;
        /* The plain client has no figures to set. */
        if (look_on()
            && !look_show_figures(strcmp(sample->figures, "-") == 0 ? nullptr : sample->figures, sample->drawn != 0,
                                  sample->torch != 0)) {
            give_up("its figures cannot be read", sample->label);
        }
    }
}

void look_tour_times(const GpuTimes *times)
{
    if (tour.done || tour.first == 0 || times->frame < tour.first || times->frame >= tour.first + (uint64_t)tour.frames
        || !times->timed[GPU_SPAN_FRAME] || tour.taken == MOST_FRAMES) {
        return;
    }
    for (int i = 0; i < TIMED; i++) {
        tour.us[i][tour.taken] = times->timed[SPAN_OF[i]] ? (float)times->ns[SPAN_OF[i]] / 1000 : 0;
    }
    tour.taken++;
}

static int compare_times(const void *a, const void *b)
{
    float x = *(const float *)a, y = *(const float *)b;
    return (x > y) - (x < y);
}

static void report(const MorkView *view, bool held)
{
    const Sample *sample = &tour.samples[tour.at];
    printf("look-tour: %s frames %d", sample->label, tour.taken);
    static const char *const NAMES[TIMED] = { "frame", "terrain", "figures" };
    for (int i = 0; i < TIMED; i++) {
        float *us = tour.us[i], sum = 0;
        qsort(us, (size_t)tour.taken, sizeof *us, compare_times);
        for (int f = 0; f < tour.taken; f++) {
            sum += us[f];
        }
        float mean = tour.taken > 0 ? sum / (float)tour.taken : 0;
        float p99 = tour.taken > 0 ? us[(tour.taken - 1) * 99 / 100] : 0;
        printf(" %s %.0f %.0f", NAMES[i], (double)mean, (double)p99);
    }
    printf(" drawn %u %llu %llu chunks %u %u session %s\n", (unsigned)tour.last.draws,
           (unsigned long long)(tour.last.vertices / 3), (unsigned long long)tour.last.vertices,
           (unsigned)view->world.view_distance_meshed, (unsigned)view->world.view_distance_chunks,
           held ? "held" : "ended");
    fflush(stdout);
}

/* The wall faces of the terrain held, in voxel sides: those of blocks that state a finish, and among them those with
   a tone and those with a slid corner, which the harness asks of either side of the study's comparison. */
static void report_walls(const char *label, MorkCore *core, const MorkContent *content)
{
    MorkTerrain terrain = {};
    if (mork_core_terrain(core, &terrain) != MorkResult_Ok) {
        give_up("the core gave no terrain", label);
        return;
    }
    uint64_t faces = 0, toned = 0, slid = 0;
    for (uint32_t s = 0; s < terrain.sector_count; s++) {
        uint32_t page = terrain.sectors[s].first;
        for (uint32_t n = 0; n < terrain.sectors[s].pages; n++, page = terrain.next_live[page]) {
            uint32_t count = (uint32_t)terrain.page_headers[(size_t)page * 4 + 3] & ((1u << MORK_PAGE_COUNT_BITS) - 1);
            const uint32_t *quads = &terrain.pages[(size_t)page * MORK_PAGE_QUADS * MORK_QUAD_WORDS];
            for (uint32_t q = 0; q < count; q++, quads += MORK_QUAD_WORDS) {
                if (content->blocks.finish[look_quad_block(quads)].panel[0] == 0) {
                    continue;
                }
                uint64_t area = (uint64_t)look_quad_size(quads, 0) * (uint64_t)look_quad_size(quads, 1);
                faces += area;
                toned += (quads[1] >> 6 & 7) != 0 ? area : 0;
                slid += quads[0] >> 31 ? area : 0;
            }
        }
    }
    printf("look-tour: walls %s %llu %llu %llu\n", label, (unsigned long long)faces, (unsigned long long)toned,
           (unsigned long long)slid);
}

/* Whether the view has come: whole, or no more of it for a while. */
static bool view_come(const MorkWorldStats *world, uint64_t now)
{
    constexpr uint64_t STOPPED_MS = 3000;
    uint32_t held = world->view_distance_resident + world->view_distance_meshed;
    if (held != tour.held) {
        tour.held = held;
        tour.held_ms = now;
    }
    return measure_view_whole(world) || (held > 0 && now - tour.held_ms > STOPPED_MS);
}

const char *look_tour_step(const MorkView *view, bool ready, bool held, MorkCore *core, const MorkContent *content)
{
    /* A moved camera takes a while to show what of the view is missing, and a set figure a frame to stand. */
    constexpr uint64_t PLACED_MS = 1500;
    constexpr uint64_t READY_MS = 1000;
    constexpr uint64_t NEVER_MS = 180000;
    if (tour.done || !tour.placed || view == nullptr) {
        return nullptr;
    }
    const char *label = tour.samples[tour.at].label;
    uint64_t now = now_ms();
    uint64_t frame = gpu_timer_frame();
    if (tour.first == 0) {
        bool rests = view_come(&view->world, now) && ready;
        tour.ready_ms = !rests ? 0 : tour.ready_ms == 0 ? now : tour.ready_ms;
        if (now - tour.placed_ms > NEVER_MS) {
            give_up("the view never rested", label);
        } else if (tour.ready_ms != 0 && now - tour.ready_ms > READY_MS && now - tour.placed_ms > PLACED_MS
                   && ++tour.warmed > tour.warm) {
            tour.first = frame + 1;
        }
        return nullptr;
    }
    if (frame < tour.first + (uint64_t)tour.frames) {
        tour.last = look_drawn();
        return nullptr;
    }
    /* The last frames' times come in frames later. */
    if (frame < tour.first + (uint64_t)tour.frames + GPU_TIMER_RING) {
        return nullptr;
    }
    report_walls(label, core, content);
    report(view, held);
    const char *folder = getenv("MORK_LOOK_TOUR_SHOTS");
    snprintf(tour.shot, sizeof tour.shot, "%s/%s.png", folder != nullptr ? folder : "", label);
    tour.placed = false;
    if (++tour.at == tour.count) {
        printf("look-tour: done %d\n", tour.count);
        fflush(stdout);
        tour.done = true;
    }
    return folder != nullptr ? tour.shot : nullptr;
}
